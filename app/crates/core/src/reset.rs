//! "Restaurar padrão de fábrica": erases everything and leaves the database as new.

use crate::db::{migrations, Store};
use crate::error::Result;

impl Store {
    /// Erases the profile, applications, resumes, history, agent connections and preferences
    /// in one transaction: either everything goes or nothing does. The next opening shows the
    /// first run again. Backups and downloaded PDFs are files of the person and stay.
    pub fn factory_reset(&self) -> Result<()> {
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
