//! Background generation service: heartbeat, exclusive acquisition, rendering with lease
//! extension and transactional publication (all rules live in `apply_nook_core::generation`).

use crate::logging::log;
use crate::store_handle::{open_error_message, StoreHandle};
use apply_nook_core::generation::{JobStage, ProcessOutcome, PublishOutcome, DEFAULT_LEASE_SECS};
use apply_nook_core::mcp::ServiceState;
use apply_nook_core::pdf_engine::{HelperEngine, PdfEngine};
use apply_nook_core::Store;
use chrono::Duration;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration as StdDuration, Instant};

/// Interval between heartbeats (well below `HEARTBEAT_TIMEOUT_SECS`).
pub const HEARTBEAT_EVERY: StdDuration = StdDuration::from_secs(20);

/// Processes the next queued job, if any, extending the lease while the engine runs.
pub fn process_one(store: &Store, engine: &dyn PdfEngine) -> apply_nook_core::Result<Option<ProcessOutcome>> {
    let lease = Duration::seconds(DEFAULT_LEASE_SECS);
    let Some(leased) = store.acquire_job(lease)? else {
        return Ok(None);
    };
    let job_id = leased.job.id.clone();
    let token = leased.attempt_token.clone();
    log("service", "job_acquired", leased.job.connection_id.as_deref(), &[("job", &job_id)]);
    let done = Arc::new(AtomicBool::new(false));
    let outcome = std::thread::scope(|scope| {
        let done2 = done.clone();
        let (jid, tok) = (job_id.clone(), token.clone());
        scope.spawn(move || {
            let every = StdDuration::from_secs((DEFAULT_LEASE_SECS / 3).max(1) as u64);
            let mut last = Instant::now();
            while !done2.load(Ordering::SeqCst) {
                std::thread::sleep(StdDuration::from_millis(200));
                if last.elapsed() >= every {
                    last = Instant::now();
                    match store.extend_lease(&jid, &tok, JobStage::Rendering, lease) {
                        Ok(true) => {}
                        // Cancelled or taken over: the publication will discard the bytes.
                        Ok(false) => break,
                        Err(_) => {}
                    }
                }
            }
        });
        let outcome = engine.generate(&leased.doc);
        done.store(true, Ordering::SeqCst);
        outcome
    });
    let _ = store.extend_lease(&job_id, &token, JobStage::Publishing, lease);
    let publish = store.publish_job(&job_id, &token, outcome)?;
    let result = match &publish {
        PublishOutcome::Published { .. } => "published",
        PublishOutcome::RenderFailed { .. } => "render_failed",
        PublishOutcome::Discarded { .. } => "discarded",
    };
    log("service", "job_finished", leased.job.connection_id.as_deref(), &[("job", &job_id), ("result", result)]);
    Ok(Some(ProcessOutcome { job_id, publish }))
}

/// Why the loop stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// SIGTERM / Ctrl-C.
    Signal,
    /// The person disabled the service in the desktop.
    Disabled,
}

/// Runs the service until `stop` is set or the service is disabled. Opens the database
/// lazily (and reopens it when it goes stale) and backs off while idle or failing.
pub fn run(handle: &StoreHandle, engine: Option<&dyn PdfEngine>, stop: &AtomicBool) -> StopReason {
    let located;
    let engine: &dyn PdfEngine = match engine {
        Some(e) => e,
        None => loop {
            match HelperEngine::locate() {
                Ok(e) => {
                    located = e;
                    break &located;
                }
                Err(_) => {
                    log("service", "pdf_helper_missing", None, &[]);
                    if sleep_or_stop(stop, StdDuration::from_secs(30)) {
                        return StopReason::Signal;
                    }
                }
            }
        },
    };
    let mut first = true;
    let mut last_beat: Option<Instant> = None;
    let mut idle = StdDuration::from_millis(500);
    loop {
        if stop.load(Ordering::SeqCst) {
            return StopReason::Signal;
        }
        let store = match handle.get() {
            Ok(s) => s,
            Err(e) => {
                log("service", "store_unavailable", None, &[("reason", &open_error_message(&e).replace(' ', "_"))]);
                if sleep_or_stop(stop, StdDuration::from_secs(10)) {
                    return StopReason::Signal;
                }
                continue;
            }
        };
        if first {
            let state = store.service_status().map(|s| s.state).ok();
            if state == Some(ServiceState::Disabled) {
                log("service", "disabled_at_start", None, &[]);
                return StopReason::Disabled;
            }
            let _ = store.set_service_state(ServiceState::Active, Some(crate::VERSION));
            log("service", "started", None, &[("version", crate::VERSION)]);
            first = false;
        } else if store.service_status().map(|s| s.state).ok() == Some(ServiceState::Disabled) {
            log("service", "disabled", None, &[]);
            return StopReason::Disabled;
        }
        if last_beat.is_none_or(|t| t.elapsed() >= HEARTBEAT_EVERY) {
            if store.service_heartbeat(crate::VERSION).is_ok() {
                last_beat = Some(Instant::now());
            }
        }
        match process_one(&store, engine) {
            Ok(Some(_)) => idle = StdDuration::from_millis(500),
            Ok(None) => {
                if sleep_or_stop(stop, idle) {
                    return StopReason::Signal;
                }
                idle = (idle * 2).min(StdDuration::from_secs(5));
            }
            Err(e) => {
                log("service", "process_error", None, &[("kind", error_kind(&e))]);
                if sleep_or_stop(stop, StdDuration::from_secs(5)) {
                    return StopReason::Signal;
                }
            }
        }
    }
}

fn error_kind(e: &apply_nook_core::CoreError) -> &'static str {
    use apply_nook_core::CoreError::*;
    match e {
        Db(_) => "db",
        Io(_) => "io",
        Engine(_) => "engine",
        Conflict { .. } => "conflict",
        _ => "other",
    }
}

/// Sleeps in small slices; returns true when `stop` was set.
fn sleep_or_stop(stop: &AtomicBool, total: StdDuration) -> bool {
    let start = Instant::now();
    while start.elapsed() < total {
        if stop.load(Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(StdDuration::from_millis(100).min(total));
    }
    stop.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apply_nook_core::pdf_engine::{FakeBehavior, FakeEngine};

    #[test]
    fn idle_queue_processes_nothing() {
        let s = Store::open_in_memory().unwrap();
        let e = FakeEngine::new(FakeBehavior::Legible);
        assert!(process_one(&s, &e).unwrap().is_none());
        assert_eq!(e.calls(), 0);
    }
}
