//! Notifications: agent requests that need a decision and results of agent-requested
//! PDF generations. Nothing changes in the person's data until they decide here.

use crate::applications::{DuplicateMatch, NewApplication};
use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::generation::{CancelReason, Verdict};
use crate::mcp::{self, ClientKind, IntakeDecision, IntakeProposal, IntakeResolveOutcome};
use crate::model::Origin;
use crate::profile::{self, SkillInput, SourceRef};
use crate::resumes::Revision;
use crate::str_enum;
use crate::util::{new_id, query_opt, query_vec, to_json, ts, RowExt};
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

str_enum! {
    /// Kind of notification.
    pub enum NotificationKind {
        IntakeRequest => "intake_request",
        ProfileSkillSuggestion => "profile_skill_suggestion",
        ProfileEvidenceSuggestion => "profile_evidence_suggestion",
        ProfileAliasSuggestion => "profile_alias_suggestion",
        DraftCreated => "draft_created",
        PdfReady => "pdf_ready",
        PdfFailed => "pdf_failed",
        PdfCancelled => "pdf_cancelled",
    }
}

str_enum! {
    /// Type filter of the screen: Cadastros, Perfil, Currículos, PDFs.
    pub enum NotificationGroup {
        Intake => "intake",
        Profile => "profile",
        Resume => "resume",
        Pdf => "pdf",
    }
}

impl NotificationKind {
    /// Filter group of this kind.
    pub fn group(self) -> NotificationGroup {
        match self {
            NotificationKind::IntakeRequest => NotificationGroup::Intake,
            NotificationKind::ProfileSkillSuggestion
            | NotificationKind::ProfileEvidenceSuggestion
            | NotificationKind::ProfileAliasSuggestion => NotificationGroup::Profile,
            NotificationKind::DraftCreated => NotificationGroup::Resume,
            _ => NotificationGroup::Pdf,
        }
    }
}

str_enum! {
    /// Pending or resolved.
    pub enum NotificationState {
        Pending => "pending",
        Resolved => "resolved",
    }
}

str_enum! {
    /// Result shown on a resolved notification ("Você usou o registro existente.").
    pub enum ResolutionResult {
        UsedExisting => "used_existing",
        CreatedDistinct => "created_distinct",
        IntakeCancelled => "intake_cancelled",
        /// Cancelled automatically (permission removed or connection revoked).
        AutoCancelled => "auto_cancelled",
        Confirmed => "confirmed",
        Refused => "refused",
        Seen => "seen",
        DraftApproved => "draft_approved",
        DraftDiscarded => "draft_discarded",
        RetryQueued => "retry_queued",
        /// Generation cancelled (the notification is born resolved).
        GenerationCancelled => "generation_cancelled",
    }
}

/// Where the link of a resolved notification leads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum LinkTarget {
    Application { application_id: String },
    Applications,
    Profile,
    Queue,
    Analysis { generation_id: String },
    Review { revision_id: String },
}

/// Content of a notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationPayload {
    /// "Claude Desktop quer cadastrar …": request, similar records and agent proposal.
    IntakeRequest {
        intake_id: String,
        request: NewApplication,
        duplicates: Vec<DuplicateMatch>,
        proposal: Option<IntakeProposal>,
    },
    /// New skill proposed by an agent, with where it was demonstrated.
    ProfileSkillSuggestion {
        skill_name: String,
        aliases: Vec<String>,
        evidence: Vec<SourceRef>,
        evidence_labels: Vec<String>,
    },
    /// New evidence for an existing skill.
    ProfileEvidenceSuggestion {
        skill_id: String,
        skill_name: String,
        source: SourceRef,
        source_label: String,
    },
    /// Other names for existing skills, all in one card.
    ProfileAliasSuggestion { items: Vec<AliasSuggestion> },
    /// Draft created by an agent.
    DraftCreated {
        application_id: String,
        title: String,
        company: String,
        revision_id: String,
        number: u32,
        items_used: usize,
        gaps: usize,
    },
    /// Background PDF generated.
    PdfReady {
        job_id: String,
        application_id: Option<String>,
        title: String,
        company: String,
        revision_number: u32,
        generation_id: String,
        verdict: Verdict,
    },
    /// Background generation failed (the version stays approved).
    PdfFailed {
        job_id: String,
        application_id: Option<String>,
        title: String,
        company: String,
        revision_id: Option<String>,
        revision_number: u32,
        stage: Option<String>,
        message: String,
    },
    /// Background generation cancelled.
    PdfCancelled {
        job_id: String,
        application_id: Option<String>,
        title: String,
        company: String,
        revision_number: u32,
        reason: CancelReason,
    },
}

