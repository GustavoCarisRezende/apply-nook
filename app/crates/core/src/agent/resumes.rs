//! Resume drafts proposed by agents and the current revision.

use super::{
    applications::RevisionRef, refuse_archived, refuse_redacted, require_key, AgentError, AgentResult, AgentSession, CoreResultExt,
    Guidance, GuidanceCode, Workflow, WorkflowStage,
};
use crate::mcp::{IdempotencyLookup, Scope};
use crate::model::Lang;
use crate::profile::SourceRef;
use crate::resumes::{DraftContent, DraftInput, DraftItem, DraftSection, ResumeSection, Revision, RevisionState};
use apply_nook_ats::{ReqKind, SelectionStatus};
use serde::{Deserialize, Serialize};

const OP_DRAFT: &str = "save_resume_draft";

/// One selected profile item with the proposed wording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftItemInput {
    /// Profile item id (its kind comes from the section).
    pub id: String,
    /// Proposed wording: bullets (one per line) for an experience, description for a
    /// project. Omit to use the profile text.
    #[serde(default)]
    pub proposed_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftSectionInput {
    pub kind: ResumeSection,
    #[serde(default)]
    pub items: Vec<DraftItemInput>,
}

/// "Criar ou revisar rascunho". Contact data are chosen by the person in the desktop
/// and are kept from the previous version.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SaveDraftInput {
    pub application_id: String,
    /// Revise this revision (else a new version is created).
    #[serde(default)]
    pub revision_id: Option<String>,
    /// Required when revising.
    #[serde(default)]
    pub expected_version: Option<i64>,
    #[serde(default)]
    pub lang: Option<Lang>,
    /// Sections in resume order.
    pub sections: Vec<DraftSectionInput>,
    /// Makes the creation of a new version repeatable.
    #[serde(default)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceView {
    pub source: SourceRef,
    /// Profile revision of the source when saved.
    pub source_revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GapView {
    pub requirement_id: u32,
    pub kind: ReqKind,
    pub excerpt: Option<String>,
    pub status: SelectionStatus,
    pub missing: Vec<String>,
    /// Skills cited only in the skills list: an experience or project should describe them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub listed_only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftItemView {
    pub source: SourceRef,
    pub adjusted_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftSectionView {
    pub kind: ResumeSection,
    pub items: Vec<DraftItemView>,
}

/// A profile fact the draft does not use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OmittedFact {
    pub id: String,
    /// Empty without `read_profile`.
    pub label: String,
}

/// Education and experiences of the profile that the draft left out (ids to add in one revision).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OmittedFacts {
    pub education: Vec<OmittedFact>,
    pub experiences: Vec<OmittedFact>,
}

/// Result of saving a draft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftView {
    pub application_id: String,
    pub revision_id: String,
    pub number: u32,
    pub version: i64,
    pub state: RevisionState,
    pub lang: Lang,
    pub changed: bool,
    pub approval_withdrawn: bool,
    pub sources: Vec<SourceView>,
    pub gaps_count: usize,
    /// Only with `read_applications` + `read_profile`.
    pub gaps: Option<Vec<GapView>>,
    /// Saved content; only with `read_applications` + `read_profile`.
    pub content: Option<Vec<DraftSectionView>>,
    /// Education and experiences of the profile the draft does not use.
    pub omitted: OmittedFacts,
    pub guidance: Vec<Guidance>,
    /// The application's stage after saving (normally `approval`, waiting for the person).
    pub workflow: Workflow,
}

/// "Consultar revisão atual".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurrentRevisionView {
    pub application_id: String,
    pub current: Option<RevisionRef>,
    pub latest: Option<RevisionRef>,
    pub guidance: Vec<Guidance>,
    pub workflow: Workflow,
}

fn to_content(sections: Vec<DraftSectionInput>, contact: crate::resumes::ContactSelection) -> DraftContent {
    DraftContent {
        contact,
        sections: sections
            .into_iter()
            .map(|s| DraftSection {
                kind: s.kind,
                items: s
                    .items
                    .into_iter()
                    .map(|i| DraftItem {
                        adjusted_text: i.proposed_text,
                        ..DraftItem::new(s.kind.item_kind(), i.id)
                    })
                    .collect(),
            })
            .collect(),
    }
}

