//! Profile facts (confirmed professional facts only) and profile suggestions.

use super::{
    refuse_archived, refuse_redacted, AgentError, AgentResult, AgentSession, CoreResultExt, Guidance, GuidanceCode,
    Redactor,
};
use crate::mcp::{Connection, Scope};
use crate::model::{Lang, YearMonth};
use crate::notifications::NotificationState;
use crate::profile::{EducationLevel, EducationStatus, LanguageLevel, Profile, ProfileItemKind, SourceRef};
use crate::resumes::assist::condition_skills;
use crate::util::normalize;
use apply_nook_ats as ats;
use serde::{Deserialize, Serialize};

/// "Consultar fatos do perfil".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QueryProfileInput {
    /// Terms to look for (skills, technologies, roles…). Empty = every fact.
    #[serde(default)]
    pub terms: Vec<String>,
    /// Restrict to these kinds (experience, project, skill, education, language,
    /// certification, volunteer).
    #[serde(default)]
    pub kinds: Vec<ProfileItemKind>,
    /// Application whose job requirements guide the search (needs `read_applications`).
    #[serde(default)]
    pub application_id: Option<String>,
    /// Free text describing the purpose (logged nowhere; informative only).
    #[serde(default)]
    pub purpose: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExperienceFact {
    pub id: String,
    pub revision: i64,
    pub role: String,
    pub org: String,
    pub start: YearMonth,
    pub end: Option<YearMonth>,
    pub current: bool,
    pub bullets: Vec<String>,
    pub skill_ids: Vec<String>,
    /// The experience matches the terms or the job (prioritise these); every experience is
    /// returned anyway, so a resume never loses a position because of the search terms.
    #[serde(default)]
    pub matched: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFact {
    pub id: String,
    pub revision: i64,
    pub name: String,
    pub context: Option<String>,
    pub period: Option<String>,
    pub description: Option<String>,
    pub skill_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillFact {
    pub id: String,
    pub revision: i64,
    pub name: String,
    pub aliases: Vec<String>,
    /// Evidence links (experiences and projects).
    pub experience_ids: Vec<String>,
    pub project_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EducationFact {
    pub id: String,
    pub revision: i64,
    pub course: String,
    pub institution: String,
    pub start_year: Option<i32>,
    pub end_year: Option<i32>,
    pub status: Option<EducationStatus>,
    pub level: Option<EducationLevel>,
    /// The person's own text when `level` is `other`.
    pub level_other: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LanguageFact {
    pub id: String,
    pub revision: i64,
    pub name: String,
    pub level: Option<LanguageLevel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CertificationFact {
    pub id: String,
    pub revision: i64,
    pub name: String,
    pub issuer: Option<String>,
    pub year: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VolunteerFact {
    pub id: String,
    pub revision: i64,
    pub role: String,
    pub org: Option<String>,
    pub period: Option<String>,
}

/// Status of a dependency between skills (e.g. Spring Boot → Java).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyStatus {
    /// The base skill is confirmed in the profile: it can be included with its references.
    ConfirmedInProfile,
    /// Not confirmed: a point for review. Ask the person; do not claim the skill.
    NeedsReview,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DependencyHint {
    /// Skill cited by the job or the terms.
    pub skill: String,
    /// Skill it depends on.
    pub depends_on: String,
    pub status: DependencyStatus,
    pub skill_id: Option<String>,
    /// Profile items that evidence the base skill.
    pub evidence: Vec<SourceRef>,
    /// The job also requires the base skill explicitly (it is a requirement of its own).
    pub explicit_in_job: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobRequirementView {
    pub id: u32,
    pub kind: ats::ReqKind,
    /// Excerpt of the job posting (data); `None` when hidden by the filter.
    pub excerpt: Option<String>,
    pub skills: Vec<String>,
    pub min_years: Option<f32>,
    /// Skills of the requirement confirmed in the profile.
    pub in_profile: Vec<String>,
    /// Skills without a confirmed fact in the profile.
    pub without_evidence: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobContext {
    pub application_id: String,
    pub description_number: Option<u32>,
    pub lang: Option<Lang>,
    pub requirements: Vec<JobRequirementView>,
}

/// Confirmed professional facts. Identity, contact data and links are never returned.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileFacts {
    pub experiences: Vec<ExperienceFact>,
    pub projects: Vec<ProjectFact>,
    pub skills: Vec<SkillFact>,
    pub education: Vec<EducationFact>,
    pub languages: Vec<LanguageFact>,
    pub certifications: Vec<CertificationFact>,
    pub volunteer: Vec<VolunteerFact>,
    pub dependencies: Vec<DependencyHint>,
    pub job: Option<JobContext>,
    pub hidden_excerpts: usize,
    pub guidance: Vec<Guidance>,
}

/// "Sugerir competência" for the profile (pending until the person confirms).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SuggestSkillInput {
    pub skill_name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Experiences/projects that evidence it.
    #[serde(default)]
    pub evidence: Vec<SourceRef>,
    /// Application being prepared: groups the suggestion with its draft in one card.
    /// Needs `read_applications`.
    #[serde(default)]
    pub application_id: Option<String>,
}

/// "Sugerir evidência" for an existing skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuggestEvidenceInput {
    pub skill_id: String,
    pub source: SourceRef,
    /// Application being prepared (optional; needs `read_applications`).
    #[serde(default)]
    pub application_id: Option<String>,
}

/// "Sugerir outros nomes" for one skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillAliasesInput {
    pub skill_id: String,
    pub aliases: Vec<String>,
}

/// "Sugerir outros nomes" for one or more existing skills.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuggestAliasesInput {
    pub skills: Vec<SkillAliasesInput>,
    /// Application being prepared (optional; needs `read_applications`).
    #[serde(default)]
    pub application_id: Option<String>,
}

/// `read_profile`, plus `read_applications` when the suggestion is tied to an application.
fn suggest_scopes(application_id: &Option<String>) -> Vec<Scope> {
    match application_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(_) => vec![Scope::ReadProfile, Scope::ReadApplications],
        None => vec![Scope::ReadProfile],
    }
}

/// "Sugerir bullets" for an existing experience (profile interview).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SuggestBulletsInput {
    pub experience_id: String,
    /// What the person did, in their words, one achievement or activity per bullet (1 to 5).
    pub bullets: Vec<String>,
    /// Existing skills these bullets show (ids from query_profile); linked to the experience on confirm.
    #[serde(default)]
    pub skill_ids: Vec<String>,
    /// Application being prepared: the suggestion joins its batch (needs `read_applications`).
    #[serde(default)]
    pub application_id: Option<String>,
}

/// "Sugerir projeto" for the profile (profile interview).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SuggestProjectInput {
    pub name: String,
    #[serde(default)]
    pub context: Option<String>,
    #[serde(default)]
    pub period: Option<String>,
    /// What the project is and what the person did in it.
    #[serde(default)]
    pub description: Option<String>,
    /// Existing skills it shows (ids); a new skill goes through suggest_profile_skill first.
    #[serde(default)]
    pub skill_ids: Vec<String>,
    #[serde(default)]
    pub application_id: Option<String>,
}

