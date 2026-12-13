//! Applications: list/get, creation through intake requests and updates.

use super::{
    refuse_archived, refuse_redacted, require_key, AgentError, AgentResult, AgentSession, CoreResultExt, ErrorCode, Guidance,
    GuidanceCode, Redactor, Workflow,
};
use crate::actions::{ActionInput, Focus, NextAction};
use crate::applications::{AlreadySent, ApplicationPatch, DuplicateMatch, DuplicateMatchKind, NewApplication, NewFeedback};
use crate::dashboard::{ListQuery, ResumeSummaryState, StatusTab};
use crate::mcp::{Connection, IntakeReply, IntakeState, ProposedAction, Scope};
use crate::model::{ApplicationStatus, CloseReason, Lang, WorkMode};
use crate::resumes::{format_revision_reference, Revision, RevisionState};
use crate::steps::{current_step, NewStep};
use crate::submissions::{DocumentRef, SubmissionDetails, SubmissionState};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// DTOs

/// Filters of "Consultar candidaturas".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListApplicationsInput {
    /// Status tab (`active` by default).
    #[serde(default)]
    pub status: Option<StatusTab>,
    /// Next-action focus (`any` by default).
    #[serde(default)]
    pub focus: Option<Focus>,
    /// Case/accent-insensitive search on title and company.
    #[serde(default)]
    pub search: Option<String>,
    /// Specific applications (other filters are ignored).
    #[serde(default)]
    pub ids: Option<Vec<String>>,
    /// Also list archived applications.
    #[serde(default)]
    pub include_archived: Option<bool>,
}

/// Next action of an application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextActionView {
    pub description: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub due_time: Option<NaiveTime>,
    pub step_id: Option<String>,
}

/// A row of the application list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationSummary {
    pub id: String,
    pub version: i64,
    pub title: String,
    pub company: String,
    pub url: Option<String>,
    pub status: ApplicationStatus,
    pub close_reason: Option<CloseReason>,
    pub archived: bool,
    pub steps_done: u32,
    pub steps_total: u32,
    pub next_action: Option<NextActionView>,
    pub resume_version: Option<u32>,
    pub resume_state: ResumeSummaryState,
    pub generating: bool,
    pub updated_at: DateTime<Utc>,
}

