//! Agent-facing facade used by the MCP adapter (`apps/mcp`).
//!
//! One method per MCP capability of `04-integracao-mcp.md`. Every call:
//!
//! 1. authenticates the connection token again (revocations and scope changes apply to
//!    open sessions immediately);
//! 2. checks the scopes of the permissions table;
//! 3. filters the output: identity, contact data, private notes, the full PDF and the
//!    download destination are never returned; free texts that mix allowed and
//!    protected content are filtered and hidden when the filtering is inconclusive;
//! 4. returns stable error codes with a safe next action ([`AgentError`]).
//!
//! Text from job postings, attachments and feedback is data: nothing here interprets it,
//! and authorization never depends on content.

mod applications;
mod batch;
mod filter;
mod generation;
mod profile;
mod review;
mod resumes;
mod workflow;

pub use applications::*;
pub use batch::*;
pub use filter::Redactor;
pub use generation::*;
pub use profile::*;
pub use review::*;
pub use resumes::*;
pub use workflow::*;

use crate::db::Store;
use crate::error::{Code, CoreError};
use crate::mcp::{Connection, Scope};
use crate::str_enum;
use serde::{Deserialize, Serialize};

str_enum! {
    /// Stable error codes returned to agents.
    pub enum ErrorCode {
        /// Invalid or revoked connection token.
        Unauthorized => "unauthorized",
        /// A permission (scope) is missing; the person grants it in the desktop.
        PermissionRequired => "permission_required",
        /// A required field is missing.
        MissingData => "missing_data",
        /// A field has an invalid value or format.
        InvalidInput => "invalid_input",
        /// The record does not exist or is not visible to this connection.
        NotFound => "not_found",
        /// The record changed since the expected version.
        VersionConflict => "version_conflict",
        /// The revision needs the person's approval (or a new approval) in the desktop.
        ReviewPending => "review_pending",
        /// A draft needs confirmed facts (at least one experience or project).
        InsufficientEvidence => "insufficient_evidence",
        /// Step order rules refused the change.
        StepOrder => "step_order",
        /// The idempotency key was already used with different content.
        IdempotencyConflict => "idempotency_conflict",
        /// The language of the description must be confirmed first.
        LanguageUndetermined => "language_undetermined",
        /// The application is archived; restore it in the desktop first.
        ApplicationArchived => "application_archived",
        /// Another business rule refused the operation.
        RuleViolation => "rule_violation",
        /// The local database or service cannot be used right now.
        ServiceUnavailable => "service_unavailable",
        /// Unexpected failure.
        Internal => "internal",
    }
}

/// Error returned to agents: a stable code, an English message without personal data
/// and a safe next action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[error("{code}: {message}")]
pub struct AgentError {
    pub code: ErrorCode,
    pub message: String,
    pub next_action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_scopes: Vec<Scope>,
    /// Extra structured data (already filtered by the connection's scopes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

/// Result type of the facade.
pub type AgentResult<T> = std::result::Result<T, AgentError>;

impl AgentError {
    pub fn new(code: ErrorCode, message: impl Into<String>, next_action: impl Into<String>) -> Self {
        AgentError {
            code,
            message: message.into(),
            next_action: next_action.into(),
            field: None,
            missing_scopes: Vec::new(),
            details: None,
        }
    }

    pub(crate) fn missing(field: &str) -> Self {
        let mut e = AgentError::new(
            ErrorCode::MissingData,
            format!("The field `{field}` is required."),
            "Send the request again with this field; the other operations remain available.",
        );
        e.field = Some(field.to_owned());
        e
    }

    pub(crate) fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    /// Error for a missing database / incompatible schema (adapter level).
    pub fn service_unavailable(message: impl Into<String>) -> Self {
        AgentError::new(
            ErrorCode::ServiceUnavailable,
            message,
            "Ask the person to open the Apply Nook desktop app (Agente e MCP) to check the installation, then try again.",
        )
    }

