//! "Aguardar o lote": the agent waits, inside its turn, for the person to answer the batch of
//! requests it sent. Works with every MCP client, because the agent is the one asking.

use super::{AgentError, AgentResult, AgentSession, CoreResultExt, Guidance, GuidanceCode, Workflow};
use crate::batches::{Batch, BatchState};
use crate::mcp::Scope;
use crate::str_enum;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Default and maximum wait of one call. Clients cut tool calls that last too long, so the agent
/// calls again instead of waiting for minutes in one call.
pub const DEFAULT_WAIT_SECONDS: u64 = 45;
pub const MAX_WAIT_SECONDS: u64 = 50;

str_enum! {
    /// What `wait_for_batch` found.
    pub enum BatchWait {
        /// The person answered every request. The result was marked as seen.
        Resolved => "resolved",
        /// Requests still wait for the person.
        Open => "open",
        /// This connection has no batch waiting for this application.
        None => "none",
    }
}

/// "Aguardar o lote".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WaitForBatchInput {
    pub application_id: String,
    /// Seconds to wait for the answers (default 45, at most 50; 0 only looks).
    #[serde(default)]
    pub timeout_seconds: Option<u64>,
}

/// Result of waiting for a batch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchWaitView {
    pub application_id: String,
    pub state: BatchWait,
    pub waited_seconds: u64,
    pub batch: Option<Batch>,
    pub guidance: Vec<Guidance>,
    pub workflow: Workflow,
}

impl AgentSession<'_> {
    /// `wait_for_batch` (`read_applications`). Returns as soon as the batch is resolved (and marks
    /// it as seen), or after the timeout with the batch still open.
    pub fn wait_for_batch(&self, input: WaitForBatchInput) -> AgentResult<BatchWaitView> {
        let conn = self.connect(&[Scope::ReadApplications])?;
        let id = input.application_id.trim().to_owned();
        if id.is_empty() {
            return Err(AgentError::missing("application_id"));
        }
        self.store.get_application(&id).agent(&conn)?;
        let limit = Duration::from_secs(input.timeout_seconds.unwrap_or(DEFAULT_WAIT_SECONDS).min(MAX_WAIT_SECONDS));
        let started = Instant::now();
        let batch = loop {
            let batch = self.store.pending_batch(&conn.id, &id).agent(&conn)?;
            let open = batch.as_ref().is_some_and(|b| b.state == BatchState::Open);
            if !open || started.elapsed() >= limit {
                break batch;
            }
            std::thread::sleep(Duration::from_millis(500));
        };
        let waited_seconds = started.elapsed().as_secs();
        let (state, text) = match &batch {
            None => (
                BatchWait::None,
                "No batch of requests is waiting for this application. Nothing was sent to the person, or you already saw the result.",
            ),
            Some(b) if b.state == BatchState::Resolved => (
                BatchWait::Resolved,
                "The person answered every request. Review the application now (see workflow.next_step) instead of reacting to each answer.",
            ),
            Some(_) => (
                BatchWait::Open,
                "Requests still wait for the person in Apply Nook > Notificações. Call wait_for_batch again, or tell the person what is pending and stop.",
            ),
        };
        if state == BatchWait::Resolved {
            self.store.acknowledge_batches(&conn.id, &id).agent(&conn)?;
        }
        let mut workflow = self.workflow_of(&conn, &id)?;
        if state == BatchWait::Resolved {
            // The review is what this call is for: describe it from the batch just read.
            workflow.batch = batch.clone();
        }
        let code = match state {
            BatchWait::Resolved => GuidanceCode::BatchResolved,
            BatchWait::Open => GuidanceCode::BatchOpen,
            BatchWait::None => GuidanceCode::NoBatch,
        };
        Ok(BatchWaitView {
            application_id: id,
            state,
            waited_seconds,
            batch,
            guidance: vec![Guidance::new(code, text)],
            workflow,
        })
    }
}

