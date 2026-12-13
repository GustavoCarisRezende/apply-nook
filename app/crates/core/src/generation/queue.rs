//! Background generation queue: exclusive acquisition with leases, resumption after
//! interruption, cancellation and transactional publication.

use super::{decode, record, Generation, RecordInput, Verdict};
use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::events::{self, EventData};
use crate::mcp::{self, idempotency, Connection, Scope};
use crate::model::Origin;
use crate::notifications::{self, LinkTarget, NotificationPayload, ResolutionResult};
use crate::pdf_engine::PdfEngine;
use crate::resumes;
use crate::str_enum;
use crate::submissions::Submission;
use crate::util::{new_id, query_opt, query_vec, to_json, ts, RowExt};
use apply_nook_pdf_model::{FailureStage, GenerateOutcome, ResumeDoc};
use chrono::{DateTime, Duration, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// Default lease of a running attempt.
pub const DEFAULT_LEASE_SECS: i64 = 120;

const OP_GENERATE: &str = "request_generation";

str_enum! {
    /// State of a queued generation ("Pendente", "Em execução", "Concluído",
    /// "Falha de geração", "Cancelado").
    pub enum JobState {
        Pending => "pending",
        Running => "running",
        Done => "done",
        Failed => "failed",
        Cancelled => "cancelled",
    }
}

impl JobState {
    /// Pending or running.
    pub fn is_open(self) -> bool {
        matches!(self, JobState::Pending | JobState::Running)
    }
}

str_enum! {
    /// Progress stage of a running job (the UI shows e.g. "Analisando o texto extraído").
    pub enum JobStage {
        Queued => "queued",
        Rendering => "rendering",
        Analyzing => "analyzing",
        Publishing => "publishing",
    }
}

str_enum! {
    /// Why a job was cancelled.
    pub enum CancelReason {
        /// "Cancelar geração" in the desktop.
        ByPerson => "by_person",
        /// `GeneratePdf` or `EditApplications` removed, or connection revoked.
        PermissionRevoked => "permission_revoked",
        /// The service was disabled.
        ServiceDisabled => "service_disabled",
        /// The application was deleted.
        ApplicationDeleted => "application_deleted",
    }
}

/// Why a job failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobFailure {
    pub stage: Option<FailureStage>,
    pub message: String,
}

/// A queued generation request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationJob {
    pub id: String,
    pub application_id: Option<String>,
    pub revision_id: Option<String>,
    pub approval_id: String,
    pub description_id: Option<String>,
    pub revision_number: u32,
    /// Application title/company at request time (kept after deletion).
    pub title: String,
    pub company: String,
    pub origin: Origin,
    pub connection_id: Option<String>,
    pub idempotency_key: Option<String>,
    pub state: JobState,
    pub stage: Option<JobStage>,
    pub attempts: u32,
    pub lease_expires_at: Option<DateTime<Utc>>,
    pub generation_id: Option<String>,
    pub failure: Option<JobFailure>,
    pub cancel_reason: Option<CancelReason>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// A job acquired by a worker, with the document to render from the approved copy.
#[derive(Debug, Clone, PartialEq)]
pub struct LeasedJob {
    pub job: GenerationJob,
    /// Only the current attempt may publish.
    pub attempt_token: String,
    pub doc: ResumeDoc,
}

/// Result of publishing an attempt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PublishOutcome {
    /// Generation recorded (maybe historical); bytes are released by the caller.
    Published {
        generation: Generation,
        presumed: Option<Submission>,
    },
    /// The engine failed; the job is `Failed`.
    RenderFailed { job: GenerationJob },
    /// The attempt lost (cancelled, revoked or superseded attempt); bytes discarded.
    Discarded { job: GenerationJob },
}

/// Result of processing one job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessOutcome {
    pub job_id: String,
    pub publish: PublishOutcome,
}

/// Result of "Cancelar geração".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum CancelOutcome {
    Cancelled { job: GenerationJob },
    /// The job had already finished; its result is preserved.
    AlreadyFinished { job: GenerationJob },
}

/// Technical state of a job for the agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobReply {
    pub job_id: String,
    pub state: JobState,
    pub stage: Option<JobStage>,
    pub cancel_reason: Option<CancelReason>,
    pub failure: Option<JobFailure>,
    pub generation_id: Option<String>,
    pub verdict: Option<Verdict>,
    /// The result went to the history (revision no longer current or app archived).
    pub historical: Option<bool>,
    /// The publication created the presumed submission.
    pub presumed_submission: bool,
    pub revision_id: Option<String>,
}

