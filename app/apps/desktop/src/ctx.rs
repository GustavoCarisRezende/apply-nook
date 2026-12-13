//! Application context shared by every screen module (held in an `Rc`).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;

use apply_nook_core::settings::Theme as ThemePref;
use apply_nook_core::{Clock, FixedClock, Store, SystemClock};
use chrono::NaiveDate;

use crate::i18n::Lang;
use crate::{NavParams, Page};

/// Interface preferences mirrored from `core::settings` (persisted in the database).
#[derive(Clone, Debug)]
pub struct Prefs {
    pub lang: Lang,
    pub dark: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { lang: Lang::PtBr, dark: true }
    }
}

/// Where the data lives for this run.
pub enum StoreSource {
    /// The person's database (`$APPLY_NOOK_DATA_DIR` or the OS data dir), migrated on open.
    Default,
    /// A specific database file.
    File(PathBuf),
    /// Throw-away in-memory database (screenshots, trying the app with `--memory`).
    Memory,
}

pub struct AppCtx {
    /// The domain API. One store per process, shared with worker threads (PDF generation).
    pub store: Arc<Store>,
    pub prefs: RefCell<Prefs>,
    /// Back stack of (page, params); see nav.rs.
    pub history: RefCell<Vec<(Page, NavParams)>>,
    /// Last change token seen by the refresh timer.
    pub seen_token: Cell<u64>,
}

impl AppCtx {
    /// Opens the store and loads the saved preferences. `APPLY_NOOK_TODAY=YYYY-MM-DD` fixes
    /// "today" (10:00 local) for reproducible screenshots and demos.
    pub fn open(source: StoreSource, demo: bool) -> Result<Self, apply_nook_core::CoreError> {
        let clock: Arc<dyn Clock> = match today_override() {
            Some(date) => Arc::new(FixedClock::at_local(date, 10, 0)),
            None => Arc::new(SystemClock),
        };
        let store = match source {
            StoreSource::Default => Store::open_with_clock(apply_nook_core::db::default_db_path(), clock)?,
            StoreSource::File(path) => Store::open_with_clock(path, clock)?,
            StoreSource::Memory => Store::open_in_memory_with_clock(clock)?,
        };
        if demo {
            apply_nook_core::demo::seed_demo(&store, store.clock())?;
        }
        let settings = store.settings()?;
        let prefs = Prefs {
            lang: Lang::from_code(settings.ui_language.as_str()),
            dark: settings.theme == ThemePref::Dark,
        };
        Ok(Self {
            store: Arc::new(store),
            prefs: RefCell::new(prefs),
            history: RefCell::new(Vec::new()),
            seen_token: Cell::new(0),
        })
    }

    pub fn lang(&self) -> Lang {
        self.prefs.borrow().lang
    }

    /// Today's local date, from the store's clock.
    pub fn today(&self) -> NaiveDate {
        self.store.clock().today()
    }

    /// Token that moves whenever the data changes, including changes made by the MCP
    /// service in another process. The 2 s timer refreshes the current screen when it moves.
    pub fn change_token(&self) -> u64 {
        self.store.change_token().unwrap_or(0)
    }
}

fn today_override() -> Option<NaiveDate> {
    std::env::var("APPLY_NOOK_TODAY")
        .ok()
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
}
