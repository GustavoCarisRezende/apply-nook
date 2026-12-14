//! Automatic copy of the database, taken before a schema migration and kept next to it.
//!
//! There is one file per schema version left behind, `<name>-before-update-v<version>.db`
//! (`apply-nook-before-update-v6.db`). A migration that fails half way, tried again at every
//! opening, rewrites the copy of the version it stopped at instead of pushing the older ones
//! out. After a successful migration the [`KEPT`] most recent copies stay: the one just made
//! and the highest versions among the others.

use crate::db::{migrations, LATEST_SCHEMA_VERSION};
use crate::error::{CoreError, Result};
use crate::util::new_id;
use rusqlite::types::{ToSqlOutput, ValueRef};
use rusqlite::Connection;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// How many copies stay after a migration.
const KEPT: usize = 3;

/// Between the name of the database and what tells its copies apart.
const MARK: &str = "-before-update-";

fn folder(db: &Path) -> &Path {
    db.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."))
}

fn sibling(db: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = db.file_stem().unwrap_or_default().to_owned();
    name.push(MARK);
    name.push(suffix);
    folder(db).join(name)
}

/// The copy of the database at `db` as it was in schema `version`.
fn path_for(db: &Path, version: i64) -> PathBuf {
    sibling(db, &format!("v{version}.db"))
}

/// Copies the database open in `conn` (file `db`) before it is migrated. The copy is a
/// consistent snapshot, including what is still only in the WAL, and takes its name only
/// once complete and on disk. `None` when another process migrated the database meanwhile.
pub(crate) fn save(conn: &Connection, db: &Path) -> Result<Option<PathBuf>> {
    let partial = sibling(db, &format!("{}.tmp", new_id()));
    let saved = save_as(conn, db, &partial);
    if !matches!(saved, Ok(Some(_))) {
        let _ = std::fs::remove_file(&partial);
    }
    saved
}

fn save_as(conn: &Connection, db: &Path, partial: &Path) -> Result<Option<PathBuf>> {
    let target = ToSqlOutput::Borrowed(ValueRef::Text(partial.as_os_str().as_encoded_bytes()));
    conn.execute("VACUUM INTO ?1", [target])?;
    // Named after what it holds, which another process may have changed since it was read.
    let held = migrations::schema_version(&Connection::open(partial)?)?;
    if held >= LATEST_SCHEMA_VERSION {
        return Ok(None);
    }
    if held < 1 {
        return Err(CoreError::Corrupt("the copy made before the update holds no database".into()));
    }
    // Readable by whoever can read the database, no one else.
    if let Ok(metadata) = std::fs::metadata(db) {
        let _ = std::fs::set_permissions(partial, metadata.permissions());
    }
    std::fs::OpenOptions::new().write(true).open(partial)?.sync_all()?;
    let copy = path_for(db, held);
    std::fs::rename(partial, &copy)?;
    Ok(Some(copy))
}

/// Every file this module wrote for `db`: finished copies with their version, and partial
/// ones left by an interrupted copy (no version).
fn list(db: &Path) -> std::io::Result<Vec<(Option<i64>, PathBuf)>> {
    let prefix = sibling(db, "").file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder(db))? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(suffix) = name.strip_prefix(&prefix) else { continue };
        let version = suffix.strip_prefix('v').and_then(|s| s.strip_suffix(".db")).and_then(|s| s.parse().ok());
        if version.is_some() || suffix.ends_with(".tmp") {
            found.push((version, entry.path()));
        }
    }
    Ok(found)
}

/// Removes the copies beyond [`KEPT`], never `newest`. Best effort: the migration is done.
pub(crate) fn prune(db: &Path, newest: &Path) {
    let Ok(found) = list(db) else { return };
    let mut older: Vec<(i64, PathBuf)> =
        found.into_iter().filter_map(|(v, path)| Some((v?, path))).filter(|(_, path)| path.file_name() != newest.file_name()).collect();
    older.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    for (_, path) in older.into_iter().skip(KEPT - 1) {
        let _ = std::fs::remove_file(path);
    }
}

