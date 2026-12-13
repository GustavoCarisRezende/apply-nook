//! Resumes per application: versioned drafts, approvals with a frozen copy, diffs,
//! approval invalidation and the montagem helpers.
//!
//! A revision is *current* when it is the latest version of its resume and has a valid
//! approval. Editing the draft, the job description or a profile item the approval used
//! withdraws the approval immediately (unused profile items do not).

pub mod assist;
pub mod content;
pub mod snapshot;

pub use content::{ContactSelection, DraftContent, DraftItem, DraftSection, Layout, ResumeSection};
pub use snapshot::{build_doc, format_experience_period, format_month, ResumeSnapshot, SnapshotEntry};

use crate::applications;
use crate::db::{Ctx, Store};
use crate::descriptions::{self, Description};
use crate::error::{Code, CoreError, Result};
use crate::events::{self, EventData, InvalidationReason};
use crate::model::{Lang, Origin};
use crate::profile::{self, ProfileItemKind, SourceRef};
use crate::str_enum;
use crate::util::{new_id, query_opt, query_vec, to_json, ts, RowExt};
use apply_nook_pdf_model::ResumeDoc;
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// Metadata of an approval (the frozen copy is loaded with [`Store::get_approval`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApprovalInfo {
    pub id: String,
    pub revision_id: String,
    /// Revision `version` that was approved.
    pub revision_version: i64,
    pub lang: Lang,
    pub layout: Layout,
    /// Description version fixed by the approval.
    pub description_id: Option<String>,
    pub approved_at: DateTime<Utc>,
    pub invalidated_at: Option<DateTime<Utc>>,
    pub invalidation_reason: Option<InvalidationReason>,
}

/// An approval with its frozen copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Approval {
    pub info: ApprovalInfo,
    pub snapshot: ResumeSnapshot,
}

str_enum! {
    /// Review state of a revision.
    pub enum RevisionState {
        /// Never approved: pending review.
        Draft => "draft",
        /// Has a valid approval.
        Approved => "approved",
        /// Was approved, but an edit withdrew the approval.
        ApprovalWithdrawn => "approval_withdrawn",
    }
}

/// A resume version (1, 2, 3…) of an application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Revision {
    pub id: String,
    pub resume_id: String,
    pub application_id: String,
    pub number: u32,
    pub content: DraftContent,
    pub lang: Lang,
    pub layout: Layout,
    /// Description version used while assembling.
    pub description_id: Option<String>,
    /// Pilot suggestions the person chose to ignore.
    pub ignored_suggestions: Vec<SourceRef>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub origin: Origin,
    /// Optimistic version, bumped on each content change.
    pub version: i64,
    /// Valid approval, if any.
    pub approval: Option<ApprovalInfo>,
    /// Most recent approval, valid or withdrawn.
    pub last_approval: Option<ApprovalInfo>,
    /// True when no later version exists in this resume.
    pub is_latest: bool,
}

impl Revision {
    /// Review state.
    pub fn state(&self) -> RevisionState {
        match (&self.approval, &self.last_approval) {
            (Some(_), _) => RevisionState::Approved,
            (None, Some(_)) => RevisionState::ApprovalWithdrawn,
            (None, None) => RevisionState::Draft,
        }
    }

    /// Latest version with a valid approval: eligible for first generations and presumption.
    pub fn is_current(&self) -> bool {
        self.is_latest && self.approval.is_some()
    }
}

/// Draft content to save.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DraftInput {
    pub content: DraftContent,
    /// Resume language; defaults to the previous one.
    pub lang: Option<Lang>,
    /// Pilot suggestions ignored in the montagem.
    #[serde(default)]
    pub ignored_suggestions: Vec<SourceRef>,
}

/// What the montagem opens with for a new version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewVersionProposal {
    pub number: u32,
    /// Starts from the previous version's selection (or empty with default order).
    pub content: DraftContent,
    /// Previous version's language, else the description's, else pt-BR.
    pub lang: Lang,
    pub description: Option<Description>,
    pub based_on_revision_id: Option<String>,
}

