//! Profile review ("Revisão do perfil"): where the profile can be completed, crossed with the
//! job when an application is given. The agent uses it to interview the person and suggest
//! better content; nothing here changes the profile.

use super::{AgentResult, AgentSession, CoreResultExt, Guidance, GuidanceCode};
use crate::mcp::Scope;
use crate::notifications::{NotificationPayload, NotificationState, ResolutionResult};
use crate::profile::{Experience, Profile};
use crate::resumes::assist::condition_skills;
use crate::str_enum;
use crate::util::normalize;
use apply_nook_ats as ats;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Topics returned by default: enough to start, few enough not to overwhelm the person.
pub const DEFAULT_TOPICS: usize = 5;
pub const MAX_TOPICS: usize = 8;

str_enum! {
    /// What the opportunity is about.
    pub enum OpportunityCode {
        /// Skills linked to an experience whose bullets never say what the person did with them.
        SkillNotDescribed => "skill_not_described",
        /// Skills with no experience or project linked.
        SkillWithoutEvidence => "skill_without_evidence",
        /// Skills the job asks for that the profile does not have.
        JobSkillMissing => "job_skill_missing",
        /// An experience with few bullets, or bullets without results.
        ThinExperience => "thin_experience",
        /// A section with nothing in it (projects, certifications, languages).
        EmptySection => "empty_section",
    }
}

str_enum! {
    pub enum Priority {
        High => "high",
        Medium => "medium",
        Low => "low",
    }
}

/// One thing worth asking the person about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opportunity {
    pub code: OpportunityCode,
    pub priority: Priority,
    /// Tied to the job of the application given to the review.
    pub job_related: bool,
    pub experience_id: Option<String>,
    /// "Backend Developer (Java) · AGSI Sistemas", or the name of the section.
    pub subject: String,
    /// Skill names involved (ids are in `skill_ids` when the profile has them).
    pub skills: Vec<String>,
    pub skill_ids: Vec<String>,
    pub why: String,
    /// What to ask the person, in your words (translate to the person's language).
    pub question: String,
    /// Tool to use once the person answered.
    pub then: String,
}

/// How full the profile is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completeness {
    pub experiences: usize,
    pub projects: usize,
    pub education: usize,
    pub skills: usize,
    pub languages: usize,
    pub certifications: usize,
    pub volunteer: usize,
}

/// "Revisar o perfil".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileReviewInput {
    /// Application whose job guides the review (needs `read_applications`).
    #[serde(default)]
    pub application_id: Option<String>,
    /// Topics to return (default 5, at most 8).
    #[serde(default)]
    pub max_topics: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileReview {
    pub completeness: Completeness,
    pub opportunities: Vec<Opportunity>,
    /// Opportunities found before the cap.
    pub total_opportunities: usize,
    pub guidance: Vec<Guidance>,
}

