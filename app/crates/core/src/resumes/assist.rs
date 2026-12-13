//! Montagem helpers backed by the local comparator: requirements of the job against the
//! current selection, the pilot suggestions and the gaps shown in the review.

use super::content::DraftContent;
use super::Revision;
use crate::db::{Ctx, Store};
use crate::descriptions::{self, Description};
use crate::error::Result;
use crate::model::Lang;
use crate::profile::{self, Profile, ProfileItemKind, SourceRef};
use apply_nook_ats::{self as ats, Condition, ItemSkills, Requirement, SelectionStatus};
use apply_nook_pdf_model::{ResumeDoc, SectionKind};
use serde::{Deserialize, Serialize};

/// Minimum number of job skills an item must share to be suggested by the pilot.
pub const PILOT_MIN_SHARED: usize = 2;

/// Why the job comparison is unavailable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum ComparisonUnavailable {
    /// The application has no description.
    NoDescription,
    /// The description language is undetermined and not confirmed.
    LanguageUndetermined,
    /// Description and resume are in different languages.
    LanguageMismatch { job: Lang, resume: Lang },
}

/// Where a requirement skill is evidenced in the selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceLocation {
    /// Selected experience/project; `None` means the Skills section.
    pub source: Option<SourceRef>,
    /// Organisation or project name (empty for the Skills section).
    pub label: String,
}

/// One requirement of the job against the current selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequirementView {
    pub requirement: Requirement,
    pub status: SelectionStatus,
    /// Skills named by the requirement's condition.
    pub skills: Vec<String>,
    /// Skills already in the selection.
    pub in_selection: Vec<String>,
    /// Skills in the profile but not selected.
    pub out_of_selection: Vec<String>,
    /// Skills without evidence in the profile.
    pub no_evidence: Vec<String>,
    /// Selected skills that only the skills list cites; the requirement is partial.
    pub listed_only: Vec<String>,
    pub evidence_in: Vec<EvidenceLocation>,
    /// What "Incluir na seleção" selects: each missing skill and the first item linked to it.
    pub include: Vec<SourceRef>,
    /// An agent suggestion pending in the notifications covers a missing skill.
    pub agent_suggestion_pending: bool,
}

/// Requirements tab of the montagem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RequirementsView {
    Available {
        lang: Lang,
        requirements: Vec<RequirementView>,
        /// Requirements with evidence in the selection ("N pontos da vaga").
        in_selection: usize,
        /// Profile skills cited by the job (ids, first mention first) — "na vaga" chips.
        job_skill_ids: Vec<String>,
    },
    Unavailable(ComparisonUnavailable),
}

/// A pilot suggestion of an experience or project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSuggestion {
    pub source: SourceRef,
    /// Job skills linked to the item (reason: "a vaga cita React e Acessibilidade…").
    pub matched: Vec<String>,
    pub selected: bool,
    pub ignored: bool,
}

/// The pilot suggestions box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SuggestionsView {
    Available {
        /// Profile skills cited by the job (ids).
        skill_ids: Vec<String>,
        items: Vec<ItemSuggestion>,
        /// Suggestions (skills + items) not yet in the selection and not ignored.
        pending: usize,
    },
    Unavailable(ComparisonUnavailable),
}

/// A point of the job the draft does not support (review "Lacunas").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub requirement: Requirement,
    pub status: SelectionStatus,
    pub missing: Vec<String>,
    /// Skills the resume only lists, without describing them anywhere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub listed_only: Vec<String>,
    pub agent_suggestion_pending: bool,
}

/// Collects the skill names of a condition.
pub fn condition_skills(c: &Condition) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(c: &Condition, out: &mut Vec<String>) {
        match c {
            Condition::Skill(s) => {
                if !out.contains(s) {
                    out.push(s.clone())
                }
            }
            Condition::All(v) | Condition::Any(v) => v.iter().for_each(|x| walk(x, out)),
            Condition::Unsupported(_) => {}
        }
    }
    walk(c, &mut out);
    out
}

