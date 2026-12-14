//! "Restaurar padrão de fábrica": erases everything and leaves the database as new.

use crate::db::{migration_copy, migrations, Store};
use crate::error::Result;

impl Store {
    /// Erases the profile, applications, resumes, history, agent connections and preferences
    /// in one transaction: either everything goes or nothing does. The next opening shows the
    /// first run again. Exported backups and downloaded PDFs are files of the person and stay;
    /// the copies the app made before updating the database are erased.
    pub fn factory_reset(&self) -> Result<()> {
        // First, so a copy that cannot be removed leaves the data as it is.
        if let Some(path) = self.path() {
            migration_copy::remove_all(path)?;
        }
        self.write(|ctx| {
            ctx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
            let tables: Vec<String> = ctx
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND (name NOT LIKE 'sqlite_%' OR name = 'sqlite_sequence')")?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for table in tables {
                ctx.execute(&format!("DELETE FROM \"{table}\""), [])?;
            }
            migrations::ensure_defaults(ctx, ctx.now())
        })?;
        // Also drop the erased content from the file itself. Best effort: another process may
        // be reading, and the data is already gone for every query.
        let _ = self.lock().execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);");
        Ok(())
    }
}
