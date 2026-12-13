//! Application history timeline (and the source of the weekly activity chart).

use crate::db::{Ctx, Store};
use crate::error::Result;
use crate::model::{ApplicationStatus, CloseReason, Origin};
use crate::str_enum;
use crate::util::{new_id, query_vec, to_json, ts, RowExt};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

str_enum! {
    /// Why a status changed.
    pub enum StatusReason {
        /// The person (or an agent) chose the new status.
        Manual => "manual",
        /// First eligible generation of the current revision created a presumed submission.
        PresumedSubmission => "presumed_submission",
        /// Discarding the presumed submission restored the previous status.
        PresumptionDiscarded => "presumption_discarded",
        /// A submission declared at creation ("Já enviei o currículo").
        DeclaredSubmission => "declared_submission",
    }
}

str_enum! {
    /// Why an approval stopped being valid.
    pub enum InvalidationReason {
        DraftEdited => "draft_edited",
        DescriptionEdited => "description_edited",
        ProfileItemChanged => "profile_item_changed",
        ProfileItemDeleted => "profile_item_deleted",
        Restored => "restored",
    }
}

/// Typed payload of a history event. Serialised with a `kind` tag (snake_case).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventData {
    /// Application registered with its initial status.
    Created {
        title: String,
        company: String,
        status: ApplicationStatus,
    },
    /// Fields of the application changed (names of the changed fields).
    DetailsEdited { fields: Vec<String> },
    /// Status moved (corrections are just another change, kept in history).
    StatusChanged {
        from: ApplicationStatus,
        to: ApplicationStatus,
        reason: StatusReason,
        close_reason: Option<CloseReason>,
        note: Option<String>,
        revision_number: Option<u32>,
    },
    /// A step was marked done.
    StepCompleted { step_id: String, title: String, position: u32 },
    /// A step was unmarked (correction).
    StepUncompleted { step_id: String, title: String, position: u32 },
    /// Steps were added, removed, reordered or edited in "Gerenciar etapas".
    StepsEdited {
        added: Vec<String>,
        removed: Vec<String>,
        edited: Vec<String>,
        reordered: bool,
    },
    /// Feedback/contact from the company registered.
    Feedback {
        feedback_id: String,
        channel: Option<String>,
        received_on: NaiveDate,
    },
    /// A next action was completed.
    ActionCompleted { action_id: String, description: String },
    /// The job description was edited (new version `number`).
    DescriptionEdited { description_id: String, number: u32 },
    /// Only the formatting of a description changed; approvals were kept.
    DescriptionFormatted { description_id: String, number: u32 },
    /// A submission was declared by the person or the agent.
    SubmissionRegistered {
        submission_id: String,
        sent_on: Option<NaiveDate>,
        channel: Option<String>,
    },
    /// A presumed submission was created by the first eligible generation.
    SubmissionPresumed {
        submission_id: String,
        revision_id: String,
        revision_number: u32,
        generation_id: String,
        generation_number: u32,
    },
    /// Details of a submission were documented.
    SubmissionDocumented {
        submission_id: String,
        sent_on: Option<NaiveDate>,
        channel: Option<String>,
    },
    /// A presumed submission was discarded ("Não enviei esta versão").
    SubmissionDiscarded {
        submission_id: String,
        restored_status: Option<ApplicationStatus>,
    },
    /// A presumed submission was superseded by a newer one.
    SubmissionSuperseded {
        submission_id: String,
        by_submission_id: String,
    },
    /// A resume draft was saved.
    ResumeDraftSaved { revision_id: String, number: u32 },
    /// A resume revision was approved.
    ResumeApproved {
        revision_id: String,
        number: u32,
        approval_id: String,
    },
    /// An approval was withdrawn.
    ApprovalInvalidated {
        revision_id: String,
        number: u32,
        reason: InvalidationReason,
    },
    /// A PDF was generated and analysed.
    ResumeGenerated {
        generation_id: String,
        number: u32,
        revision_id: String,
        revision_number: u32,
        verdict: crate::generation::Verdict,
        historical: bool,
        background: bool,
    },
    /// A generation request failed to render.
    GenerationFailed { job_id: String, revision_number: u32 },
    /// A generation request was cancelled.
    GenerationCancelled {
        job_id: String,
        revision_number: u32,
        reason: crate::generation::CancelReason,
    },
    /// A PDF was saved to disk.
    PdfDownloaded {
        generation_id: String,
        download_id: String,
        file_name: String,
    },
    /// The application was archived.
    Archived,
    /// The application was restored from the archive.
    Unarchived,
}

impl EventData {
    /// The `kind` tag of this payload.
    pub fn kind(&self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_owned))
            .unwrap_or_default()
    }

    /// True for events counted as "Etapas e retornos registrados" in the activity chart.
    pub fn is_step_or_feedback(&self) -> bool {
        matches!(self, EventData::StepCompleted { .. } | EventData::Feedback { .. })
    }
}

/// One history entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Opaque id.
    pub id: String,
    /// Monotonic sequence (total order of events).
    pub seq: i64,
    /// Application the event belongs to.
    pub application_id: Option<String>,
    /// When it happened (may be in the past for back-dated records).
    pub occurred_at: DateTime<Utc>,
    /// When it was recorded.
    pub recorded_at: DateTime<Utc>,
    /// Who did it.
    pub origin: Origin,
    /// What happened.
    pub data: EventData,
}

/// Inserts an event happening now; returns its sequence number.
pub(crate) fn record(
    ctx: &Ctx<'_>,
    application_id: &str,
    origin: &Origin,
    data: &EventData,
) -> Result<i64> {
    record_at(ctx, application_id, origin, data, ctx.now())
}

/// Inserts an event with an explicit occurrence instant.
pub(crate) fn record_at(
    ctx: &Ctx<'_>,
    application_id: &str,
    origin: &Origin,
    data: &EventData,
    occurred_at: DateTime<Utc>,
) -> Result<i64> {
    ctx.execute(
        "INSERT INTO events (id, application_id, kind, occurred_at, recorded_at, origin, payload)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            new_id(),
            application_id,
            data.kind(),
            ts(occurred_at),
            ts(ctx.now()),
            to_json(origin)?,
            to_json(data)?,
        ],
    )?;
    Ok(ctx.last_insert_rowid())
}

fn map_event(row: &rusqlite::Row<'_>) -> Result<Event> {
    Ok(Event {
        id: row.get("id")?,
        seq: row.get("seq")?,
        application_id: row.get("application_id")?,
        occurred_at: row.ts("occurred_at")?,
        recorded_at: row.ts("recorded_at")?,
        origin: row.json("origin")?,
        data: row.json("payload")?,
    })
}

/// Events of one application, newest first.
pub(crate) fn list_for(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<Event>> {
    query_vec(
        ctx,
        "SELECT * FROM events WHERE application_id = ?1 ORDER BY occurred_at DESC, seq DESC",
        [application_id],
        map_event,
    )
}

/// Events recorded at or after `since` (all applications), oldest first.
pub(crate) fn recorded_since(ctx: &Ctx<'_>, since: DateTime<Utc>) -> Result<Vec<Event>> {
    query_vec(
        ctx,
        "SELECT * FROM events WHERE recorded_at >= ?1 ORDER BY seq",
        [ts(since)],
        map_event,
    )
}

impl Store {
    /// History timeline of an application, newest first.
    pub fn list_events(&self, application_id: &str) -> Result<Vec<Event>> {
        self.read(|ctx| list_for(ctx, application_id))
    }
}
