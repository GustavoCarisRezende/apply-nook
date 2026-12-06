//! Submissions ("envios"): presumed by the first eligible generation, documented by
//! the person or the agent, superseded or discarded.

use crate::applications::{self, AlreadySent, Application};
use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::events::{self, EventData, StatusReason};
use crate::model::{ApplicationStatus, Origin};
use crate::str_enum;
use crate::util::{clean_opt, date_str, new_id, query_opt, query_vec, to_json, ts, RowExt};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

str_enum! {
    /// Where a submission record came from.
    pub enum SubmissionSource {
        /// Presumed by the first eligible generation of the current revision.
        Generation => "generation",
        /// Declared by the person (UI) or reported by an agent.
        Person => "person",
    }
}

str_enum! {
    /// Lifecycle of a submission record.
    pub enum SubmissionState {
        /// Presumed, details pending ("Envio presumido").
        Presumed => "presumed",
        /// Documented with the details the person informed.
        Documented => "documented",
        /// Presumption replaced by a newer one.
        Superseded => "superseded",
        /// Presumption discarded ("Não enviei esta versão").
        Discarded => "discarded",
    }
}

/// A submission record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Submission {
    pub id: String,
    pub application_id: String,
    pub source: SubmissionSource,
    pub state: SubmissionState,
    pub revision_id: Option<String>,
    /// Resume version number of `revision_id`.
    pub revision_number: Option<u32>,
    pub generation_id: Option<String>,
    /// Generation number of `generation_id`.
    pub generation_number: Option<u32>,
    pub external_file_name: Option<String>,
    pub sent_on: Option<NaiveDate>,
    pub channel: Option<String>,
    pub note: Option<String>,
    /// Documented without identifying the document ("Documento pendente").
    pub document_pending: bool,
    /// Status before the presumption moved the application to `Sent`.
    pub previous_status: Option<ApplicationStatus>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub origin: Origin,
    pub version: i64,
}

impl Submission {
    /// True when this record makes the application appear in "Envios a documentar".
    pub fn needs_documenting(&self) -> bool {
        self.state == SubmissionState::Presumed
            || (self.state == SubmissionState::Documented && self.document_pending)
    }
}

/// Which document was sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DocumentRef {
    /// A generation produced by Apply Nook (its revision is recorded too).
    Generation { generation_id: String },
    /// A revision, without saying which generation.
    Revision { revision_id: String },
    /// A file produced outside Apply Nook.
    ExternalFile { name: String },
}

/// Details informed when documenting a submission.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SubmissionDetails {
    pub sent_on: Option<NaiveDate>,
    pub channel: Option<String>,
    pub note: Option<String>,
    /// `None` keeps the current reference (or leaves the document pending).
    pub document: Option<DocumentRef>,
}

fn map_submission(row: &rusqlite::Row<'_>) -> Result<Submission> {
    Ok(Submission {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        source: row.get("source")?,
        state: row.get("state")?,
        revision_id: row.get("revision_id")?,
        revision_number: row.get("revision_number")?,
        generation_id: row.get("generation_id")?,
        generation_number: row.get("generation_number")?,
        external_file_name: row.get("external_file_name")?,
        sent_on: row.date_opt("sent_on")?,
        channel: row.get("channel")?,
        note: row.get("note")?,
        document_pending: row.flag("document_pending")?,
        previous_status: row.get("previous_status")?,
        created_at: row.ts("created_at")?,
        updated_at: row.ts("updated_at")?,
        origin: row.json("origin")?,
        version: row.get("version")?,
    })
}

const SELECT: &str = "SELECT s.*, r.number AS revision_number, g.number AS generation_number
     FROM submissions s
     LEFT JOIN resume_revisions r ON r.id = s.revision_id
     LEFT JOIN generations g ON g.id = s.generation_id";

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Submission> {
    query_opt(ctx, &format!("{SELECT} WHERE s.id = ?1"), [id], map_submission)?
        .ok_or_else(|| CoreError::not_found("submission", id))
}