fn map_job(row: &rusqlite::Row<'_>) -> Result<GenerationJob> {
    Ok(GenerationJob {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        revision_id: row.get("revision_id")?,
        approval_id: row.get("approval_id")?,
        description_id: row.get("description_id")?,
        revision_number: row.get("revision_number")?,
        title: row.get("label_title")?,
        company: row.get("label_company")?,
        origin: row.json("origin")?,
        connection_id: row.get("connection_id")?,
        idempotency_key: row.get("idempotency_key")?,
        state: row.get("state")?,
        stage: row.get("stage")?,
        attempts: row.get("attempts")?,
        lease_expires_at: row.ts_opt("lease_expires_at")?,
        generation_id: row.get("generation_id")?,
        failure: row.json_opt("failure")?,
        cancel_reason: row.get("cancel_reason")?,
        created_at: row.ts("created_at")?,
        updated_at: row.ts("updated_at")?,
        finished_at: row.ts_opt("finished_at")?,
    })
}

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<GenerationJob> {
    query_opt(ctx, "SELECT * FROM generation_jobs WHERE id = ?1", [id], map_job)?
        .ok_or_else(|| CoreError::not_found("generation job", id))
}

fn needs_scopes(origin: &Origin) -> bool {
    origin.is_mcp()
}

/// True when an MCP-origin job still has `GeneratePdf` and `EditApplications`.
fn job_authorised(ctx: &Ctx<'_>, job: &GenerationJob) -> Result<bool> {
    let Some(conn) = job.connection_id.as_deref() else {
        return Ok(true);
    };
    let scopes = mcp::scopes_of(ctx, conn)?;
    Ok(scopes.contains(&Scope::GeneratePdf) && scopes.contains(&Scope::EditApplications))
}

fn notify(ctx: &Ctx<'_>, job: &GenerationJob, payload: NotificationPayload, resolved: Option<(ResolutionResult, Option<LinkTarget>)>) -> Result<()> {
    if needs_scopes(&job.origin) {
        notifications::insert(ctx, &job.origin, resolved, &payload)?;
    }
    Ok(())
}

fn cancel_one(ctx: &Ctx<'_>, job: &GenerationJob, reason: CancelReason) -> Result<()> {
    let now = ts(ctx.now());
    ctx.execute(
        "UPDATE generation_jobs SET state = 'cancelled', cancel_reason = ?2, attempt_token = NULL,
             lease_expires_at = NULL, finished_at = ?3, updated_at = ?3
         WHERE id = ?1",
        params![job.id, reason, now],
    )?;
    if let Some(app) = &job.application_id {
        if reason != CancelReason::ApplicationDeleted {
            events::record(
                ctx,
                app,
                &Origin::Ui,
                &EventData::GenerationCancelled {
                    job_id: job.id.clone(),
                    revision_number: job.revision_number,
                    reason,
                },
            )?;
        }
    }
    notify(
        ctx,
        job,
        NotificationPayload::PdfCancelled {
            job_id: job.id.clone(),
            application_id: job.application_id.clone().filter(|_| reason != CancelReason::ApplicationDeleted),
            title: job.title.clone(),
            company: job.company.clone(),
            revision_number: job.revision_number,
            reason,
        },
        Some((ResolutionResult::GenerationCancelled, Some(LinkTarget::Queue))),
    )
}

/// Cancels the open (pending/running) jobs matching `where_sql`; returns how many.
pub(crate) fn cancel_jobs_where(
    ctx: &Ctx<'_>,
    where_sql: &str,
    p: impl rusqlite::Params,
    reason: CancelReason,
) -> Result<usize> {
    let jobs = query_vec(
        ctx,
        &format!("SELECT * FROM generation_jobs WHERE state IN ('pending', 'running') AND ({where_sql})"),
        p,
        map_job,
    )?;
    for job in &jobs {
        cancel_one(ctx, job, reason)?;
    }
    Ok(jobs.len())
}