impl NotificationPayload {
    /// Kind of this payload.
    pub fn kind(&self) -> NotificationKind {
        match self {
            NotificationPayload::IntakeRequest { .. } => NotificationKind::IntakeRequest,
            NotificationPayload::ProfileSkillSuggestion { .. } => NotificationKind::ProfileSkillSuggestion,
            NotificationPayload::ProfileEvidenceSuggestion { .. } => NotificationKind::ProfileEvidenceSuggestion,
            NotificationPayload::ProfileAliasSuggestion { .. } => NotificationKind::ProfileAliasSuggestion,
            NotificationPayload::DraftCreated { .. } => NotificationKind::DraftCreated,
            NotificationPayload::PdfReady { .. } => NotificationKind::PdfReady,
            NotificationPayload::PdfFailed { .. } => NotificationKind::PdfFailed,
            NotificationPayload::PdfCancelled { .. } => NotificationKind::PdfCancelled,
        }
    }
}

/// Other names proposed for one skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AliasSuggestion {
    pub skill_id: String,
    pub skill_name: String,
    pub aliases: Vec<String>,
}

/// A notification card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub kind: NotificationKind,
    pub state: NotificationState,
    pub connection_id: Option<String>,
    /// Agent icon.
    pub client_kind: Option<ClientKind>,
    /// Agent name.
    pub client_name: Option<String>,
    pub application_id: Option<String>,
    pub payload: NotificationPayload,
    pub result: Option<ResolutionResult>,
    pub link: Option<LinkTarget>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

/// Tab and filter counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationCounts {
    pub pending: usize,
    pub resolved: usize,
    pub pending_by_group: BTreeMap<NotificationGroup, usize>,
    pub resolved_by_group: BTreeMap<NotificationGroup, usize>,
}

fn map_notification(row: &rusqlite::Row<'_>) -> Result<Notification> {
    Ok(Notification {
        id: row.get("id")?,
        kind: row.get("kind")?,
        state: row.get("state")?,
        connection_id: row.get("connection_id")?,
        client_kind: row.get("client_kind")?,
        client_name: row.get("client_name")?,
        application_id: row.get("application_id")?,
        payload: row.json("payload")?,
        result: row.get("result")?,
        link: row.json_opt("link")?,
        created_at: row.ts("created_at")?,
        resolved_at: row.ts_opt("resolved_at")?,
    })
}

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Notification> {
    query_opt(ctx, "SELECT * FROM notifications WHERE id = ?1", [id], map_notification)?
        .ok_or_else(|| CoreError::not_found("notification", id))
}

fn payload_application(p: &NotificationPayload) -> Option<String> {
    match p {
        NotificationPayload::DraftCreated { application_id, .. } => Some(application_id.clone()),
        NotificationPayload::PdfReady { application_id, .. }
        | NotificationPayload::PdfFailed { application_id, .. }
        | NotificationPayload::PdfCancelled { application_id, .. } => application_id.clone(),
        _ => None,
    }
}

