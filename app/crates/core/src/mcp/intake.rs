//! Registration requests from agents ("solicitações de cadastro").
//!
//! With `EditApplications` + `ReadApplications` and no possible duplicate, the
//! application is created directly. Otherwise the request stays pending until the
//! person decides in the desktop (notification). Connections without read access get
//! the same initial answer with or without a duplicate.

use super::{idempotency, Connection, Scope};
use crate::applications::{self, DuplicateMatch, NewApplication};
use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::notifications::{self, LinkTarget, NotificationPayload, ResolutionResult};
use crate::str_enum;
use crate::util::{new_id, query_opt, query_vec, to_json, ts, RowExt};
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

const OP_CREATE: &str = "create_application";
const OP_PROPOSE: &str = "propose_intake_resolution";

str_enum! {
    /// State of an intake request as seen by the agent.
    pub enum IntakeState {
        /// Waiting for the person in the desktop.
        Pending => "pending",
        /// Decided: existing record used or application created.
        Resolved => "resolved",
        /// Cancelled by the person or by revoking `EditApplications`.
        Cancelled => "cancelled",
    }
}

/// Resolution proposed by the agent (never applied without the person).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ProposedAction {
    UseExisting { application_id: String },
    CreateDistinct,
    Cancel,
}

/// A proposal recorded on a pending request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntakeProposal {
    pub action: ProposedAction,
    /// Records the agent saw when proposing.
    pub presented_application_ids: Vec<String>,
    pub proposed_at: DateTime<Utc>,
}

/// Decision taken by the person in the desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum IntakeDecision {
    UseExisting { application_id: String },
    CreateDistinct,
    Cancel,
}

/// Result of applying the person's decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum IntakeResolveOutcome {
    /// The decision was applied (or the request cancelled).
    Done { intake: IntakeRequest },
    /// The possible duplicates changed since they were presented: show them again.
    DataChanged { duplicates: Vec<DuplicateMatch> },
}

/// An intake request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntakeRequest {
    pub id: String,
    pub connection_id: String,
    pub state: IntakeState,
    pub request: NewApplication,
    /// Possible duplicates found (application ids).
    pub duplicate_ids: Vec<String>,
    pub proposal: Option<IntakeProposal>,
    /// `used_existing` or `created_distinct` when resolved.
    pub resolution: Option<ResolutionResult>,
    pub application_id: Option<String>,
    pub notification_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

/// What an agent receives about its request, filtered by its scopes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntakeReply {
    pub intake_id: String,
    pub state: IntakeState,
    /// Only with `ReadApplications`.
    pub application_id: Option<String>,
    /// Only with `ReadApplications`: possible duplicates while pending.
    pub duplicates: Vec<DuplicateMatch>,
    /// True when the decision is waiting in the desktop.
    pub awaiting_desktop: bool,
}

fn map_intake(row: &rusqlite::Row<'_>) -> Result<IntakeRequest> {
    Ok(IntakeRequest {
        id: row.get("id")?,
        connection_id: row.get("connection_id")?,
        state: row.get("state")?,
        request: row.json("request")?,
        duplicate_ids: row.json("duplicates")?,
        proposal: row.json_opt("proposal")?,
        resolution: row.get("resolution")?,
        application_id: row.get("application_id")?,
        notification_id: row.get("notification_id")?,
        created_at: row.ts("created_at")?,
        resolved_at: row.ts_opt("resolved_at")?,
    })
}

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<IntakeRequest> {
    query_opt(ctx, "SELECT * FROM intake_requests WHERE id = ?1", [id], map_intake)?
        .ok_or_else(|| CoreError::not_found("intake request", id))
}

fn reply(ctx: &Ctx<'_>, conn: &Connection, intake: &IntakeRequest) -> Result<IntakeReply> {
    let can_read = conn.has(Scope::ReadApplications);
    let duplicates = if can_read && intake.state == IntakeState::Pending {
        duplicates_now(ctx, &intake.request)?
    } else {
        Vec::new()
    };
    Ok(IntakeReply {
        intake_id: intake.id.clone(),
        state: intake.state,
        application_id: intake.application_id.clone().filter(|_| can_read),
        duplicates,
        awaiting_desktop: intake.state == IntakeState::Pending,
    })
}

fn duplicates_now(ctx: &Ctx<'_>, req: &NewApplication) -> Result<Vec<DuplicateMatch>> {
    applications::find_duplicates_in(ctx, &req.title, &req.company, req.url.as_deref())
}

fn ids(d: &[DuplicateMatch]) -> Vec<String> {
    let mut v: Vec<String> = d.iter().map(|m| m.application_id.clone()).collect();
    v.sort();
    v
}

