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
        ProfileBulletsSuggestion => "profile_bullets_suggestion",
        ProfileProjectSuggestion => "profile_project_suggestion",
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
            | NotificationKind::ProfileAliasSuggestion
            | NotificationKind::ProfileBulletsSuggestion
            | NotificationKind::ProfileProjectSuggestion => NotificationGroup::Profile,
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
        /// Application the agent was preparing when it suggested this (groups the package).
        #[serde(default)]
        application_id: Option<String>,
    },
    /// New evidence for an existing skill.
    ProfileEvidenceSuggestion {
        skill_id: String,
        skill_name: String,
        source: SourceRef,
        source_label: String,
        #[serde(default)]
        application_id: Option<String>,
    },
    /// Other names for existing skills, all in one card.
    ProfileAliasSuggestion {
        items: Vec<AliasSuggestion>,
        #[serde(default)]
        application_id: Option<String>,
    },
    /// Bullets about what the person did, added to an existing experience (profile interview).
    ProfileBulletsSuggestion {
        experience_id: String,
        /// "Backend Developer (Java) · AGSI Sistemas".
        experience_label: String,
        bullets: Vec<String>,
        /// Existing skills these bullets demonstrate: linked to the experience on confirm.
        skill_ids: Vec<String>,
        skill_labels: Vec<String>,
        #[serde(default)]
        application_id: Option<String>,
    },
    /// A project to add to the profile (profile interview).
    ProfileProjectSuggestion {
        name: String,
        context: Option<String>,
        period: Option<String>,
        description: Option<String>,
        /// Existing skills linked to the project on confirm (new skills use a skill suggestion).
        skill_ids: Vec<String>,
        skill_labels: Vec<String>,
        #[serde(default)]
        application_id: Option<String>,
    },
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
            NotificationPayload::ProfileBulletsSuggestion { .. } => NotificationKind::ProfileBulletsSuggestion,
            NotificationPayload::ProfileProjectSuggestion { .. } => NotificationKind::ProfileProjectSuggestion,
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
    /// Batch of agent requests this one belongs to (draft and suggestions of one application).
    #[serde(default)]
    pub batch_id: Option<String>,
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

pub(crate) fn map_notification(row: &rusqlite::Row<'_>) -> Result<Notification> {
    Ok(Notification {
        id: row.get("id")?,
        kind: row.get("kind")?,
        state: row.get("state")?,
        connection_id: row.get("connection_id")?,
        client_kind: row.get("client_kind")?,
        client_name: row.get("client_name")?,
        application_id: row.get("application_id")?,
        batch_id: row.get("batch_id")?,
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
        NotificationPayload::ProfileSkillSuggestion { application_id, .. }
        | NotificationPayload::ProfileEvidenceSuggestion { application_id, .. }
        | NotificationPayload::ProfileAliasSuggestion { application_id, .. }
        | NotificationPayload::ProfileBulletsSuggestion { application_id, .. }
        | NotificationPayload::ProfileProjectSuggestion { application_id, .. } => application_id.clone(),
        NotificationPayload::PdfReady { application_id, .. }
        | NotificationPayload::PdfFailed { application_id, .. }
        | NotificationPayload::PdfCancelled { application_id, .. } => application_id.clone(),
        _ => None,
    }
}

/// Batch of a new request: the draft and the profile suggestions of one agent for one
/// application join the batch that still has a pending request, or start a new one.
fn batch_for(
    ctx: &Ctx<'_>,
    kind: NotificationKind,
    connection_id: Option<&str>,
    application_id: Option<&str>,
) -> Result<Option<String>> {
    let (Some(conn), Some(app)) = (connection_id, application_id) else { return Ok(None) };
    if !matches!(kind.group(), NotificationGroup::Resume | NotificationGroup::Profile) {
        return Ok(None);
    }
    let open: Option<String> = query_opt(
        ctx,
        "SELECT batch_id FROM notifications
         WHERE connection_id = ?1 AND application_id = ?2 AND batch_id IS NOT NULL AND state = 'pending'
         ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![conn, app],
        |r| Ok(r.get::<_, String>(0)?),
    )?;
    Ok(Some(open.unwrap_or_else(new_id)))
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
    let application_id = payload_application(payload);
    let batch_id = if state == NotificationState::Pending {
        batch_for(ctx, payload.kind(), connection_id.as_deref(), application_id.as_deref())?
    } else {
        None
    };
    ctx.execute(
        "INSERT INTO notifications (id, kind, state, connection_id, client_kind, client_name,
             application_id, payload, result, link, created_at, resolved_at, batch_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            id,
            payload.kind(),
            state,
            connection_id,
            client_kind,
            client_name,
            application_id,
            to_json(payload)?,
            result,
            link.map(|l| to_json(&l)).transpose()?,
            now,
            resolved_at,
            batch_id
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

/// An application id given with a suggestion must exist (the card groups under it).
fn checked_application(ctx: &Ctx<'_>, application_id: Option<&str>) -> Result<Option<String>> {
    match application_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => Ok(Some(crate::applications::get(ctx, id)?.id)),
        None => Ok(None),
    }
}

/// A pending draft with the profile suggestions that the same agent made for the same
/// application ("pacote da candidatura", 05-notificacoes.md): one card, each suggestion
/// decided on its own. The menu counts it as one request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationPackage {
    pub draft: Notification,
    pub suggestions: Vec<Notification>,
}

fn packages_in(ctx: &Ctx<'_>) -> Result<Vec<NotificationPackage>> {
    let pending = list_in(ctx, Some(NotificationState::Pending), None)?;
    let mut taken: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for d in pending.iter().filter(|n| n.kind == NotificationKind::DraftCreated) {
        let Some(app) = d.application_id.as_deref() else { continue };
        let suggestions: Vec<Notification> = pending
            .iter()
            .filter(|n| n.kind.group() == NotificationGroup::Profile)
            .filter(|n| n.application_id.as_deref() == Some(app) && n.connection_id == d.connection_id)
            .filter(|n| !taken.contains(&n.id))
            .cloned()
            .collect();
        if suggestions.is_empty() {
            continue;
        }
        taken.extend(suggestions.iter().map(|s| s.id.clone()));
        out.push(NotificationPackage { draft: d.clone(), suggestions });
    }
    Ok(out)
}

/// What waits for the person on one application (flow stage `pending_for_person`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingForApplication {
    pub draft_review: usize,
    pub profile_suggestions: usize,
    pub pdf_notices: usize,
}

