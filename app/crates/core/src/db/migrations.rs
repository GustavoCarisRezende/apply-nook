//! Versioned schema migrations (`PRAGMA user_version`).

use crate::error::Result;
use crate::util::{new_id, ts};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};

/// `(version, name, sql)` for every migration, in order.
pub const MIGRATIONS: &[(i64, &str, &str)] = &[
    (1, "0001_initial", include_str!("migrations/0001_initial.sql")),
    (2, "0002_education_level", include_str!("migrations/0002_education_level.sql")),
    (3, "0003_benefits", include_str!("migrations/0003_benefits.sql")),
    (4, "0004_notification_batches", include_str!("migrations/0004_notification_batches.sql")),
    (5, "0005_notification_application_index", include_str!("migrations/0005_notification_application_index.sql")),
];

/// Schema version this binary knows.
pub const LATEST_SCHEMA_VERSION: i64 = MIGRATIONS[MIGRATIONS.len() - 1].0;

/// Current `user_version` of a connection.
pub(crate) fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Applies every migration above the current version up to `target`.
pub(crate) fn migrate(conn: &mut Connection, target: i64) -> Result<()> {
    let current = schema_version(conn)?;
    if current > LATEST_SCHEMA_VERSION {
        return Err(crate::CoreError::SchemaMismatch {
            found: current,
            expected: LATEST_SCHEMA_VERSION,
        });
    }
    for (version, _name, sql) in MIGRATIONS {
        if *version <= current || *version > target {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

/// Inserts singleton rows that every database needs.
pub(crate) fn ensure_defaults(conn: &Connection, now: DateTime<Utc>) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES ('instance_id', ?1)",
        [new_id()],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO service_status (id, installed, state, updated_at)
         VALUES (1, 0, 'not_installed', ?1)",
        [ts(now)],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO profile_identity (id, display_name, updated_at)
         VALUES ('identity', '', ?1)",
        [ts(now)],
    )?;
    Ok(())
}

/// The database instance identifier stored in `meta`.
pub(crate) fn instance_id(conn: &Connection) -> Result<String> {
    Ok(conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'instance_id'",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default())
}