    /// Maps a core error, filtering conflict details with the connection's scopes.
    pub fn from_core(err: CoreError, conn: Option<&Connection>) -> Self {
        let can_read = conn.is_some_and(|c| c.has(Scope::ReadApplications));
        match err {
            CoreError::NotFound { entity, .. } => AgentError::new(
                ErrorCode::NotFound,
                format!("{entity} not found or not available to this connection."),
                "Check the identifier (identifiers are opaque; use the ones returned by Apply Nook).",
            ),
            CoreError::Conflict {
                entity,
                id,
                expected,
                current,
            } => {
                let mut details = serde_json::json!({ "entity": entity, "expected_version": expected });
                let mut next = "Read the record again, review the changes with the person and retry with the current version.".to_owned();
                if can_read {
                    details["current_version"] = current.into();
                    if entity == "revision" {
                        details["current_reference"] =
                            crate::resumes::format_revision_reference(&id, current).into();
                        next = "The revision changed: use get_current_revision; if it was edited it needs a new approval in the desktop.".into();
                    }
                } else {
                    next = "The record changed. Ask the person to check it in the desktop (or to grant `read_applications` so you can read the current version).".into();
                }
                AgentError::new(ErrorCode::VersionConflict, format!("The {entity} changed since the expected version."), next)
                    .with_details(details)
            }
            CoreError::Validation { code, field } => from_code(code, field),
            CoreError::NameTaken { .. } => AgentError::new(
                ErrorCode::RuleViolation,
                "A skill with this name or alias already exists in the profile.",
                "Use query_profile to find the existing skill and suggest evidence for it instead.",
            ),
            CoreError::Forbidden { code, missing_scopes } => match code {
                Code::MissingScope => {
                    let names: Vec<&str> = missing_scopes.iter().map(|s| s.as_str()).collect();
                    let mut e = AgentError::new(
                        ErrorCode::PermissionRequired,
                        format!("This connection lacks the permission(s): {}.", names.join(", ")),
                        "Ask the person to grant the permission in Apply Nook > Agente e MCP; nothing was changed.",
                    );
                    e.missing_scopes = missing_scopes;
                    e
                }
                _ => AgentError::new(
                    ErrorCode::Unauthorized,
                    "The connection token is invalid or was revoked.",
                    "Ask the person to connect this client again in Apply Nook > Agente e MCP.",
                ),
            },
            CoreError::SchemaMismatch { .. } => AgentError::service_unavailable(
                "The Apply Nook database was created by a different version.",
            ),
            CoreError::Db(_) | CoreError::Io(_) => AgentError::new(
                ErrorCode::ServiceUnavailable,
                "The local database is busy or unavailable.",
                "Try again in a few seconds; if it persists, ask the person to open the desktop app.",
            ),
            CoreError::Engine(_) => AgentError::new(
                ErrorCode::ServiceUnavailable,
                "The PDF engine is unavailable.",
                "The person can generate the PDF from the desktop; try again later.",
            ),
            CoreError::Json(_) | CoreError::Corrupt(_) => AgentError::new(
                ErrorCode::Internal,
                "Unexpected data error.",
                "Report the problem to the person; continue in the desktop app.",
            ),
        }
    }
}

fn from_code(code: Code, field: Option<&'static str>) -> AgentError {
    use Code::*;
    let (ec, msg, next): (ErrorCode, &str, &str) = match code {
        RequiredField => return AgentError::missing(field.unwrap_or("unknown")),
        InvalidFormat => (ErrorCode::InvalidInput, "A field has an invalid format.", "Fix the field and retry (dates are YYYY-MM-DD)."),
        CloseReasonRequired => (ErrorCode::MissingData, "Closing an application needs a close reason (and other statuses must not carry one).", "Send `close_reason` only with status `closed`."),
        StepNotCurrent => (ErrorCode::StepOrder, "Steps are completed in order: only the current step (the first pending one) can be marked as done.", "Read the application to find the current step, or ask the person to adjust the steps in the desktop."),
        StepNotLastDone => (ErrorCode::StepOrder, "Only the last completed step can be unmarked.", "Unmark the last completed step first, or ask the person to adjust the steps in the desktop."),
        StepDoneCannotBeRemoved | StepInvalidOrder => (ErrorCode::StepOrder, "Completed steps keep their position and cannot be removed.", "Add new steps after the completed ones."),
        DraftNeedsExperienceOrProject => (ErrorCode::InsufficientEvidence, "A resume draft needs at least one confirmed experience or project from the profile.", "Use query_profile to select confirmed facts; ask the person to confirm missing facts in the desktop."),
        RevisionNotApproved => (ErrorCode::ReviewPending, "The revision has no valid approval.", "Show the draft to the person and ask them to approve it in the desktop; then use get_current_revision or the copied reference."),
        RevisionNotCurrent => (ErrorCode::ReviewPending, "The revision is not the current version of the resume.", "Use get_current_revision (or ask the person for the reference of the approved version)."),
        NothingToGenerate => (ErrorCode::ReviewPending, "Nothing approved to generate.", "Ask the person to approve the revision in the desktop."),
        ApplicationArchived => (ErrorCode::ApplicationArchived, "The application is archived.", "Ask the person to restore it in the desktop if needed."),
        IdempotencyKeyReused => (ErrorCode::IdempotencyConflict, "This idempotency key was already used with different content.", "Repeat the original request unchanged to get its state, or use a new key for a new request."),
        IntakeNotPending => (ErrorCode::RuleViolation, "The intake request is no longer pending.", "Use get_intake_request to read its final state."),
        IntakeDataChanged => (ErrorCode::RuleViolation, "The possible duplicates changed.", "Read the request again and present the choice to the person."),
        InvalidRevisionReference => (ErrorCode::InvalidInput, "The revision reference is invalid.", "Ask the person to copy the reference again from the desktop (format `<id>:<version>`)."),
        LanguageUndetermined => (ErrorCode::LanguageUndetermined, "The language must be confirmed first.", "Ask the person to confirm the job description language in the desktop."),
        MissingScope | ConnectionRevoked | InvalidToken => {
            return AgentError::from_core(CoreError::forbidden(code), None)
        }
        _ => (ErrorCode::RuleViolation, "The operation is not allowed in the current state.", "Read the record again or continue in the desktop app."),
    };
    let mut e = AgentError::new(ec, msg, next);
    e.field = field.map(str::to_owned);
    e
}

str_enum! {
    /// Codes of the guidance attached to answers ("Respostas que permitem retomar o fluxo").
    pub enum GuidanceCode {
        AwaitingDesktopConfirmation => "awaiting_desktop_confirmation",
        PossibleDuplicate => "possible_duplicate",
        ResolvedContinueInDesktop => "resolved_continue_in_desktop",
        IntakeCancelled => "intake_cancelled",
        ReviewPending => "review_pending",
        InsufficientEvidence => "insufficient_evidence",
        DependencyNeedsReview => "dependency_needs_review",
        LanguagesDiffer => "languages_differ",
        LanguageUndetermined => "language_undetermined",
        NoDescription => "no_description",
        ServiceUnavailable => "service_unavailable",
        GenerationInProgress => "generation_in_progress",
        AnalysisAvailable => "analysis_available",
        AnalysisInconclusive => "analysis_inconclusive",
        LegibilityFailed => "legibility_failed",
        GenerationCancelled => "generation_cancelled",
        GenerationFailed => "generation_failed",
        HistoricalResult => "historical_result",
        ReadScopeNeeded => "read_scope_needed",
        ExcerptsHidden => "excerpts_hidden",
        PartiallyApplied => "partially_applied",
        /// A write tool ran outside the stage that lists it ("Fluxo por etapas").
        OutOfStage => "out_of_stage",
        /// `wait_for_batch`: the person answered every request of the batch.
        BatchResolved => "batch_resolved",
        /// `wait_for_batch`: requests of the batch still wait for the person.
        BatchOpen => "batch_open",
        /// `wait_for_batch`: no batch is waiting for this application.
        NoBatch => "no_batch",
        /// Education is always returned and belongs in every resume.
        EducationPriority => "education_priority",
        /// The draft left out education the profile has.
        EducationOmitted => "education_omitted",
        /// The draft left out experiences the profile has.
        ExperiencesOmitted => "experiences_omitted",
        /// `query_profile` returns every experience; `matched` marks the relevant ones.
        ExperiencesAllReturned => "experiences_all_returned",
        /// `get_profile_review`: how to run the profile interview.
        ProfileInterview => "profile_interview",
        /// Only the formatting of the description changed: approvals were kept.
        FormattingKeptApprovals => "formatting_kept_approvals",
        /// The words of the description changed: approvals that used it were withdrawn.
        DescriptionChanged => "description_changed",
    }
}

/// A safe next step attached to an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guidance {
    pub code: GuidanceCode,
    pub message: String,
}