fn notification_payload(intake: &IntakeRequest, duplicates: Vec<DuplicateMatch>) -> NotificationPayload {
    NotificationPayload::IntakeRequest {
        intake_id: intake.id.clone(),
        request: intake.request.clone(),
        duplicates,
        proposal: intake.proposal.clone(),
    }
}

fn create_in(ctx: &Ctx<'_>, conn: &Connection, input: NewApplication) -> Result<IntakeRequest> {
    crate::util::required(&input.title, "title")?;
    crate::util::required(&input.company, "company")?;
    let duplicates = duplicates_now(ctx, &input)?;
    let id = new_id();
    let now = ts(ctx.now());
    let direct = conn.has(Scope::ReadApplications) && duplicates.is_empty();
    ctx.execute(
        "INSERT INTO intake_requests (id, connection_id, state, request, duplicates, created_at)
         VALUES (?1, ?2, 'pending', ?3, ?4, ?5)",
        params![id, conn.id, to_json(&input)?, to_json(&ids(&duplicates))?, now],
    )?;
    if direct {
        let app = applications::insert(ctx, input, &conn.origin())?;
        ctx.execute(
            "UPDATE intake_requests SET state = 'resolved', resolution = 'created_distinct',
                 application_id = ?2, resolved_at = ?3 WHERE id = ?1",
            params![id, app.id, now],
        )?;
        return get(ctx, &id);
    }
    let intake = get(ctx, &id)?;
    let n = notifications::insert(
        ctx,
        &conn.origin(),
        None,
        &notification_payload(&intake, duplicates),
    )?;
    ctx.execute(
        "UPDATE intake_requests SET notification_id = ?2 WHERE id = ?1",
        params![id, n],
    )?;
    get(ctx, &id)
}

/// Cancels the pending intake requests of a connection (and resolves their notifications).
pub(crate) fn cancel_pending_of(ctx: &Ctx<'_>, connection_id: &str) -> Result<usize> {
    let pending = query_vec(
        ctx,
        "SELECT * FROM intake_requests WHERE connection_id = ?1 AND state = 'pending'",
        [connection_id],
        map_intake,
    )?;
    for i in &pending {
        set_cancelled(ctx, i, ResolutionResult::AutoCancelled)?;
    }
    Ok(pending.len())
}

fn set_cancelled(ctx: &Ctx<'_>, intake: &IntakeRequest, result: ResolutionResult) -> Result<()> {
    ctx.execute(
        "UPDATE intake_requests SET state = 'cancelled', resolved_at = ?2 WHERE id = ?1",
        params![intake.id, ts(ctx.now())],
    )?;
    if let Some(n) = &intake.notification_id {
        notifications::resolve(ctx, n, result, None)?;
    }
    Ok(())
}

/// Applies the person's decision (desktop). `presented_ids` are the duplicates shown;
/// if they changed meanwhile the request stays pending with `IntakeDataChanged`.
pub(crate) fn resolve_in(
    ctx: &Ctx<'_>,
    intake_id: &str,
    decision: IntakeDecision,
    presented_ids: &[String],
) -> Result<IntakeResolveOutcome> {
    let intake = get(ctx, intake_id)?;
    if intake.state != IntakeState::Pending {
        return Err(CoreError::rule(Code::IntakeNotPending));
    }
    let done = |ctx: &Ctx<'_>| -> Result<IntakeResolveOutcome> {
        Ok(IntakeResolveOutcome::Done {
            intake: get(ctx, intake_id)?,
        })
    };
    if decision == IntakeDecision::Cancel {
        set_cancelled(ctx, &intake, ResolutionResult::IntakeCancelled)?;
        return done(ctx);
    }
    let conn = super::get(ctx, &intake.connection_id)?;
    if conn.revoked_at.is_some() || !conn.has(Scope::EditApplications) {
        set_cancelled(ctx, &intake, ResolutionResult::AutoCancelled)?;
        return done(ctx);
    }
    let duplicates = duplicates_now(ctx, &intake.request)?;
    let mut presented = presented_ids.to_vec();
    presented.sort();
    if ids(&duplicates) != presented {
        ctx.execute(
            "UPDATE intake_requests SET duplicates = ?2 WHERE id = ?1",
            params![intake_id, to_json(&ids(&duplicates))?],
        )?;
        if let Some(n) = &intake.notification_id {
            let fresh = get(ctx, intake_id)?;
            notifications::update_payload(ctx, n, &notification_payload(&fresh, duplicates.clone()))?;
        }
        return Ok(IntakeResolveOutcome::DataChanged { duplicates });
    }
    let now = ts(ctx.now());
    let (app_id, result) = match decision {
        IntakeDecision::UseExisting { application_id } => {
            applications::get(ctx, &application_id)?;
            (application_id, ResolutionResult::UsedExisting)
        }
        IntakeDecision::CreateDistinct => {
            let app = applications::insert(ctx, intake.request.clone(), &conn.origin())?;
            (app.id, ResolutionResult::CreatedDistinct)
        }
        IntakeDecision::Cancel => unreachable!("handled above"),
    };
    ctx.execute(
        "UPDATE intake_requests SET state = 'resolved', resolution = ?2, application_id = ?3,
             resolved_at = ?4 WHERE id = ?1",
        params![intake_id, result, app_id, now],
    )?;
    if let Some(n) = &intake.notification_id {
        notifications::resolve(
            ctx,
            n,
            result,
            Some(LinkTarget::Application {
                application_id: app_id.clone(),
            }),
        )?;
    }
    done(ctx)
}

