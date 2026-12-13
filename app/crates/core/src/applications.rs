//! Applications: quick add, duplicates, edits, status, archive, delete, notes and feedback.

use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::events::{self, EventData, StatusReason};
use crate::model::{ApplicationStatus, CloseReason, Origin, WorkMode};
use crate::util::{
    clean_list, clean_opt, new_id, normalize, normalize_url, query_opt, query_vec, required, to_json, ts,
    RowExt,
};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// A job application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Application {
    pub id: String,
    pub title: String,
    pub company: String,
    pub url: Option<String>,
    pub source: Option<String>,
    pub location: Option<String>,
    pub work_mode: Option<WorkMode>,
    pub contract_type: Option<String>,
    pub salary: Option<String>,
    /// Benefits listed in the job (one short text each), in the order of the posting.
    pub benefits: Vec<String>,
    pub status: ApplicationStatus,
    pub close_reason: Option<CloseReason>,
    /// Private notes (never exposed through MCP).
    pub notes: String,
    pub notes_updated_at: Option<DateTime<Utc>>,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Who registered it ("Cadastrada em 10 nov pelo Claude Desktop").
    pub origin: Origin,
    /// Optimistic concurrency version.
    pub version: i64,
}

impl Application {
    /// Active = not closed and not archived (counts in home, list and reminders).
    pub fn is_active(&self) -> bool {
        self.status.is_open() && self.archived_at.is_none()
    }
}

/// Details of a submission that happened before the registration ("Já enviei o currículo").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AlreadySent {
    pub sent_on: Option<NaiveDate>,
    pub channel: Option<String>,
    pub note: Option<String>,
    /// Name of a file sent outside Apply Nook, when known.
    pub external_file_name: Option<String>,
}

/// Input of the quick add (UI) and of the MCP creation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewApplication {
    pub title: String,
    pub company: String,
    pub url: Option<String>,
    pub source: Option<String>,
    /// Pasted job description (creates description version 1).
    pub description: Option<String>,
    pub location: Option<String>,
    pub work_mode: Option<WorkMode>,
    pub contract_type: Option<String>,
    pub salary: Option<String>,
    /// Benefits listed in the posting.
    #[serde(default)]
    pub benefits: Vec<String>,
    /// Stages of the selection process listed in the posting, in order (pending, without dates
    /// unless the posting gives them).
    #[serde(default)]
    pub steps: Vec<crate::steps::NewStep>,
    /// Initial status. Defaults to `Saved`, or `Sent` when `already_sent` is given.
    /// With `already_sent`, only `Sent`, `InProcess` or `Offer` are accepted.
    pub status: Option<ApplicationStatus>,
    /// Registers a previous submission.
    pub already_sent: Option<AlreadySent>,
}

/// Partial update; `None` leaves a field unchanged, `Some(None)` clears an optional field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApplicationPatch {
    pub title: Option<String>,
    pub company: Option<String>,
    pub url: Option<Option<String>>,
    pub source: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub work_mode: Option<Option<WorkMode>>,
    pub contract_type: Option<Option<String>>,
    pub salary: Option<Option<String>>,
    /// Replaces the whole list (an empty list clears it).
    pub benefits: Option<Vec<String>>,
}

/// How a possible duplicate matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateMatchKind {
    /// Same URL (ignoring scheme, `www.`, query and trailing slash).
    Url,
    /// Same title and company ignoring case and accents.
    TitleAndCompany,
}

/// An existing application that looks like the one being registered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DuplicateMatch {
    pub application_id: String,
    pub title: String,
    pub company: String,
    pub url: Option<String>,
    pub status: ApplicationStatus,
    pub archived: bool,
    pub created_at: DateTime<Utc>,
    pub matched_by: DuplicateMatchKind,
}

/// Result of [`Store::create_application_checked`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum CreateOutcome {
    /// Created.
    Created { application: Application },
    /// Not created: confirm with [`Store::create_application`] or pick an existing record.
    PossibleDuplicates { matches: Vec<DuplicateMatch> },
}