/// Enqueues a generation of the *current* revision (valid approval required).
pub(crate) fn enqueue_in(
    ctx: &Ctx<'_>,
    revision_id: &str,
    expected_version: Option<i64>,
    origin: &Origin,
    idempotency_key: Option<&str>,
) -> Result<GenerationJob> {
    let rev = resumes::get(ctx, revision_id)?;
    if let Some(v) = expected_version.filter(|v| *v != rev.version) {
        return Err(CoreError::Conflict {
            entity: "revision",
            id: rev.id.clone(),
            expected: v,
            current: rev.version,
        });
    }
    let approval = rev
        .approval
        .clone()
        .ok_or_else(|| CoreError::rule(Code::RevisionNotApproved))?;
    if !rev.is_latest {
        return Err(CoreError::rule(Code::RevisionNotCurrent));
    }
    let app = crate::applications::get(ctx, &rev.application_id)?;
    if app.archived_at.is_some() {
        return Err(CoreError::rule(Code::ApplicationArchived));
    }
    if let Some(conn) = origin.connection_id() {
        let scopes = mcp::scopes_of(ctx, conn)?;
        let missing: Vec<Scope> = [Scope::GeneratePdf, Scope::EditApplications]
            .into_iter()
            .filter(|s| !scopes.contains(s))
            .collect();
        if !missing.is_empty() {
            return Err(CoreError::Forbidden {
                code: Code::MissingScope,
                missing_scopes: missing,
            });
        }
    }
    let id = new_id();
    let now = ts(ctx.now());
    ctx.execute(
        "INSERT INTO generation_jobs (id, application_id, revision_id, approval_id, description_id,
             revision_number, label_title, label_company, origin, connection_id, idempotency_key,
             state, stage, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'pending', 'queued', ?12, ?12)",
        params![
            id,
            app.id,
            rev.id,
            approval.id,
            approval.description_id,
            rev.number,
            app.title,
            app.company,
            to_json(origin)?,
            origin.connection_id(),
            idempotency_key,
            now
        ],
    )?;
    get(ctx, &id)
}

fn reply(ctx: &Ctx<'_>, job: &GenerationJob) -> Result<JobReply> {
    let generation = job
        .generation_id
        .as_deref()
        .map(|g| super::get(ctx, g))
        .transpose()?;
    let presumed = match &generation {
        Some(g) => {
            let n: i64 = ctx.query_row(
                "SELECT COUNT(*) FROM submissions WHERE generation_id = ?1 AND source = 'generation'",
                [&g.id],
                |r| r.get(0),
            )?;
            n > 0
        }
        None => false,
    };
    Ok(JobReply {
        job_id: job.id.clone(),
        state: job.state,
        stage: job.stage,
        cancel_reason: job.cancel_reason,
        failure: job.failure.clone(),
        generation_id: job.generation_id.clone(),
        verdict: generation.as_ref().map(|g| g.verdict),
        historical: generation.as_ref().map(|g| g.historical),
        presumed_submission: presumed,
        revision_id: job.revision_id.clone(),
    })
}

fn acquire_in(ctx: &Ctx<'_>, lease: Duration) -> Result<Option<LeasedJob>> {
    let now = ctx.now();
    let candidates = query_vec(
        ctx,
        "SELECT * FROM generation_jobs
         WHERE state = 'pending' OR (state = 'running' AND lease_expires_at < ?1)
         ORDER BY created_at, rowid",
        [ts(now)],
        map_job,
    )?;
    for job in candidates {
        if !job_authorised(ctx, &job)? {
            cancel_one(ctx, &job, CancelReason::PermissionRevoked)?;
            continue;
        }
        if job.revision_id.is_none() || job.application_id.is_none() {
            cancel_one(ctx, &job, CancelReason::ApplicationDeleted)?;
            continue;
        }
        let approval = resumes::approval(ctx, &job.approval_id)?;
        let doc = resumes::build_doc(&approval.snapshot, approval.info.lang);
        let token = new_id();
        ctx.execute(
            "UPDATE generation_jobs SET state = 'running', attempt_token = ?2, lease_expires_at = ?3,
                 attempts = attempts + 1, stage = 'rendering', updated_at = ?4
             WHERE id = ?1",
            params![job.id, token, ts(now + lease), ts(now)],
        )?;
        return Ok(Some(LeasedJob {
            job: get(ctx, &job.id)?,
            attempt_token: token,
            doc,
        }));
    }
    Ok(None)
}

fn current_attempt(ctx: &Ctx<'_>, job_id: &str, token: &str) -> Result<Option<GenerationJob>> {
    let job = get(ctx, job_id)?;
    let token_now: Option<String> =
        ctx.query_row("SELECT attempt_token FROM generation_jobs WHERE id = ?1", [job_id], |r| r.get(0))?;
    Ok((job.state == JobState::Running && token_now.as_deref() == Some(token)).then_some(job))
}

