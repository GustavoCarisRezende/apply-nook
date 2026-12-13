//! Small helpers shared by the services: ids, timestamps, text normalisation,
//! hashing and row decoding.

use crate::error::{CoreError, Result};
use chrono::{DateTime, NaiveDate, NaiveTime, SecondsFormat, Utc};
use rusqlite::Row;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// A new opaque record identifier (UUID v4).
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Formats an instant as fixed-width RFC 3339 UTC (sortable as text).
pub fn ts(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Micros, true)
}

/// Parses an RFC 3339 instant.
pub fn parse_ts(s: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| CoreError::Corrupt(format!("timestamp {s:?}: {e}")))
}

/// Formats a calendar date as `YYYY-MM-DD`.
pub fn date_str(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// Parses `YYYY-MM-DD`.
pub fn parse_date(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|e| CoreError::Corrupt(format!("date {s:?}: {e}")))
}

/// Formats a time of day as `HH:MM`.
pub fn time_str(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// Parses `HH:MM` (seconds tolerated).
pub fn parse_time(s: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(s, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(s, "%H:%M:%S"))
        .map_err(|e| CoreError::Corrupt(format!("time {s:?}: {e}")))
}

/// Lower-case, accent-free, whitespace-collapsed form used for search and duplicates.
pub fn normalize(text: &str) -> String {
    let stripped: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalises a URL for duplicate detection: scheme, `www.`, query, fragment
/// and trailing slash are ignored; host is lower-cased.
pub fn normalize_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let no_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let no_fragment = no_scheme.split('#').next().unwrap_or_default();
    let no_query = no_fragment.split('?').next().unwrap_or_default();
    let (host, path) = no_query.split_once('/').unwrap_or((no_query, ""));
    let host = host.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    let path = path.trim_end_matches('/');
    Some(if path.is_empty() {
        host
    } else {
        format!("{host}/{path}")
    })
}

/// True when `haystack` contains `needle` ignoring case and accents.
pub fn contains_normalized(haystack: &str, needle_normalized: &str) -> bool {
    needle_normalized.is_empty() || normalize(haystack).contains(needle_normalized)
}

/// Lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest.iter() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Trims and turns an empty string into `None`.
pub fn clean_opt(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let t = v.trim();
        (!t.is_empty()).then(|| t.to_owned())
    })
}

/// Trims every text, drops the empty ones and the repeats (ignoring case), keeping the order.
pub fn clean_list(values: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        let t = v.trim();
        if !t.is_empty() && !out.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            out.push(t.to_owned());
        }
    }
    out
}

/// Trims a required value, failing with [`crate::Code::RequiredField`] when empty.
pub fn required(value: &str, field: &'static str) -> Result<String> {
    let t = value.trim();
    if t.is_empty() {
        Err(CoreError::required(field))
    } else {
        Ok(t.to_owned())
    }
}

/// Typed accessors for rows whose columns store text-encoded values.
pub trait RowExt {
    /// RFC 3339 instant column.
    fn ts(&self, idx: &str) -> Result<DateTime<Utc>>;
    /// Nullable RFC 3339 instant column.
    fn ts_opt(&self, idx: &str) -> Result<Option<DateTime<Utc>>>;
    /// Nullable `YYYY-MM-DD` column.
    fn date_opt(&self, idx: &str) -> Result<Option<NaiveDate>>;
    /// `YYYY-MM-DD` column.
    fn date(&self, idx: &str) -> Result<NaiveDate>;
    /// Nullable `HH:MM` column.
    fn time_opt(&self, idx: &str) -> Result<Option<NaiveTime>>;
    /// JSON column.
    fn json<T: DeserializeOwned>(&self, idx: &str) -> Result<T>;
    /// Nullable JSON column.
    fn json_opt<T: DeserializeOwned>(&self, idx: &str) -> Result<Option<T>>;
    /// Boolean stored as INTEGER.
    fn flag(&self, idx: &str) -> Result<bool>;
}