/// Result of saving a draft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveDraftOutcome {
    pub revision: Revision,
    /// True when the save withdrew a valid approval ("A edição retirou a aprovação").
    pub approval_withdrawn: bool,
    /// False when the content was identical (nothing changed).
    pub changed: bool,
}

/// Result of approving a revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApproveOutcome {
    pub revision: Revision,
    pub approval: ApprovalInfo,
    /// Copyable revision reference for agents that cannot read applications.
    pub reference: String,
}

/// Changes of a revision compared with the previous version of the same resume.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RevisionDiff {
    pub previous_revision_id: Option<String>,
    pub previous_number: Option<u32>,
    /// Items (non-skill) new in this version.
    pub added: Vec<SourceRef>,
    /// Items (non-skill) removed in this version.
    pub removed: Vec<SourceRef>,
    /// Items whose text differs from the previous version.
    pub adjusted: Vec<SourceRef>,
    /// Skills new in this version (ids).
    pub skills_added: Vec<String>,
    /// Skills removed in this version (ids).
    pub skills_removed: Vec<String>,
}

impl RevisionDiff {
    /// True when nothing changed.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.removed.is_empty()
            && self.adjusted.is_empty()
            && self.skills_added.is_empty()
            && self.skills_removed.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Loading

fn map_approval(row: &rusqlite::Row<'_>) -> Result<ApprovalInfo> {
    Ok(ApprovalInfo {
        id: row.get("id")?,
        revision_id: row.get("revision_id")?,
        revision_version: row.get("revision_version")?,
        lang: row.get("lang")?,
        layout: row.get("layout")?,
        description_id: row.get("description_id")?,
        approved_at: row.ts("approved_at")?,
        invalidated_at: row.ts_opt("invalidated_at")?,
        invalidation_reason: row.get("invalidation_reason")?,
    })
}

pub(crate) fn approval_info(ctx: &Ctx<'_>, approval_id: &str) -> Result<ApprovalInfo> {
    query_opt(ctx, "SELECT * FROM approvals WHERE id = ?1", [approval_id], map_approval)?
        .ok_or_else(|| CoreError::not_found("approval", approval_id))
}

pub(crate) fn approval(ctx: &Ctx<'_>, approval_id: &str) -> Result<Approval> {
    let info = approval_info(ctx, approval_id)?;
    let snapshot = ctx.query_row("SELECT snapshot FROM approvals WHERE id = ?1", [approval_id], |r| {
        r.get::<_, String>(0)
    })?;
    Ok(Approval {
        info,
        snapshot: serde_json::from_str(&snapshot)?,
    })
}

fn approvals_of(ctx: &Ctx<'_>, revision_id: &str) -> Result<Vec<ApprovalInfo>> {
    query_vec(
        ctx,
        "SELECT * FROM approvals WHERE revision_id = ?1 ORDER BY approved_at DESC, rowid DESC",
        [revision_id],
        map_approval,
    )
}

fn map_revision(ctx: &Ctx<'_>, row: &rusqlite::Row<'_>) -> Result<Revision> {
    let id: String = row.get("id")?;
    let approvals = approvals_of(ctx, &id)?;
    Ok(Revision {
        approval: approvals.iter().find(|a| a.invalidated_at.is_none()).cloned(),
        last_approval: approvals.first().cloned(),
        id,
        resume_id: row.get("resume_id")?,
        application_id: row.get("application_id")?,
        number: row.get("number")?,
        content: row.json("content")?,
        lang: row.get("lang")?,
        layout: row.get("layout")?,
        description_id: row.get("description_id")?,
        ignored_suggestions: row.json("ignored_suggestions")?,
        created_at: row.ts("created_at")?,
        updated_at: row.ts("updated_at")?,
        origin: row.json("origin")?,
        version: row.get("version")?,
        is_latest: row.get::<_, i64>("is_latest")? != 0,
    })
}

const SELECT_REVISION: &str = "SELECT r.*, (r.number = (SELECT MAX(number) FROM resume_revisions x
     WHERE x.resume_id = r.resume_id)) AS is_latest FROM resume_revisions r";

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Revision> {
    query_opt(ctx, &format!("{SELECT_REVISION} WHERE r.id = ?1"), [id], |r| map_revision(ctx, r))?
        .ok_or_else(|| CoreError::not_found("revision", id))
}

