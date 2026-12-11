//! MCP domain primitives: connections with revocable tokens, scopes, idempotency keys,
//! intake requests and the local service status. The agent-facing facade and the rmcp
//! server live in `apps/mcp` and call these functions.

pub mod idempotency;
pub mod intake;
pub mod service;

pub use idempotency::{request_hash, IdempotencyLookup};
pub use intake::{
    IntakeDecision, IntakeProposal, IntakeReply, IntakeRequest, IntakeResolveOutcome, IntakeState,
    ProposedAction,
};
pub use service::{ServiceState, ServiceStatus};

use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::generation::{self, CancelReason};
use crate::model::Origin;
use crate::str_enum;
use crate::util::{new_id, query_opt, query_vec, sha256_hex, ts, RowExt};
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

str_enum! {
    /// Supported MCP clients.
    pub enum ClientKind {
        ClaudeDesktop => "claude_desktop",
        ClaudeCode => "claude_code",
        Codex => "codex",
        Other => "other",
    }
}

str_enum! {
    /// Permission scopes of a connection. A new connection starts with all of them
    /// ([`Scope::ALL`]); the person unchecks the ones the agent must not have.
    pub enum Scope {
        /// "Ler candidaturas".
        ReadApplications => "read_applications",
        /// "Editar candidaturas".
        EditApplications => "edit_applications",
        /// "Ler perfil".
        ReadProfile => "read_profile",
        /// "Preparar currículos".
        PrepareResumes => "prepare_resumes",
        /// "Gerar PDF".
        GeneratePdf => "generate_pdf",
    }
}

/// An authorised MCP client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub client_kind: ClientKind,
    /// Name declared by the client (presentation only).
    pub display_name: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub scopes: Vec<Scope>,
}

impl Connection {
    /// True when the connection holds `scope`.
    pub fn has(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }

    /// Fails with `Forbidden` listing the missing scopes.
    pub fn require(&self, scopes: &[Scope]) -> Result<()> {
        if self.revoked_at.is_some() {
            return Err(CoreError::forbidden(Code::ConnectionRevoked));
        }
        let missing: Vec<Scope> = scopes.iter().copied().filter(|s| !self.has(*s)).collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(CoreError::Forbidden {
                code: Code::MissingScope,
                missing_scopes: missing,
            })
        }
    }

    /// Origin recorded for operations of this connection.
    pub fn origin(&self) -> Origin {
        Origin::Mcp {
            connection_id: self.id.clone(),
            client_name: self.display_name.clone(),
        }
    }
}

/// A freshly created connection and its token (shown once, stored only as a hash).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewConnection {
    pub connection: Connection,
    pub token: String,
}

/// Result of changing scopes or revoking a connection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScopeChangeOutcome {
    pub connection: Connection,
    /// Generation jobs of this connection cancelled in the same transaction.
    pub cancelled_jobs: usize,
    /// Pending intake requests cancelled (Edit applications removed).
    pub cancelled_intakes: usize,
}

fn token_hash(token: &str) -> String {
    sha256_hex(token.trim().as_bytes())
}