impl Store {
    /// MCP "Criar candidatura" (requires `EditApplications`). Keyed by `idempotency_key`:
    /// repeating the same request returns the current state; a different request with
    /// the same key fails with `IdempotencyKeyReused`.
    pub fn mcp_create_application(
        &self,
        conn: &Connection,
        idempotency_key: &str,
        input: NewApplication,
    ) -> Result<IntakeReply> {
        conn.require(&[Scope::EditApplications])?;
        let hash = idempotency::request_hash(&input)?;
        self.write(|ctx| {
            match idempotency::lookup(ctx, &conn.id, OP_CREATE, idempotency_key, &hash)? {
                idempotency::IdempotencyLookup::Replay { result_ref } => {
                    let intake = get(ctx, &result_ref)?;
                    reply(ctx, conn, &intake)
                }
                idempotency::IdempotencyLookup::New => {
                    let intake = create_in(ctx, conn, input)?;
                    idempotency::record(ctx, &conn.id, OP_CREATE, idempotency_key, &hash, &intake.id)?;
                    reply(ctx, conn, &intake)
                }
            }
        })
    }

    /// MCP "Consultar solicitação de cadastro" for the connection's own request.
    pub fn mcp_get_intake(&self, conn: &Connection, intake_id: &str) -> Result<IntakeReply> {
        conn.require(&[Scope::EditApplications])?;
        self.read(|ctx| {
            let intake = get(ctx, intake_id)?;
            if intake.connection_id != conn.id {
                return Err(CoreError::not_found("intake request", intake_id));
            }
            reply(ctx, conn, &intake)
        })
    }

    /// MCP "Propor resolução de cadastro" (requires edit + read). The proposal is shown
    /// in the desktop; the request stays pending until the person confirms there.
    pub fn mcp_propose_intake_resolution(
        &self,
        conn: &Connection,
        intake_id: &str,
        action: ProposedAction,
        presented_application_ids: Vec<String>,
        idempotency_key: &str,
    ) -> Result<IntakeReply> {
        conn.require(&[Scope::EditApplications, Scope::ReadApplications])?;
        let hash = idempotency::request_hash(&(intake_id, &action))?;
        self.write(|ctx| {
            let intake = get(ctx, intake_id)?;
            if intake.connection_id != conn.id {
                return Err(CoreError::not_found("intake request", intake_id));
            }
            if let idempotency::IdempotencyLookup::Replay { .. } =
                idempotency::lookup(ctx, &conn.id, OP_PROPOSE, idempotency_key, &hash)?
            {
                return reply(ctx, conn, &intake);
            }
            if intake.state == IntakeState::Pending {
                let proposal = IntakeProposal {
                    action,
                    presented_application_ids,
                    proposed_at: ctx.now(),
                };
                ctx.execute(
                    "UPDATE intake_requests SET proposal = ?2 WHERE id = ?1",
                    params![intake_id, to_json(&proposal)?],
                )?;
                if let Some(n) = &intake.notification_id {
                    let fresh = get(ctx, intake_id)?;
                    let dups = duplicates_now(ctx, &fresh.request)?;
                    notifications::update_payload(ctx, n, &notification_payload(&fresh, dups))?;
                }
            }
            idempotency::record(ctx, &conn.id, OP_PROPOSE, idempotency_key, &hash, intake_id)?;
            reply(ctx, conn, &get(ctx, intake_id)?)
        })
    }

    /// Full intake request (desktop).
    pub fn get_intake(&self, intake_id: &str) -> Result<IntakeRequest> {
        self.read(|ctx| get(ctx, intake_id))
    }

    /// Applies the person's decision on an intake request (desktop).
    pub fn resolve_intake(
        &self,
        intake_id: &str,
        decision: IntakeDecision,
        presented_application_ids: &[String],
    ) -> Result<IntakeResolveOutcome> {
        self.write(|ctx| resolve_in(ctx, intake_id, decision, presented_application_ids))
    }
}