/// Language check shared by the montagem and the coverage report.
pub(crate) fn comparison_lang(desc: Option<&Description>, resume: Lang) -> Result<Lang, ComparisonUnavailable> {
    let desc = desc.ok_or(ComparisonUnavailable::NoDescription)?;
    let job = desc.lang.ok_or(ComparisonUnavailable::LanguageUndetermined)?;
    if job != resume {
        return Err(ComparisonUnavailable::LanguageMismatch { job, resume });
    }
    Ok(job)
}

/// Profile skill names evidenced by the selection (marked skills + skills of selected items).
fn selected_skill_names(profile: &Profile, content: &DraftContent) -> Vec<String> {
    let mut ids: Vec<String> = content.ids_of(ProfileItemKind::Skill);
    for e in content.ids_of(ProfileItemKind::Experience) {
        ids.extend(profile.experience(&e).map(|x| x.skill_ids.clone()).unwrap_or_default());
    }
    for p in content.ids_of(ProfileItemKind::Project) {
        ids.extend(profile.project(&p).map(|x| x.skill_ids.clone()).unwrap_or_default());
    }
    let mut names = Vec::new();
    for id in ids {
        if let Some(s) = profile.skill(&id) {
            if !names.contains(&s.name) {
                names.push(s.name.clone());
            }
        }
    }
    names
}

/// Profile skills mentioned in the job text, in first-mention order.
fn job_skill_ids(profile: &Profile, text: &str, lang: Lang) -> Vec<String> {
    let vocab = ats::merge_vocab(&profile.vocab());
    let mut out = Vec::new();
    for m in ats::find_mentions(&crate::markdown::unformatted(text), lang.to_ats(), &vocab) {
        if m.negated {
            continue;
        }
        if let Some(s) = profile.skill_named(&m.skill) {
            if !out.contains(&s.id) {
                out.push(s.id.clone());
            }
        }
    }
    out
}

fn first_item_with_skill(profile: &Profile, skill_id: &str) -> Option<SourceRef> {
    profile
        .experiences
        .iter()
        .find(|e| e.skill_ids.iter().any(|s| s == skill_id))
        .map(|e| SourceRef::new(ProfileItemKind::Experience, &e.id))
        .or_else(|| {
            profile
                .projects
                .iter()
                .find(|p| p.skill_ids.iter().any(|s| s == skill_id))
                .map(|p| SourceRef::new(ProfileItemKind::Project, &p.id))
        })
}

fn evidence_locations(profile: &Profile, content: &DraftContent, skill: &str) -> Vec<EvidenceLocation> {
    let Some(sk) = profile.skill_named(skill) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in content.ids_of(ProfileItemKind::Experience) {
        if let Some(x) = profile.experience(&e).filter(|x| x.skill_ids.contains(&sk.id)) {
            out.push(EvidenceLocation {
                source: Some(SourceRef::new(ProfileItemKind::Experience, &x.id)),
                label: x.org.clone(),
            });
        }
    }
    for p in content.ids_of(ProfileItemKind::Project) {
        if let Some(x) = profile.project(&p).filter(|x| x.skill_ids.contains(&sk.id)) {
            out.push(EvidenceLocation {
                source: Some(SourceRef::new(ProfileItemKind::Project, &x.id)),
                label: x.name.clone(),
            });
        }
    }
    if content.ids_of(ProfileItemKind::Skill).contains(&sk.id) {
        out.push(EvidenceLocation {
            source: None,
            label: String::new(),
        });
    }
    out
}

/// Skills the document mentions outside its skills section.
pub(crate) fn described_skills(doc: &ResumeDoc, vocab: &[ats::SkillVocab], lang: Lang) -> Vec<String> {
    let mut text: Vec<&str> = doc.headline.iter().map(String::as_str).collect();
    for section in doc.sections.iter().filter(|s| s.kind != SectionKind::Skills) {
        for e in &section.entries {
            text.push(&e.title);
            text.extend(e.subtitle.as_deref());
            text.extend(e.text.as_deref());
            text.extend(e.bullets.iter().chain(&e.tags).map(String::as_str));
        }
    }
    let mut out: Vec<String> = Vec::new();
    for m in ats::find_mentions(&text.join("\n"), lang.to_ats(), vocab) {
        if !m.negated && !out.contains(&m.skill) {
            out.push(m.skill);
        }
    }
    out
}