/// Feedback / contact received during the process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feedback {
    pub id: String,
    pub application_id: String,
    pub received_on: NaiveDate,
    pub channel: Option<String>,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub origin: Origin,
}

/// Input for [`Store::add_feedback`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewFeedback {
    pub received_on: NaiveDate,
    pub channel: Option<String>,
    pub content: String,
}

/// Result of deleting an application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteOutcome {
    /// Generation jobs that were pending or running and got cancelled.
    pub cancelled_jobs: usize,
}

pub(crate) fn map_application(row: &rusqlite::Row<'_>) -> Result<Application> {
    Ok(Application {
        id: row.get("id")?,
        title: row.get("title")?,
        company: row.get("company")?,
        url: row.get("url")?,
        source: row.get("source")?,
        location: row.get("location")?,
        work_mode: row.get("work_mode")?,
        contract_type: row.get("contract_type")?,
        salary: row.get("salary")?,
        benefits: row.json("benefits")?,
        status: row.get("status")?,
        close_reason: row.get("close_reason")?,
        notes: row.get("notes")?,
        notes_updated_at: row.ts_opt("notes_updated_at")?,
        archived_at: row.ts_opt("archived_at")?,
        created_at: row.ts("created_at")?,
        updated_at: row.ts("updated_at")?,
        origin: row.json("origin")?,
        version: row.get("version")?,
    })
}

/// Loads an application or fails with `NotFound`.
pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Application> {
    query_opt(
        ctx,
        "SELECT * FROM applications WHERE id = ?1",
        [id],
        map_application,
    )?
    .ok_or_else(|| CoreError::not_found("application", id))
}

/// All applications (archived included).
pub(crate) fn all(ctx: &Ctx<'_>) -> Result<Vec<Application>> {
    query_vec(ctx, "SELECT * FROM applications", [], map_application)
}

/// Fails with `Conflict` when `expected` differs from the stored version.
pub(crate) fn check_version(app: &Application, expected: Option<i64>) -> Result<()> {
    match expected {
        Some(v) if v != app.version => Err(CoreError::Conflict {
            entity: "application",
            id: app.id.clone(),
            expected: v,
            current: app.version,
        }),
        _ => Ok(()),
    }
}

/// Bumps `updated_at` and `version`.
pub(crate) fn touch(ctx: &Ctx<'_>, id: &str) -> Result<()> {
    ctx.execute(
        "UPDATE applications SET updated_at = ?2, version = version + 1 WHERE id = ?1",
        params![id, ts(ctx.now())],
    )?;
    Ok(())
}

/// Sets the status without validation or events (callers record the event).
pub(crate) fn set_status_raw(
    ctx: &Ctx<'_>,
    id: &str,
    status: ApplicationStatus,
    close_reason: Option<CloseReason>,
) -> Result<()> {
    ctx.execute(
        "UPDATE applications SET status = ?2, close_reason = ?3, updated_at = ?4, version = version + 1
         WHERE id = ?1",
        params![id, status, close_reason, ts(ctx.now())],
    )?;
    Ok(())
}