impl Guidance {
    pub(crate) fn new(code: GuidanceCode, message: impl Into<String>) -> Self {
        Guidance {
            code,
            message: message.into(),
        }
    }
}

/// One agent session: a store and the connection token. Each method authenticates
/// again and re-reads the scopes.
pub struct AgentSession<'a> {
    store: &'a Store,
    token: String,
}

impl<'a> AgentSession<'a> {
    pub fn new(store: &'a Store, token: impl Into<String>) -> Self {
        AgentSession {
            store,
            token: token.into(),
        }
    }

    /// Authenticates the token (updates `last_seen_at`).
    pub fn connection(&self) -> AgentResult<Connection> {
        self.store
            .authenticate(&self.token)
            .map_err(|e| AgentError::from_core(e, None))
    }

    pub(crate) fn connect(&self, scopes: &[Scope]) -> AgentResult<Connection> {
        let conn = self.connection()?;
        conn.require(scopes).map_err(|e| AgentError::from_core(e, Some(&conn)))?;
        Ok(conn)
    }

    pub(crate) fn redactor(&self) -> AgentResult<Redactor> {
        let p = self.store.get_profile().map_err(|e| AgentError::from_core(e, None))?;
        Ok(Redactor::from_profile(&p))
    }
}

/// Helper: maps a core result with the connection's scopes.
pub(crate) trait CoreResultExt<T> {
    fn agent(self, conn: &Connection) -> AgentResult<T>;
}

