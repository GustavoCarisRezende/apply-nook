//! Batches ("lotes") of agent requests (04-integracao-mcp.md, "Lote de pedidos").
//!
//! The draft and the profile suggestions that one agent sends for one application share a
//! batch id while any of them is pending. The batch is resolved when the person has answered
//! every request; the agent is told once (workflow block or `wait_for_batch`) and reviews the
//! application then, instead of reacting to each answer. Nothing here wakes an agent: the
//! MCP transport is request and response, so the agent asks.

use crate::db::{Ctx, Store};
use crate::error::Result;
use crate::notifications::{map_notification, Notification, NotificationKind, NotificationPayload, NotificationState, ResolutionResult};
use crate::str_enum;
use crate::util::{query_opt, query_vec, ts};
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

str_enum! {
    /// State of a batch of requests.
    pub enum BatchState {
        /// At least one request still waits for the person.
        Open => "open",
        /// The person answered every request.
        Resolved => "resolved",
    }
}

/// One request of a batch and what the person decided (`None` while pending).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchItem {
    pub kind: NotificationKind,
    /// Short label without personal data: the skill, or the draft version.
    pub label: String,
    pub outcome: Option<ResolutionResult>,
}

/// A batch as the agent sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    pub id: String,
    pub state: BatchState,
    pub total: usize,
    pub pending: usize,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
    /// The agent already saw the resolved result.
    pub acknowledged: bool,
    pub items: Vec<BatchItem>,
}

fn label_of(p: &NotificationPayload) -> String {
    match p {
        NotificationPayload::ProfileSkillSuggestion { skill_name, .. } => format!("skill: {skill_name}"),
        NotificationPayload::ProfileEvidenceSuggestion { skill_name, source_label, .. } => {
            format!("evidence for {skill_name}: {source_label}")
        }
        NotificationPayload::ProfileAliasSuggestion { items, .. } => {
            let names: Vec<String> = items.iter().map(|i| i.skill_name.clone()).collect();
            format!("other names for {}", names.join(", "))
        }
        NotificationPayload::ProfileBulletsSuggestion { experience_label, .. } => format!("bullets for {experience_label}"),
        NotificationPayload::ProfileProjectSuggestion { name, .. } => format!("project: {name}"),
        NotificationPayload::DraftCreated { number, .. } => format!("draft of version {number}"),
        _ => String::new(),
    }
}

fn load(ctx: &Ctx<'_>, batch_id: &str) -> Result<Option<Batch>> {
    let members: Vec<Notification> = query_vec(
        ctx,
        "SELECT * FROM notifications WHERE batch_id = ?1 ORDER BY created_at, rowid",
        [batch_id],
        map_notification,
    )?;
    if members.is_empty() {
        return Ok(None);
    }
    let pending = members.iter().filter(|n| n.state == NotificationState::Pending).count();
    let acknowledged: Option<String> = query_opt(
        ctx,
        "SELECT batch_acknowledged_at FROM notifications WHERE batch_id = ?1 AND batch_acknowledged_at IS NOT NULL LIMIT 1",
        [batch_id],
        |r| Ok(r.get::<_, String>(0)?),
    )?;
    Ok(Some(Batch {
        id: batch_id.to_owned(),
        state: if pending == 0 { BatchState::Resolved } else { BatchState::Open },
        total: members.len(),
        pending,
        created_at: members[0].created_at,
        resolved_at: if pending == 0 { members.iter().filter_map(|n| n.resolved_at).max() } else { None },
        acknowledged: acknowledged.is_some(),
        items: members.iter().map(|n| BatchItem { kind: n.kind, label: label_of(&n.payload), outcome: n.result }).collect(),
    }))
}

impl Store {
    /// The newest batch of `connection_id` for `application_id`, if it still matters to the agent:
    /// open, or resolved and not yet acknowledged.
    pub fn pending_batch(&self, connection_id: &str, application_id: &str) -> Result<Option<Batch>> {
        self.read(|ctx| {
            let id: Option<String> = query_opt(
                ctx,
                "SELECT batch_id FROM notifications
                 WHERE connection_id = ?1 AND application_id = ?2 AND batch_id IS NOT NULL
                 GROUP BY batch_id ORDER BY MIN(created_at) DESC, MIN(rowid) DESC LIMIT 1",
                params![connection_id, application_id],
                |r| Ok(r.get::<_, String>(0)?),
            )?;
            Ok(match id {
                Some(id) => load(ctx, &id)?.filter(|b| b.state == BatchState::Open || !b.acknowledged),
                None => None,
            })
        })
    }

    /// Marks the resolved batches of this connection and application as seen by the agent.
    /// Open batches are untouched. Returns how many requests were marked.
    pub fn acknowledge_batches(&self, connection_id: &str, application_id: &str) -> Result<usize> {
        self.write(|ctx| {
            Ok(ctx.execute(
                "UPDATE notifications SET batch_acknowledged_at = ?3
                 WHERE connection_id = ?1 AND application_id = ?2 AND batch_id IS NOT NULL
                   AND batch_acknowledged_at IS NULL
                   AND batch_id NOT IN (SELECT batch_id FROM notifications WHERE state = 'pending' AND batch_id IS NOT NULL)",
                params![connection_id, application_id, ts(ctx.now())],
            )?)
        })
    }
}