impl PendingForApplication {
    pub fn total(&self) -> usize {
        self.draft_review + self.profile_suggestions + self.pdf_notices
    }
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

    /// Pending packages: a draft and the suggestions that travel with it.
    pub fn notification_packages(&self) -> Result<Vec<NotificationPackage>> {
        self.read(packages_in)
    }

    /// Tab and filter counts. A package counts as one request (its draft); the suggestions
    /// inside it are not counted again under Perfil.
    pub fn notification_counts(&self) -> Result<NotificationCounts> {
        self.read(|ctx| {
            let grouped: Vec<String> =
                packages_in(ctx)?.into_iter().flat_map(|p| p.suggestions.into_iter().map(|s| s.id)).collect();
            let mut c = NotificationCounts::default();
            for n in list_in(ctx, None, None)? {
                if grouped.contains(&n.id) {
                    continue;
                }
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

    /// Pending notifications tied to one application, by kind of request.
    pub fn pending_for_application(&self, application_id: &str) -> Result<PendingForApplication> {
        self.read(|ctx| {
            let mut c = PendingForApplication::default();
            for n in list_in(ctx, Some(NotificationState::Pending), None)? {
                if n.application_id.as_deref() != Some(application_id) {
                    continue;
                }
                match n.kind.group() {
                    NotificationGroup::Resume => c.draft_review += 1,
                    NotificationGroup::Profile => c.profile_suggestions += 1,
                    NotificationGroup::Pdf => c.pdf_notices += 1,
                    NotificationGroup::Intake => {}
                }
            }
            Ok(c)
        })
    }

    /// Pending count for the menu badge (PDF results count until marked as seen).
    pub fn pending_notification_count(&self) -> Result<usize> {
        Ok(self.notification_counts()?.pending)
    }

    /// Agent proposes a new skill (pending until the person confirms).
    pub fn suggest_skill(
        &self,
        origin: &Origin,
        skill_name: &str,
        aliases: Vec<String>,
        evidence: Vec<SourceRef>,
        application_id: Option<&str>,
    ) -> Result<Notification> {
        let skill_name = crate::util::required(skill_name, "skill_name")?;
        self.write(|ctx| {
            let application_id = checked_application(ctx, application_id)?;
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
                    application_id,
                },
            )?;
            get(ctx, &id)
        })
    }

    /// Agent proposes `source` as evidence of an existing skill.
    pub fn suggest_evidence(
        &self,
        origin: &Origin,
        skill_id: &str,
        source: SourceRef,
        application_id: Option<&str>,
    ) -> Result<Notification> {
        self.write(|ctx| {
            let application_id = checked_application(ctx, application_id)?;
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
                    application_id,
                },
            )?;
            get(ctx, &id)
        })
    }

