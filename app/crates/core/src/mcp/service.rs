//! Status record of the optional local MCP service (written by the service process,
//! read by the desktop).

use crate::db::{Ctx, Store};
use crate::error::Result;
use crate::generation::{self, CancelReason};
use crate::str_enum;
use crate::util::{ts, RowExt};

use chrono::{DateTime, Duration, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// A heartbeat older than this means the service stopped ("Indisponível").
pub const HEARTBEAT_TIMEOUT_SECS: i64 = 90;

str_enum! {
    /// State of the local service.
    pub enum ServiceState {
        NotInstalled => "not_installed",
        Installing => "installing",
        Active => "active",
        Unavailable => "unavailable",
        Disabled => "disabled",
    }
}

/// Status of the service as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub installed: bool,
    /// Stored state; see [`ServiceStatus::effective_state`].
    pub state: ServiceState,
    pub version: Option<String>,
    pub heartbeat_at: Option<DateTime<Utc>>,
    pub state_changed_at: Option<DateTime<Utc>>,
    /// Jobs cancelled when the service was last disabled.
    pub cancelled_on_disable: u32,
    pub updated_at: DateTime<Utc>,
}

impl ServiceStatus {
    /// `Active` with a stale heartbeat is reported as `Unavailable`.
    pub fn effective_state(&self, now: DateTime<Utc>) -> ServiceState {
        match (self.state, self.heartbeat_at) {
            (ServiceState::Active, Some(h)) if now - h > Duration::seconds(HEARTBEAT_TIMEOUT_SECS) => {
                ServiceState::Unavailable
            }
            (ServiceState::Active, None) => ServiceState::Unavailable,
            (s, _) => s,
        }
    }
}

pub(crate) fn get(ctx: &Ctx<'_>) -> Result<ServiceStatus> {
    let mut stmt = ctx.prepare_cached("SELECT * FROM service_status WHERE id = 1")?;
    let mut rows = stmt.query([])?;
    let row = rows.next()?.ok_or_else(|| crate::CoreError::not_found("service status", "1"))?;
    Ok(ServiceStatus {
        installed: row.flag("installed")?,
        state: row.get("state")?,
        version: row.get("version")?,
        heartbeat_at: row.ts_opt("heartbeat_at")?,
        state_changed_at: row.ts_opt("state_changed_at")?,
        cancelled_on_disable: row.get("cancelled_on_disable")?,
        updated_at: row.ts("updated_at")?,
    })
}

fn set_state(ctx: &Ctx<'_>, state: ServiceState, version: Option<&str>) -> Result<()> {
    let now = ts(ctx.now());
    let installed = !matches!(state, ServiceState::NotInstalled);
    ctx.execute(
        "UPDATE service_status SET installed = ?1, state = ?2,
             version = COALESCE(?3, version),
             state_changed_at = CASE WHEN state = ?2 THEN state_changed_at ELSE ?4 END,
             updated_at = ?4
         WHERE id = 1",
        params![installed, state, version, now],
    )?;
    Ok(())
}

impl Store {
    /// Current service status.
    pub fn service_status(&self) -> Result<ServiceStatus> {
        self.read(get)
    }

    /// Records a new service state (installer, desktop or service process).
    pub fn set_service_state(&self, state: ServiceState, version: Option<&str>) -> Result<ServiceStatus> {
        self.write(|ctx| {
            set_state(ctx, state, version)?;
            get(ctx)
        })
    }

    /// Heartbeat from the running service: marks it `Active`. A service the person has just
    /// disabled stays disabled, even if its last heartbeat arrives late.
    pub fn service_heartbeat(&self, version: &str) -> Result<()> {
        self.write(|ctx| {
            if get(ctx)?.state == ServiceState::Disabled {
                return Ok(());
            }
            set_state(ctx, ServiceState::Active, Some(version))?;
            ctx.execute(
                "UPDATE service_status SET heartbeat_at = ?1 WHERE id = 1",
                [ts(ctx.now())],
            )?;
            Ok(())
        })
    }

    /// "Desativar o serviço": cancels every pending or running job (same transaction)
    /// and marks the service `Disabled`. Returns how many jobs were cancelled.
    pub fn disable_service(&self) -> Result<usize> {
        self.write(|ctx| {
            let n = generation::cancel_jobs_where(
                ctx,
                "1 = ?1",
                [1],
                CancelReason::ServiceDisabled,
            )?;
            set_state(ctx, ServiceState::Disabled, None)?;
            ctx.execute(
                "UPDATE service_status SET cancelled_on_disable = ?1 WHERE id = 1",
                [n as i64],
            )?;
            Ok(n)
        })
    }
}

