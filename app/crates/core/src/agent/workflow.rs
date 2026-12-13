//! Stage of the agent flow ("Fluxo por etapas" in `04-integracao-mcp.md`).
//!
//! The stage is computed on every call from data that is already saved (intake request,
//! application, latest and current revision, generation jobs and analyses). Nothing is
//! stored, so it cannot drift from what the interface shows. It guides; it never blocks.

use super::{AgentResult, AgentSession, CoreResultExt, Guidance, GuidanceCode};
use crate::batches::{Batch, BatchState};
use crate::dashboard::ApplicationDetail;
use crate::generation::{Coverage, Verdict};
use crate::mcp::{Connection, Scope};
use crate::notifications::PendingForApplication;
use crate::resumes::Revision;
use crate::str_enum;
use apply_nook_ats::ActionCode;
use serde::{Deserialize, Serialize};

str_enum! {
    /// Stage of an application in the agent flow.
    pub enum WorkflowStage {
        /// 1. The application does not exist yet, or its registration awaits the person.
        Register => "register",
        /// 2. The application exists and has no resume version.
        Prepare => "prepare",
        /// 3. The latest version is a draft (or lost its approval).
        Approval => "approval",
        /// 4. The current version is approved and its PDF is not analysed yet.
        Pdf => "pdf",
        /// 5. The analysis points to adjustments.
        Adjust => "adjust",
        /// The analysis of the current version is available and needs nothing.
        Done => "done",
    }
}

impl WorkflowStage {
    /// 1 to 5; `None` for `Done`.
    pub fn number(self) -> Option<u8> {
        match self {
            WorkflowStage::Register => Some(1),
            WorkflowStage::Prepare => Some(2),
            WorkflowStage::Approval => Some(3),
            WorkflowStage::Pdf => Some(4),
            WorkflowStage::Adjust => Some(5),
            WorkflowStage::Done => None,
        }
    }
}

str_enum! {
    /// Who must act next.
    pub enum WaitingOn {
        Agent => "agent",
        Person => "person",
        /// The local MCP service (PDF generation in the background).
        Service => "service",
    }
}

/// The recommended next step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextStep {
    /// Tool to call, when the agent is the one acting.
    pub tool: Option<String>,
    pub text: String,
}

/// What waits for the person on this application. Without `read_applications` only `total`
/// is filled.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingForPerson {
    pub total: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_suggestions: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_review: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf_notices: Option<usize>,
}

/// The `workflow` block of agent answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
    pub stage: WorkflowStage,
    pub stage_number: Option<u8>,
    pub waiting_on: WaitingOn,
    pub next_step: NextStep,
    /// Stages 1 and 2, with `read_applications`: what the registration still lacks. A hint:
    /// the agent fills only what the job posting states.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registration_gaps: Vec<String>,
    pub pending_for_person: PendingForPerson,
    /// With `read_applications`: the batch of requests this agent sent for the application, while
    /// it is open or its result was not seen yet. Resolved means the person answered everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<Batch>,
}

fn next(tool: Option<&str>, text: &str) -> NextStep {
    NextStep { tool: tool.map(str::to_owned), text: text.to_owned() }
}

fn workflow(stage: WorkflowStage, waiting_on: WaitingOn, next_step: NextStep, pending: PendingForPerson) -> Workflow {
    Workflow { stage, stage_number: stage.number(), waiting_on, next_step, registration_gaps: Vec::new(), pending_for_person: pending, batch: None }
}

impl Workflow {
    /// A registration request awaits the person in the desktop.
    pub(crate) fn intake_pending(read: bool) -> Workflow {
        let pending = PendingForPerson {
            total: 1,
            registration: read.then_some(1),
            ..Default::default()
        };
        workflow(
            WorkflowStage::Register,
            WaitingOn::Person,
            next(Some("get_intake_request"), "Tell the person to decide on the registration in Apply Nook > Notificações, then query the request again. Do not repeat it."),
            pending,
        )
    }