/// Removes every copy of `db` (factory reset).
pub(crate) fn remove_all(db: &Path) -> Result<()> {
    for (_, path) in list(db)? {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::configure;
    use crate::Store;

    const OLD: i64 = LATEST_SCHEMA_VERSION - 1;

    /// A database one version behind, left open with a row that is only in the WAL.
    fn old_database(path: &Path) -> Connection {
        let mut conn = Connection::open(path).unwrap();
        configure(&conn, true).unwrap();
        conn.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
        migrations::migrate(&mut conn, OLD).unwrap();
        conn.execute("INSERT INTO meta (key, value) VALUES ('probe', 'kept')", []).unwrap();
        conn
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn copies(db: &Path) -> Vec<String> {
        let mut names: Vec<String> =
            list(db).unwrap().into_iter().map(|(_, p)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn version_of(path: &Path) -> i64 {
        migrations::schema_version(&Connection::open(path).unwrap()).unwrap()
    }

    #[test]
    fn an_old_database_is_copied_before_it_is_migrated() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("apply-nook.db");
        let other_process = old_database(&db);

        Store::open(&db).unwrap();

        assert_eq!(version_of(&db), LATEST_SCHEMA_VERSION);
        let name = format!("apply-nook-before-update-v{OLD}.db");
        assert_eq!(copies(&db), [name.clone()]);
        // The copy is one file on its own, readable in the old version, WAL content included.
        drop(other_process);
        assert_eq!(files(dir.path()).iter().filter(|f| f.starts_with(&name)).count(), 1);
        let copy = Connection::open(path_for(&db, OLD)).unwrap();
        assert_eq!(migrations::schema_version(&copy).unwrap(), OLD);
        let row: String = copy.query_row("SELECT value FROM meta WHERE key = 'probe'", [], |r| r.get(0)).unwrap();
        assert_eq!(row, "kept");
        let check: String = copy.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
        assert_eq!(check, "ok");
    }

    #[test]
    fn a_new_or_current_database_is_not_copied() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("apply-nook.db");
        Store::open(&db).unwrap();
        Store::open(&db).unwrap();
        assert!(copies(&db).is_empty(), "{:?}", files(dir.path()));
    }

    #[test]
    fn a_failed_copy_stops_the_migration() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("apply-nook.db");
        drop(old_database(&db));
        // A folder where the copy should go.
        std::fs::create_dir_all(path_for(&db, OLD).join("in the way")).unwrap();

        assert!(Store::open(&db).is_err());

        assert_eq!(version_of(&db), OLD);
        assert!(!files(dir.path()).iter().any(|f| f.ends_with(".tmp")), "{:?}", files(dir.path()));
    }

    #[test]
    fn the_last_copies_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("apply-nook.db");
        drop(old_database(&db));
        // Made by earlier updates (numbers no real schema reaches) and by someone else.
        for version in 101..=104 {
            std::fs::write(path_for(&db, version), "older copy").unwrap();
        }
        let others = ["apply-nook.backup", "apply-nook-before-update-notes.txt", "other-before-update-v1.db"];
        for name in others {
            std::fs::write(dir.path().join(name), "not ours").unwrap();
        }
        // Left by an earlier try at the same version: the new one takes its place.
        std::fs::write(path_for(&db, OLD), "half a migration ago").unwrap();

        Store::open(&db).unwrap();

        let mut kept = vec![
            "apply-nook-before-update-v103.db".to_owned(),
            "apply-nook-before-update-v104.db".to_owned(),
            format!("apply-nook-before-update-v{OLD}.db"),
        ];
        kept.sort();
        assert_eq!(copies(&db), kept);
        assert_eq!(version_of(&path_for(&db, OLD)), OLD);
        for name in others {
            assert!(dir.path().join(name).exists(), "{name}");
        }
    }

    #[test]
    fn factory_reset_erases_the_copies() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("apply-nook.db");
        drop(old_database(&db));
        let store = Store::open(&db).unwrap();
        std::fs::write(sibling(&db, "interrupted.tmp"), "half a copy").unwrap();
        std::fs::write(dir.path().join("mine.backup"), "exported").unwrap();
        assert_eq!(copies(&db).len(), 2);

        store.factory_reset().unwrap();

        assert!(copies(&db).is_empty(), "{:?}", files(dir.path()));
        assert!(dir.path().join("mine.backup").exists());
    }
}
