//! Installation preferences (key/value).

use crate::db::{Ctx, Store};
use crate::error::Result;
use crate::model::Lang;
use crate::str_enum;
use crate::util::{query_opt, ts};
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

str_enum! {
    /// Interface theme (dark is the default).
    pub enum Theme {
        Dark => "dark",
        Light => "light",
    }
}

const KEY_UI_LANG: &str = "ui_language";
const KEY_THEME: &str = "theme";
const KEY_FIRST_RUN: &str = "first_run_completed";
const KEY_CHECK_UPDATES: &str = "check_updates";
const KEY_MENU_SHORTCUT: &str = "menu_shortcut";
const KEY_LAST_BACKUP: &str = "last_backup";

/// Information about the last backup made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastBackup {
    pub at: DateTime<Utc>,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// All preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Interface language (pt-BR by default); independent of job/resume languages.
    pub ui_language: Lang,
    pub theme: Theme,
    pub first_run_completed: bool,
    pub last_backup: Option<LastBackup>,
    /// Ask GitHub for a newer version when the app opens (on by default).
    pub check_updates: bool,
    /// Keep a menu entry and icon for the AppImage (on by default).
    pub menu_shortcut: bool,
}

pub(crate) fn get_raw(ctx: &Ctx<'_>, key: &str) -> Result<Option<String>> {
    query_opt(ctx, "SELECT value FROM settings WHERE key = ?1", [key], |r| Ok(r.get(0)?))
}

pub(crate) fn set_raw(ctx: &Ctx<'_>, key: &str, value: &str) -> Result<()> {
    ctx.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, ts(ctx.now())],
    )?;
    Ok(())
}

pub(crate) fn load(ctx: &Ctx<'_>) -> Result<Settings> {
    Ok(Settings {
        ui_language: get_raw(ctx, KEY_UI_LANG)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(Lang::PtBr),
        theme: get_raw(ctx, KEY_THEME)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(Theme::Dark),
        first_run_completed: get_raw(ctx, KEY_FIRST_RUN)?.as_deref() == Some("true"),
        last_backup: get_raw(ctx, KEY_LAST_BACKUP)?.and_then(|v| serde_json::from_str(&v).ok()),
        check_updates: get_raw(ctx, KEY_CHECK_UPDATES)?.as_deref() != Some("false"),
        menu_shortcut: get_raw(ctx, KEY_MENU_SHORTCUT)?.as_deref() != Some("false"),
    })
}

pub(crate) fn record_backup(ctx: &Ctx<'_>, info: &LastBackup) -> Result<()> {
    set_raw(ctx, KEY_LAST_BACKUP, &serde_json::to_string(info)?)
}

/// The language saved in the database at `path`, read without opening it as a [`Store`]:
/// for the message shown when this version cannot open it.
pub fn saved_ui_language(path: &std::path::Path) -> Option<Lang> {
    let conn = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let value: String = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [KEY_UI_LANG], |r| r.get(0))
        .ok()?;
    value.parse().ok()
}

impl Store {
    /// All preferences (with defaults).
    pub fn settings(&self) -> Result<Settings> {
        self.read(load)
    }

    /// Sets the interface language.
    pub fn set_ui_language(&self, lang: Lang) -> Result<()> {
        self.write(|ctx| set_raw(ctx, KEY_UI_LANG, lang.as_str()))
    }

    /// Sets the theme.
    pub fn set_theme(&self, theme: Theme) -> Result<()> {
        self.write(|ctx| set_raw(ctx, KEY_THEME, theme.as_str()))
    }

    /// Turns the update check on or off.
    pub fn set_check_updates(&self, on: bool) -> Result<()> {
        self.write(|ctx| set_raw(ctx, KEY_CHECK_UPDATES, if on { "true" } else { "false" }))
    }

    /// Turns the AppImage menu entry on or off.
    pub fn set_menu_shortcut(&self, on: bool) -> Result<()> {
        self.write(|ctx| set_raw(ctx, KEY_MENU_SHORTCUT, if on { "true" } else { "false" }))
    }

    /// Marks the first-use flow as completed (or not).
    pub fn set_first_run_completed(&self, done: bool) -> Result<()> {
        self.write(|ctx| set_raw(ctx, KEY_FIRST_RUN, if done { "true" } else { "false" }))
    }

    /// Reads an arbitrary preference (UI-specific keys such as the accent color).
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        self.read(|ctx| get_raw(ctx, key))
    }

    /// Writes an arbitrary preference.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.write(|ctx| set_raw(ctx, key, value))
    }
}
