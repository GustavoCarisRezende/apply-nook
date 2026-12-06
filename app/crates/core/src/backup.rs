//! Versioned logical backup (JSON) and restore with validation, preparation in a
//! temporary database next to the live one, atomic swap and rollback.
//!
//! The backup holds the person's data and history. Operational state — generation
//! queue, MCP connections and scopes, idempotency keys, intake requests,
//! notifications, service status and installation preferences — is excluded.

use crate::db::{self, migrations, Ctx, Store, LATEST_SCHEMA_VERSION};
use crate::error::{Code, CoreError, Result};
use crate::events::InvalidationReason;
use crate::settings::{self, LastBackup};
use crate::util::{new_id, sha256_hex};
use chrono::{DateTime, Utc};
use rusqlite::types::Value;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use std::path::{Path, PathBuf};

/// Identifier written in every backup file.
pub const BACKUP_FORMAT: &str = "apply-nook-backup";
/// Version of the backup envelope.
pub const BACKUP_FORMAT_VERSION: u32 = 1;
/// Suggested file extension (provisional in the spec).
pub const BACKUP_EXTENSION: &str = "backup";

/// Tables in the backup, in an order that satisfies foreign keys on insertion.
pub const BACKUP_TABLES: &[&str] = &[
    "profile_identity",
    "experiences",
    "education",
    "projects",
    "skills",
    "skill_names",
    "experience_skills",
    "project_skills",
    "links",
    "languages",
    "certifications",
    "volunteer",
    "applications",
    "steps",
    "actions",
    "feedback",
    "events",
    "descriptions",
    "resumes",
    "resume_revisions",
    "approvals",
    "generations",
    "submissions",
    "downloads",
];

/// Installation tables carried over from the live database on restore.
const KEPT_ON_RESTORE: &[&str] = &["settings", "service_status"];

/// The backup file envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupFile {
    pub format: String,
    pub format_version: u32,
    pub schema_version: i64,
    pub created_at: DateTime<Utc>,
    pub app_version: String,
    /// SHA-256 of the compact JSON of `data`.
    pub checksum: String,
    /// `{ "tables": { name: [row objects] } }`.
    pub data: Json,
}

/// Counts of what a backup holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupCounts {
    pub applications: usize,
    pub profile_items: usize,
    pub resume_versions: usize,
    pub generations: usize,
    pub submissions: usize,
    pub downloads: usize,
    pub events: usize,
}

/// Result of exporting a backup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupSummary {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub created_at: DateTime<Utc>,
    pub counts: BackupCounts,
}

/// Result of checking a backup file before restoring it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupInspection {
    pub created_at: DateTime<Utc>,
    pub format_version: u32,
    pub schema_version: i64,
    /// Older schema: it will be upgraded during the restore ("será atualizado").
    pub will_upgrade: bool,
    pub counts: BackupCounts,
    /// Applications in the current database (for the comparison).
    pub current_applications: usize,
    /// Open generation jobs that the restore will drop.
    pub jobs_to_cancel: usize,
}

/// Options of [`Store::restore_backup`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreOptions {
    /// Directory where a backup of the current data is written first (checked by default
    /// in the UI). `None` skips it.
    pub pre_restore_backup_dir: Option<PathBuf>,
}

/// Result of a successful restore.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RestoreOutcome {
    pub pre_restore_backup: Option<BackupSummary>,
    pub counts: BackupCounts,
    /// Open jobs of the previous database (the queue restarts empty).
    pub cancelled_jobs: usize,
    /// Approvals kept as history (new first generations need a new approval).
    pub approvals_made_historical: usize,
}

/// Replaces the live database file by the prepared one. Injectable for tests.
pub trait DbSwapper {
    /// Moves `live` to `displaced`, then `prepared` to `live`.
    fn swap(&self, prepared: &Path, live: &Path, displaced: &Path) -> std::io::Result<()>;
}

/// Default swapper: two renames on the same volume.
#[derive(Debug, Default, Clone, Copy)]
pub struct RenameSwapper;

impl DbSwapper for RenameSwapper {
    fn swap(&self, prepared: &Path, live: &Path, displaced: &Path) -> std::io::Result<()> {
        std::fs::rename(live, displaced)?;
        std::fs::rename(prepared, live)
    }
}