pub const MAX_SUGGESTED_BULLETS: usize = 5;
pub const MAX_BULLET_CHARS: usize = 300;

/// A suggestion waiting for the person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuggestionView {
    pub notification_id: String,
    pub state: NotificationState,
    pub guidance: Vec<Guidance>,
}

fn term_matches(text: &str, terms: &[String]) -> bool {
    let n = normalize(text);
    terms.iter().any(|t| !t.is_empty() && (n == *t || (t.chars().count() >= 2 && n.contains(t.as_str()))))
}

fn skill_matches(p: &Profile, skill_id: &str, terms: &[String]) -> bool {
    p.skill(skill_id).is_some_and(|s| {
        term_matches(&s.name, terms) || s.aliases.iter().any(|a| term_matches(a, terms))
    })
}

impl AgentSession<'_> {
    /// "Consultar fatos do perfil" (`read_profile`). Only confirmed professional facts;
    /// identity, contact data, links and notes are never returned. With an application
    /// (and `read_applications`), the job requirements guide the search and the
    /// dependent technologies are explained (Spring Boot → Java when confirmed).
    pub fn query_profile(&self, input: QueryProfileInput) -> AgentResult<ProfileFacts> {
        let conn = self.connect(&[Scope::ReadProfile])?;
        let p = self.store.get_profile().agent(&conn)?;
        let r = Redactor::from_profile(&p);
        let mut out = ProfileFacts::default();
        let mut terms: Vec<String> = input.terms.iter().map(|t| normalize(t)).filter(|t| !t.is_empty()).collect();
        let mut job_skills: Vec<String> = Vec::new();

        if let Some(app_id) = input.application_id.as_deref().filter(|s| !s.trim().is_empty()) {
            if !conn.has(Scope::ReadApplications) {
                out.guidance.push(Guidance::new(
                    GuidanceCode::ReadScopeNeeded,
                    "Reading the job requirements needs `read_applications`; the facts were filtered by the terms only.",
                ));
            } else {
                self.store.get_application(app_id).agent(&conn)?;
                let desc = self.store.current_description(app_id).agent(&conn)?;
                let mut ctx = JobContext {
                    application_id: app_id.to_owned(),
                    description_number: desc.as_ref().map(|d| d.number),
                    lang: desc.as_ref().and_then(|d| d.lang),
                    requirements: Vec::new(),
                };
                match &desc {
                    None => out.guidance.push(Guidance::new(
                        GuidanceCode::NoDescription,
                        "The application has no job description; ask the person for it or use update_application to add it.",
                    )),
                    Some(d) if d.lang.is_none() => out.guidance.push(Guidance::new(
                        GuidanceCode::LanguageUndetermined,
                        "The description language is undetermined; ask the person to confirm it in the desktop.",
                    )),
                    Some(d) => {
                        let vocab = ats::merge_vocab(&p.vocab());
                        let reqs = ats::extract_requirements(&crate::markdown::unformatted(&d.text), d.lang.expect("checked").to_ats(), &vocab);
                        for q in reqs {
                            let skills = condition_skills(&q.condition);
                            let (in_profile, without): (Vec<String>, Vec<String>) =
                                skills.iter().cloned().partition(|s| p.skill_named(s).is_some());
                            for s in &skills {
                                if !job_skills.contains(s) {
                                    job_skills.push(s.clone());
                                }
                            }
                            let excerpt = r.filter_job(&q.excerpt);
                            if excerpt.is_none() {
                                out.hidden_excerpts += 1;
                            }
                            ctx.requirements.push(JobRequirementView {
                                id: q.id,
                                kind: q.kind,
                                excerpt,
                                skills,
                                min_years: q.min_years,
                                in_profile,
                                without_evidence: without,
                            });
                        }
                    }
                }
                out.job = Some(ctx);
            }
        }
        terms.extend(job_skills.iter().map(|s| normalize(s)));
        let all = terms.is_empty() && out.job.is_none();
        let want = |k: ProfileItemKind| input.kinds.is_empty() || input.kinds.contains(&k);

        if want(ProfileItemKind::Skill) {
            for s in &p.skills {
                if all || skill_matches(&p, &s.id, &terms) {
                    out.skills.push(SkillFact {
                        id: s.id.clone(),
                        revision: s.revision,
                        name: s.name.clone(),
                        aliases: s.aliases.clone(),
                        experience_ids: s.experience_ids.clone(),
                        project_ids: s.project_ids.clone(),
                    });
                }
            }
        }
        if want(ProfileItemKind::Experience) {
            for e in &p.experiences {
                let hit = all
                    || term_matches(&e.role, &terms)
                    || term_matches(&e.org, &terms)
                    || e.bullets.iter().any(|b| term_matches(b, &terms))
                    || e.skill_ids.iter().any(|s| skill_matches(&p, s, &terms));
                {
                    let (bullets, hidden) = r.filter_list(&e.bullets);
                    out.hidden_excerpts += hidden;
                    out.experiences.push(ExperienceFact {
                        id: e.id.clone(),
                        revision: e.revision,
                        role: e.role.clone(),
                        org: e.org.clone(),
                        start: e.start,
                        end: e.end,
                        current: e.current,
                        bullets,
                        skill_ids: e.skill_ids.clone(),
                        matched: hit,
                    });
                }
            }
        }
        if want(ProfileItemKind::Project) {
            for pr in &p.projects {
                let hit = all
                    || term_matches(&pr.name, &terms)
                    || pr.description.as_deref().is_some_and(|d| term_matches(d, &terms))
                    || pr.skill_ids.iter().any(|s| skill_matches(&p, s, &terms));
                if hit {
                    let description = pr.description.as_deref().and_then(|d| {
                        let f = r.filter(d);
                        if f.is_none() {
                            out.hidden_excerpts += 1;
                        }
                        f
                    });
                    out.projects.push(ProjectFact {
                        id: pr.id.clone(),
                        revision: pr.revision,
                        name: r.filter(&pr.name).unwrap_or_else(|| super::filter::REDACTED.into()),
                        context: r.filter_opt(pr.context.as_deref()),
                        period: pr.period.clone(),
                        description,
                        skill_ids: pr.skill_ids.clone(),
                    });
                }
            }
        }
        if want(ProfileItemKind::Education) {
            // Education is always returned: it belongs in every resume, whether or not a skill of
            // the job is tied to it.
            for e in &p.education {
                {
                    out.education.push(EducationFact {
                        id: e.id.clone(),
                        revision: e.revision,
                        course: e.course.clone(),
                        institution: e.institution.clone(),
                        start_year: e.start_year,
                        end_year: e.end_year,
                        status: e.status,
                        level: e.level,
                        level_other: e.level_other.clone(),
                    });
                }
            }
        }
        if want(ProfileItemKind::Language) {
            for l in &p.languages {
                if all || term_matches(&l.name, &terms) || out.job.is_some() {
                    out.languages.push(LanguageFact { id: l.id.clone(), revision: l.revision, name: l.name.clone(), level: l.level });
                }
            }
        }
        if want(ProfileItemKind::Certification) {
            for c in &p.certifications {
                {
                    out.certifications.push(CertificationFact {
                        id: c.id.clone(),
                        revision: c.revision,
                        name: c.name.clone(),
                        issuer: c.issuer.clone(),
                        year: c.year,
                    });
                }
            }
        }
        if want(ProfileItemKind::Volunteer) {
            for v in &p.volunteer {
                if all || term_matches(&v.role, &terms) {
                    out.volunteer.push(VolunteerFact { id: v.id.clone(), revision: v.revision, role: v.role.clone(), org: v.org.clone(), period: v.period.clone() });
                }
            }
        }

        if !out.education.is_empty() {
            out.guidance.push(Guidance::new(
                GuidanceCode::EducationPriority,
                "Include every education entry in the resume, even when no skill of the job is tied to it: a degree in the field matters to recruiters and to ATS filters. List the higher education in the field first. Education is always returned, whatever the terms or the job.",
            ));
        }
        if out.experiences.iter().any(|e| !e.matched) && !input.terms.is_empty() || out.job.is_some() && out.experiences.iter().any(|e| !e.matched) {
            out.guidance.push(Guidance::new(
                GuidanceCode::ExperiencesAllReturned,
                "Every experience is returned; `matched` marks the ones that match the terms or the job. Include the unmatched ones too when they fit the resume (short, with the bullets that show transferable skills), and never drop a position without a reason.",
            ));
        }

        // Dependencies between skills (03-curriculos-e-ats.md, "Dependências entre competências").
        let cited: Vec<String> = input.terms.iter().cloned().chain(job_skills.iter().cloned()).collect();
        for (dep, base) in ats::builtin_dependencies() {
            let is_cited = cited.iter().any(|c| normalize(c) == normalize(dep))
                || p.skill_named(dep).is_some_and(|s| cited.iter().any(|c| s.answers_to(c)));
            if !is_cited || out.dependencies.iter().any(|d| d.skill == dep) {
                continue;
            }
            let base_skill = p.skill_named(base);
            let explicit = job_skills.iter().any(|s| normalize(s) == normalize(base));
            let hint = match base_skill {
                Some(s) => {
                    let mut evidence: Vec<SourceRef> =
                        s.experience_ids.iter().map(|i| SourceRef::new(ProfileItemKind::Experience, i.clone())).collect();
                    evidence.extend(s.project_ids.iter().map(|i| SourceRef::new(ProfileItemKind::Project, i.clone())));
                    DependencyHint {
                        skill: dep.into(),
                        depends_on: base.into(),
                        status: DependencyStatus::ConfirmedInProfile,
                        skill_id: Some(s.id.clone()),
                        evidence,
                        explicit_in_job: explicit,
                    }
                }
                None => {
                    out.guidance.push(Guidance::new(
                        GuidanceCode::DependencyNeedsReview,
                        format!(
                            "{dep} usually implies {base}, which is not confirmed in the profile. Treat it as a point for review: ask the person; do not claim {base} nor change the profile."
                        ),
                    ));
                    DependencyHint {
                        skill: dep.into(),
                        depends_on: base.into(),
                        status: DependencyStatus::NeedsReview,
                        skill_id: None,
                        evidence: Vec::new(),
                        explicit_in_job: explicit,
                    }
                }
            };
            if let Some(id) = &hint.skill_id {
                if want(ProfileItemKind::Skill) && !out.skills.iter().any(|s| &s.id == id) {
                    let s = p.skill(id).expect("exists");
                    out.skills.push(SkillFact {
                        id: s.id.clone(),
                        revision: s.revision,
                        name: s.name.clone(),
                        aliases: s.aliases.clone(),
                        experience_ids: s.experience_ids.clone(),
                        project_ids: s.project_ids.clone(),
                    });
                }
            }
            out.dependencies.push(hint);
        }
        if let Some(job) = &out.job {
            if job.requirements.iter().any(|q| !q.without_evidence.is_empty()) {
                out.guidance.push(Guidance::new(
                    GuidanceCode::InsufficientEvidence,
                    "Some requirements have no confirmed fact in the profile. Keep them as visible gaps and ask the person to confirm; never invent dates, seniority, certifications, results or technologies.",
                ));
            }
        }
        if out.hidden_excerpts > 0 {
            out.guidance.push(Guidance::new(
                GuidanceCode::ExcerptsHidden,
                "Some excerpts were hidden because they may contain personal data; the person can see them in the desktop.",
            ));
        }
        Ok(out)
    }

    /// A suggestion tied to an application is a write on it.
    fn refuse_archived_application(&self, conn: &Connection, application_id: &Option<String>) -> AgentResult<()> {
        match application_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => refuse_archived(&self.store.get_application(id).agent(conn)?, conn),
            None => Ok(()),
        }
    }

    /// Suggests a new skill for the profile (`read_profile`). It stays pending in
    /// Notificações until the person confirms; the profile is not changed.
    pub fn suggest_profile_skill(&self, input: SuggestSkillInput) -> AgentResult<SuggestionView> {
        let conn = self.connect(&suggest_scopes(&input.application_id))?;
        refuse_redacted(&input)?;
        self.refuse_archived_application(&conn, &input.application_id)?;
        let application_id = input.application_id.clone();
        if input.skill_name.trim().is_empty() {
            return Err(AgentError::missing("skill_name"));
        }
        let p = self.store.get_profile().agent(&conn)?;
        for e in &input.evidence {
            if !matches!(e.kind, ProfileItemKind::Experience | ProfileItemKind::Project) || p.revision_of(e).is_none() {
                return Err(AgentError::from_core(crate::CoreError::not_found("profile item", e.id.clone()), Some(&conn)));
            }
        }
        if p.skill_named(&input.skill_name).is_some() {
            return Err(AgentError::from_core(
                crate::CoreError::NameTaken { name: String::new(), existing_id: String::new(), existing_name: String::new() },
                Some(&conn),
            ));
        }
        let n = self
            .store
            .suggest_skill(&conn.origin(), &input.skill_name, input.aliases, input.evidence, application_id.as_deref())
            .agent(&conn)?;
        Ok(suggestion(n.id, n.state))
    }

    /// Suggests an experience/project as evidence of an existing skill (`read_profile`).
    pub fn suggest_profile_evidence(&self, input: SuggestEvidenceInput) -> AgentResult<SuggestionView> {
        let conn = self.connect(&suggest_scopes(&input.application_id))?;
        refuse_redacted(&input)?;
        self.refuse_archived_application(&conn, &input.application_id)?;
        let application_id = input.application_id.clone();
        if !matches!(input.source.kind, ProfileItemKind::Experience | ProfileItemKind::Project) {
            return Err(AgentError::new(
                super::ErrorCode::InvalidInput,
                "Evidence must be an experience or a project.",
                "Use an experience or project id from query_profile.",
            ));
        }
        let n = self
            .store
            .suggest_evidence(&conn.origin(), &input.skill_id, input.source, application_id.as_deref())
            .agent(&conn)?;
        Ok(suggestion(n.id, n.state))
    }

    /// Suggests other names for existing skills (`read_profile`), all in one card.
    pub fn suggest_profile_aliases(&self, input: SuggestAliasesInput) -> AgentResult<SuggestionView> {
        let conn = self.connect(&suggest_scopes(&input.application_id))?;
        refuse_redacted(&input)?;
        self.refuse_archived_application(&conn, &input.application_id)?;
        let application_id = input.application_id.clone();
        if input.skills.is_empty() {
            return Err(AgentError::missing("skills"));
        }
        let proposals: Vec<_> = input.skills.into_iter().map(|s| (s.skill_id, s.aliases)).collect();
        match self.store.suggest_aliases(&conn.origin(), &proposals, application_id.as_deref()).agent(&conn)? {
            Some(n) => Ok(suggestion(n.id, n.state)),
            None => Err(AgentError::new(
                super::ErrorCode::InvalidInput,
                "The profile already uses every proposed name.",
                "Check the aliases in query_profile and propose only names that are missing.",
            )),
        }
    }
}