impl AgentSession<'_> {
    /// "Criar ou revisar rascunho" (`prepare_resumes`). Saved text and gaps details are
    /// returned only with `read_applications` + `read_profile`.
    pub fn save_resume_draft(&self, input: SaveDraftInput) -> AgentResult<DraftView> {
        let conn = self.connect(&[Scope::PrepareResumes])?;
        let app_id = input.application_id.trim().to_owned();
        if app_id.is_empty() {
            return Err(AgentError::missing("application_id"));
        }
        if input.sections.iter().all(|s| s.items.is_empty()) {
            return Err(AgentError::missing("sections"));
        }
        refuse_redacted(&input)?;
        refuse_archived(&self.store.get_application(&app_id).agent(&conn)?, &conn)?;
        let origin = conn.origin();
        // Stage before the write, to tell the agent when it saved a draft out of order.
        let before = self.workflow_of(&conn, &app_id).ok();
        let (rev, changed, withdrawn) = match input.revision_id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(rid) => {
                let expected = input.expected_version.ok_or_else(|| AgentError::missing("expected_version"))?;
                let rev = self.store.get_revision(rid).agent(&conn)?;
                if rev.application_id != app_id {
                    return Err(AgentError::from_core(crate::CoreError::not_found("revision", rid), Some(&conn)));
                }
                let content = to_content(input.sections, rev.content.contact.clone());
                let out = self
                    .store
                    .save_draft(rid, Some(expected), DraftInput { content, lang: input.lang, ignored_suggestions: rev.ignored_suggestions.clone() }, &origin)
                    .agent(&conn)?;
                (out.revision, out.changed, out.approval_withdrawn)
            }
            None => {
                let key = input.idempotency_key.as_deref().map(|k| require_key(k, "idempotency_key")).transpose()?;
                let hash = crate::mcp::request_hash(&(&app_id, &input.lang, &input.sections)).agent(&conn)?;
                if let Some(k) = &key {
                    if let IdempotencyLookup::Replay { result_ref } =
                        self.store.idempotency_lookup(&conn.id, OP_DRAFT, k, &hash).agent(&conn)?
                    {
                        let rev = self.store.get_revision(&result_ref).agent(&conn)?;
                        return self.draft_view(&conn, rev, false, false);
                    }
                }
                let proposal = self.store.prepare_new_version(&app_id).agent(&conn)?;
                let content = to_content(input.sections, proposal.content.contact);
                let rev = self
                    .store
                    .create_resume_version(&app_id, DraftInput { content, lang: input.lang, ignored_suggestions: Vec::new() }, &origin)
                    .agent(&conn)?;
                if let Some(k) = &key {
                    self.store.idempotency_record(&conn.id, OP_DRAFT, k, &hash, &rev.id).agent(&conn)?;
                }
                (rev, true, false)
            }
        };
        // Saving a draft is the review of a resolved batch: the agent has seen its result.
        self.store.acknowledge_batches(&conn.id, &app_id).agent(&conn)?;
        let mut view = self.draft_view(&conn, rev, changed, withdrawn)?;
        if let Some(g) = before.as_ref().and_then(|b| {
            AgentSession::out_of_stage(b, "save_resume_draft", &[WorkflowStage::Prepare, WorkflowStage::Approval, WorkflowStage::Adjust])
        }) {
            view.guidance.push(g);
        }
        Ok(view)
    }

    fn draft_view(&self, conn: &crate::mcp::Connection, rev: Revision, changed: bool, withdrawn: bool) -> AgentResult<DraftView> {
        let full = conn.has(Scope::ReadApplications) && conn.has(Scope::ReadProfile);
        let gaps = self.store.revision_gaps(&rev.id).agent(conn)?;
        let r = self.redactor()?;
        let mut guidance = vec![Guidance::new(
            GuidanceCode::ReviewPending,
            format!(
                "Version {} was saved as a draft. Present the changes and ask the person to review and approve it in the Apply Nook desktop; approval is never done by the agent.",
                rev.number
            ),
        )];
        if withdrawn {
            guidance.push(Guidance::new(
                GuidanceCode::ReviewPending,
                "The edit withdrew the previous approval: a new approval is required before generating.",
            ));
        }
        if !gaps.is_empty() {
            guidance.push(Guidance::new(
                GuidanceCode::InsufficientEvidence,
                "Some job requirements are not supported by the selected facts. Keep these gaps visible and ask the person to confirm missing facts.",
            ));
        }
        if let Some(desc_id) = &rev.description_id {
            if let Ok(d) = self.store.get_description(desc_id) {
                if let Some(job) = d.lang.filter(|l| *l != rev.lang) {
                    guidance.push(Guidance::new(
                        GuidanceCode::LanguagesDiffer,
                        format!(
                            "The job description is in {job} and the resume in {}. The comparison needs both in the same language: change the resume language or confirm the description language in the desktop.",
                            rev.lang
                        ),
                    ));
                }
            }
        }
        // Profile facts: the labels need `read_profile`; the ids are enough to add the items.
        let label = |text: String| {
            conn.has(Scope::ReadProfile).then(|| r.filter(&text)).flatten().unwrap_or_default()
        };
        let omitted = match self.store.get_profile() {
            Ok(p) => {
                let used = |kind: crate::profile::ProfileItemKind, id: &str| {
                    rev.content.items().any(|i| i.source.kind == kind && i.source.id == id)
                };
                OmittedFacts {
                    education: p
                        .education
                        .iter()
                        .filter(|e| !used(crate::profile::ProfileItemKind::Education, &e.id))
                        .map(|e| OmittedFact { id: e.id.clone(), label: label(format!("{} · {}", e.course, e.institution)) })
                        .collect(),
                    experiences: p
                        .experiences
                        .iter()
                        .filter(|e| !used(crate::profile::ProfileItemKind::Experience, &e.id))
                        .map(|e| OmittedFact { id: e.id.clone(), label: label(format!("{} · {}", e.role, e.org)) })
                        .collect(),
                }
            }
            Err(_) => OmittedFacts::default(),
        };
        if !omitted.education.is_empty() {
            guidance.push(Guidance::new(
                GuidanceCode::EducationOmitted,
                format!(
                    "The draft leaves out {} education {} of the profile. Education belongs in every resume, even when no skill of the job is tied to it; add the Education section (higher education in the field first) in one revision. Ids are in `omitted.education`.",
                    omitted.education.len(),
                    if omitted.education.len() == 1 { "entry" } else { "entries" }
                ),
            ));
        }
        if !omitted.experiences.is_empty() {
            guidance.push(Guidance::new(
                GuidanceCode::ExperiencesOmitted,
                format!(
                    "The draft leaves out {} experience(s) of the profile (`omitted.experiences`). Include them unless they clearly do not fit; a shorter entry is better than a missing position.",
                    omitted.experiences.len()
                ),
            ));
        }
        let sources = rev
            .content
            .items()
            .map(|i| SourceView { source: i.source.clone(), source_revision: i.source_revision })
            .collect();
        let gaps_view = full.then(|| {
            gaps.iter()
                .map(|g| GapView {
                    requirement_id: g.requirement.id,
                    kind: g.requirement.kind,
                    excerpt: r.filter_job(&g.requirement.excerpt),
                    status: g.status,
                    missing: g.missing.clone(),
                    listed_only: g.listed_only.clone(),
                })
                .collect()
        });
        let content = full.then(|| {
            rev.content
                .sections
                .iter()
                .map(|s| DraftSectionView {
                    kind: s.kind,
                    items: s
                        .items
                        .iter()
                        .map(|i| DraftItemView { source: i.source.clone(), adjusted_text: r.filter_opt(i.adjusted_text.as_deref()) })
                        .collect(),
                })
                .collect()
        });
        Ok(DraftView {
            application_id: rev.application_id.clone(),
            revision_id: rev.id.clone(),
            number: rev.number,
            version: rev.version,
            state: rev.state(),
            lang: rev.lang,
            changed,
            approval_withdrawn: withdrawn,
            sources,
            gaps_count: gaps.len(),
            gaps: gaps_view,
            content,
            omitted,
            guidance,
            workflow: self.workflow_of(conn, &rev.application_id)?,
        })
    }

    /// "Consultar revisão atual" (`read_applications`).
    pub fn get_current_revision(&self, application_id: &str) -> AgentResult<CurrentRevisionView> {
        let conn = self.connect(&[Scope::ReadApplications])?;
        self.store.get_application(application_id).agent(&conn)?;
        let workflow = self.workflow_of(&conn, application_id)?;
        let revisions = self.store.list_revisions(application_id).agent(&conn)?;
        let current = revisions.iter().find(|r| r.is_current()).map(RevisionRef::of);
        let latest = revisions.first().map(RevisionRef::of);
        let mut guidance = Vec::new();
        match (&current, &latest) {
            (None, None) => guidance.push(Guidance::new(
                GuidanceCode::ReviewPending,
                "No resume yet: create a draft with save_resume_draft, then ask the person to approve it in the desktop.",
            )),
            (None, Some(l)) => guidance.push(Guidance::new(
                GuidanceCode::ReviewPending,
                format!("Version {} is waiting for the person's approval in the desktop.", l.number),
            )),
            _ => {}
        }
        Ok(CurrentRevisionView { application_id: application_id.to_owned(), current, latest, guidance, workflow })
    }
}