/// Whether `text` mentions `name` as a word (so "Go" does not match "gerenciamento").
fn mentions(text: &str, name: &str) -> bool {
    let (t, n) = (normalize(text), normalize(name));
    if n.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(i) = t[from..].find(&n) {
        let start = from + i;
        let end = start + n.len();
        let before = t[..start].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = t[end..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = end;
    }
    false
}

fn label(e: &Experience) -> String {
    format!("{} · {}", e.role, e.org)
}

fn describes(e: &Experience, p: &Profile, skill_id: &str) -> bool {
    let Some(s) = p.skill(skill_id) else { return true };
    e.bullets.iter().any(|b| mentions(b, &s.name) || s.aliases.iter().any(|a| mentions(b, a)))
}

impl AgentSession<'_> {
    /// `get_profile_review` (`read_profile`; the job needs `read_applications`).
    pub fn get_profile_review(&self, input: ProfileReviewInput) -> AgentResult<ProfileReview> {
        let conn = self.connect(&[Scope::ReadProfile])?;
        let p = self.store.get_profile().agent(&conn)?;
        let cap = input.max_topics.unwrap_or(DEFAULT_TOPICS).clamp(1, MAX_TOPICS);
        let mut guidance = Vec::new();

        // Job skills with their weight (Required first).
        let mut job: Vec<(String, bool)> = Vec::new();
        if let Some(app_id) = input.application_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if !conn.has(Scope::ReadApplications) {
                guidance.push(Guidance::new(
                    GuidanceCode::ReadScopeNeeded,
                    "Reading the job needs `read_applications`; this is the general review of the profile.",
                ));
            } else {
                self.store.get_application(app_id).agent(&conn)?;
                if let Some(d) = self.store.current_description(app_id).agent(&conn)? {
                    if let Some(lang) = d.lang {
                        let vocab = ats::merge_vocab(&p.vocab());
                        for q in ats::extract_requirements(&crate::markdown::unformatted(&d.text), lang.to_ats(), &vocab) {
                            let required = matches!(q.kind, ats::ReqKind::Required);
                            for s in condition_skills(&q.condition) {
                                match job.iter_mut().find(|(n, _)| normalize(n) == normalize(&s)) {
                                    Some(entry) => entry.1 |= required,
                                    None => job.push((s, required)),
                                }
                            }
                        }
                    }
                }
            }
        }
        let in_job = |name: &str| job.iter().find(|(n, _)| normalize(n) == normalize(name)).map(|(_, req)| *req);

        // Topics the person already refused are not asked again.
        let refused = self.store.list_notifications(NotificationState::Resolved, None).agent(&conn)?;
        let mut refused_pairs: BTreeSet<(String, String)> = BTreeSet::new();
        let mut refused_project = false;
        for n in refused.iter().filter(|n| n.result == Some(ResolutionResult::Refused)) {
            match &n.payload {
                NotificationPayload::ProfileBulletsSuggestion { experience_id, skill_ids, .. } => {
                    for s in skill_ids {
                        refused_pairs.insert((experience_id.clone(), s.clone()));
                    }
                }
                NotificationPayload::ProfileProjectSuggestion { .. } => refused_project = true,
                _ => {}
            }
        }

        let mut found: Vec<Opportunity> = Vec::new();
        // Skills linked to an experience but never described in its bullets.
        for e in &p.experiences {
            let mut names = Vec::new();
            let mut ids = Vec::new();
            let mut weight = None::<bool>;
            for sid in &e.skill_ids {
                let Some(s) = p.skill(sid) else { continue };
                if describes(e, &p, sid) || refused_pairs.contains(&(e.id.clone(), sid.clone())) {
                    continue;
                }
                match (in_job(&s.name), job.is_empty()) {
                    (Some(req), _) => {
                        weight = Some(weight.unwrap_or(false) | req);
                        names.push(s.name.clone());
                        ids.push(s.id.clone());
                    }
                    (None, true) => {
                        names.push(s.name.clone());
                        ids.push(s.id.clone());
                    }
                    (None, false) => {}
                }
            }
            if names.is_empty() {
                continue;
            }
            names.truncate(8);
            ids.truncate(8);
            let job_related = weight.is_some();
            found.push(Opportunity {
                code: OpportunityCode::SkillNotDescribed,
                priority: match weight {
                    Some(true) => Priority::High,
                    Some(false) => Priority::Medium,
                    None => Priority::Medium,
                },
                job_related,
                experience_id: Some(e.id.clone()),
                subject: label(e),
                why: "These skills are linked to the experience, but no bullet says what the person did with them, so a resume (and an ATS keyword search) shows them only as a list.".into(),
                question: format!(
                    "At {}, what did you actually do with {}? Ask for what was built or run, the scale and a result if the person knows one; one skill at a time.",
                    e.org,
                    names.join(", ")
                ),
                skills: names,
                skill_ids: ids,
                then: "suggest_profile_bullets".into(),
            });
        }
        // Skills without any experience or project.
        let (job_orphans, other_orphans): (Vec<&crate::profile::Skill>, Vec<&crate::profile::Skill>) = p
            .skills
            .iter()
            .filter(|s| s.experience_ids.is_empty() && s.project_ids.is_empty())
            .partition(|s| in_job(&s.name).is_some());
        if !job_orphans.is_empty() {
            let high = job_orphans.iter().any(|s| in_job(&s.name) == Some(true));
            found.push(Opportunity {
                code: OpportunityCode::SkillWithoutEvidence,
                priority: if high { Priority::High } else { Priority::Medium },
                job_related: true,
                experience_id: None,
                subject: "Skills of the job without experience linked".into(),
                skills: job_orphans.iter().map(|s| s.name.clone()).take(8).collect(),
                skill_ids: job_orphans.iter().map(|s| s.id.clone()).take(8).collect(),
                why: "The profile lists these skills, but no experience or project shows where they were used.".into(),
                question: "Where did you use each of these (which job or project) and what did you do? If you did not use it professionally, say so: it stays a listed skill.".into(),
                then: "suggest_profile_bullets or suggest_profile_project".into(),
            });
        }
        if job.is_empty() && !other_orphans.is_empty() {
            found.push(Opportunity {
                code: OpportunityCode::SkillWithoutEvidence,
                priority: Priority::Low,
                job_related: false,
                experience_id: None,
                subject: "Skills without experience linked".into(),
                skills: other_orphans.iter().map(|s| s.name.clone()).take(8).collect(),
                skill_ids: other_orphans.iter().map(|s| s.id.clone()).take(8).collect(),
                why: "The profile lists these skills, but no experience or project shows where they were used.".into(),
                question: "Where did you use these? Only the ones the person wants to highlight.".into(),
                then: "suggest_profile_bullets or suggest_profile_project".into(),
            });
        }
        // Skills the job asks for that the profile does not have.
        let missing: Vec<&(String, bool)> = job.iter().filter(|(n, _)| p.skill_named(n).is_none()).collect();
        if !missing.is_empty() {
            let high = missing.iter().any(|(_, req)| *req);
            found.push(Opportunity {
                code: OpportunityCode::JobSkillMissing,
                priority: if high { Priority::High } else { Priority::Medium },
                job_related: true,
                experience_id: None,
                subject: "Skills of the job that the profile does not have".into(),
                skills: missing.iter().map(|(n, _)| n.clone()).take(8).collect(),
                skill_ids: Vec::new(),
                why: "The job asks for these and the profile has no fact about them.".into(),
                question: "Do you have real experience with any of these, even outside your main job? If yes, ask where and what you did, then suggest the skill (suggest_profile_skill) and the bullets. If not, leave them as honest gaps: never claim them.".into(),
                then: "suggest_profile_skill, then suggest_profile_bullets".into(),
            });
        }
        // Thin experiences.
        for e in &p.experiences {
            let has_number = e.bullets.iter().any(|b| b.chars().any(|c| c.is_ascii_digit()));
            if e.bullets.len() < 3 {
                found.push(Opportunity {
                    code: OpportunityCode::ThinExperience,
                    priority: Priority::Medium,
                    job_related: false,
                    experience_id: Some(e.id.clone()),
                    subject: label(e),
                    skills: Vec::new(),
                    skill_ids: Vec::new(),
                    why: format!("Only {} bullet(s): too little to show what the person did.", e.bullets.len()),
                    question: "What were your main responsibilities and results here? Ask for concrete things, not adjectives.".into(),
                    then: "suggest_profile_bullets".into(),
                });
            } else if !has_number {
                found.push(Opportunity {
                    code: OpportunityCode::ThinExperience,
                    priority: Priority::Low,
                    job_related: false,
                    experience_id: Some(e.id.clone()),
                    subject: label(e),
                    skills: Vec::new(),
                    skill_ids: Vec::new(),
                    why: "No bullet carries a number (users, volume, time, size). Numbers written in words do not count here.".into(),
                    question: "Do you remember a size, volume or result for any of these? Only if the person knows it; never invent numbers.".into(),
                    then: "suggest_profile_bullets".into(),
                });
            }
        }
        // Empty sections.
        for (empty, name, priority, then, skip) in [
            (p.projects.is_empty(), "Projects", Priority::Medium, "suggest_profile_project", refused_project),
            (p.certifications.is_empty(), "Certifications", Priority::Low, "the person adds it in the desktop", false),
            (p.languages.is_empty(), "Languages", Priority::Low, "the person adds it in the desktop", false),
        ] {
            if empty && !skip {
                found.push(Opportunity {
                    code: OpportunityCode::EmptySection,
                    priority,
                    job_related: false,
                    experience_id: None,
                    subject: name.into(),
                    skills: Vec::new(),
                    skill_ids: Vec::new(),
                    why: format!("The profile has no {}.", name.to_lowercase()),
                    question: format!("Do you have {} worth listing (personal, open source, study, freelance)? Ask once; no is a fine answer.", name.to_lowercase()),
                    then: then.into(),
                });
            }
        }

        // High before Medium before Low; job-related first inside each level.
        found.sort_by_key(|o| (o.priority, !o.job_related));
        let total = found.len();
        found.truncate(cap);
        guidance.push(Guidance::new(
            GuidanceCode::ProfileInterview,
            "Interview rules: tell the person what you found in one message and ask about at most three topics at a time, one question at a time, starting with the ones tied to the job. Write only what the person says: no invented facts, numbers or technologies. Show the wording and get an OK in the chat before calling a suggest tool, and pass the application_id so the suggestions arrive in the same batch as the draft. If the person skips a topic, drop it. The person confirms everything in Apply Nook > Notificações.",
        ));
        Ok(ProfileReview {
            completeness: Completeness {
                experiences: p.experiences.len(),
                projects: p.projects.len(),
                education: p.education.len(),
                skills: p.skills.len(),
                languages: p.languages.len(),
                certifications: p.certifications.len(),
                volunteer: p.volunteer.len(),
            },
            opportunities: found,
            total_opportunities: total,
            guidance,
        })
    }
}