fn new_token() -> String {
    format!(
        "ank_{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn map_connection(ctx: &Ctx<'_>, row: &rusqlite::Row<'_>) -> Result<Connection> {
    let id: String = row.get("id")?;
    let scopes = query_vec(
        ctx,
        "SELECT scope FROM mcp_scopes WHERE connection_id = ?1 ORDER BY scope",
        [&id],
        |r| Ok(r.get::<_, Scope>(0)?),
    )?;
    Ok(Connection {
        id,
        client_kind: row.get("client_kind")?,
        display_name: row.get("display_name")?,
        created_at: row.ts("created_at")?,
        last_seen_at: row.ts_opt("last_seen_at")?,
        revoked_at: row.ts_opt("revoked_at")?,
        scopes,
    })
}

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Connection> {
    query_opt(ctx, "SELECT * FROM mcp_connections WHERE id = ?1", [id], |r| map_connection(ctx, r))?
        .ok_or_else(|| CoreError::not_found("connection", id))
}

/// Client kind of a connection, if it still exists.
pub(crate) fn client_kind_of(ctx: &Ctx<'_>, id: &str) -> Result<Option<ClientKind>> {
    query_opt(ctx, "SELECT client_kind FROM mcp_connections WHERE id = ?1", [id], |r| {
        Ok(r.get::<_, ClientKind>(0)?)
    })
}

/// Current scopes of a connection (empty if revoked or unknown).
pub(crate) fn scopes_of(ctx: &Ctx<'_>, connection_id: &str) -> Result<Vec<Scope>> {
    match query_opt(ctx, "SELECT * FROM mcp_connections WHERE id = ?1", [connection_id], |r| {
        map_connection(ctx, r)
    })? {
        Some(c) if c.revoked_at.is_none() => Ok(c.scopes),
        _ => Ok(Vec::new()),
    }
}

fn set_scopes_in(ctx: &Ctx<'_>, connection_id: &str, scopes: &[Scope]) -> Result<ScopeChangeOutcome> {
    let before = get(ctx, connection_id)?;
    ctx.execute("DELETE FROM mcp_scopes WHERE connection_id = ?1", [connection_id])?;
    let now = ts(ctx.now());
    let mut wanted: Vec<Scope> = scopes.to_vec();
    wanted.sort();
    wanted.dedup();
    for s in &wanted {
        ctx.execute(
            "INSERT INTO mcp_scopes (connection_id, scope, granted_at) VALUES (?1, ?2, ?3)",
            params![connection_id, s, now],
        )?;
    }
    let lost = |s: Scope| before.has(s) && !wanted.contains(&s);
    let mut cancelled_jobs = 0;
    if lost(Scope::GeneratePdf) || lost(Scope::EditApplications) {
        cancelled_jobs = generation::cancel_jobs_where(
            ctx,
            "connection_id = ?1",
            [connection_id],
            CancelReason::PermissionRevoked,
        )?;
    }
    let mut cancelled_intakes = 0;
    if lost(Scope::EditApplications) {
        cancelled_intakes = intake::cancel_pending_of(ctx, connection_id)?;
    }
    Ok(ScopeChangeOutcome {
        connection: get(ctx, connection_id)?,
        cancelled_jobs,
        cancelled_intakes,
    })
}

fn revoke_in(ctx: &Ctx<'_>, connection_id: &str) -> Result<ScopeChangeOutcome> {
    let out = set_scopes_in(ctx, connection_id, &[])?;
    ctx.execute(
        "UPDATE mcp_connections SET revoked_at = COALESCE(revoked_at, ?2) WHERE id = ?1",
        params![connection_id, ts(ctx.now())],
    )?;
    Ok(ScopeChangeOutcome {
        connection: get(ctx, connection_id)?,
        ..out
    })
}

impl Store {
    /// Registers a connection for a client. It starts with **all five scopes**
    /// ([`Scope::ALL`], decision of 2026-12-11): the person unchecks the ones the agent
    /// must not have, and only the desktop ever grants or widens scopes. The returned
    /// token is shown once; only its hash is stored.
    pub fn create_connection(&self, client_kind: ClientKind, display_name: &str) -> Result<NewConnection> {
        let display_name = crate::util::required(display_name, "display_name")?;
        self.write(|ctx| {
            let id = new_id();
            let token = new_token();
            ctx.execute(
                "INSERT INTO mcp_connections (id, client_kind, display_name, token_hash, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, client_kind, display_name, token_hash(&token), ts(ctx.now())],
            )?;
            let now = ts(ctx.now());
            for scope in Scope::ALL {
                ctx.execute(
                    "INSERT INTO mcp_scopes (connection_id, scope, granted_at) VALUES (?1, ?2, ?3)",
                    params![id, scope, now],
                )?;
            }
            Ok(NewConnection {
                connection: get(ctx, &id)?,
                token,
            })
        })
    }

    /// Connections, newest first (revoked ones included and flagged).
    pub fn list_connections(&self) -> Result<Vec<Connection>> {
        self.read(|ctx| {
            query_vec(ctx, "SELECT * FROM mcp_connections ORDER BY created_at DESC", [], |r| {
                map_connection(ctx, r)
            })
        })
    }

    /// One connection.
    pub fn get_connection(&self, id: &str) -> Result<Connection> {
        self.read(|ctx| get(ctx, id))
    }

    /// Resolves a token into its connection (called on every MCP request so that
    /// revocations apply to open sessions) and updates `last_seen_at`.
    pub fn authenticate(&self, token: &str) -> Result<Connection> {
        self.write(|ctx| {
            let conn = query_opt(
                ctx,
                "SELECT * FROM mcp_connections WHERE token_hash = ?1",
                [token_hash(token)],
                |r| map_connection(ctx, r),
            )?
            .ok_or_else(|| CoreError::forbidden(Code::InvalidToken))?;
            if conn.revoked_at.is_some() {
                return Err(CoreError::forbidden(Code::ConnectionRevoked));
            }
            ctx.execute(
                "UPDATE mcp_connections SET last_seen_at = ?2 WHERE id = ?1",
                params![conn.id, ts(ctx.now())],
            )?;
            get(ctx, &conn.id)
        })
    }

    /// Replaces the scopes of a connection. Removing `GeneratePdf` or `EditApplications`
    /// cancels its pending/running generation jobs in the same transaction; removing
    /// `EditApplications` also cancels its pending intake requests. Granting again does
    /// not resume cancelled work.
    pub fn set_scopes(&self, connection_id: &str, scopes: &[Scope]) -> Result<ScopeChangeOutcome> {
        self.write(|ctx| set_scopes_in(ctx, connection_id, scopes))
    }

    /// Revokes a connection: removes every scope, invalidates the token and cancels
    /// its jobs and intake requests.
    pub fn revoke_connection(&self, connection_id: &str) -> Result<ScopeChangeOutcome> {
        self.write(|ctx| revoke_in(ctx, connection_id))
    }

    /// Revokes every connection.
    pub fn revoke_all_connections(&self) -> Result<Vec<ScopeChangeOutcome>> {
        self.write(|ctx| {
            let ids = query_vec(ctx, "SELECT id FROM mcp_connections WHERE revoked_at IS NULL", [], |r| {
                Ok(r.get::<_, String>(0)?)
            })?;
            ids.iter().map(|id| revoke_in(ctx, id)).collect()
        })
    }
}