/// Possible duplicates by URL or by normalised title + company.
pub(crate) fn find_duplicates_in(
    ctx: &Ctx<'_>,
    title: &str,
    company: &str,
    url: Option<&str>,
) -> Result<Vec<DuplicateMatch>> {
    let key = (normalize(title), normalize(company));
    let url_key = url.and_then(normalize_url);
    let mut out = Vec::new();
    for app in all(ctx)? {
        let matched_by = if url_key.is_some() && app.url.as_deref().and_then(normalize_url) == url_key
        {
            Some(DuplicateMatchKind::Url)
        } else if (normalize(&app.title), normalize(&app.company)) == key {
            Some(DuplicateMatchKind::TitleAndCompany)
        } else {
            None
        };
        if let Some(matched_by) = matched_by {
            out.push(DuplicateMatch {
                application_id: app.id,
                title: app.title,
                company: app.company,
                url: app.url,
                status: app.status,
                archived: app.archived_at.is_some(),
                created_at: app.created_at,
                matched_by,
            });
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(out)
}

fn initial_status(input: &NewApplication) -> Result<ApplicationStatus> {
    match (&input.already_sent, input.status) {
        (None, None) => Ok(ApplicationStatus::Saved),
        (None, Some(ApplicationStatus::Closed)) => Err(CoreError::rule(Code::CloseReasonRequired)),
        (None, Some(s)) => Ok(s),
        (Some(_), None) => Ok(ApplicationStatus::Sent),
        (Some(_), Some(s))
            if matches!(
                s,
                ApplicationStatus::Sent | ApplicationStatus::InProcess | ApplicationStatus::Offer
            ) =>
        {
            Ok(s)
        }
        (Some(_), Some(_)) => Err(CoreError::invalid("status")),
    }
}

/// Inserts an application with its creation events, description and declared submission.
pub(crate) fn insert(ctx: &Ctx<'_>, input: NewApplication, origin: &Origin) -> Result<Application> {
    let title = required(&input.title, "title")?;
    let company = required(&input.company, "company")?;
    let status = initial_status(&input)?;
    let id = new_id();
    let now = ts(ctx.now());
    ctx.execute(
        "INSERT INTO applications (id, title, company, url, source, location, work_mode,
             contract_type, salary, benefits, status, created_at, updated_at, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, ?13)",
        params![
            id,
            title,
            company,
            clean_opt(input.url.clone()),
            clean_opt(input.source.clone()),
            clean_opt(input.location.clone()),
            input.work_mode,
            clean_opt(input.contract_type.clone()),
            clean_opt(input.salary.clone()),
            to_json(&clean_list(input.benefits.clone()))?,
            status,
            now,
            to_json(origin)?,
        ],
    )?;
    crate::steps::insert_declared(ctx, &id, &input.steps)?;
    events::record(
        ctx,
        &id,
        origin,
        &EventData::Created {
            title,
            company,
            status,
        },
    )?;
    if let Some(text) = clean_opt(input.description.clone()) {
        crate::descriptions::insert_version(ctx, &id, &text, origin)?;
    }
    if let Some(sent) = input.already_sent {
        crate::submissions::insert_declared(ctx, &id, sent, origin)?;
    }
    get(ctx, &id)
}

fn apply_patch(app: &mut Application, patch: ApplicationPatch) -> Result<Vec<String>> {
    let mut changed = Vec::new();
    macro_rules! set {
        ($field:ident, $value:expr) => {
            let value = $value;
            if app.$field != value {
                app.$field = value;
                changed.push(stringify!($field).to_owned());
            }
        };
    }
    if let Some(v) = patch.title {
        set!(title, required(&v, "title")?);
    }
    if let Some(v) = patch.company {
        set!(company, required(&v, "company")?);
    }
    if let Some(v) = patch.url {
        set!(url, clean_opt(v));
    }
    if let Some(v) = patch.source {
        set!(source, clean_opt(v));
    }
    if let Some(v) = patch.location {
        set!(location, clean_opt(v));
    }
    if let Some(v) = patch.work_mode {
        set!(work_mode, v);
    }
    if let Some(v) = patch.contract_type {
        set!(contract_type, clean_opt(v));
    }
    if let Some(v) = patch.salary {
        set!(salary, clean_opt(v));
    }
    if let Some(v) = patch.benefits {
        set!(benefits, clean_list(v));
    }
    Ok(changed)
}

/// Changes the status with validation and a history event. Returns false when unchanged.
pub(crate) fn change_status_in(
    ctx: &Ctx<'_>,
    app: &Application,
    to: ApplicationStatus,
    close_reason: Option<CloseReason>,
    note: Option<String>,
    reason: StatusReason,
    origin: &Origin,
) -> Result<bool> {
    let close_reason = match (to, close_reason) {
        (ApplicationStatus::Closed, None) => return Err(CoreError::rule(Code::CloseReasonRequired)),
        (ApplicationStatus::Closed, r) => r,
        _ => None,
    };
    if app.status == to && app.close_reason == close_reason {
        return Ok(false);
    }
    set_status_raw(ctx, &app.id, to, close_reason)?;
    events::record(
        ctx,
        &app.id,
        origin,
        &EventData::StatusChanged {
            from: app.status,
            to,
            reason,
            close_reason,
            note: clean_opt(note),
            revision_number: None,
        },
    )?;
    Ok(true)
}

impl Store {
    /// Applications that may be the same opportunity (URL or title + company,
    /// ignoring case and accents). Archived ones are included and flagged.
    pub fn find_duplicates(
        &self,
        title: &str,
        company: &str,
        url: Option<&str>,
    ) -> Result<Vec<DuplicateMatch>> {
        self.read(|ctx| find_duplicates_in(ctx, title, company, url))
    }

    /// Creates an application without duplicate checks (use after the person confirmed
    /// a distinct opportunity). Title and company are required.
    pub fn create_application(&self, input: NewApplication, origin: &Origin) -> Result<Application> {
        self.write(|ctx| insert(ctx, input, origin))
    }

    /// Creates the application unless possible duplicates exist.
    pub fn create_application_checked(
        &self,
        input: NewApplication,
        origin: &Origin,
    ) -> Result<CreateOutcome> {
        self.write(|ctx| {
            let matches = find_duplicates_in(ctx, &input.title, &input.company, input.url.as_deref())?;
            if !matches.is_empty() {
                return Ok(CreateOutcome::PossibleDuplicates { matches });
            }
            Ok(CreateOutcome::Created {
                application: insert(ctx, input, origin)?,
            })
        })
    }

    /// Loads an application.
    pub fn get_application(&self, id: &str) -> Result<Application> {
        self.read(|ctx| get(ctx, id))
    }

    /// Edits the application fields, checking `expected_version` when given.
    pub fn update_application(
        &self,
        id: &str,
        expected_version: Option<i64>,
        patch: ApplicationPatch,
        origin: &Origin,
    ) -> Result<Application> {
        self.write(|ctx| {
            let mut app = get(ctx, id)?;
            check_version(&app, expected_version)?;
            let changed = apply_patch(&mut app, patch)?;
            if changed.is_empty() {
                return Ok(app);
            }
            ctx.execute(
                "UPDATE applications SET title = ?2, company = ?3, url = ?4, source = ?5,
                     location = ?6, work_mode = ?7, contract_type = ?8, salary = ?9, benefits = ?10
                 WHERE id = ?1",
                params![
                    id,
                    app.title,
                    app.company,
                    app.url,
                    app.source,
                    app.location,
                    app.work_mode,
                    app.contract_type,
                    app.salary,
                    to_json(&app.benefits)?
                ],
            )?;
            touch(ctx, id)?;
            events::record(ctx, id, origin, &EventData::DetailsEdited { fields: changed })?;
            get(ctx, id)
        })
    }

    /// Moves the application to `to`. `Closed` requires `close_reason`.
    /// Every change (including corrections) is kept in the history.
    pub fn change_status(
        &self,
        id: &str,
        expected_version: Option<i64>,
        to: ApplicationStatus,
        close_reason: Option<CloseReason>,
        note: Option<String>,
        origin: &Origin,
    ) -> Result<Application> {
        self.write(|ctx| {
            let app = get(ctx, id)?;
            check_version(&app, expected_version)?;
            change_status_in(ctx, &app, to, close_reason, note, StatusReason::Manual, origin)?;
            get(ctx, id)
        })
    }

    /// Archives: the application leaves the list, home and reminders; history is kept
    /// and running generations continue (their result becomes historical).
    pub fn archive_application(&self, id: &str, origin: &Origin) -> Result<Application> {
        self.write(|ctx| {
            let app = get(ctx, id)?;
            if app.archived_at.is_some() {
                return Ok(app);
            }
            ctx.execute(
                "UPDATE applications SET archived_at = ?2 WHERE id = ?1",
                params![id, ts(ctx.now())],
            )?;
            touch(ctx, id)?;
            events::record(ctx, id, origin, &EventData::Archived)?;
            get(ctx, id)
        })
    }

    /// Restores an archived application with the same status.
    pub fn unarchive_application(&self, id: &str, origin: &Origin) -> Result<Application> {
        self.write(|ctx| {
            let app = get(ctx, id)?;
            if app.archived_at.is_none() {
                return Err(CoreError::rule(Code::ApplicationNotArchived));
            }
            ctx.execute("UPDATE applications SET archived_at = NULL WHERE id = ?1", [id])?;
            touch(ctx, id)?;
            events::record(ctx, id, origin, &EventData::Unarchived)?;
            get(ctx, id)
        })
    }

    /// Deletes the application and everything that belongs to it (descriptions, steps,
    /// actions, events, resumes, generations, submissions, download records), cancelling
    /// its open generation jobs first. Downloaded PDFs stay on disk.
    pub fn delete_application(&self, id: &str) -> Result<DeleteOutcome> {
        self.write(|ctx| {
            get(ctx, id)?;
            let cancelled_jobs = crate::generation::cancel_jobs_where(
                ctx,
                "application_id = ?1",
                [id],
                crate::generation::CancelReason::ApplicationDeleted,
            )?;
            ctx.execute("DELETE FROM applications WHERE id = ?1", [id])?;
            Ok(DeleteOutcome { cancelled_jobs })
        })
    }

    /// Autosaves the private notes (no history event, no version bump).
    pub fn save_notes(&self, id: &str, notes: &str) -> Result<DateTime<Utc>> {
        self.write(|ctx| {
            get(ctx, id)?;
            let now = ctx.now();
            ctx.execute(
                "UPDATE applications SET notes = ?2, notes_updated_at = ?3 WHERE id = ?1",
                params![id, notes, ts(now)],
            )?;
            Ok(now)
        })
    }

    /// Registers feedback received from the company (counts as activity).
    pub fn add_feedback(
        &self,
        application_id: &str,
        input: NewFeedback,
        origin: &Origin,
    ) -> Result<Feedback> {
        self.write(|ctx| add_feedback_in(ctx, application_id, input, origin))
    }

    /// Feedback entries of an application, newest first.
    pub fn list_feedback(&self, application_id: &str) -> Result<Vec<Feedback>> {
        self.read(|ctx| feedback_for(ctx, application_id))
    }
}

/// Feedback entries of an application, newest first.
pub(crate) fn feedback_for(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<Feedback>> {
    query_vec(
        ctx,
        "SELECT * FROM feedback WHERE application_id = ?1 ORDER BY received_on DESC, created_at DESC",
        [application_id],
        |row| {
            Ok(Feedback {
                id: row.get("id")?,
                application_id: row.get("application_id")?,
                received_on: row.date("received_on")?,
                channel: row.get("channel")?,
                content: row.get("content")?,
                created_at: row.ts("created_at")?,
                origin: row.json("origin")?,
            })
        },
    )
}

pub(crate) fn add_feedback_in(
    ctx: &Ctx<'_>,
    application_id: &str,
    input: NewFeedback,
    origin: &Origin,
) -> Result<Feedback> {
    get(ctx, application_id)?;
    let content = required(&input.content, "content")?;
    let channel = clean_opt(input.channel);
    let id = new_id();
    let now = ctx.now();
    ctx.execute(
        "INSERT INTO feedback (id, application_id, received_on, channel, content, created_at, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            application_id,
            crate::util::date_str(input.received_on),
            channel,
            content,
            ts(now),
            to_json(origin)?
        ],
    )?;
    touch(ctx, application_id)?;
    events::record(
        ctx,
        application_id,
        origin,
        &EventData::Feedback {
            feedback_id: id.clone(),
            channel: channel.clone(),
            received_on: input.received_on,
        },
    )?;
    Ok(Feedback {
        id,
        application_id: application_id.to_owned(),
        received_on: input.received_on,
        channel,
        content,
        created_at: now,
        origin: origin.clone(),
    })
}