fn publish_in(
    ctx: &Ctx<'_>,
    job_id: &str,
    token: &str,
    outcome: Result<GenerateOutcome>,
) -> Result<PublishOutcome> {
    let Some(job) = current_attempt(ctx, job_id, token)? else {
        return Ok(PublishOutcome::Discarded { job: get(ctx, job_id)? });
    };
    if !job_authorised(ctx, &job)? {
        cancel_one(ctx, &job, CancelReason::PermissionRevoked)?;
        return Ok(PublishOutcome::Discarded { job: get(ctx, job_id)? });
    }
    let (Some(revision_id), Some(_)) = (&job.revision_id, &job.application_id) else {
        cancel_one(ctx, &job, CancelReason::ApplicationDeleted)?;
        return Ok(PublishOutcome::Discarded { job: get(ctx, job_id)? });
    };
    let now = ts(ctx.now());
    let failure = match outcome.and_then(decode) {
        Ok(Ok((_bytes, rendered))) => {
            let revision = resumes::get(ctx, revision_id)?;
            let approval = resumes::approval_info(ctx, &job.approval_id)?;
            let (generation, presumed) = record(
                ctx,
                RecordInput {
                    revision: &revision,
                    approval: &approval,
                    rendered,
                    origin: &job.origin,
                    background: true,
                    job_id: Some(&job.id),
                },
            )?;
            ctx.execute(
                "UPDATE generation_jobs SET state = 'done', generation_id = ?2, attempt_token = NULL,
                     lease_expires_at = NULL, stage = NULL, finished_at = ?3, updated_at = ?3
                 WHERE id = ?1",
                params![job.id, generation.id, now],
            )?;
            notify(
                ctx,
                &job,
                NotificationPayload::PdfReady {
                    job_id: job.id.clone(),
                    application_id: job.application_id.clone(),
                    title: job.title.clone(),
                    company: job.company.clone(),
                    revision_number: job.revision_number,
                    generation_id: generation.id.clone(),
                    verdict: generation.verdict,
                },
                None,
            )?;
            return Ok(PublishOutcome::Published { generation, presumed });
        }
        Ok(Err((stage, message))) => JobFailure { stage, message },
        Err(e) => JobFailure {
            stage: None,
            message: e.to_string(),
        },
    };
    ctx.execute(
        "UPDATE generation_jobs SET state = 'failed', failure = ?2, attempt_token = NULL,
             lease_expires_at = NULL, stage = NULL, finished_at = ?3, updated_at = ?3
         WHERE id = ?1",
        params![job.id, to_json(&failure)?, now],
    )?;
    if let Some(app) = &job.application_id {
        events::record(
            ctx,
            app,
            &job.origin,
            &EventData::GenerationFailed {
                job_id: job.id.clone(),
                revision_number: job.revision_number,
            },
        )?;
    }
    notify(
        ctx,
        &job,
        NotificationPayload::PdfFailed {
            job_id: job.id.clone(),
            application_id: job.application_id.clone(),
            title: job.title.clone(),
            company: job.company.clone(),
            revision_id: job.revision_id.clone(),
            revision_number: job.revision_number,
            stage: failure.stage.map(|s| format!("{s:?}").to_lowercase()),
            message: failure.message.clone(),
        },
        None,
    )?;
    Ok(PublishOutcome::RenderFailed { job: get(ctx, job_id)? })
}

impl Store {
    /// Enqueues a background generation requested from the desktop.
    pub fn request_generation(&self, revision_id: &str, expected_version: Option<i64>) -> Result<GenerationJob> {
        self.write(|ctx| enqueue_in(ctx, revision_id, expected_version, &Origin::Ui, None))
    }

    /// MCP "Solicitar geração e análise do PDF". `revision` is a revision id or a copied
    /// revision reference. The idempotency key is checked first: a replay returns the
    /// original job (no new job), a different request with the same key conflicts. A new
    /// key requires `GeneratePdf` + `EditApplications` and a current approved revision.
    pub fn mcp_request_generation(
        &self,
        conn: &Connection,
        revision: &str,
        expected_version: Option<i64>,
        idempotency_key: &str,
    ) -> Result<JobReply> {
        let (revision_id, expected_version) = match resumes::parse_revision_reference(revision) {
            Ok((id, v)) if expected_version.is_none() => (id, Some(v)),
            _ => (revision.to_owned(), expected_version),
        };
        let hash = idempotency::request_hash(&(&revision_id, expected_version))?;
        conn.require(&[Scope::GeneratePdf])?;
        self.write(|ctx| {
            match idempotency::lookup(ctx, &conn.id, OP_GENERATE, idempotency_key, &hash)? {
                idempotency::IdempotencyLookup::Replay { result_ref } => reply(ctx, &get(ctx, &result_ref)?),
                idempotency::IdempotencyLookup::New => {
                    conn.require(&[Scope::GeneratePdf, Scope::EditApplications])?;
                    let job = enqueue_in(ctx, &revision_id, expected_version, &conn.origin(), Some(idempotency_key))?;
                    idempotency::record(ctx, &conn.id, OP_GENERATE, idempotency_key, &hash, &job.id)?;
                    reply(ctx, &job)
                }
            }
        })
    }