    /// Agent proposes other names for existing skills (`(skill id, names)`), in one card. Names
    /// the profile already uses are left out; `None` when nothing new remains.
    pub fn suggest_aliases(
        &self,
        origin: &Origin,
        proposals: &[(String, Vec<String>)],
        application_id: Option<&str>,
    ) -> Result<Option<Notification>> {
        self.write(|ctx| {
            let application_id = checked_application(ctx, application_id)?;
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
            let id = insert(ctx, origin, None, &NotificationPayload::ProfileAliasSuggestion { items, application_id })?;
            get(ctx, &id).map(Some)
        })
    }

    /// Agent proposes bullets for an existing experience, with the existing skills they show.
    /// Nothing changes until the person confirms.
    pub fn suggest_bullets(
        &self,
        origin: &Origin,
        experience_id: &str,
        bullets: Vec<String>,
        skill_ids: Vec<String>,
        application_id: Option<&str>,
    ) -> Result<Notification> {
        let bullets: Vec<String> = bullets.into_iter().map(|b| b.trim().to_owned()).filter(|b| !b.is_empty()).collect();
        if bullets.is_empty() {
            return Err(CoreError::required("bullets"));
        }
        self.write(|ctx| {
            let application_id = checked_application(ctx, application_id)?;
            let p = profile::load(ctx)?;
            let exp = p.experience(experience_id).ok_or_else(|| CoreError::not_found("experience", experience_id))?;
            let mut labels = Vec::new();
            for id in &skill_ids {
                let s = p.skill(id).ok_or_else(|| CoreError::not_found("skill", id.clone()))?;
                labels.push(s.name.clone());
            }
            let id = insert(
                ctx,
                origin,
                None,
                &NotificationPayload::ProfileBulletsSuggestion {
                    experience_id: exp.id.clone(),
                    experience_label: format!("{} · {}", exp.role, exp.org),
                    bullets,
                    skill_ids,
                    skill_labels: labels,
                    application_id,
                },
            )?;
            get(ctx, &id)
        })
    }

    /// Agent proposes a project for the profile, linked to existing skills only.
    pub fn suggest_project(
        &self,
        origin: &Origin,
        input: profile::ProjectInput,
        application_id: Option<&str>,
    ) -> Result<Notification> {
        let name = crate::util::required(&input.name, "name")?;
        self.write(|ctx| {
            let application_id = checked_application(ctx, application_id)?;
            let p = profile::load(ctx)?;
            let mut labels = Vec::new();
            for id in &input.skill_ids {
                let s = p.skill(id).ok_or_else(|| CoreError::not_found("skill", id.clone()))?;
                labels.push(s.name.clone());
            }
            let id = insert(
                ctx,
                origin,
                None,
                &NotificationPayload::ProfileProjectSuggestion {
                    name,
                    context: input.context.clone().filter(|s| !s.trim().is_empty()),
                    period: input.period.clone().filter(|s| !s.trim().is_empty()),
                    description: input.description.clone().filter(|s| !s.trim().is_empty()),
                    skill_ids: input.skill_ids.clone(),
                    skill_labels: labels,
                    application_id,
                },
            )?;
            get(ctx, &id)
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
                NotificationPayload::ProfileBulletsSuggestion { experience_id, bullets, skill_ids, .. } => {
                    // Skills deleted meanwhile are skipped; a deleted experience fails as not found.
                    let p = profile::load(ctx)?;
                    let skills: Vec<String> = skill_ids.iter().filter(|s| p.skill(s).is_some()).cloned().collect();
                    profile::add_bullets_in(ctx, experience_id, bullets, &skills)?;
                }
                NotificationPayload::ProfileProjectSuggestion { name, context, period, description, skill_ids, .. } => {
                    let p = profile::load(ctx)?;
                    let skills: Vec<String> = skill_ids.iter().filter(|s| p.skill(s).is_some()).cloned().collect();
                    profile::add_project_in(
                        ctx,
                        profile::ProjectInput {
                            name: name.clone(),
                            context: context.clone(),
                            period: period.clone(),
                            description: description.clone(),
                            link: None,
                            skill_ids: skills,
                        },
                    )?;
                }
                NotificationPayload::ProfileAliasSuggestion { items, .. } => {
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