impl RowExt for Row<'_> {
    fn ts(&self, idx: &str) -> Result<DateTime<Utc>> {
        parse_ts(&self.get::<_, String>(idx)?)
    }
    fn ts_opt(&self, idx: &str) -> Result<Option<DateTime<Utc>>> {
        self.get::<_, Option<String>>(idx)?
            .map(|s| parse_ts(&s))
            .transpose()
    }
    fn date_opt(&self, idx: &str) -> Result<Option<NaiveDate>> {
        self.get::<_, Option<String>>(idx)?
            .map(|s| parse_date(&s))
            .transpose()
    }
    fn date(&self, idx: &str) -> Result<NaiveDate> {
        parse_date(&self.get::<_, String>(idx)?)
    }
    fn time_opt(&self, idx: &str) -> Result<Option<NaiveTime>> {
        self.get::<_, Option<String>>(idx)?
            .map(|s| parse_time(&s))
            .transpose()
    }
    fn json<T: DeserializeOwned>(&self, idx: &str) -> Result<T> {
        Ok(serde_json::from_str(&self.get::<_, String>(idx)?)?)
    }
    fn json_opt<T: DeserializeOwned>(&self, idx: &str) -> Result<Option<T>> {
        self.get::<_, Option<String>>(idx)?
            .map(|s| serde_json::from_str(&s).map_err(CoreError::from))
            .transpose()
    }
    fn flag(&self, idx: &str) -> Result<bool> {
        Ok(self.get::<_, i64>(idx)? != 0)
    }
}

/// Serialises a value to a JSON string for storage.
pub fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> Result<String> {
    Ok(serde_json::to_string(value)?)
}

/// Collects a query into a vector, mapping each row with a fallible closure.
pub fn query_vec<T>(
    conn: &rusqlite::Connection,
    sql: &str,
    params: impl rusqlite::Params,
    mut map: impl FnMut(&Row<'_>) -> Result<T>,
) -> Result<Vec<T>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = stmt.query(params)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        out.push(map(row)?);
    }
    Ok(out)
}

/// Runs a query expected to return at most one row.
pub fn query_opt<T>(
    conn: &rusqlite::Connection,
    sql: &str,
    params: impl rusqlite::Params,
    map: impl FnMut(&Row<'_>) -> Result<T>,
) -> Result<Option<T>> {
    Ok(query_vec(conn, sql, params, map)?.into_iter().next())
}

/// Declares a string-backed enum with serde, `as_str`, `FromStr` and SQLite conversions.
#[macro_export]
#[doc(hidden)]
macro_rules! str_enum {
    ($(#[$m:meta])* pub enum $name:ident { $($(#[$vm:meta])* $var:ident => $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        pub enum $name { $($(#[$vm])* #[serde(rename = $s)] $var),+ }

        impl $name {
            /// Every variant, in declaration order.
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            /// Stable storage / wire code.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$var => $s),+ }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::error::CoreError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($s => Ok($name::$var),)+
                    other => Err($crate::error::CoreError::Corrupt(
                        format!("unknown {} {:?}", stringify!($name), other))),
                }
            }
        }

        impl rusqlite::types::ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                Ok(rusqlite::types::ToSqlOutput::from(self.as_str()))
            }
        }

        impl rusqlite::types::FromSql for $name {
            fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
                let s = value.as_str()?;
                s.parse().map_err(|e: $crate::error::CoreError| {
                    rusqlite::types::FromSqlError::Other(Box::new(std::io::Error::other(e.to_string())))
                })
            }
        }
    };
}

/// A child process that never opens a console window (on Windows a console program
/// started by a windowed one would flash its own window).
pub fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_accents_case_and_spaces() {
        assert_eq!(normalize("  Desenvolvedora   Front-end SÊNIOR "), "desenvolvedora front-end senior");
        assert_eq!(normalize("Ação"), "acao");
    }

    #[test]
    fn normalize_url_ignores_noise() {
        assert_eq!(
            normalize_url("https://www.Example.com/jobs/1/?utm=x#top"),
            normalize_url("http://example.com/jobs/1")
        );
        assert_eq!(normalize_url("  "), None);
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