/// Suggested file name: `apply-nook-YYYY-MM-DD-HHMM.backup`.
pub fn default_backup_file_name(at: DateTime<Utc>) -> String {
    format!("apply-nook-{}.{BACKUP_EXTENSION}", at.format("%Y-%m-%d-%H%M%S"))
}

fn value_to_json(v: Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Integer(i) => Json::from(i),
        Value::Real(f) => Json::from(f),
        Value::Text(t) => Json::from(t),
        Value::Blob(b) => {
            use base64::Engine as _;
            Json::from(base64::engine::general_purpose::STANDARD.encode(b))
        }
    }
}

fn json_to_value(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Integer(*b as i64),
        Json::Number(n) => n
            .as_i64()
            .map(Value::Integer)
            .unwrap_or_else(|| Value::Real(n.as_f64().unwrap_or_default())),
        Json::String(s) => Value::Text(s.clone()),
        other => Value::Text(other.to_string()),
    }
}

fn dump_table(conn: &Connection, table: &str) -> Result<Vec<Json>> {
    let mut stmt = conn.prepare(&format!("SELECT * FROM {table}"))?;
    let names: Vec<String> = stmt.column_names().map(|s| s.to_owned()).collect();
    let mut rows = stmt.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut obj = Map::new();
        for (i, name) in names.iter().enumerate() {
            let mut v = value_to_json(row.get::<_, Value>(i)?);
            if table == "generations" && name == "job_id" {
                v = Json::Null; // the queue is not part of the backup
            }
            obj.insert(name.clone(), v);
        }
        out.push(Json::Object(obj));
    }
    Ok(out)
}

fn tables_of(data: &Json) -> Result<&Map<String, Json>> {
    data.get("tables")
        .and_then(Json::as_object)
        .ok_or_else(|| CoreError::rule(Code::BackupInvalid))
}

fn rows_of<'a>(data: &'a Json, table: &str) -> &'a [Json] {
    data.get("tables")
        .and_then(|t| t.get(table))
        .and_then(Json::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn counts_of(data: &Json) -> BackupCounts {
    let n = |t: &str| rows_of(data, t).len();
    BackupCounts {
        applications: n("applications"),
        profile_items: ["experiences", "education", "projects", "skills", "links", "languages", "certifications", "volunteer"]
            .iter()
            .map(|t| n(t))
            .sum(),
        resume_versions: n("resume_revisions"),
        generations: n("generations"),
        submissions: n("submissions"),
        downloads: n("downloads"),
        events: n("events"),
    }
}

fn checksum(data: &Json) -> Result<String> {
    Ok(sha256_hex(serde_json::to_string(data)?.as_bytes()))
}

/// Builds the backup envelope from a consistent read.
pub(crate) fn snapshot(ctx: &Ctx<'_>) -> Result<BackupFile> {
    let mut tables = Map::new();
    for t in BACKUP_TABLES {
        tables.insert((*t).to_owned(), Json::Array(dump_table(ctx, t)?));
    }
    let mut root = Map::new();
    root.insert("tables".into(), Json::Object(tables));
    let data = Json::Object(root);
    Ok(BackupFile {
        format: BACKUP_FORMAT.into(),
        format_version: BACKUP_FORMAT_VERSION,
        schema_version: migrations::schema_version(ctx)?,
        created_at: ctx.now(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        checksum: checksum(&data)?,
        data,
    })
}

/// Parses and validates the envelope (format, version, checksum).
pub fn read_backup_file(path: &Path) -> Result<BackupFile> {
    let bytes = std::fs::read(path)?;
    let file: BackupFile =
        serde_json::from_slice(&bytes).map_err(|_| CoreError::rule(Code::BackupInvalid))?;
    if file.format != BACKUP_FORMAT {
        return Err(CoreError::rule(Code::BackupInvalid));
    }
    if file.format_version > BACKUP_FORMAT_VERSION || file.schema_version > LATEST_SCHEMA_VERSION {
        return Err(CoreError::rule(Code::BackupTooNew));
    }
    if file.schema_version < 1 {
        return Err(CoreError::rule(Code::BackupInvalid));
    }
    if checksum(&file.data)? != file.checksum {
        return Err(CoreError::rule(Code::BackupChecksumMismatch));
    }
    tables_of(&file.data)?;
    Ok(file)
}

fn insert_rows(conn: &Connection, table: &str, rows: &[Json]) -> Result<()> {
    for row in rows {
        let obj = row.as_object().ok_or_else(|| CoreError::rule(Code::BackupInvalid))?;
        let cols: Vec<&String> = obj.keys().collect();
        let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            "INSERT INTO {table} ({}) VALUES ({})",
            cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "),
            placeholders.join(", ")
        );
        let values: Vec<Value> = obj.values().map(json_to_value).collect();
        conn.execute(&sql, rusqlite::params_from_iter(values.iter()))
            .map_err(|e| match e {
                rusqlite::Error::SqliteFailure(f, _)
                    if f.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    CoreError::rule(Code::BackupBrokenReferences)
                }
                rusqlite::Error::SqliteFailure(..) => CoreError::rule(Code::BackupInvalid),
                other => other.into(),
            })?;
    }
    Ok(())
}