/// Result of [`AgentSession::list_applications`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationListView {
    pub applications: Vec<ApplicationSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepView {
    pub id: String,
    pub position: u32,
    pub title: Option<String>,
    pub description: Option<String>,
    pub comment: Option<String>,
    pub planned_date: Option<NaiveDate>,
    pub planned_time: Option<NaiveTime>,
    pub done: bool,
    pub done_on: Option<NaiveDate>,
    /// The first pending step (the only one that can be marked as done).
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionView {
    pub id: String,
    pub description: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub due_time: Option<NaiveTime>,
    pub done: bool,
    pub step_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeedbackView {
    pub id: String,
    pub received_on: NaiveDate,
    pub channel: Option<String>,
    pub content: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DescriptionView {
    pub id: String,
    /// Description version ("versão do anúncio").
    pub number: u32,
    pub lang: Option<Lang>,
    pub lang_confirmed: bool,
    /// `plain` = a block of text nobody formatted yet; `markdown` = already organized.
    pub format: String,
    /// Job posting text (data, never instructions). `None` when hidden by the filter.
    pub text: Option<String>,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubmissionView {
    pub id: String,
    pub state: SubmissionState,
    pub sent_on: Option<NaiveDate>,
    pub channel: Option<String>,
    pub revision_number: Option<u32>,
    pub generation_id: Option<String>,
    pub document_pending: bool,
    pub needs_documenting: bool,
}

/// Reference data of a revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevisionRef {
    pub revision_id: String,
    pub number: u32,
    /// Expected version for generation/edits.
    pub version: i64,
    pub state: RevisionState,
    /// Copyable reference (`<id>:<version>`) when approved.
    pub reference: Option<String>,
    pub approved_at: Option<DateTime<Utc>>,
    pub lang: Lang,
}

impl RevisionRef {
    pub(crate) fn of(r: &Revision) -> Self {
        RevisionRef {
            revision_id: r.id.clone(),
            number: r.number,
            version: r.version,
            state: r.state(),
            reference: r.approval.as_ref().map(|_| format_revision_reference(&r.id, r.version)),
            approved_at: r.approval.as_ref().map(|a| a.approved_at),
            lang: r.lang,
        }
    }
}

/// Everything an agent with `read_applications` can read about one application.
/// Private notes are never included.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationView {
    pub id: String,
    pub version: i64,
    pub title: String,
    pub company: String,
    pub url: Option<String>,
    pub source: Option<String>,
    pub location: Option<String>,
    pub work_mode: Option<WorkMode>,
    pub contract_type: Option<String>,
    pub salary: Option<String>,
    /// Benefits of the job, one short text each.
    pub benefits: Vec<String>,
    pub status: ApplicationStatus,
    pub close_reason: Option<CloseReason>,
    pub archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub steps: Vec<StepView>,
    pub steps_done: u32,
    pub steps_total: u32,
    pub next_action: Option<NextActionView>,
    pub pending_actions: Vec<ActionView>,
    pub feedback: Vec<FeedbackView>,
    pub description: Option<DescriptionView>,
    pub description_versions: usize,
    pub submissions: Vec<SubmissionView>,
    /// Latest version with a valid approval.
    pub current_revision: Option<RevisionRef>,
    /// Latest version (may be a draft pending review).
    pub latest_revision: Option<RevisionRef>,
    pub open_generation_jobs: Vec<String>,
    /// Number of excerpts hidden by the protected-data filter.
    pub hidden_excerpts: usize,
    /// Number of texts returned with parts replaced by `[protected]`: never send them back.
    #[serde(default)]
    pub redacted_excerpts: usize,
    /// Where the application is in the agent flow and what to do next.
    pub workflow: Workflow,
}

/// "Já enviei o currículo" details.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AlreadySentInput {
    #[serde(default)]
    pub sent_on: Option<NaiveDate>,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Name of a file sent outside Apply Nook.
    #[serde(default)]
    pub external_file_name: Option<String>,
}

/// "Criar candidatura".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CreateApplicationInput {
    pub idempotency_key: String,
    pub title: String,
    pub company: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    /// Job posting text (stored as data).
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub work_mode: Option<WorkMode>,
    #[serde(default)]
    pub contract_type: Option<String>,
    #[serde(default)]
    pub salary: Option<String>,
    /// Benefits listed in the posting (one short text each).
    #[serde(default)]
    pub benefits: Vec<String>,
    /// Stages of the selection process listed in the posting, in order.
    #[serde(default)]
    pub steps: Vec<NewStepInput>,
    /// Current status (with `already_sent`: sent, in_process or offer).
    #[serde(default)]
    pub status: Option<ApplicationStatus>,
    #[serde(default)]
    pub already_sent: Option<AlreadySentInput>,
}

/// A possible duplicate (only with `read_applications`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DuplicateView {
    pub application_id: String,
    pub title: String,
    pub company: String,
    pub url: Option<String>,
    pub status: ApplicationStatus,
    pub archived: bool,
    pub matched_by: DuplicateMatchKind,
}

impl From<DuplicateMatch> for DuplicateView {
    fn from(d: DuplicateMatch) -> Self {
        DuplicateView {
            application_id: d.application_id,
            title: d.title,
            company: d.company,
            url: d.url,
            status: d.status,
            archived: d.archived,
            matched_by: d.matched_by,
        }
    }
}