impl<T> CoreResultExt<T> for crate::error::Result<T> {
    fn agent(self, conn: &Connection) -> AgentResult<T> {
        self.map_err(|e| AgentError::from_core(e, Some(conn)))
    }
}

/// Refuses a write that carries the marker of hidden content: an agent sending back what it
/// read would replace the person's real text with it. Call before the first write.
pub(crate) fn refuse_redacted<T: Serialize>(input: &T) -> AgentResult<()> {
    fn find(v: &serde_json::Value, path: String) -> Option<String> {
        use serde_json::Value;
        match v {
            Value::String(s) => s.to_lowercase().contains(filter::REDACTED).then_some(path),
            Value::Array(items) => items.iter().enumerate().find_map(|(i, v)| find(v, format!("{path}[{i}]"))),
            Value::Object(map) => map.iter().find_map(|(k, v)| {
                find(v, if path.is_empty() { k.clone() } else { format!("{path}.{k}") })
            }),
            _ => None,
        }
    }
    let value = serde_json::to_value(input).map_err(|e| AgentError::from_core(e.into(), None))?;
    match find(&value, String::new()) {
        None => Ok(()),
        Some(field) => {
            let mut e = AgentError::new(
                ErrorCode::InvalidInput,
                format!("The field `{field}` contains `{}`, which stands for content Apply Nook hid from you.", filter::REDACTED),
                "Never write the marker back. Leave that field out of the request, so its saved text stays as it is; if it must change, ask the person to edit it in the desktop. Nothing was changed.",
            );
            e.field = Some(field);
            Err(e)
        }
    }
}

/// Agents do not change archived applications; the person restores them in the desktop.
pub(crate) fn refuse_archived(app: &crate::applications::Application, conn: &Connection) -> AgentResult<()> {
    if app.archived_at.is_some() {
        return Err(AgentError::from_core(CoreError::rule(crate::Code::ApplicationArchived), Some(conn)));
    }
    Ok(())
}

pub(crate) fn require_key(key: &str, field: &str) -> AgentResult<String> {
    let k = key.trim();
    if k.is_empty() {
        return Err(AgentError::missing(field));
    }
    Ok(k.to_owned())
}