/// Inserts a notification (resolved immediately when `resolved` is given).
pub(crate) fn insert(
    ctx: &Ctx<'_>,
    origin: &Origin,
    resolved: Option<(ResolutionResult, Option<LinkTarget>)>,
    payload: &NotificationPayload,
) -> Result<String> {
    let (connection_id, client_name) = match origin {
        Origin::Mcp {
            connection_id,
            client_name,
        } => (Some(connection_id.clone()), Some(client_name.clone())),
        _ => (None, None),
    };
    let client_kind = match &connection_id {
        Some(c) => mcp::client_kind_of(ctx, c)?,
        None => None,
    };
    let id = new_id();
    let now = ts(ctx.now());
    let (state, result, link, resolved_at) = match resolved {
        Some((r, l)) => (NotificationState::Resolved, Some(r), l, Some(now.clone())),
        None => (NotificationState::Pending, None, None, None),
    };
    ctx.execute(
        "INSERT INTO notifications (id, kind, state, connection_id, client_kind, client_name,
             application_id, payload, result, link, created_at, resolved_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            id,
            payload.kind(),
            state,
            connection_id,
            client_kind,
            client_name,
            payload_application(payload),
            to_json(payload)?,
            result,
            link.map(|l| to_json(&l)).transpose()?,
            now,
            resolved_at
        ],
    )?;
    Ok(id)
}

/// Replaces the payload of a notification.
pub(crate) fn update_payload(ctx: &Ctx<'_>, id: &str, payload: &NotificationPayload) -> Result<()> {
    ctx.execute(
        "UPDATE notifications SET payload = ?2 WHERE id = ?1",
        params![id, to_json(payload)?],
    )?;
    Ok(())
}

/// Moves a notification to Resolved with a result and optional link.
pub(crate) fn resolve(ctx: &Ctx<'_>, id: &str, result: ResolutionResult, link: Option<LinkTarget>) -> Result<()> {
    ctx.execute(
        "UPDATE notifications SET state = 'resolved', result = ?2, link = ?3, resolved_at = ?4
         WHERE id = ?1 AND state = 'pending'",
        params![id, result, link.map(|l| to_json(&l)).transpose()?, ts(ctx.now())],
    )?;
    Ok(())
}

fn pending(ctx: &Ctx<'_>, id: &str) -> Result<Notification> {
    let n = get(ctx, id)?;
    if n.state != NotificationState::Pending {
        return Err(CoreError::rule(Code::NotificationResolved));
    }
    Ok(n)
}

/// `DraftCreated` for drafts saved by an agent.
pub(crate) fn notify_draft_created(ctx: &Ctx<'_>, rev: &Revision, gaps: usize, origin: &Origin) -> Result<()> {
    let app = crate::applications::get(ctx, &rev.application_id)?;
    insert(
        ctx,
        origin,
        None,
        &NotificationPayload::DraftCreated {
            application_id: app.id,
            title: app.title,
            company: app.company,
            revision_id: rev.id.clone(),
            number: rev.number,
            items_used: rev.content.item_count(),
            gaps,
        },
    )?;
    Ok(())
}

/// Resolves pending `DraftCreated` notifications of a revision once it is approved.
pub(crate) fn resolve_drafts_for_revision(ctx: &Ctx<'_>, revision_id: &str) -> Result<()> {
    for n in list_in(ctx, Some(NotificationState::Pending), Some(NotificationGroup::Resume))? {
        if let NotificationPayload::DraftCreated { revision_id: r, .. } = &n.payload {
            if r == revision_id {
                resolve(
                    ctx,
                    &n.id,
                    ResolutionResult::DraftApproved,
                    Some(LinkTarget::Review {
                        revision_id: r.clone(),
                    }),
                )?;
            }
        }
    }
    Ok(())
}

