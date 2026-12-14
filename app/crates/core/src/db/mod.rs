//! Opening, migrating and accessing the SQLite database.
//!
//! # Concurrency model
//!
//! A [`Store`] owns **one** SQLite connection behind a `Mutex`. It is `Send + Sync`
//! and meant to be shared with `Arc<Store>` between the UI thread and background
//! worker threads of the same process; calls are serialised by the mutex and each
//! call is a short transaction. Slow work (running the PDF helper) is always done
//! *outside* the lock: services read what they need, release the store, run the
//! helper and come back to publish.
//!
//! Separate processes (desktop, MCP adapter, MCP service) each open their own
//! `Store` on the same file. The database runs in WAL mode with a 5 s busy
//! timeout, and every write uses `BEGIN IMMEDIATE`, so the write lock is taken
//! up front: publish/cancel/finalize races are decided by whoever gets the lock
//! first and the loser re-reads the committed state.

pub(crate) mod migration_copy;
pub(crate) mod migrations;

pub use migrations::{LATEST_SCHEMA_VERSION, MIGRATIONS};

use crate::clock::{Clock, SystemClock};
use crate::error::{CoreError, Result};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// File name of the database inside the data directory.
pub const DB_FILE_NAME: &str = "apply-nook.db";

/// Environment variable that overrides the data directory.
pub const DATA_DIR_ENV: &str = "APPLY_NOOK_DATA_DIR";

/// The data directory: `$APPLY_NOOK_DATA_DIR` or `dirs::data_dir()/apply-nook`.
pub fn default_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(DATA_DIR_ENV) {
        return PathBuf::from(dir);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("apply-nook")
}

/// Default database path inside [`default_data_dir`].
pub fn default_db_path() -> PathBuf {
    default_data_dir().join(DB_FILE_NAME)
}

/// Why a database could not be opened, by what the person can do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFailure {
    /// Written by a newer version of the app: update the app.
    NewerVersion,
    /// Not a database, or damaged: restore a backup.
    Damaged,
    /// Permissions, disk space, another program…
    Unreadable,
}

impl OpenFailure {
    pub fn of(error: &CoreError) -> Self {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        match error {
            CoreError::SchemaMismatch { found, expected } if found > expected => Self::NewerVersion,
            CoreError::Corrupt(_) | CoreError::Json(_) => Self::Damaged,
            CoreError::Db(rusqlite::Error::SqliteFailure(f, _)) if matches!(f.code, DatabaseCorrupt | NotADatabase) => {
                Self::Damaged
            }
            _ => Self::Unreadable,
        }
    }
}

/// Handle to the Apply Nook database. All services are methods on `Store`.
pub struct Store {
    path: Option<PathBuf>,
    conn: Mutex<Connection>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("path", &self.path).finish()
    }
}

/// Connection plus clock handed to service internals inside a transaction.
pub(crate) struct Ctx<'a> {
    conn: &'a Connection,
    clock: &'a dyn Clock,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Ctx { conn, clock }
    }
    /// Current instant.
    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }
    /// Local calendar date.
    pub(crate) fn today(&self) -> NaiveDate {
        self.clock.today()
    }
    /// The clock itself.
    pub(crate) fn clock(&self) -> &dyn Clock {
        self.clock
    }
}

impl Deref for Ctx<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.conn
    }
}

impl Store {
    /// Opens (creating if needed) and migrates the database at `path`. Used by the desktop.
    ///
    /// Before migrating an existing database, a copy of it is saved next to it (see
    /// `db/migration_copy.rs`); if the copy fails, nothing is migrated.
    pub fn open(path: impl AsRef<Path>) -> Result<Store> {
        Self::open_with_clock(path, Arc::new(SystemClock))
    }