    /// The registration request was cancelled: nothing exists for this posting.
    pub(crate) fn intake_cancelled() -> Workflow {
        workflow(
            WorkflowStage::Register,
            WaitingOn::Agent,
            next(Some("create_application"), "The request was cancelled. Register again only if the person asks, with a new idempotency_key."),
            PendingForPerson::default(),
        )
    }

    /// The registration was resolved but the connection cannot read the application: the
    /// next operation of its own does not need to.
    pub(crate) fn intake_resolved_without_read() -> Workflow {
        workflow(
            WorkflowStage::Prepare,
            WaitingOn::Agent,
            next(
                Some("save_resume_draft"),
                "Registered. Continue with the application id the person opened in the desktop, or ask them to grant `read_applications` and query the request again.",
            ),
            PendingForPerson::default(),
        )
    }
}

/// Whether the latest analysis of a revision asks for changes.
fn analysis_needs_changes(g: &crate::generation::Generation) -> bool {
    if g.verdict == Verdict::Failed {
        return true;
    }
    match &g.coverage {
        Coverage::Available { findings, .. } => findings.iter().any(|f| f.action != ActionCode::None),
        Coverage::Unavailable(_) => false,
    }
}

/// "2 confirmed, 1 refused, draft approved" for the agent.
fn batch_summary(b: &Batch) -> String {
    use crate::notifications::ResolutionResult as R;
    let count = |f: &dyn Fn(R) -> bool| b.items.iter().filter(|i| i.outcome.is_some_and(f)).count();
    let confirmed = count(&|r| r == R::Confirmed);
    let refused = count(&|r| r == R::Refused);
    let approved = count(&|r| r == R::DraftApproved);
    let discarded = count(&|r| r == R::DraftDiscarded);
    let mut parts = vec![format!("{confirmed} confirmed"), format!("{refused} refused")];
    if approved > 0 {
        parts.push("draft approved".into());
    }
    if discarded > 0 {
        parts.push("draft discarded".into());
    }
    parts.join(", ")
}

fn registration_gaps(d: &ApplicationDetail) -> Vec<String> {
    let a = &d.application;
    let mut gaps = Vec::new();
    let blank = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
    match &d.description {
        None => gaps.push("description".to_owned()),
        Some(x) if !crate::markdown::is_formatted(&x.text) => gaps.push("description_format".to_owned()),
        Some(_) => {}
    }
    if d.steps.is_empty() {
        gaps.push("steps".to_owned());
    }
    if a.benefits.is_empty() {
        gaps.push("benefits".to_owned());
    }
    if blank(&a.location) {
        gaps.push("location".to_owned());
    }
    if a.work_mode.is_none() {
        gaps.push("work_mode".to_owned());
    }
    if blank(&a.contract_type) {
        gaps.push("contract_type".to_owned());
    }
    if blank(&a.salary) {
        gaps.push("salary".to_owned());
    }
    gaps
}