pub(crate) fn list(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<Submission>> {
    query_vec(
        ctx,
        &format!("{SELECT} WHERE s.application_id = ?1 ORDER BY s.created_at DESC, s.rowid DESC"),
        [application_id],
        map_submission,
    )
}

/// Resolves a document reference into (revision, generation, external name) columns.
fn resolve_ref(
    ctx: &Ctx<'_>,
    application_id: &str,
    doc: &DocumentRef,
) -> Result<(Option<String>, Option<String>, Option<String>)> {
    match doc {
        DocumentRef::Generation { generation_id } => {
            let (app, rev): (String, String) = ctx
                .query_row(
                    "SELECT application_id, revision_id FROM generations WHERE id = ?1",
                    [generation_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|_| CoreError::not_found("generation", generation_id.clone()))?;
            if app != application_id {
                return Err(CoreError::invalid("document"));
            }
            Ok((Some(rev), Some(generation_id.clone()), None))
        }
        DocumentRef::Revision { revision_id } => {
            let app: String = ctx
                .query_row(
                    "SELECT application_id FROM resume_revisions WHERE id = ?1",
                    [revision_id],
                    |r| r.get(0),
                )
                .map_err(|_| CoreError::not_found("revision", revision_id.clone()))?;
            if app != application_id {
                return Err(CoreError::invalid("document"));
            }
            Ok((Some(revision_id.clone()), None, None))
        }
        DocumentRef::ExternalFile { name } => {
            Ok((None, None, Some(crate::util::required(name, "external_file_name")?)))
        }
    }
}

fn insert_person(
    ctx: &Ctx<'_>,
    application_id: &str,
    details: SubmissionDetails,
    origin: &Origin,
) -> Result<Submission> {
    let (revision_id, generation_id, external) = match &details.document {
        Some(doc) => resolve_ref(ctx, application_id, doc)?,
        None => (None, None, None),
    };
    let document_pending = details.document.is_none();
    let id = new_id();
    let now = ts(ctx.now());
    let channel = clean_opt(details.channel);
    ctx.execute(
        "INSERT INTO submissions (id, application_id, source, state, revision_id, generation_id,
             external_file_name, sent_on, channel, note, document_pending, created_at, updated_at, origin)
         VALUES (?1, ?2, 'person', 'documented', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?11)",
        params![
            id,
            application_id,
            revision_id,
            generation_id,
            external,
            details.sent_on.map(date_str),
            channel,
            clean_opt(details.note),
            document_pending,
            now,
            to_json(origin)?
        ],
    )?;
    events::record(
        ctx,
        application_id,
        origin,
        &EventData::SubmissionRegistered {
            submission_id: id.clone(),
            sent_on: details.sent_on,
            channel,
        },
    )?;
    get(ctx, &id)
}

/// Records the "Já enviei o currículo" submission given at registration.
pub(crate) fn insert_declared(
    ctx: &Ctx<'_>,
    application_id: &str,
    sent: AlreadySent,
    origin: &Origin,
) -> Result<Submission> {
    let document = clean_opt(sent.external_file_name).map(|name| DocumentRef::ExternalFile { name });
    insert_person(
        ctx,
        application_id,
        SubmissionDetails {
            sent_on: sent.sent_on,
            channel: sent.channel,
            note: sent.note,
            document,
        },
        origin,
    )
}

/// True when no status transition happened after `cause_seq` (other than the one at it).
fn no_transition_since(ctx: &Ctx<'_>, application_id: &str, cause_seq: i64) -> Result<bool> {
    let n: i64 = ctx.query_row(
        "SELECT COUNT(*) FROM events WHERE application_id = ?1 AND kind = 'status_changed' AND seq > ?2",
        params![application_id, cause_seq],
        |r| r.get(0),
    )?;
    Ok(n == 0)
}

fn has_documented(ctx: &Ctx<'_>, application_id: &str) -> Result<bool> {
    let n: i64 = ctx.query_row(
        "SELECT COUNT(*) FROM submissions WHERE application_id = ?1 AND state = 'documented'",
        [application_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Inputs of the presumption rule, provided by the generation publisher.
pub(crate) struct PresumptionInput<'a> {
    pub app: &'a Application,
    pub revision_id: &'a str,
    pub revision_number: u32,
    pub generation_id: &'a str,
    pub generation_number: u32,
}

/// True if a presumption was ever recorded for this revision (kept after discard).
pub(crate) fn revision_has_presumption(ctx: &Ctx<'_>, revision_id: &str) -> Result<bool> {
    let n: i64 = ctx.query_row(
        "SELECT COUNT(*) FROM submissions WHERE revision_id = ?1 AND source = 'generation'",
        [revision_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Creates the presumed submission (callers already checked eligibility): supersedes the
/// previous active presumption, moves `Saved`/`Preparing` to `Sent` and remembers whether
/// the presumption is the sole cause of `Sent` so that discarding can restore the status.
pub(crate) fn presume(ctx: &Ctx<'_>, input: PresumptionInput<'_>, origin: &Origin) -> Result<Submission> {
    let app = input.app;
    let previous = query_opt(
        ctx,
        &format!("{SELECT} WHERE s.application_id = ?1 AND s.state = 'presumed'"),
        [&app.id],
        map_submission,
    )?;
    let id = new_id();
    let now = ts(ctx.now());

    let mut previous_status = None;
    let mut cause_seq: Option<i64> = None;
    if let Some(prev) = &previous {
        let prev_cause: Option<i64> = ctx.query_row(
            "SELECT cause_event_seq FROM submissions WHERE id = ?1",
            [&prev.id],
            |r| r.get(0),
        )?;
        if let (Some(status), Some(seq)) = (prev.previous_status, prev_cause) {
            if app.status == ApplicationStatus::Sent && no_transition_since(ctx, &app.id, seq)? {
                previous_status = Some(status);
                cause_seq = Some(seq);
            }
        }
    }
    ctx.execute(
        "INSERT INTO submissions (id, application_id, source, state, revision_id, generation_id,
             created_at, updated_at, origin)
         VALUES (?1, ?2, 'generation', 'presumed', ?3, ?4, ?5, ?5, ?6)",
        params![id, app.id, input.revision_id, input.generation_id, now, to_json(origin)?],
    )?;
    events::record(
        ctx,
        &app.id,
        origin,
        &EventData::SubmissionPresumed {
            submission_id: id.clone(),
            revision_id: input.revision_id.to_owned(),
            revision_number: input.revision_number,
            generation_id: input.generation_id.to_owned(),
            generation_number: input.generation_number,
        },
    )?;
    if let Some(prev) = &previous {
        ctx.execute(
            "UPDATE submissions SET state = 'superseded', updated_at = ?2, version = version + 1 WHERE id = ?1",
            params![prev.id, now],
        )?;
        events::record(
            ctx,
            &app.id,
            origin,
            &EventData::SubmissionSuperseded {
                submission_id: prev.id.clone(),
                by_submission_id: id.clone(),
            },
        )?;
    }
    if app.status.is_before_sent() {
        applications::set_status_raw(ctx, &app.id, ApplicationStatus::Sent, None)?;
        let seq = events::record(
            ctx,
            &app.id,
            origin,
            &EventData::StatusChanged {
                from: app.status,
                to: ApplicationStatus::Sent,
                reason: StatusReason::PresumedSubmission,
                close_reason: None,
                note: None,
                revision_number: Some(input.revision_number),
            },
        )?;
        previous_status = Some(app.status);
        cause_seq = Some(seq);
    }
    ctx.execute(
        "UPDATE submissions SET previous_status = ?2, cause_event_seq = ?3 WHERE id = ?1",
        params![id, previous_status, cause_seq],
    )?;
    get(ctx, &id)
}

fn document_in(
    ctx: &Ctx<'_>,
    submission_id: &str,
    details: SubmissionDetails,
    origin: &Origin,
) -> Result<Submission> {
    let sub = get(ctx, submission_id)?;
    if !matches!(sub.state, SubmissionState::Presumed | SubmissionState::Documented) {
        return Err(CoreError::rule(Code::SubmissionInvalidState));
    }
    let (mut revision_id, mut generation_id, mut external) =
        (sub.revision_id.clone(), sub.generation_id.clone(), sub.external_file_name.clone());
    if let Some(doc) = &details.document {
        (revision_id, generation_id, external) = resolve_ref(ctx, &sub.application_id, doc)?;
    }
    let document_pending = revision_id.is_none() && generation_id.is_none() && external.is_none();
    let channel = clean_opt(details.channel).or(sub.channel.clone());
    let sent_on = details.sent_on.or(sub.sent_on);
    ctx.execute(
        "UPDATE submissions SET state = 'documented', revision_id = ?2, generation_id = ?3,
             external_file_name = ?4, sent_on = ?5, channel = ?6, note = ?7, document_pending = ?8,
             updated_at = ?9, version = version + 1
         WHERE id = ?1",
        params![
            submission_id,
            revision_id,
            generation_id,
            external,
            sent_on.map(date_str),
            channel,
            clean_opt(details.note).or(sub.note.clone()),
            document_pending,
            ts(ctx.now())
        ],
    )?;
    applications::touch(ctx, &sub.application_id)?;
    events::record(
        ctx,
        &sub.application_id,
        origin,
        &EventData::SubmissionDocumented {
            submission_id: submission_id.to_owned(),
            sent_on,
            channel,
        },
    )?;
    get(ctx, submission_id)
}

impl Store {
    /// Submissions of an application, newest first.
    pub fn list_submissions(&self, application_id: &str) -> Result<Vec<Submission>> {
        self.read(|ctx| list(ctx, application_id))
    }

    /// One submission.
    pub fn get_submission(&self, id: &str) -> Result<Submission> {
        self.read(|ctx| get(ctx, id))
    }

    /// "Registrar envio": declares a submission (documented). Without a document it is
    /// flagged "Documento pendente". An application in `Saved`/`Preparing` moves to `Sent`.
    pub fn register_submission(
        &self,
        application_id: &str,
        details: SubmissionDetails,
        origin: &Origin,
    ) -> Result<Submission> {
        self.write(|ctx| {
            let app = applications::get(ctx, application_id)?;
            let sub = insert_person(ctx, application_id, details, origin)?;
            if app.status.is_before_sent() {
                applications::change_status_in(
                    ctx,
                    &app,
                    ApplicationStatus::Sent,
                    None,
                    None,
                    StatusReason::DeclaredSubmission,
                    origin,
                )?;
            } else {
                applications::touch(ctx, application_id)?;
            }
            Ok(sub)
        })
    }

    /// Documents a presumed submission (or completes a documented one): date, channel,
    /// note and document. A presumed record keeps its generation as the document unless
    /// another reference is given.
    pub fn document_submission(
        &self,
        submission_id: &str,
        details: SubmissionDetails,
        origin: &Origin,
    ) -> Result<Submission> {
        self.write(|ctx| document_in(ctx, submission_id, details, origin))
    }

    /// "Completar a referência" of a submission with document pending.
    pub fn complete_submission_reference(
        &self,
        submission_id: &str,
        document: DocumentRef,
        origin: &Origin,
    ) -> Result<Submission> {
        self.document_submission(
            submission_id,
            SubmissionDetails {
                document: Some(document),
                ..Default::default()
            },
            origin,
        )
    }

    /// "Não enviei esta versão": discards an active presumption (kept in history). If the
    /// application is still `Sent`, no later transition happened and no documented
    /// submission exists, the status before the presumption is restored.
    pub fn discard_presumed_submission(&self, submission_id: &str, origin: &Origin) -> Result<Submission> {
        self.write(|ctx| {
            let sub = get(ctx, submission_id)?;
            if sub.state != SubmissionState::Presumed {
                return Err(CoreError::rule(Code::SubmissionInvalidState));
            }
            let cause_seq: Option<i64> = ctx.query_row(
                "SELECT cause_event_seq FROM submissions WHERE id = ?1",
                [submission_id],
                |r| r.get(0),
            )?;
            ctx.execute(
                "UPDATE submissions SET state = 'discarded', updated_at = ?2, version = version + 1 WHERE id = ?1",
                params![submission_id, ts(ctx.now())],
            )?;
            let app = applications::get(ctx, &sub.application_id)?;
            let mut restored = None;
            if let (Some(prev), Some(seq)) = (sub.previous_status, cause_seq) {
                if app.status == ApplicationStatus::Sent
                    && no_transition_since(ctx, &app.id, seq)?
                    && !has_documented(ctx, &app.id)?
                {
                    applications::change_status_in(
                        ctx,
                        &app,
                        prev,
                        None,
                        None,
                        StatusReason::PresumptionDiscarded,
                        origin,
                    )?;
                    restored = Some(prev);
                }
            }
            applications::touch(ctx, &app.id)?;
            events::record(
                ctx,
                &app.id,
                origin,
                &EventData::SubmissionDiscarded {
                    submission_id: submission_id.to_owned(),
                    restored_status: restored,
                },
            )?;
            get(ctx, submission_id)
        })
    }
}