/// Skill names of pending agent skill suggestions (montagem "Ver sugestão nas notificações").
pub(crate) fn pending_skill_suggestion_names(ctx: &Ctx<'_>) -> Result<Vec<String>> {
    Ok(list_in(ctx, Some(NotificationState::Pending), Some(NotificationGroup::Profile))?
        .into_iter()
        .filter_map(|n| match n.payload {
            NotificationPayload::ProfileSkillSuggestion { skill_name, .. } => Some(skill_name),
            NotificationPayload::ProfileEvidenceSuggestion { skill_name, .. } => Some(skill_name),
            _ => None,
        })
        .collect())
}

fn list_in(
    ctx: &Ctx<'_>,
    state: Option<NotificationState>,
    group: Option<NotificationGroup>,
) -> Result<Vec<Notification>> {
    let all = query_vec(
        ctx,
        "SELECT * FROM notifications ORDER BY COALESCE(resolved_at, created_at) DESC, rowid DESC",
        [],
        map_notification,
    )?;
    Ok(all
        .into_iter()
        .filter(|n| state.is_none_or(|s| n.state == s))
        .filter(|n| group.is_none_or(|g| n.kind.group() == g))
        .collect())
}

fn source_label(p: &profile::Profile, s: &SourceRef) -> String {
    match s.kind {
        profile::ProfileItemKind::Experience => p.experience(&s.id).map(|e| e.org.clone()),
        profile::ProfileItemKind::Project => p.project(&s.id).map(|e| e.name.clone()),
        _ => None,
    }
    .unwrap_or_default()
}

impl Store {
    /// Notifications in a tab, optionally filtered by group. Pending are newest first;
    /// resolved are most recently resolved first.
    pub fn list_notifications(
        &self,
        state: NotificationState,
        group: Option<NotificationGroup>,
    ) -> Result<Vec<Notification>> {
        self.read(|ctx| list_in(ctx, Some(state), group))
    }

    /// One notification.
    pub fn get_notification(&self, id: &str) -> Result<Notification> {
        self.read(|ctx| get(ctx, id))
    }

    /// Tab and filter counts.
    pub fn notification_counts(&self) -> Result<NotificationCounts> {
        self.read(|ctx| {
            let mut c = NotificationCounts::default();
            for n in list_in(ctx, None, None)? {
                let g = n.kind.group();
                match n.state {
                    NotificationState::Pending => {
                        c.pending += 1;
                        *c.pending_by_group.entry(g).or_default() += 1;
                    }
                    NotificationState::Resolved => {
                        c.resolved += 1;
                        *c.resolved_by_group.entry(g).or_default() += 1;
                    }
                }
            }
            Ok(c)
        })
    }

    /// Pending count for the menu badge (PDF results count until marked as seen).
    pub fn pending_notification_count(&self) -> Result<usize> {
        self.read(|ctx| {
            Ok(ctx.query_row(
                "SELECT COUNT(*) FROM notifications WHERE state = 'pending'",
                [],
                |r| r.get::<_, i64>(0),
            )? as usize)
        })
    }

    /// Agent proposes a new skill (pending until the person confirms).
    pub fn suggest_skill(
        &self,
        origin: &Origin,
        skill_name: &str,
        aliases: Vec<String>,
        evidence: Vec<SourceRef>,
    ) -> Result<Notification> {
        let skill_name = crate::util::required(skill_name, "skill_name")?;
        self.write(|ctx| {
            let p = profile::load(ctx)?;
            let labels = evidence.iter().map(|s| source_label(&p, s)).collect();
            let id = insert(
                ctx,
                origin,
                None,
                &NotificationPayload::ProfileSkillSuggestion {
                    skill_name,
                    aliases,
                    evidence,
                    evidence_labels: labels,
                },
            )?;
            get(ctx, &id)
        })
    }