fn requirement_view(
    profile: &Profile,
    content: &DraftContent,
    req: Requirement,
    selected: &[String],
    described: &[String],
    pending_agent: &[String],
) -> RequirementView {
    let profile_skills = profile.skill_names();
    let mut status = ats::selection_status(&req, selected, &profile_skills);
    let skills = condition_skills(&req.condition);
    let mut listed_only = Vec::new();
    if status == SelectionStatus::InSelection
        && ats::selection_status(&req, described, &profile_skills) != SelectionStatus::InSelection
    {
        status = SelectionStatus::Partial;
        listed_only = skills
            .iter()
            .filter(|s| {
                let one = |names: &[String]| {
                    let single = Requirement { condition: Condition::Skill((*s).clone()), ..req.clone() };
                    ats::selection_status(&single, names, &[]) == SelectionStatus::InSelection
                };
                one(selected) && !one(described)
            })
            .cloned()
            .collect();
    }
    let mut view = RequirementView {
        status,
        in_selection: Vec::new(),
        out_of_selection: Vec::new(),
        no_evidence: Vec::new(),
        listed_only,
        evidence_in: Vec::new(),
        include: Vec::new(),
        agent_suggestion_pending: false,
        skills: skills.clone(),
        requirement: req,
    };
    for s in skills {
        let in_profile = profile.skill_named(&s);
        if selected.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
            for loc in evidence_locations(profile, content, &s) {
                if !view.evidence_in.contains(&loc) {
                    view.evidence_in.push(loc);
                }
            }
            view.in_selection.push(s);
        } else if let Some(sk) = in_profile {
            view.include.push(SourceRef::new(ProfileItemKind::Skill, &sk.id));
            view.include.extend(first_item_with_skill(profile, &sk.id));
            view.out_of_selection.push(s);
        } else {
            if pending_agent.iter().any(|p| p.eq_ignore_ascii_case(&s)) {
                view.agent_suggestion_pending = true;
            }
            view.no_evidence.push(s);
        }
    }
    view
}

pub(crate) fn requirements_in(
    ctx: &Ctx<'_>,
    application_id: &str,
    content: &DraftContent,
    lang: Lang,
) -> Result<RequirementsView> {
    let desc = descriptions::current(ctx, application_id)?;
    let job_lang = match comparison_lang(desc.as_ref(), lang) {
        Ok(l) => l,
        Err(reason) => return Ok(RequirementsView::Unavailable(reason)),
    };
    let desc = desc.expect("checked");
    let profile = profile::load(ctx)?;
    let vocab = ats::merge_vocab(&profile.vocab());
    let selected = selected_skill_names(&profile, content);
    let pending = crate::notifications::pending_skill_suggestion_names(ctx)?;
    let kept = super::prune_missing(content.clone(), &profile);
    let doc = super::build_doc(&super::snapshot::resolve(&profile, &kept)?, lang);
    let described = described_skills(&doc, &vocab, job_lang);
    let requirements: Vec<RequirementView> = ats::extract_requirements(&crate::markdown::unformatted(&desc.text), job_lang.to_ats(), &vocab)
        .into_iter()
        .map(|r| requirement_view(&profile, content, r, &selected, &described, &pending))
        .collect();
    Ok(RequirementsView::Available {
        lang: job_lang,
        in_selection: requirements
            .iter()
            .filter(|r| r.status == SelectionStatus::InSelection)
            .count(),
        job_skill_ids: job_skill_ids(&profile, &desc.text, job_lang),
        requirements,
    })
}