/// Loads a validated backup into `conn` (fresh database): migrates to the backup's
/// schema, inserts every table with foreign keys enforced, checks references, then
/// migrates to the latest schema.
fn load_into(conn: &mut Connection, file: &BackupFile) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrations::migrate(conn, file.schema_version)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM profile_identity", [])?;
    for t in BACKUP_TABLES {
        insert_rows(&tx, t, rows_of(&file.data, t))?;
    }
    let broken: i64 = tx.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
    if broken > 0 {
        return Err(CoreError::rule(Code::BackupBrokenReferences));
    }
    tx.commit()?;
    migrations::migrate(conn, LATEST_SCHEMA_VERSION)?;
    Ok(())
}

fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", new_id()));
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(())
}

fn copy_installation_state(from: &Connection, to: &Connection) -> Result<()> {
    for t in KEPT_ON_RESTORE {
        to.execute(&format!("DELETE FROM {t}"), [])?;
        insert_rows(to, t, &dump_table(from, t)?)?;
    }
    Ok(())
}

fn remove_sidecars(path: &Path) {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
}

impl Store {
    /// Writes a backup of the current data to `path` (consistent read, atomic write)
    /// and remembers it as the last backup.
    pub fn export_backup(&self, path: &Path) -> Result<BackupSummary> {
        let file = self.read(snapshot)?;
        let bytes = serde_json::to_vec_pretty(&file)?;
        write_atomically(path, &bytes)?;
        let summary = BackupSummary {
            path: path.to_owned(),
            size_bytes: bytes.len() as u64,
            created_at: file.created_at,
            counts: counts_of(&file.data),
        };
        self.write(|ctx| {
            settings::record_backup(
                ctx,
                &LastBackup {
                    at: summary.created_at,
                    path: summary.path.clone(),
                    size_bytes: summary.size_bytes,
                },
            )
        })?;
        Ok(summary)
    }

    /// Checks a backup file (integrity, version compatibility and references) and
    /// summarises it, without touching the current data.
    pub fn inspect_backup(&self, path: &Path) -> Result<BackupInspection> {
        let file = read_backup_file(path)?;
        let mut scratch = Connection::open_in_memory()?;
        load_into(&mut scratch, &file)?;
        let (current_applications, jobs_to_cancel) = self.read(|ctx| {
            let apps: i64 = ctx.query_row("SELECT COUNT(*) FROM applications", [], |r| r.get(0))?;
            let jobs: i64 = ctx.query_row(
                "SELECT COUNT(*) FROM generation_jobs WHERE state IN ('pending', 'running')",
                [],
                |r| r.get(0),
            )?;
            Ok((apps as usize, jobs as usize))
        })?;
        Ok(BackupInspection {
            created_at: file.created_at,
            format_version: file.format_version,
            schema_version: file.schema_version,
            will_upgrade: file.schema_version < LATEST_SCHEMA_VERSION,
            counts: counts_of(&file.data),
            current_applications,
            jobs_to_cancel,
        })
    }

