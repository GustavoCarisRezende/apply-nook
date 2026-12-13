//! # apply-nook-core
//!
//! Domain rules and SQLite persistence of Apply Nook, shared by the desktop
//! (`apps/desktop`) and the MCP adapter/service (`apps/mcp`). Every service is a
//! method on [`Store`]; see `README.md` for the API map.

pub mod error;
pub mod util;

pub mod clock;
pub mod db;
pub mod model;

pub mod demo;

pub mod actions;
pub mod agent;
pub mod applications;
pub mod backup;
pub mod batches;
pub mod dashboard;
pub mod descriptions;
pub mod downloads;
pub mod events;
pub mod generation;
pub mod markdown;
pub mod mcp;
pub mod notifications;
pub mod pdf_engine;
pub mod profile;
pub mod reset;
pub mod resumes;
pub mod settings;
pub mod steps;
pub mod submissions;

pub use clock::{Clock, FixedClock, SystemClock};
pub use db::Store;
pub use error::{Code, CoreError, Result};
pub use model::{ApplicationStatus, CloseReason, Lang, Origin, WorkMode, YearMonth};

/// Comparator types that appear in the public API (requirements, selection status).
pub use apply_nook_ats as ats;
/// PDF document and legibility types that appear in the public API (generations).
pub use apply_nook_pdf_model as pdf_model;