    /// Agent proposes `source` as evidence of an existing skill.
    pub fn suggest_evidence(&self, origin: &Origin, skill_id: &str, source: SourceRef) -> Result<Notification> {
        self.write(|ctx| {
            let p = profile::load(ctx)?;
            let skill = p.skill(skill_id).ok_or_else(|| CoreError::not_found("skill", skill_id))?;
            let id = insert(
                ctx,
                origin,
                None,
                &NotificationPayload::ProfileEvidenceSuggestion {
                    skill_id: skill.id.clone(),
                    skill_name: skill.name.clone(),
                    source_label: source_label(&p, &source),
                    source,
                },
            )?;
            get(ctx, &id)
        })
    }

    /// Agent proposes other names for existing skills (`(skill id, names)`), in one card. Names
    /// the profile already uses are left out; `None` when nothing new remains.
    pub fn suggest_aliases(&self, origin: &Origin, proposals: &[(String, Vec<String>)]) -> Result<Option<Notification>> {
        self.write(|ctx| {
            let p = profile::load(ctx)?;
            let mut items: Vec<AliasSuggestion> = Vec::new();
            for (skill_id, names) in proposals {
                let skill = p.skill(skill_id).ok_or_else(|| CoreError::not_found("skill", skill_id))?;
                for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
                    let same = |a: &String| a.to_lowercase() == name.to_lowercase();
                    if p.skill_named(name).is_some() || items.iter().any(|i| i.aliases.iter().any(same)) {
                        continue;
                    }
                    match items.iter_mut().find(|i| i.skill_id == skill.id) {
                        Some(i) => i.aliases.push(name.to_owned()),
                        None => items.push(AliasSuggestion {
                            skill_id: skill.id.clone(),
                            skill_name: skill.name.clone(),
                            aliases: vec![name.to_owned()],
                        }),
                    }
                }
            }
            if items.is_empty() {
                return Ok(None);
            }
            let id = insert(ctx, origin, None, &NotificationPayload::ProfileAliasSuggestion { items })?;
            get(ctx, &id).map(Some)
        })
    }

    /// "Usar o registro existente" / "Criar outra vaga" / "Cancelar pedido".
    /// `presented_application_ids` are the similar records shown on the card.
    pub fn resolve_intake_notification(
        &self,
        notification_id: &str,
        decision: IntakeDecision,
        presented_application_ids: &[String],
    ) -> Result<IntakeResolveOutcome> {
        self.write(|ctx| {
            let n = pending(ctx, notification_id)?;
            let NotificationPayload::IntakeRequest { intake_id, .. } = &n.payload else {
                return Err(CoreError::rule(Code::NotificationActionUnsupported));
            };
            mcp::intake::resolve_in(ctx, intake_id, decision, presented_application_ids)
        })
    }

    /// "Confirmar" a profile suggestion: applies it to the profile. A suggested skill
    /// whose name already exists adds the evidence to that skill instead.
    pub fn confirm_suggestion(&self, notification_id: &str) -> Result<Notification> {
        self.write(|ctx| {
            let n = pending(ctx, notification_id)?;
            match &n.payload {
                NotificationPayload::ProfileSkillSuggestion {
                    skill_name,
                    aliases,
                    evidence,
                    ..
                } => {
                    let p = profile::load(ctx)?;
                    let existing = p.skill_named(skill_name).map(|s| s.id.clone());
                    let evidence: Vec<SourceRef> =
                        evidence.iter().filter(|s| p.revision_of(s).is_some()).cloned().collect();
                    match existing {
                        Some(id) => {
                            for e in &evidence {
                                profile::link_evidence_in(ctx, &id, e)?;
                            }
                            profile::add_aliases_in(ctx, &id, aliases)?;
                        }
                        None => {
                            let by_kind = |k| {
                                evidence
                                    .iter()
                                    .filter(|s| s.kind == k)
                                    .map(|s| s.id.clone())
                                    .collect()
                            };
                            profile::add_skill_in(
                                ctx,
                                SkillInput {
                                    name: skill_name.clone(),
                                    aliases: aliases.clone(),
                                    experience_ids: by_kind(profile::ProfileItemKind::Experience),
                                    project_ids: by_kind(profile::ProfileItemKind::Project),
                                },
                            )?;
                        }
                    }
                }
                NotificationPayload::ProfileEvidenceSuggestion { skill_id, source, .. } => {
                    profile::link_evidence_in(ctx, skill_id, source)?;
                }
                NotificationPayload::ProfileAliasSuggestion { items } => {
                    // Skills deleted meanwhile are skipped; the rest still applies.
                    let p = profile::load(ctx)?;
                    for i in items.iter().filter(|i| p.skill(&i.skill_id).is_some()) {
                        profile::add_aliases_in(ctx, &i.skill_id, &i.aliases)?;
                    }
                }
                _ => return Err(CoreError::rule(Code::NotificationActionUnsupported)),
            }
            resolve(ctx, notification_id, ResolutionResult::Confirmed, Some(LinkTarget::Profile))?;
            get(ctx, notification_id)
        })
    }

    /// "Recusar" a profile suggestion: the profile does not change.
    pub fn refuse_suggestion(&self, notification_id: &str) -> Result<Notification> {
        self.write(|ctx| {
            let n = pending(ctx, notification_id)?;
            if n.kind.group() != NotificationGroup::Profile {
                return Err(CoreError::rule(Code::NotificationActionUnsupported));
            }
            resolve(ctx, notification_id, ResolutionResult::Refused, None)?;
            get(ctx, notification_id)
        })
    }

    /// "Marcar como vista" (PDF results, drafts).
    pub fn mark_notification_seen(&self, notification_id: &str) -> Result<Notification> {
        self.write(|ctx| {
            let n = pending(ctx, notification_id)?;
            let link = match &n.payload {
                NotificationPayload::PdfReady { generation_id, .. } => Some(LinkTarget::Analysis {
                    generation_id: generation_id.clone(),
                }),
                NotificationPayload::DraftCreated { revision_id, .. } => Some(LinkTarget::Review {
                    revision_id: revision_id.clone(),
                }),
                NotificationPayload::PdfFailed { .. } => Some(LinkTarget::Queue),
                _ => return Err(CoreError::rule(Code::NotificationActionUnsupported)),
            };
            resolve(ctx, notification_id, ResolutionResult::Seen, link)?;
            get(ctx, notification_id)
        })
    }

    /// "Descartar rascunho" of a `DraftCreated` notification.
    pub fn discard_draft_from_notification(&self, notification_id: &str) -> Result<Notification> {
        let n = self.get_notification(notification_id)?;
        let NotificationPayload::DraftCreated { revision_id, application_id, .. } = &n.payload else {
            return Err(CoreError::rule(Code::NotificationActionUnsupported));
        };
        if n.state != NotificationState::Pending {
            return Err(CoreError::rule(Code::NotificationResolved));
        }
        self.discard_draft(revision_id)?;
        self.write(|ctx| {
            resolve(
                ctx,
                notification_id,
                ResolutionResult::DraftDiscarded,
                Some(LinkTarget::Application {
                    application_id: application_id.clone(),
                }),
            )?;
            get(ctx, notification_id)
        })
    }

    /// "Tentar gerar de novo": enqueues a new job (requested by the person) for the
    /// revision of a failed generation, which must still be current.
    pub fn retry_generation_from_notification(&self, notification_id: &str) -> Result<Notification> {
        self.write(|ctx| {
            let n = pending(ctx, notification_id)?;
            let NotificationPayload::PdfFailed { revision_id: Some(revision_id), .. } = &n.payload else {
                return Err(CoreError::rule(Code::NotificationActionUnsupported));
            };
            crate::generation::enqueue_in(ctx, revision_id, None, &Origin::Ui, None)?;
            resolve(ctx, notification_id, ResolutionResult::RetryQueued, Some(LinkTarget::Queue))?;
            get(ctx, notification_id)
        })
    }
}