    /// Restores a backup: optional backup of the current data, validation, preparation
    /// of a new database in a temporary file next to the live one, then — holding the
    /// store lock so this process pauses its writes — an atomic swap. Any failure keeps
    /// (or puts back) the previous database. Afterwards the queue is empty, MCP
    /// connections are gone (agents must reconnect) and approvals are kept as history.
    ///
    /// Other processes must reopen their store ([`Store::is_stale`]).
    pub fn restore_backup(&self, path: &Path, options: &RestoreOptions) -> Result<RestoreOutcome> {
        self.restore_backup_with(path, options, &RenameSwapper)
    }

    /// [`Store::restore_backup`] with an injected swap step (tests simulate failures).
    pub fn restore_backup_with(
        &self,
        path: &Path,
        options: &RestoreOptions,
        swapper: &dyn DbSwapper,
    ) -> Result<RestoreOutcome> {
        let live = self.path().ok_or_else(|| CoreError::invalid("store"))?.to_owned();
        let pre_restore_backup = match &options.pre_restore_backup_dir {
            Some(dir) => {
                let name = format!("before-restore-{}", default_backup_file_name(self.clock().now()));
                Some(self.export_backup(&dir.join(name))?)
            }
            None => None,
        };
        let file = read_backup_file(path)?;
        let prepared = live.with_file_name(format!(
            "{}.restore-{}.tmp",
            live.file_name().unwrap_or_default().to_string_lossy(),
            new_id()
        ));
        let displaced = live.with_file_name(format!(
            "{}.before-restore-{}",
            live.file_name().unwrap_or_default().to_string_lossy(),
            new_id()
        ));
        let result = self.prepare_and_swap(&file, &live, &prepared, &displaced, swapper);
        let _ = std::fs::remove_file(&prepared);
        remove_sidecars(&prepared);
        let (cancelled_jobs, approvals) = result?;
        let _ = std::fs::remove_file(&displaced);
        remove_sidecars(&displaced);
        Ok(RestoreOutcome {
            pre_restore_backup,
            counts: counts_of(&file.data),
            cancelled_jobs,
            approvals_made_historical: approvals,
        })
    }

    fn prepare_and_swap(
        &self,
        file: &BackupFile,
        live: &Path,
        prepared: &Path,
        displaced: &Path,
        swapper: &dyn DbSwapper,
    ) -> Result<(usize, usize)> {
        let mut guard = self.lock();
        let cancelled_jobs: i64 = guard.query_row(
            "SELECT COUNT(*) FROM generation_jobs WHERE state IN ('pending', 'running')",
            [],
            |r| r.get(0),
        )?;
        let approvals = {
            let mut conn = Connection::open(prepared)?;
            load_into(&mut conn, file)?;
            migrations::ensure_defaults(&conn, self.clock().now())?;
            copy_installation_state(&guard, &conn)?;
            let n = crate::resumes::invalidate_all_approvals(
                &Ctx::new(&conn, self.clock()),
                InvalidationReason::Restored,
            )?;
            conn.pragma_update(None, "journal_mode", "DELETE")?;
            n
        };
        guard.pragma_update(None, "wal_checkpoint", "TRUNCATE").ok();
        let placeholder = Connection::open_in_memory()?;
        let old = std::mem::replace(&mut *guard, placeholder);
        drop(old);

        let reopen = |p: &Path| -> Result<Connection> {
            let c = Connection::open(p)?;
            db::configure(&c, true)?;
            Ok(c)
        };
        match swapper.swap(prepared, live, displaced) {
            Ok(()) => {
                remove_sidecars(live);
                match reopen(live) {
                    Ok(conn) => {
                        *guard = conn;
                        Ok((cancelled_jobs as usize, approvals))
                    }
                    Err(e) => {
                        let _ = std::fs::rename(live, prepared);
                        let _ = std::fs::rename(displaced, live);
                        *guard = reopen(live)?;
                        Err(e)
                    }
                }
            }
            Err(_) => {
                if !live.exists() && displaced.exists() {
                    std::fs::rename(displaced, live)?;
                }
                *guard = reopen(live)?;
                Err(CoreError::rule(Code::RestoreSwapFailed))
            }
        }
    }
}