    /// Same as [`Store::open`] with an injected clock.
    pub fn open_with_clock(path: impl AsRef<Path>, clock: Arc<dyn Clock>) -> Result<Store> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        // Before the pragmas: a database from a newer version is left exactly as it is.
        conn.busy_timeout(Duration::from_secs(5))?;
        let found = migrations::schema_version(&conn)?;
        if found > LATEST_SCHEMA_VERSION {
            return Err(CoreError::SchemaMismatch { found, expected: LATEST_SCHEMA_VERSION });
        }
        // Before the pragmas too: without a copy, the database stays as it was.
        let copy = if (1..LATEST_SCHEMA_VERSION).contains(&found) { migration_copy::save(&conn, path)? } else { None };
        configure(&conn, true)?;
        migrations::migrate(&mut conn, LATEST_SCHEMA_VERSION)?;
        migrations::ensure_defaults(&conn, clock.now())?;
        if let Some(copy) = copy {
            migration_copy::prune(path, &copy);
        }
        Ok(Store {
            path: Some(path.to_owned()),
            conn: Mutex::new(conn),
            clock,
        })
    }

    /// Opens an existing database without migrating (MCP adapter and service).
    /// Fails with [`CoreError::SchemaMismatch`] if the schema differs from this binary's.
    pub fn open_no_migrate(path: impl AsRef<Path>) -> Result<Store> {
        Self::open_no_migrate_with_clock(path, Arc::new(SystemClock))
    }

    /// Same as [`Store::open_no_migrate`] with an injected clock.
    pub fn open_no_migrate_with_clock(
        path: impl AsRef<Path>,
        clock: Arc<dyn Clock>,
    ) -> Result<Store> {
        let path = path.as_ref();
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        configure(&conn, true)?;
        let found = migrations::schema_version(&conn)?;
        if found != LATEST_SCHEMA_VERSION {
            return Err(CoreError::SchemaMismatch {
                found,
                expected: LATEST_SCHEMA_VERSION,
            });
        }
        Ok(Store {
            path: Some(path.to_owned()),
            conn: Mutex::new(conn),
            clock,
        })
    }

    /// A fresh, migrated in-memory database (tests, demo screenshots).
    pub fn open_in_memory() -> Result<Store> {
        Self::open_in_memory_with_clock(Arc::new(SystemClock))
    }

    /// Same as [`Store::open_in_memory`] with an injected clock.
    pub fn open_in_memory_with_clock(clock: Arc<dyn Clock>) -> Result<Store> {
        let mut conn = Connection::open_in_memory()?;
        configure(&conn, false)?;
        migrations::migrate(&mut conn, LATEST_SCHEMA_VERSION)?;
        migrations::ensure_defaults(&conn, clock.now())?;
        Ok(Store {
            path: None,
            conn: Mutex::new(conn),
            clock,
        })
    }

    /// Path of the database file (`None` for in-memory stores).
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The clock used by this store.
    pub fn clock(&self) -> &dyn Clock {
        &*self.clock
    }

    /// Shared handle to the clock.
    pub fn clock_arc(&self) -> Arc<dyn Clock> {
        self.clock.clone()
    }

    /// Schema version (`PRAGMA user_version`) of the open database.
    pub fn schema_version(&self) -> Result<i64> {
        self.read(|ctx| migrations::schema_version(ctx))
    }

    /// Identifier of this database instance; changes when a backup is restored.
    pub fn instance_id(&self) -> Result<String> {
        self.read(|ctx| migrations::instance_id(ctx))
    }

    /// True when the file on disk was replaced by another one, or migrated by another
    /// version, since this store opened it. A restore is not such a case: it writes into the
    /// same file, so an open store already reads the restored data. Long-lived MCP processes
    /// should reopen when this is true: opening again fails on a schema this binary does not
    /// know.
    pub fn is_stale(&self) -> Result<bool> {
        let Some(path) = &self.path else {
            return Ok(false);
        };
        let mine = self.instance_id()?;
        let fresh = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        fresh.busy_timeout(Duration::from_secs(5))?;
        if migrations::schema_version(&fresh)? != LATEST_SCHEMA_VERSION {
            return Ok(true);
        }
        Ok(migrations::instance_id(&fresh)? != mine)
    }

    /// A token that moves whenever the data changes: commits by this process (rows changed
    /// through its connection) and commits by other processes such as the MCP service
    /// (`PRAGMA data_version`). The desktop polls it to refresh the screen it shows.
    pub fn change_token(&self) -> Result<u64> {
        let conn = self.lock();
        let external: i64 = conn.query_row("PRAGMA data_version", [], |r| r.get(0))?;
        let own = conn.total_changes();
        Ok((external as u64).wrapping_shl(32) ^ own)
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs `f` inside a deferred (read) transaction for a consistent snapshot.
    pub(crate) fn read<T>(&self, f: impl FnOnce(&Ctx<'_>) -> Result<T>) -> Result<T> {
        let mut guard = self.lock();
        let tx = guard.transaction_with_behavior(TransactionBehavior::Deferred)?;
        let out = f(&Ctx::new(&tx, &*self.clock))?;
        tx.finish()?;
        Ok(out)
    }

    /// Runs `f` inside a `BEGIN IMMEDIATE` transaction; commits on `Ok`, rolls back on `Err`.
    pub(crate) fn write<T>(&self, f: impl FnOnce(&Ctx<'_>) -> Result<T>) -> Result<T> {
        let mut guard = self.lock();
        let tx = guard.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let out = f(&Ctx::new(&tx, &*self.clock))?;
        tx.commit()?;
        Ok(out)
    }
}

/// Applies the connection pragmas used by every process.
pub(crate) fn configure(conn: &Connection, wal: bool) -> Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    if wal {
        let mode: String = conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(std::io::Error::other(format!("journal_mode is {mode}")).into());
        }
        conn.pragma_update(None, "synchronous", "NORMAL")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_store_is_migrated() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    }

    #[test]
    fn open_no_migrate_rejects_unknown_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "user_version", 0).unwrap();
        }
        match Store::open_no_migrate(&path) {
            Err(CoreError::SchemaMismatch { found: 0, .. }) => {}
            other => panic!("unexpected {other:?}"),
        }
        Store::open(&path).unwrap();
        let store = Store::open_no_migrate(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
        assert!(!store.is_stale().unwrap());
    }

    #[test]
    fn an_open_store_is_stale_after_another_version_migrates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        Store::open(&path).unwrap();
        let service = Store::open_no_migrate(&path).unwrap();
        Connection::open(&path).unwrap().pragma_update(None, "user_version", LATEST_SCHEMA_VERSION + 1).unwrap();
        assert!(service.is_stale().unwrap());
        assert!(matches!(Store::open_no_migrate(&path), Err(CoreError::SchemaMismatch { .. })));
    }

    #[test]
    fn open_failures_are_told_apart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        let failure = |p: &Path| OpenFailure::of(&Store::open(p).unwrap_err());

        // Not in WAL mode, so that any pragma written on the way would show.
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", LATEST_SCHEMA_VERSION + 1).unwrap();
        drop(conn);
        let before = std::fs::read(&path).unwrap();
        assert_eq!(failure(&path), OpenFailure::NewerVersion);
        assert_eq!(std::fs::read(&path).unwrap(), before, "left as it was");

        let garbage = dir.path().join("garbage.db");
        std::fs::write(&garbage, "not a database ".repeat(1000)).unwrap();
        assert_eq!(failure(&garbage), OpenFailure::Damaged);
        assert_eq!(std::fs::read_to_string(&garbage).unwrap(), "not a database ".repeat(1000), "left as it was");

        // A valid header over damaged pages.
        let damaged = dir.path().join("damaged.db");
        Store::open(&damaged).unwrap();
        let mut bytes = std::fs::read(&damaged).unwrap();
        bytes[100..].fill(0xAB);
        std::fs::write(&damaged, bytes).unwrap();
        assert_eq!(failure(&damaged), OpenFailure::Damaged);

        // A folder where the file should be.
        assert_eq!(failure(dir.path()), OpenFailure::Unreadable);
    }

    #[test]
    fn file_store_uses_wal_and_foreign_keys() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("x/apply-nook.db")).unwrap();
        store
            .read(|ctx| {
                let mode: String = ctx.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
                let fk: i64 = ctx.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
                assert_eq!(mode, "wal");
                assert_eq!(fk, 1);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn store_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Store>();
    }
}