pub(crate) fn suggestions_in(
    ctx: &Ctx<'_>,
    application_id: &str,
    content: &DraftContent,
    lang: Lang,
    ignored: &[SourceRef],
) -> Result<SuggestionsView> {
    let desc = descriptions::current(ctx, application_id)?;
    let job_lang = match comparison_lang(desc.as_ref(), lang) {
        Ok(l) => l,
        Err(reason) => return Ok(SuggestionsView::Unavailable(reason)),
    };
    let desc = desc.expect("checked");
    let profile = profile::load(ctx)?;
    let skill_ids = job_skill_ids(&profile, &desc.text, job_lang);
    let job_skills: Vec<String> = skill_ids
        .iter()
        .filter_map(|id| profile.skill(id).map(|s| s.name.clone()))
        .collect();
    let names = |ids: &[String]| -> Vec<String> {
        ids.iter()
            .filter_map(|id| profile.skill(id).map(|s| s.name.clone()))
            .collect()
    };
    let mut items: Vec<ItemSkills> = profile
        .experiences
        .iter()
        .map(|e| ItemSkills {
            item_id: format!("experience:{}", e.id),
            skills: names(&e.skill_ids),
        })
        .collect();
    items.extend(profile.projects.iter().map(|p| ItemSkills {
        item_id: format!("project:{}", p.id),
        skills: names(&p.skill_ids),
    }));
    let selected_skills = content.ids_of(ProfileItemKind::Skill);
    let suggestions: Vec<ItemSuggestion> = ats::suggest_items(&job_skills, &items, PILOT_MIN_SHARED)
        .into_iter()
        .filter_map(|s| {
            let (kind, id) = s.item_id.split_once(':')?;
            let kind = if kind == "project" {
                ProfileItemKind::Project
            } else {
                ProfileItemKind::Experience
            };
            let source = SourceRef::new(kind, id);
            Some(ItemSuggestion {
                selected: content.ids_of(kind).iter().any(|x| x == id),
                ignored: ignored.contains(&source),
                source,
                matched: s.matched,
            })
        })
        .collect();
    let pending = suggestions.iter().filter(|s| !s.selected && !s.ignored).count()
        + skill_ids
            .iter()
            .filter(|id| {
                !selected_skills.contains(id)
                    && !ignored.contains(&SourceRef::new(ProfileItemKind::Skill, (*id).clone()))
            })
            .count();
    Ok(SuggestionsView::Available {
        skill_ids,
        items: suggestions,
        pending,
    })
}

/// Gaps of a revision (requirements not in its selection); empty when comparison is unavailable.
pub(crate) fn gaps_in(ctx: &Ctx<'_>, rev: &Revision) -> Result<Vec<Gap>> {
    match requirements_in(ctx, &rev.application_id, &rev.content, rev.lang)? {
        RequirementsView::Unavailable(_) => Ok(Vec::new()),
        RequirementsView::Available { requirements, .. } => Ok(requirements
            .into_iter()
            .filter(|r| r.status != SelectionStatus::InSelection)
            .map(|r| Gap {
                missing: r
                    .out_of_selection
                    .iter()
                    .chain(r.no_evidence.iter())
                    .cloned()
                    .collect(),
                listed_only: r.listed_only,
                agent_suggestion_pending: r.agent_suggestion_pending,
                status: r.status,
                requirement: r.requirement,
            })
            .collect()),
    }
}

impl Store {
    /// Requirements tab of the montagem for (unsaved) content in `lang`.
    pub fn requirements_view(&self, application_id: &str, content: &DraftContent, lang: Lang) -> Result<RequirementsView> {
        self.read(|ctx| requirements_in(ctx, application_id, content, lang))
    }

    /// Pilot suggestions (items linked to at least two job skills, plus the job skills).
    pub fn pilot_suggestions(
        &self,
        application_id: &str,
        content: &DraftContent,
        lang: Lang,
        ignored: &[SourceRef],
    ) -> Result<SuggestionsView> {
        self.read(|ctx| suggestions_in(ctx, application_id, content, lang, ignored))
    }

    /// Gaps of a saved revision (review side panel).
    pub fn revision_gaps(&self, revision_id: &str) -> Result<Vec<Gap>> {
        self.read(|ctx| gaps_in(ctx, &super::get(ctx, revision_id)?))
    }
}