impl AgentSession<'_> {
    /// Suggests bullets for an experience (`read_profile`; `read_applications` with an
    /// application). The person confirms in Notificações; confirming a fact used by an approved
    /// resume withdraws that approval.
    pub fn suggest_profile_bullets(&self, input: SuggestBulletsInput) -> AgentResult<SuggestionView> {
        let conn = self.connect(&suggest_scopes(&input.application_id))?;
        refuse_redacted(&input)?;
        self.refuse_archived_application(&conn, &input.application_id)?;
        let bullets: Vec<String> = input.bullets.iter().map(|b| b.trim().to_owned()).filter(|b| !b.is_empty()).collect();
        if input.experience_id.trim().is_empty() {
            return Err(AgentError::missing("experience_id"));
        }
        if bullets.is_empty() {
            return Err(AgentError::missing("bullets"));
        }
        if bullets.len() > MAX_SUGGESTED_BULLETS || bullets.iter().any(|b| b.chars().count() > MAX_BULLET_CHARS) {
            return Err(AgentError::new(
                super::ErrorCode::InvalidInput,
                format!("Send 1 to {MAX_SUGGESTED_BULLETS} bullets of at most {MAX_BULLET_CHARS} characters."),
                "Split the answer into short bullets, one achievement or activity each, and send them in more than one suggestion if needed.",
            ));
        }
        let n = self
            .store
            .suggest_bullets(&conn.origin(), input.experience_id.trim(), bullets, input.skill_ids, input.application_id.as_deref())
            .agent(&conn)?;
        Ok(suggestion(n.id, n.state))
    }

    /// Suggests a project (`read_profile`; `read_applications` with an application).
    pub fn suggest_profile_project(&self, input: SuggestProjectInput) -> AgentResult<SuggestionView> {
        let conn = self.connect(&suggest_scopes(&input.application_id))?;
        refuse_redacted(&input)?;
        self.refuse_archived_application(&conn, &input.application_id)?;
        if input.name.trim().is_empty() {
            return Err(AgentError::missing("name"));
        }
        let n = self
            .store
            .suggest_project(
                &conn.origin(),
                crate::profile::ProjectInput {
                    name: input.name,
                    context: input.context,
                    period: input.period,
                    description: input.description,
                    link: None,
                    skill_ids: input.skill_ids,
                },
                input.application_id.as_deref(),
            )
            .agent(&conn)?;
        Ok(suggestion(n.id, n.state))
    }
}

fn suggestion(id: String, state: NotificationState) -> SuggestionView {
    SuggestionView {
        notification_id: id,
        state,
        guidance: vec![Guidance::new(
            GuidanceCode::AwaitingDesktopConfirmation,
            "The suggestion waits for the person in Apply Nook > Notificações; the profile only changes if they confirm it.",
        )],
    }
}