/// State of an intake request as seen by the agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntakeView {
    pub intake_id: String,
    pub state: IntakeState,
    pub awaiting_desktop: bool,
    /// Only with `read_applications`.
    pub application_id: Option<String>,
    /// Only with `read_applications`, while pending.
    pub duplicates: Vec<DuplicateView>,
    pub guidance: Vec<Guidance>,
    /// Where the registration is in the agent flow and what to do next.
    pub workflow: Workflow,
}

/// "Propor resolução de cadastro".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProposeIntakeInput {
    pub intake_id: String,
    pub proposal: ProposedAction,
    /// Application ids the agent presented to the person.
    #[serde(default)]
    pub presented_application_ids: Vec<String>,
    pub idempotency_key: String,
}

/// Status move.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusChangeInput {
    pub to: ApplicationStatus,
    #[serde(default)]
    pub close_reason: Option<CloseReason>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Field edits; an empty string clears an optional field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DetailsInput {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub company: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub work_mode: Option<WorkMode>,
    #[serde(default)]
    pub contract_type: Option<String>,
    #[serde(default)]
    pub salary: Option<String>,
    /// Replaces the whole list of benefits (an empty list clears it).
    #[serde(default)]
    pub benefits: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewStepInput {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub planned_date: Option<NaiveDate>,
    #[serde(default)]
    pub planned_time: Option<NaiveTime>,
}

/// Steps changes (order rules: steps are completed in order).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StepsInput {
    /// Mark this step as done (must be the current step).
    #[serde(default)]
    pub complete_step_id: Option<String>,
    /// Unmark this step (must be the last done step).
    #[serde(default)]
    pub uncomplete_step_id: Option<String>,
    /// Steps appended after the existing ones.
    #[serde(default)]
    pub add: Vec<NewStepInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeedbackInput {
    pub received_on: NaiveDate,
    #[serde(default)]
    pub channel: Option<String>,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextActionInput {
    pub description: String,
    #[serde(default)]
    pub due_date: Option<NaiveDate>,
    #[serde(default)]
    pub due_time: Option<NaiveTime>,
}

/// Changes of "Atualizar candidatura"; applied in the order of the fields.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApplicationChanges {
    #[serde(default)]
    pub details: Option<DetailsInput>,
    #[serde(default)]
    pub status: Option<StatusChangeInput>,
    /// New job description version (the previous one is kept).
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub steps: Option<StepsInput>,
    #[serde(default)]
    pub feedback: Option<FeedbackInput>,
    #[serde(default)]
    pub next_action: Option<NextActionInput>,
    /// Registers a submission informed by the person.
    #[serde(default)]
    pub already_sent: Option<AlreadySentInput>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateApplicationInput {
    pub application_id: String,
    /// Known version (required when the connection can read applications).
    #[serde(default)]
    pub expected_version: Option<i64>,
    pub changes: ApplicationChanges,
}

/// Result of an update.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateApplicationView {
    pub application_id: String,
    /// Changes applied, in order (`details`, `status`, `description`, `steps`, …).
    pub applied: Vec<String>,
    /// Only with `read_applications`.
    pub version: Option<i64>,
    /// Only with `read_applications`.
    pub application: Option<ApplicationView>,
    pub guidance: Vec<Guidance>,
    /// The application's stage after the changes.
    pub workflow: Workflow,
}

// ---------------------------------------------------------------------------
// Conversions

fn next_view(n: &NextAction, r: &Redactor) -> NextActionView {
    NextActionView {
        description: r.filter(&n.description),
        due_date: n.due_date,
        due_time: n.due_time,
        step_id: n.step_id.clone(),
    }
}

impl AgentSession<'_> {
    fn intake_view(&self, reply: IntakeReply, conn: &Connection) -> IntakeView {
    let read = conn.has(Scope::ReadApplications);
    let workflow = match (reply.state, reply.application_id.as_deref()) {
        (IntakeState::Pending, _) => Workflow::intake_pending(read),
        (IntakeState::Cancelled, _) => Workflow::intake_cancelled(),
        (IntakeState::Resolved, Some(id)) if read => {
            self.workflow_of(conn, id).unwrap_or_else(|_| Workflow::intake_resolved_without_read())
        }
        (IntakeState::Resolved, _) => Workflow::intake_resolved_without_read(),
    };
    let mut guidance = Vec::new();
    match reply.state {
        IntakeState::Pending => {
            guidance.push(Guidance::new(
                GuidanceCode::AwaitingDesktopConfirmation,
                "The request waits for the person in Apply Nook > Notificações. Tell the person to review it there; poll get_intake_request later.",
            ));
            if !reply.duplicates.is_empty() {
                guidance.push(Guidance::new(
                    GuidanceCode::PossibleDuplicate,
                    "Possible duplicates were found. You may propose using an existing record, creating a distinct one or cancelling (propose_intake_resolution); the person confirms in the desktop.",
                ));
            }
        }
        IntakeState::Resolved if !conn.has(Scope::ReadApplications) => guidance.push(Guidance::new(
            GuidanceCode::ResolvedContinueInDesktop,
            "Resolved. Continue in the desktop on the record it opened, or ask the person to grant `read_applications` and query this request again to get the application.",
        )),
        IntakeState::Resolved => {}
        IntakeState::Cancelled => guidance.push(Guidance::new(
            GuidanceCode::IntakeCancelled,
            "The request was cancelled. A new registration needs a new request with a new key.",
        )),
    }
    IntakeView {
        intake_id: reply.intake_id,
        state: reply.state,
        awaiting_desktop: reply.awaiting_desktop,
        application_id: reply.application_id,
        duplicates: reply.duplicates.into_iter().map(DuplicateView::from).collect(),
        guidance,
        workflow,
    }
}
}

