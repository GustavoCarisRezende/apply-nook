//! Shared handle to the database that reopens when the file is replaced or migrated
//! (`Store::is_stale`).

use apply_nook_core::{CoreError, Store};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Lazily opened store (without migrating) that is reopened when the file is replaced.
pub struct StoreHandle {
    path: PathBuf,
    store: Mutex<Option<Arc<Store>>>,
}

/// Human-readable explanation of an open failure (no personal data).
pub fn open_error_message(e: &CoreError) -> String {
    match e {
        CoreError::SchemaMismatch { found, expected } => format!(
            "the Apply Nook database uses schema {found} but this service expects {expected}: open (or update) the Apply Nook desktop app, then reinstall the MCP service"
        ),
        other => format!("cannot open the Apply Nook database ({other}): open the Apply Nook desktop app once to create it"),
    }
}

impl StoreHandle {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        StoreHandle { path: path.into(), store: Mutex::new(None) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The open store, opening or reopening it when needed.
    pub fn get(&self) -> Result<Arc<Store>, CoreError> {
        let mut guard = self.store.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = guard.as_ref() {
            match s.is_stale() {
                Ok(false) => return Ok(s.clone()),
                Ok(true) => crate::logging::log("store", "reopen_stale", None, &[]),
                Err(_) => {}
            }
        }
        *guard = None;
        let s = Arc::new(Store::open_no_migrate(&self.path)?);
        *guard = Some(s.clone());
        Ok(s)
    }
}