    /// MCP "Consultar geração": own jobs need `GeneratePdf`; jobs of the interface or of
    /// other connections also need `ReadApplications`.
    pub fn mcp_get_job(&self, conn: &Connection, job_id: &str) -> Result<JobReply> {
        conn.require(&[Scope::GeneratePdf])?;
        self.read(|ctx| {
            let job = get(ctx, job_id)?;
            if job.connection_id.as_deref() != Some(conn.id.as_str()) {
                conn.require(&[Scope::GeneratePdf, Scope::ReadApplications])?;
            }
            reply(ctx, &job)
        })
    }

    /// One job.
    pub fn get_job(&self, job_id: &str) -> Result<GenerationJob> {
        self.read(|ctx| get(ctx, job_id))
    }

    /// Queue of the "Agente e MCP" screen: open jobs first, then the most recent.
    pub fn list_jobs(&self, limit: usize) -> Result<Vec<GenerationJob>> {
        self.read(|ctx| {
            query_vec(
                ctx,
                "SELECT * FROM generation_jobs
                 ORDER BY state NOT IN ('pending', 'running'), created_at DESC, rowid DESC LIMIT ?1",
                [limit as i64],
                map_job,
            )
        })
    }

    /// Open (pending/running) jobs of an application ("Geração em andamento").
    pub fn open_jobs_for(&self, application_id: &str) -> Result<Vec<GenerationJob>> {
        self.read(|ctx| {
            query_vec(
                ctx,
                "SELECT * FROM generation_jobs WHERE application_id = ?1 AND state IN ('pending', 'running')
                 ORDER BY created_at, rowid",
                [application_id],
                map_job,
            )
        })
    }

    /// "Cancelar geração" (desktop). A job that already finished keeps its result.
    pub fn cancel_job(&self, job_id: &str) -> Result<CancelOutcome> {
        self.write(|ctx| {
            let job = get(ctx, job_id)?;
            if !job.state.is_open() {
                return Ok(CancelOutcome::AlreadyFinished { job });
            }
            cancel_one(ctx, &job, CancelReason::ByPerson)?;
            Ok(CancelOutcome::Cancelled { job: get(ctx, job_id)? })
        })
    }

    /// Exclusively acquires the oldest pending job (or a running one whose lease expired),
    /// checking the connection permissions at start. Returns the document to render.
    pub fn acquire_job(&self, lease: Duration) -> Result<Option<LeasedJob>> {
        self.write(|ctx| acquire_in(ctx, lease))
    }

    /// Extends the lease of the current attempt and updates its stage. Returns false
    /// when the attempt is no longer current (cancelled or taken over).
    pub fn extend_lease(&self, job_id: &str, attempt_token: &str, stage: JobStage, lease: Duration) -> Result<bool> {
        self.write(|ctx| {
            if current_attempt(ctx, job_id, attempt_token)?.is_none() {
                return Ok(false);
            }
            let now = ctx.now();
            ctx.execute(
                "UPDATE generation_jobs SET stage = ?2, lease_expires_at = ?3, updated_at = ?4 WHERE id = ?1",
                params![job_id, stage, ts(now + lease), ts(now)],
            )?;
            Ok(true)
        })
    }

    /// Publishes the engine result in ONE transaction that re-checks the job state, the
    /// attempt token, the permissions, currency and archiving, records the generation,
    /// applies the presumed submission and finishes the job. Bytes are never stored.
    pub fn publish_job(&self, job_id: &str, attempt_token: &str, outcome: Result<GenerateOutcome>) -> Result<PublishOutcome> {
        self.write(|ctx| publish_in(ctx, job_id, attempt_token, outcome))
    }

    /// Acquires, renders (outside the lock) and publishes the next job, if any.
    pub fn process_next_job(&self, engine: &dyn PdfEngine) -> Result<Option<ProcessOutcome>> {
        let Some(leased) = self.acquire_job(Duration::seconds(DEFAULT_LEASE_SECS))? else {
            return Ok(None);
        };
        let outcome = engine.generate(&leased.doc);
        let publish = self.publish_job(&leased.job.id, &leased.attempt_token, outcome)?;
        Ok(Some(ProcessOutcome {
            job_id: leased.job.id,
            publish,
        }))
    }
}