/// Stage and next step of an application from its saved data.
fn stage_of(d: &ApplicationDetail, pending: PendingForPerson) -> Workflow {
    let latest: Option<&Revision> = d.revisions.first();
    let Some(rev) = latest else {
        return workflow(
            WorkflowStage::Prepare,
            WaitingOn::Agent,
            next(
                Some("query_profile"),
                "Read the job requirements, fetch the confirmed facts with query_profile, then save_resume_draft. Group profile suggestions in one round.",
            ),
            pending,
        );
    };
    if rev.approval.is_none() {
        return workflow(
            WorkflowStage::Approval,
            WaitingOn::Person,
            next(
                Some("get_current_revision"),
                "The draft waits for the person's approval in the desktop (Notificações, then Revisão). Say so once and stop; query get_current_revision after they approve. Revise the draft only if the person asks.",
            ),
            pending,
        );
    }
    // Approved and latest: this is the current revision.
    let analysis = d
        .generations
        .iter()
        .filter(|g| g.revision_id == rev.id)
        .max_by_key(|g| g.created_at);
    match analysis {
        None if !d.open_jobs.is_empty() => workflow(
            WorkflowStage::Pdf,
            WaitingOn::Service,
            next(Some("get_generation"), "The PDF is being generated in the background; query get_generation again in a few seconds."),
            pending,
        ),
        None => workflow(
            WorkflowStage::Pdf,
            WaitingOn::Agent,
            next(
                Some("request_pdf_generation"),
                "The revision is approved: request the PDF with its reference (get_current_revision) and a new idempotency_key.",
            ),
            pending,
        ),
        Some(g) if analysis_needs_changes(g) => workflow(
            WorkflowStage::Adjust,
            WaitingOn::Agent,
            next(
                Some("get_analysis"),
                "Present the analysis and recommend adjustments backed by it. A change is a new version (save_resume_draft) that needs a new approval; the person decides whether to adjust or keep this PDF.",
            ),
            pending,
        ),
        Some(_) => workflow(
            WorkflowStage::Done,
            WaitingOn::Person,
            next(None, "Nothing left for the agent. The person saves the PDF and documents the submission in the desktop."),
            pending,
        ),
    }
}

impl AgentSession<'_> {
    /// The `workflow` block of an application for this connection. Without
    /// `read_applications` the stage and `waiting_on` are returned, but not the registration
    /// gaps nor the breakdown of what waits for the person.
    pub(crate) fn workflow_of(&self, conn: &Connection, application_id: &str) -> AgentResult<Workflow> {
        let d = self.store.application_detail(application_id).agent(conn)?;
        self.workflow_from(conn, &d)
    }

    /// Same as [`Self::workflow_of`] for a detail that was already loaded.
    pub(crate) fn workflow_from(&self, conn: &Connection, d: &ApplicationDetail) -> AgentResult<Workflow> {
        let counts: PendingForApplication = self.store.pending_for_application(&d.application.id).agent(conn)?;
        let read = conn.has(Scope::ReadApplications);
        let pending = if read {
            PendingForPerson {
                total: counts.total(),
                registration: None,
                profile_suggestions: Some(counts.profile_suggestions),
                draft_review: Some(counts.draft_review),
                pdf_notices: Some(counts.pdf_notices),
            }
        } else {
            PendingForPerson { total: counts.total(), ..Default::default() }
        };
        let mut w = stage_of(d, pending);
        if read && matches!(w.stage, WorkflowStage::Prepare | WorkflowStage::Register) {
            w.registration_gaps = registration_gaps(d);
        }
        if read {
            w.batch = self.store.pending_batch(&conn.id, &d.application.id).agent(conn)?;
            if let Some(b) = w.batch.as_ref().filter(|b| b.state == BatchState::Resolved) {
                // The person answered every request: review once, not per answer. A draft that
                // still waits for approval keeps the agent waiting.
                if w.waiting_on == WaitingOn::Agent {
                    w.next_step = NextStep {
                        tool: Some("query_profile".to_owned()),
                        text: format!(
                            "The person answered every request of the batch ({}). Review the application now: query_profile again for the confirmed facts and revise the draft if they close gaps (a changed approved draft needs a new approval), then {}",
                            batch_summary(b),
                            w.next_step.text
                        ),
                    };
                }
            }
        }
        Ok(w)
    }

    /// The `out_of_stage` guidance for a write tool that ran while the application was in a
    /// stage that does not list it (`before` is the block read before the write).
    pub(crate) fn out_of_stage(before: &Workflow, tool: &str, allowed: &[WorkflowStage]) -> Option<Guidance> {
        (!allowed.contains(&before.stage)).then(|| {
            Guidance::new(
                GuidanceCode::OutOfStage,
                format!(
                    "`{tool}` ran while the application was in stage `{}` (not its stage). The write was applied; follow the next step: {}",
                    before.stage, before.next_step.text
                ),
            )
        })
    }
}