/// Revisions of an application, newest first.
pub(crate) fn list(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<Revision>> {
    query_vec(
        ctx,
        &format!("{SELECT_REVISION} WHERE r.application_id = ?1 ORDER BY r.number DESC"),
        [application_id],
        |r| map_revision(ctx, r),
    )
}

/// The current revision (latest with a valid approval), if any.
pub(crate) fn current(ctx: &Ctx<'_>, application_id: &str) -> Result<Option<Revision>> {
    Ok(list(ctx, application_id)?.into_iter().find(Revision::is_current))
}

fn check_version(rev: &Revision, expected: Option<i64>) -> Result<()> {
    match expected {
        Some(v) if v != rev.version => Err(CoreError::Conflict {
            entity: "revision",
            id: rev.id.clone(),
            expected: v,
            current: rev.version,
        }),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// Invalidation

fn invalidate(
    ctx: &Ctx<'_>,
    approval: &ApprovalInfo,
    reason: InvalidationReason,
    origin: &Origin,
) -> Result<()> {
    ctx.execute(
        "UPDATE approvals SET invalidated_at = ?2, invalidation_reason = ?3 WHERE id = ?1",
        params![approval.id, ts(ctx.now()), reason],
    )?;
    let (app_id, number): (String, u32) = ctx.query_row(
        "SELECT application_id, number FROM resume_revisions WHERE id = ?1",
        [&approval.revision_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    events::record(
        ctx,
        &app_id,
        origin,
        &EventData::ApprovalInvalidated {
            revision_id: approval.revision_id.clone(),
            number,
            reason,
        },
    )?;
    Ok(())
}

fn valid_approvals(ctx: &Ctx<'_>, where_sql: &str, p: impl rusqlite::Params) -> Result<Vec<ApprovalInfo>> {
    query_vec(
        ctx,
        &format!("SELECT * FROM approvals WHERE invalidated_at IS NULL AND {where_sql}"),
        p,
        map_approval,
    )
}

/// Withdraws every valid approval of an application (description edited, restore).
pub(crate) fn invalidate_application_approvals(
    ctx: &Ctx<'_>,
    application_id: &str,
    reason: InvalidationReason,
    origin: &Origin,
) -> Result<usize> {
    let list = valid_approvals(ctx, "application_id = ?1", [application_id])?;
    for a in &list {
        invalidate(ctx, a, reason, origin)?;
    }
    Ok(list.len())
}

/// Withdraws every valid approval in the database (used after a restore).
pub(crate) fn invalidate_all_approvals(ctx: &Ctx<'_>, reason: InvalidationReason) -> Result<usize> {
    let list = valid_approvals(ctx, "1 = 1", [])?;
    for a in &list {
        invalidate(ctx, a, reason, &Origin::Ui)?;
    }
    Ok(list.len())
}

/// Withdraws valid approvals whose frozen copy used `source`.
pub(crate) fn invalidate_approvals_using(
    ctx: &Ctx<'_>,
    source: &SourceRef,
    reason: InvalidationReason,
    origin: &Origin,
) -> Result<usize> {
    let mut n = 0;
    for a in valid_approvals(ctx, "1 = 1", [])? {
        if approval(ctx, &a.id)?.snapshot.uses(source) {
            invalidate(ctx, &a, reason, origin)?;
            n += 1;
        }
    }
    Ok(n)
}

// ---------------------------------------------------------------------------
// Writing

fn resume_id_for(ctx: &Ctx<'_>, application_id: &str) -> Result<String> {
    if let Some(id) = query_opt(
        ctx,
        "SELECT id FROM resumes WHERE application_id = ?1",
        [application_id],
        |r| Ok(r.get::<_, String>(0)?),
    )? {
        return Ok(id);
    }
    let id = new_id();
    ctx.execute(
        "INSERT INTO resumes (id, application_id, created_at) VALUES (?1, ?2, ?3)",
        params![id, application_id, ts(ctx.now())],
    )?;
    Ok(id)
}

fn proposal(ctx: &Ctx<'_>, application_id: &str) -> Result<NewVersionProposal> {
    applications::get(ctx, application_id)?;
    let description = descriptions::current(ctx, application_id)?;
    let latest = list(ctx, application_id)?.into_iter().next();
    let profile = profile::load(ctx)?;
    let content = match &latest {
        Some(prev) => prune_missing(prev.content.clone(), &profile),
        None => DraftContent::empty_default(),
    };
    let lang = latest
        .as_ref()
        .map(|r| r.lang)
        .or(description.as_ref().and_then(|d| d.lang))
        .unwrap_or(Lang::PtBr);
    Ok(NewVersionProposal {
        number: latest.as_ref().map(|r| r.number + 1).unwrap_or(1),
        content,
        lang,
        description,
        based_on_revision_id: latest.map(|r| r.id),
    })
}

/// Removes items whose source no longer exists in the profile.
pub(crate) fn prune_missing(mut content: DraftContent, profile: &profile::Profile) -> DraftContent {
    content
        .contact
        .link_ids
        .retain(|id| profile.links.iter().any(|l| &l.id == id));
    for s in &mut content.sections {
        s.items.retain(|i| profile.revision_of(&i.source).is_some());
    }
    content
}

pub(crate) fn create_version_in(
    ctx: &Ctx<'_>,
    application_id: &str,
    input: DraftInput,
    origin: &Origin,
) -> Result<Revision> {
    let proposal = proposal(ctx, application_id)?;
    let profile = profile::load(ctx)?;
    let content = input.content.normalized(&profile)?;
    if !content.has_experience_or_project() {
        return Err(CoreError::rule(Code::DraftNeedsExperienceOrProject));
    }
    let resume_id = resume_id_for(ctx, application_id)?;
    let id = new_id();
    let now = ts(ctx.now());
    ctx.execute(
        "INSERT INTO resume_revisions (id, resume_id, application_id, number, content, lang, layout,
             description_id, ignored_suggestions, created_at, updated_at, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'classic', ?7, ?8, ?9, ?9, ?10)",
        params![
            id,
            resume_id,
            application_id,
            proposal.number,
            to_json(&content)?,
            input.lang.unwrap_or(proposal.lang),
            proposal.description.as_ref().map(|d| d.id.clone()),
            to_json(&input.ignored_suggestions)?,
            now,
            to_json(origin)?
        ],
    )?;
    applications::touch(ctx, application_id)?;
    events::record(
        ctx,
        application_id,
        origin,
        &EventData::ResumeDraftSaved {
            revision_id: id.clone(),
            number: proposal.number,
        },
    )?;
    let rev = get(ctx, &id)?;
    if origin.is_mcp() {
        let gaps = assist::gaps_in(ctx, &rev)?.len();
        crate::notifications::notify_draft_created(ctx, &rev, gaps, origin)?;
    }
    Ok(rev)
}

pub(crate) fn save_draft_in(
    ctx: &Ctx<'_>,
    revision_id: &str,
    expected_version: Option<i64>,
    input: DraftInput,
    origin: &Origin,
) -> Result<SaveDraftOutcome> {
    let rev = get(ctx, revision_id)?;
    check_version(&rev, expected_version)?;
    let profile = profile::load(ctx)?;
    let content = input.content.normalized(&profile)?;
    if !content.has_experience_or_project() {
        return Err(CoreError::rule(Code::DraftNeedsExperienceOrProject));
    }
    let lang = input.lang.unwrap_or(rev.lang);
    let changed = content != rev.content || lang != rev.lang;
    if !changed {
        if input.ignored_suggestions != rev.ignored_suggestions {
            ctx.execute(
                "UPDATE resume_revisions SET ignored_suggestions = ?2 WHERE id = ?1",
                params![revision_id, to_json(&input.ignored_suggestions)?],
            )?;
        }
        return Ok(SaveDraftOutcome {
            revision: get(ctx, revision_id)?,
            approval_withdrawn: false,
            changed: false,
        });
    }
    let description_id = descriptions::current(ctx, &rev.application_id)?.map(|d| d.id);
    ctx.execute(
        "UPDATE resume_revisions SET content = ?2, lang = ?3, description_id = ?4,
             ignored_suggestions = ?5, updated_at = ?6, version = version + 1
         WHERE id = ?1",
        params![
            revision_id,
            to_json(&content)?,
            lang,
            description_id,
            to_json(&input.ignored_suggestions)?,
            ts(ctx.now())
        ],
    )?;
    let withdrawn = match &rev.approval {
        Some(a) => {
            invalidate(ctx, a, InvalidationReason::DraftEdited, origin)?;
            true
        }
        None => false,
    };
    applications::touch(ctx, &rev.application_id)?;
    events::record(
        ctx,
        &rev.application_id,
        origin,
        &EventData::ResumeDraftSaved {
            revision_id: rev.id.clone(),
            number: rev.number,
        },
    )?;
    Ok(SaveDraftOutcome {
        revision: get(ctx, revision_id)?,
        approval_withdrawn: withdrawn,
        changed: true,
    })
}

/// Formats the copyable revision reference (`<revision id>:<version>`).
pub fn format_revision_reference(revision_id: &str, version: i64) -> String {
    format!("{revision_id}:{version}")
}

/// Parses a revision reference into `(revision id, expected version)`.
pub fn parse_revision_reference(reference: &str) -> Result<(String, i64)> {
    let (id, v) = reference
        .trim()
        .rsplit_once(':')
        .ok_or_else(|| CoreError::rule(Code::InvalidRevisionReference))?;
    let version = v
        .parse()
        .map_err(|_| CoreError::rule(Code::InvalidRevisionReference))?;
    if id.is_empty() {
        return Err(CoreError::rule(Code::InvalidRevisionReference));
    }
    Ok((id.to_owned(), version))
}

fn approve_in(
    ctx: &Ctx<'_>,
    revision_id: &str,
    expected_version: Option<i64>,
    origin: &Origin,
) -> Result<ApproveOutcome> {
    let rev = get(ctx, revision_id)?;
    check_version(&rev, expected_version)?;
    if !rev.is_latest {
        return Err(CoreError::rule(Code::RevisionNotCurrent));
    }
    if let Some(a) = &rev.approval {
        return Ok(ApproveOutcome {
            reference: format_revision_reference(&rev.id, rev.version),
            approval: a.clone(),
            revision: rev,
        });
    }
    if !rev.content.has_experience_or_project() {
        return Err(CoreError::rule(Code::DraftNeedsExperienceOrProject));
    }
    let profile = profile::load(ctx)?;
    let snapshot = snapshot::resolve(&profile, &rev.content)?;
    let description_id = descriptions::current(ctx, &rev.application_id)?.map(|d| d.id);
    let id = new_id();
    ctx.execute(
        "INSERT INTO approvals (id, revision_id, application_id, revision_version, snapshot, lang,
             layout, description_id, approved_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            rev.id,
            rev.application_id,
            rev.version,
            to_json(&snapshot)?,
            rev.lang,
            rev.layout,
            description_id,
            ts(ctx.now())
        ],
    )?;
    ctx.execute(
        "UPDATE resume_revisions SET description_id = ?2 WHERE id = ?1",
        params![rev.id, description_id],
    )?;
    applications::touch(ctx, &rev.application_id)?;
    events::record(
        ctx,
        &rev.application_id,
        origin,
        &EventData::ResumeApproved {
            revision_id: rev.id.clone(),
            number: rev.number,
            approval_id: id.clone(),
        },
    )?;
    crate::notifications::resolve_drafts_for_revision(ctx, &rev.id)?;
    let revision = get(ctx, revision_id)?;
    Ok(ApproveOutcome {
        reference: format_revision_reference(&revision.id, revision.version),
        approval: approval_info(ctx, &id)?,
        revision,
    })
}

fn diff(prev: Option<&Revision>, rev: &Revision) -> RevisionDiff {
    let Some(prev) = prev else {
        return RevisionDiff::default();
    };
    let non_skill = |c: &DraftContent| -> Vec<DraftItem> {
        c.items()
            .filter(|i| i.source.kind != ProfileItemKind::Skill)
            .cloned()
            .collect()
    };
    let (old, new) = (non_skill(&prev.content), non_skill(&rev.content));
    let find = |list: &[DraftItem], s: &SourceRef| list.iter().find(|i| &i.source == s).cloned();
    let added = new
        .iter()
        .filter(|i| find(&old, &i.source).is_none())
        .map(|i| i.source.clone())
        .collect();
    let removed = old
        .iter()
        .filter(|i| find(&new, &i.source).is_none())
        .map(|i| i.source.clone())
        .collect();
    let adjusted = new
        .iter()
        .filter(|i| {
            find(&old, &i.source).is_some_and(|o| o.adjusted_text != i.adjusted_text)
                || (find(&old, &i.source).is_none() && i.adjusted_text.is_some())
        })
        .map(|i| i.source.clone())
        .collect();
    let (old_sk, new_sk) = (
        prev.content.ids_of(ProfileItemKind::Skill),
        rev.content.ids_of(ProfileItemKind::Skill),
    );
    RevisionDiff {
        previous_revision_id: Some(prev.id.clone()),
        previous_number: Some(prev.number),
        added,
        removed,
        adjusted,
        skills_added: new_sk.iter().filter(|s| !old_sk.contains(s)).cloned().collect(),
        skills_removed: old_sk.iter().filter(|s| !new_sk.contains(s)).cloned().collect(),
    }
}

/// The approval used to rebuild a revision's PDF: the valid one, else the most recent
/// approval that already produced a generation (download from history).
pub(crate) fn approval_for_generation(ctx: &Ctx<'_>, rev: &Revision) -> Result<ApprovalInfo> {
    if let Some(a) = &rev.approval {
        return Ok(a.clone());
    }
    query_opt(
        ctx,
        "SELECT a.* FROM approvals a WHERE a.revision_id = ?1
           AND EXISTS (SELECT 1 FROM generations g WHERE g.approval_id = a.id)
         ORDER BY a.approved_at DESC, a.rowid DESC LIMIT 1",
        [&rev.id],
        map_approval,
    )?
    .ok_or_else(|| CoreError::rule(Code::NothingToGenerate))
}

impl Store {
    /// What the montagem should start with for a new version (no write).
    pub fn prepare_new_version(&self, application_id: &str) -> Result<NewVersionProposal> {
        self.read(|ctx| proposal(ctx, application_id))
    }

    /// Saves a new version (draft) of the application's resume. Requires at least one
    /// experience or project. Agent-created drafts raise a `DraftCreated` notification.
    pub fn create_resume_version(&self, application_id: &str, input: DraftInput, origin: &Origin) -> Result<Revision> {
        self.write(|ctx| create_version_in(ctx, application_id, input, origin))
    }

    /// Saves the draft of an existing revision. Changing content or language bumps the
    /// version and withdraws a valid approval; saving identical content changes nothing.
    pub fn save_draft(
        &self,
        revision_id: &str,
        expected_version: Option<i64>,
        input: DraftInput,
        origin: &Origin,
    ) -> Result<SaveDraftOutcome> {
        self.write(|ctx| save_draft_in(ctx, revision_id, expected_version, input, origin))
    }

    /// Approves the latest revision: freezes the content, sources, language, layout and
    /// the current description version. Idempotent while the approval is valid.
    pub fn approve_revision(&self, revision_id: &str, expected_version: Option<i64>, origin: &Origin) -> Result<ApproveOutcome> {
        self.write(|ctx| approve_in(ctx, revision_id, expected_version, origin))
    }

    /// One revision.
    pub fn get_revision(&self, revision_id: &str) -> Result<Revision> {
        self.read(|ctx| get(ctx, revision_id))
    }

    /// All revisions of an application, newest first.
    pub fn list_revisions(&self, application_id: &str) -> Result<Vec<Revision>> {
        self.read(|ctx| list(ctx, application_id))
    }

    /// The current revision (latest version with a valid approval).
    pub fn current_revision(&self, application_id: &str) -> Result<Option<Revision>> {
        self.read(|ctx| current(ctx, application_id))
    }

    /// An approval with its frozen copy.
    pub fn get_approval(&self, approval_id: &str) -> Result<Approval> {
        self.read(|ctx| approval(ctx, approval_id))
    }

    /// Copyable reference of a revision with a valid approval.
    pub fn revision_reference(&self, revision_id: &str) -> Result<String> {
        self.read(|ctx| {
            let rev = get(ctx, revision_id)?;
            if rev.approval.is_none() {
                return Err(CoreError::rule(Code::RevisionNotApproved));
            }
            Ok(format_revision_reference(&rev.id, rev.version))
        })
    }

    /// Changes compared with the previous version.
    pub fn revision_diff(&self, revision_id: &str) -> Result<RevisionDiff> {
        self.read(|ctx| {
            let rev = get(ctx, revision_id)?;
            let prev = list(ctx, &rev.application_id)?
                .into_iter()
                .find(|r| r.number < rev.number);
            Ok(diff(prev.as_ref(), &rev))
        })
    }

    /// Draft items whose profile source changed (or was deleted) since the draft was saved.
    pub fn stale_sources(&self, revision_id: &str) -> Result<Vec<SourceRef>> {
        self.read(|ctx| {
            let rev = get(ctx, revision_id)?;
            let profile = profile::load(ctx)?;
            Ok(rev
                .content
                .items()
                .filter(|i| profile.revision_of(&i.source) != Some(i.source_revision))
                .map(|i| i.source.clone())
                .collect())
        })
    }

    /// Discards a draft that was never approved nor generated ("Descartar rascunho").
    pub fn discard_draft(&self, revision_id: &str) -> Result<()> {
        self.write(|ctx| {
            let rev = get(ctx, revision_id)?;
            let generated: i64 = ctx.query_row(
                "SELECT COUNT(*) FROM generations WHERE revision_id = ?1",
                [revision_id],
                |r| r.get(0),
            )?;
            if rev.last_approval.is_some() || generated > 0 || !rev.is_latest {
                return Err(CoreError::rule(Code::DraftNotDiscardable));
            }
            ctx.execute("DELETE FROM resume_revisions WHERE id = ?1", [revision_id])?;
            applications::touch(ctx, &rev.application_id)?;
            Ok(())
        })
    }

    /// PDF document of a revision from its approved copy (valid approval, else the last
    /// generated one).
    pub fn revision_doc(&self, revision_id: &str) -> Result<ResumeDoc> {
        self.read(|ctx| {
            let rev = get(ctx, revision_id)?;
            let a = approval(ctx, &approval_for_generation(ctx, &rev)?.id)?;
            Ok(build_doc(&a.snapshot, a.info.lang))
        })
    }

    /// Live preview document of unsaved content (the montagem "Prévia" tab).
    pub fn preview_doc(&self, content: &DraftContent, lang: Lang) -> Result<ResumeDoc> {
        self.read(|ctx| {
            let profile = profile::load(ctx)?;
            let content = prune_missing(content.clone(), &profile);
            Ok(build_doc(&snapshot::resolve(&profile, &content)?, lang))
        })
    }
}