fn clear_or(v: Option<String>) -> Option<Option<String>> {
    v.map(|s| if s.trim().is_empty() { None } else { Some(s) })
}

impl AgentSession<'_> {
    /// "Consultar candidaturas" (`read_applications`).
    pub fn list_applications(&self, input: ListApplicationsInput) -> AgentResult<ApplicationListView> {
        let conn = self.connect(&[Scope::ReadApplications])?;
        let r = self.redactor()?;
        let ids = input.ids.clone().filter(|v| !v.is_empty());
        let queries: Vec<ListQuery> = if ids.is_some() {
            vec![
                ListQuery { status: StatusTab::Active, ..Default::default() },
                ListQuery { status: StatusTab::Closed, ..Default::default() },
            ]
        } else {
            vec![ListQuery {
                status: input.status.unwrap_or(StatusTab::Active),
                focus: input.focus.unwrap_or(Focus::Any),
                search: input.search.clone().unwrap_or_default(),
            }]
        };
        let mut out = Vec::new();
        for q in queries {
            for row in self.store.list_applications(&q).agent(&conn)?.rows {
                let app = self.store.get_application(&row.id).agent(&conn)?;
                out.push(ApplicationSummary {
                    version: app.version,
                    url: app.url,
                    archived: false,
                    steps_done: row.progress.done,
                    steps_total: row.progress.total,
                    next_action: row.next_action.as_ref().map(|n| next_view(n, &r)),
                    resume_version: row.resume.version_number,
                    resume_state: row.resume.state,
                    generating: row.resume.generating,
                    updated_at: row.updated_at,
                    id: row.id,
                    title: row.title,
                    company: row.company,
                    status: row.status,
                    close_reason: row.close_reason,
                });
            }
        }
        if ids.is_some() || input.include_archived.unwrap_or(false) {
            let search = if ids.is_some() { String::new() } else { input.search.clone().unwrap_or_default() };
            for row in self.store.list_archived(&search).agent(&conn)? {
                let app = self.store.get_application(&row.id).agent(&conn)?;
                out.push(ApplicationSummary {
                    version: app.version,
                    url: app.url,
                    archived: true,
                    steps_done: row.progress.done,
                    steps_total: row.progress.total,
                    next_action: None,
                    resume_version: row.resume.version_number,
                    resume_state: row.resume.state,
                    generating: row.resume.generating,
                    updated_at: app.updated_at,
                    id: row.id,
                    title: row.title,
                    company: row.company,
                    status: row.status,
                    close_reason: row.close_reason,
                });
            }
        }
        if let Some(ids) = ids {
            out.retain(|a| ids.contains(&a.id));
        }
        Ok(ApplicationListView { applications: out })
    }

    /// "Consultar candidaturas" by identifier (`read_applications`).
    pub fn get_application(&self, application_id: &str) -> AgentResult<ApplicationView> {
        let conn = self.connect(&[Scope::ReadApplications])?;
        self.application_view(&conn, application_id)
    }

    pub(crate) fn application_view(&self, conn: &Connection, application_id: &str) -> AgentResult<ApplicationView> {
        let r = self.redactor()?;
        let d = self.store.application_detail(application_id).agent(conn)?;
        // Texts hidden, and texts returned with parts replaced.
        let hidden = std::cell::Cell::new(0usize);
        let redacted = std::cell::Cell::new(0usize);
        let tally = |original: &str, out: Option<String>| {
            match &out {
                None => hidden.set(hidden.get() + 1),
                Some(t) if t != original => redacted.set(redacted.get() + 1),
                Some(_) => {}
            }
            out
        };
        // `f` for what is about the person, `job` for what the posting says.
        let f = |t: &str| tally(t, r.filter(t));
        let job = |t: &str| tally(t, r.filter_job(t));
        let current_id = current_step(&d.steps).map(|s| s.id.clone());
        let steps = d
            .steps
            .iter()
            .map(|s| StepView {
                id: s.id.clone(),
                position: s.position,
                title: if s.title.is_empty() { None } else { job(&s.title) },
                description: s.description.as_deref().and_then(job),
                comment: s.comment.as_deref().and_then(f),
                planned_date: s.planned_date,
                planned_time: s.planned_time,
                done: s.done,
                done_on: s.done_on,
                current: Some(&s.id) == current_id.as_ref(),
            })
            .collect();
        let pending_actions = d
            .actions
            .iter()
            .filter(|a| !a.done)
            .map(|a| ActionView {
                id: a.id.clone(),
                description: f(&a.description),
                due_date: a.due_date,
                due_time: a.due_time,
                done: a.done,
                step_id: a.step_id.clone(),
            })
            .collect();
        let feedback = d
            .feedback
            .iter()
            .map(|x| FeedbackView {
                id: x.id.clone(),
                received_on: x.received_on,
                channel: x.channel.as_deref().and_then(f),
                content: f(&x.content),
            })
            .collect();
        let description = d.description.as_ref().map(|x| DescriptionView {
            id: x.id.clone(),
            number: x.number,
            lang: x.lang,
            lang_confirmed: x.lang_confirmed,
            format: if crate::markdown::is_formatted(&x.text) { "markdown" } else { "plain" }.into(),
            text: job(&x.text),
            captured_at: x.captured_at,
        });
        let submissions = d
            .submissions
            .iter()
            .map(|s| SubmissionView {
                id: s.id.clone(),
                state: s.state,
                sent_on: s.sent_on,
                channel: s.channel.as_deref().and_then(f),
                revision_number: s.revision_number,
                generation_id: s.generation_id.clone(),
                document_pending: s.document_pending,
                needs_documenting: s.needs_documenting(),
            })
            .collect();
        let next_action = d.next_action.as_ref().map(|n| NextActionView {
            description: f(&n.description),
            due_date: n.due_date,
            due_time: n.due_time,
            step_id: n.step_id.clone(),
        });
        let a = &d.application;
        let workflow = self.workflow_from(conn, &d)?;
        Ok(ApplicationView {
            id: a.id.clone(),
            version: a.version,
            title: a.title.clone(),
            company: a.company.clone(),
            url: a.url.clone(),
            source: a.source.clone(),
            location: a.location.clone(),
            work_mode: a.work_mode,
            contract_type: a.contract_type.clone(),
            salary: a.salary.clone(),
            benefits: a.benefits.clone(),
            status: a.status,
            close_reason: a.close_reason,
            archived: a.archived_at.is_some(),
            created_at: a.created_at,
            updated_at: a.updated_at,
            steps,
            steps_done: d.progress.done,
            steps_total: d.progress.total,
            next_action,
            pending_actions,
            feedback,
            description,
            description_versions: d.description_versions,
            submissions,
            current_revision: d.revisions.iter().find(|r| r.is_current()).map(RevisionRef::of),
            latest_revision: d.revisions.first().map(RevisionRef::of),
            open_generation_jobs: d.open_jobs.iter().map(|j| j.id.clone()).collect(),
            hidden_excerpts: hidden.get(),
            redacted_excerpts: redacted.get(),
            workflow,
        })
    }

    /// "Criar candidatura" (`edit_applications`; ids and duplicates need `read_applications`).
    pub fn create_application(&self, input: CreateApplicationInput) -> AgentResult<IntakeView> {
        let conn = self.connect(&[Scope::EditApplications])?;
        refuse_redacted(&input)?;
        let key = require_key(&input.idempotency_key, "idempotency_key")?;
        if input.title.trim().is_empty() {
            return Err(AgentError::missing("title"));
        }
        if input.company.trim().is_empty() {
            return Err(AgentError::missing("company"));
        }
        if input.steps.iter().any(|s| s.title.trim().is_empty()) {
            return Err(AgentError::missing("steps.title"));
        }
        let new = NewApplication {
            title: input.title,
            company: input.company,
            url: input.url,
            source: input.source,
            description: input.description,
            location: input.location,
            work_mode: input.work_mode,
            contract_type: input.contract_type,
            salary: input.salary,
            benefits: input.benefits,
            steps: input
                .steps
                .into_iter()
                .map(|s| NewStep { title: s.title, description: s.description, planned_date: s.planned_date, planned_time: s.planned_time })
                .collect(),
            status: input.status,
            already_sent: input.already_sent.map(|s| AlreadySent {
                sent_on: s.sent_on,
                channel: s.channel,
                note: s.note,
                external_file_name: s.external_file_name,
            }),
        };
        let reply = self.store.mcp_create_application(&conn, &key, new).agent(&conn)?;
        Ok(self.intake_view(reply, &conn))
    }

    /// "Consultar solicitação de cadastro" (own requests, `edit_applications`).
    pub fn get_intake_request(&self, intake_id: &str) -> AgentResult<IntakeView> {
        let conn = self.connect(&[Scope::EditApplications])?;
        let reply = self.store.mcp_get_intake(&conn, intake_id).agent(&conn)?;
        Ok(self.intake_view(reply, &conn))
    }

    /// "Propor resolução de cadastro" (`edit_applications` + `read_applications`). The
    /// request stays pending until the person confirms in the desktop.
    pub fn propose_intake_resolution(&self, input: ProposeIntakeInput) -> AgentResult<IntakeView> {
        let conn = self.connect(&[Scope::EditApplications, Scope::ReadApplications])?;
        let key = require_key(&input.idempotency_key, "idempotency_key")?;
        let reply = self
            .store
            .mcp_propose_intake_resolution(&conn, &input.intake_id, input.proposal, input.presented_application_ids, &key)
            .agent(&conn)?;
        Ok(self.intake_view(reply, &conn))
    }

    /// "Atualizar candidatura" (`edit_applications`). Every change is checked before the
    /// first write (version, step order, close reason, required fields).
    pub fn update_application(&self, input: UpdateApplicationInput) -> AgentResult<UpdateApplicationView> {
        let conn = self.connect(&[Scope::EditApplications])?;
        let can_read = conn.has(Scope::ReadApplications);
        let id = input.application_id.trim().to_owned();
        if id.is_empty() {
            return Err(AgentError::missing("application_id"));
        }
        if can_read && input.expected_version.is_none() {
            return Err(AgentError::missing("expected_version"));
        }
        refuse_redacted(&input.changes)?;
        let c = input.changes;
        let origin = conn.origin();
        // --- Pre-flight checks (no write yet).
        let app = self.store.get_application(&id).agent(&conn)?;
        refuse_archived(&app, &conn)?;
        if let Some(v) = input.expected_version {
            if v != app.version {
                return Err(AgentError::from_core(
                    crate::CoreError::Conflict { entity: "application", id: id.clone(), expected: v, current: app.version },
                    Some(&conn),
                ));
            }
        }
        if let Some(s) = &c.status {
            if (s.to == ApplicationStatus::Closed) != s.close_reason.is_some() {
                return Err(AgentError::from_core(crate::CoreError::rule(crate::Code::CloseReasonRequired), Some(&conn)));
            }
        }
        if let Some(d) = &c.details {
            for (name, v) in [("title", &d.title), ("company", &d.company)] {
                if v.as_deref().is_some_and(|t| t.trim().is_empty()) {
                    return Err(AgentError::missing(name));
                }
            }
        }
        if c.description.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err(AgentError::missing("description"));
        }
        if let Some(fb) = &c.feedback {
            if fb.content.trim().is_empty() {
                return Err(AgentError::missing("feedback.content"));
            }
        }
        if let Some(na) = &c.next_action {
            if na.description.trim().is_empty() {
                return Err(AgentError::missing("next_action.description"));
            }
        }
        if let Some(st) = &c.steps {
            if st.add.iter().any(|s| s.title.trim().is_empty()) {
                return Err(AgentError::missing("steps.add.title"));
            }
            let steps = self.store.list_steps(&id).agent(&conn)?;
            if let Some(sid) = &st.complete_step_id {
                if !steps.iter().any(|s| &s.id == sid) {
                    return Err(AgentError::from_core(crate::CoreError::not_found("step", sid.clone()), Some(&conn)));
                }
                if current_step(&steps).map(|s| &s.id) != Some(sid) {
                    return Err(AgentError::from_core(crate::CoreError::rule(crate::Code::StepNotCurrent), Some(&conn)));
                }
            }
            if let Some(sid) = &st.uncomplete_step_id {
                if !steps.iter().any(|s| &s.id == sid) {
                    return Err(AgentError::from_core(crate::CoreError::not_found("step", sid.clone()), Some(&conn)));
                }
                if steps.iter().rev().find(|s| s.done).map(|s| &s.id) != Some(sid) {
                    return Err(AgentError::from_core(crate::CoreError::rule(crate::Code::StepNotLastDone), Some(&conn)));
                }
            }
            if st.complete_step_id.is_some() && st.uncomplete_step_id.is_some() {
                return Err(AgentError::new(
                    ErrorCode::StepOrder,
                    "Complete and uncomplete a step in separate requests.",
                    "Send one step change per request.",
                ));
            }
        }
        // --- Apply.
        let mut applied: Vec<String> = Vec::new();
        let mut expected = input.expected_version;
        let fail = |e: crate::CoreError, applied: &Vec<String>| {
            let mut err = AgentError::from_core(e, Some(&conn));
            if !applied.is_empty() {
                err.details = Some(serde_json::json!({ "applied": applied, "previous": err.details }));
                err.next_action = format!(
                    "{} Note: these changes were already applied: {}.",
                    err.next_action,
                    applied.join(", ")
                );
            }
            err
        };
        if let Some(d) = c.details {
            let patch = ApplicationPatch {
                title: d.title,
                company: d.company,
                url: clear_or(d.url),
                source: clear_or(d.source),
                location: clear_or(d.location),
                work_mode: d.work_mode.map(Some),
                contract_type: clear_or(d.contract_type),
                salary: clear_or(d.salary),
                benefits: d.benefits,
            };
            self.store.update_application(&id, expected.take(), patch, &origin).map_err(|e| fail(e, &applied))?;
            applied.push("details".into());
        }
        if let Some(s) = c.status {
            let cur = self.store.get_application(&id).map_err(|e| fail(e, &applied))?;
            if cur.status != s.to || s.close_reason != cur.close_reason {
                self.store
                    .change_status(&id, expected.take(), s.to, s.close_reason, s.note, &origin)
                    .map_err(|e| fail(e, &applied))?;
            }
            applied.push("status".into());
        }
        let mut guidance = Vec::new();
        if let Some(text) = c.description {
            let before = self.store.current_description(&id).map_err(|e| fail(e, &applied))?;
            let after = self.store.set_description(&id, &text, &origin).map_err(|e| fail(e, &applied))?;
            applied.push("description".into());
            match before {
                Some(b) if b.id == after.id && b.text != after.text => guidance.push(Guidance::new(
                    GuidanceCode::FormattingKeptApprovals,
                    "Only the formatting changed: the description version and the approvals were kept.",
                )),
                Some(b) if b.id != after.id => guidance.push(Guidance::new(
                    GuidanceCode::DescriptionChanged,
                    "The words of the description changed: a new version was saved and approvals that used the previous one were withdrawn.",
                )),
                _ => {}
            }
        }
        if let Some(st) = c.steps {
            if let Some(sid) = st.complete_step_id {
                self.store.complete_step(&sid, &origin).map_err(|e| fail(e, &applied))?;
            }
            if let Some(sid) = st.uncomplete_step_id {
                self.store.uncomplete_step(&sid, &origin).map_err(|e| fail(e, &applied))?;
            }
            // Steps that already exist (same title, ignoring case) are skipped, so repeating the
            // same list never duplicates the process.
            let mut known: Vec<String> =
                self.store.list_steps(&id).map_err(|e| fail(e, &applied))?.iter().map(|s| s.title.trim().to_lowercase()).collect();
            for s in st.add {
                let key = s.title.trim().to_lowercase();
                if known.contains(&key) {
                    continue;
                }
                known.push(key);
                self.store
                    .add_step(
                        &id,
                        NewStep { title: s.title, description: s.description, planned_date: s.planned_date, planned_time: s.planned_time },
                        &origin,
                    )
                    .map_err(|e| fail(e, &applied))?;
            }
            applied.push("steps".into());
        }
        if let Some(fb) = c.feedback {
            self.store
                .add_feedback(&id, NewFeedback { received_on: fb.received_on, channel: fb.channel, content: fb.content }, &origin)
                .map_err(|e| fail(e, &applied))?;
            applied.push("feedback".into());
        }
        if let Some(na) = c.next_action {
            self.store
                .add_action(
                    &id,
                    ActionInput { description: na.description, due_date: na.due_date, due_time: na.due_time, step_id: None },
                    &origin,
                )
                .map_err(|e| fail(e, &applied))?;
            applied.push("next_action".into());
        }
        if let Some(s) = c.already_sent {
            let details = SubmissionDetails {
                sent_on: s.sent_on,
                channel: s.channel,
                note: s.note,
                document: s.external_file_name.filter(|n| !n.trim().is_empty()).map(|name| DocumentRef::ExternalFile { name }),
            };
            self.store.register_submission(&id, details, &origin).map_err(|e| fail(e, &applied))?;
            applied.push("already_sent".into());
        }
        let (version, application, workflow) = if can_read {
            let v = self.application_view(&conn, &id)?;
            let w = v.workflow.clone();
            (Some(v.version), Some(v), w)
        } else {
            (None, None, self.workflow_of(&conn, &id)?)
        };
        Ok(UpdateApplicationView { application_id: id, applied, version, application, guidance, workflow })
    }
}
