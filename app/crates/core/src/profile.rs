//! The professional profile (one per installation): identity, experiences, education,
//! projects, skills with aliases and evidence, links, languages, certifications and
//! volunteer work.
//!
//! Every item has a stable id and a `revision` counter bumped whenever its content
//! changes. Resume revisions record the revision of each source they use; changing or
//! deleting a used item withdraws the approvals that used it (unused items do not).

use crate::db::{Ctx, Store};
use crate::error::{CoreError, Result};
use crate::events::InvalidationReason;
use crate::model::{Lang, Origin, YearMonth};
use crate::str_enum;
use crate::util::{clean_opt, new_id, query_opt, query_vec, required, to_json, ts, RowExt};
use chrono::NaiveDate;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// Id of the identity record (there is only one).
pub const IDENTITY_ID: &str = "identity";

str_enum! {
    /// Kind of profile item referenced by resumes, evidence and suggestions.
    pub enum ProfileItemKind {
        Identity => "identity",
        Experience => "experience",
        Education => "education",
        Project => "project",
        Skill => "skill",
        Link => "link",
        Language => "language",
        Certification => "certification",
        Volunteer => "volunteer",
    }
}

impl ProfileItemKind {
    fn table(self) -> &'static str {
        match self {
            ProfileItemKind::Identity => "profile_identity",
            ProfileItemKind::Experience => "experiences",
            ProfileItemKind::Education => "education",
            ProfileItemKind::Project => "projects",
            ProfileItemKind::Skill => "skills",
            ProfileItemKind::Link => "links",
            ProfileItemKind::Language => "languages",
            ProfileItemKind::Certification => "certifications",
            ProfileItemKind::Volunteer => "volunteer",
        }
    }
}

/// Stable reference to a profile item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SourceRef {
    pub kind: ProfileItemKind,
    pub id: String,
}

impl SourceRef {
    /// Builds a reference.
    pub fn new(kind: ProfileItemKind, id: impl Into<String>) -> Self {
        SourceRef { kind, id: id.into() }
    }
}

str_enum! {
    /// Education status.
    pub enum EducationStatus {
        Completed => "completed",
        InProgress => "in_progress",
        Paused => "paused",
        Incomplete => "incomplete",
    }
}

str_enum! {
    /// Type of education. `Other` comes with the person's own text (`level_other`).
    pub enum EducationLevel {
        Elementary => "elementary",
        HighSchool => "high_school",
        Technical => "technical",
        Undergraduate => "undergraduate",
        Postgraduate => "postgraduate",
        Masters => "masters",
        Doctorate => "doctorate",
        ShortCourse => "short_course",
        Other => "other",
    }
}

/// Result of [`Store::add_skills`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AddSkillsOutcome {
    pub added: Vec<Skill>,
    /// Pasted names the profile already had.
    pub existing: Vec<String>,
}

/// Splits a pasted list into skill names: one per line, or separated by commas, semicolons,
/// tabs, "|" or "•". Commas inside parentheses stay, list marks ("- ", "1. ") are removed and
/// repeated names are kept once (ignoring case). "CI/CD", "C++" and ".NET" are preserved.
pub fn parse_skill_list(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        let mut depth = 0_u32;
        let parts = line.split(|c: char| {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            matches!(c, ';' | '\t' | '|' | '•') || (c == ',' && depth == 0)
        });
        for part in parts {
            let name = strip_list_mark(part.trim()).trim_end_matches('.').trim();
            if !name.is_empty() && !names.iter().any(|n| n.to_lowercase() == name.to_lowercase()) {
                names.push(name.to_owned());
            }
        }
    }
    names
}

fn strip_list_mark(text: &str) -> &str {
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() < text.len() {
        // "1. React", "2) Vue"; "3D" and "5S" are names.
        return rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")).map_or(text, str::trim);
    }
    ["- ", "* ", "– ", "— ", "· "].iter().find_map(|m| text.strip_prefix(m)).map_or(text, str::trim)
}

/// Type of education to show: the preset name in `lang`, or the person's text for `Other`.
pub fn education_level_text(level: Option<EducationLevel>, other: Option<&str>, lang: Lang) -> Option<String> {
    use EducationLevel::*;
    let (pt, en) = match level? {
        Elementary => ("Ensino fundamental", "Elementary school"),
        HighSchool => ("Ensino médio", "High school"),
        Technical => ("Ensino técnico", "Technical education"),
        Undergraduate => ("Ensino superior", "Higher education"),
        Postgraduate => ("Pós-graduação", "Postgraduate"),
        Masters => ("Mestrado", "Master's degree"),
        Doctorate => ("Doutorado", "Doctorate"),
        ShortCourse => ("Curso livre", "Short course"),
        Other => return other.map(str::to_owned),
    };
    Some(if lang == Lang::PtBr { pt } else { en }.to_owned())
}

str_enum! {
    /// Type of a profile link.
    pub enum LinkType {
        ProfessionalProfile => "professional_profile",
        CodeRepository => "code_repository",
        Portfolio => "portfolio",
        Publication => "publication",
        AcademicCv => "academic_cv",
        Other => "other",
    }
}

str_enum! {
    /// Proficiency in a spoken language.
    pub enum LanguageLevel {
        Basic => "basic",
        Intermediate => "intermediate",
        Advanced => "advanced",
        Fluent => "fluent",
        Native => "native",
    }
}

/// Identification and contact (always shown above the tabs).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Identity {
    pub display_name: String,
    pub headline: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub location: Option<String>,
    pub revision: i64,
}

/// Input for [`Store::update_identity`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IdentityInput {
    pub display_name: String,
    pub headline: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub location: Option<String>,
}

/// A professional experience.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Experience {
    pub id: String,
    pub role: String,
    pub org: String,
    /// Location or work mode ("São Paulo · Híbrido").
    pub location: Option<String>,
    pub start: YearMonth,
    /// `None` when `current`.
    pub end: Option<YearMonth>,
    pub current: bool,
    /// Activities and achievements, one per line.
    pub bullets: Vec<String>,
    /// Skills demonstrated here (evidence links).
    pub skill_ids: Vec<String>,
    pub revision: i64,
}

/// Input for experiences.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExperienceInput {
    pub role: String,
    pub org: String,
    pub location: Option<String>,
    pub start: Option<YearMonth>,
    pub end: Option<YearMonth>,
    pub current: bool,
    pub bullets: Vec<String>,
    pub skill_ids: Vec<String>,
}

/// Education entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Education {
    pub id: String,
    pub course: String,
    pub institution: String,
    pub start_year: Option<i32>,
    /// Conclusion (or expected) year.
    pub end_year: Option<i32>,
    pub status: Option<EducationStatus>,
    pub level: Option<EducationLevel>,
    /// The person's own text when `level` is `Other`.
    pub level_other: Option<String>,
    pub revision: i64,
}

/// Input for education entries.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EducationInput {
    pub course: String,
    pub institution: String,
    pub start_year: Option<i32>,
    pub end_year: Option<i32>,
    pub status: Option<EducationStatus>,
    pub level: Option<EducationLevel>,
    /// Required when `level` is `Other`, ignored otherwise.
    pub level_other: Option<String>,
}

impl EducationInput {
    fn other_text(&self) -> Result<Option<String>> {
        match self.level {
            Some(EducationLevel::Other) => Ok(Some(required(self.level_other.as_deref().unwrap_or_default(), "level_other")?)),
            _ => Ok(None),
        }
    }
}

/// Project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub context: Option<String>,
    /// Year or period as typed ("2024", "2023–2024").
    pub period: Option<String>,
    /// Description and contribution.
    pub description: Option<String>,
    pub link: Option<String>,
    pub skill_ids: Vec<String>,
    pub revision: i64,
}

/// Input for projects.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectInput {
    pub name: String,
    pub context: Option<String>,
    pub period: Option<String>,
    pub description: Option<String>,
    pub link: Option<String>,
    pub skill_ids: Vec<String>,
}

/// Skill (no category): preferred name, aliases and evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub experience_ids: Vec<String>,
    pub project_ids: Vec<String>,
    pub revision: i64,
}

impl Skill {
    /// Number of evidence links ("2 evidências · 1 experiência · 1 projeto").
    pub fn evidence_count(&self) -> usize {
        self.experience_ids.len() + self.project_ids.len()
    }

    /// True when `text` equals the name or an alias, ignoring case.
    pub fn answers_to(&self, text: &str) -> bool {
        let t = text.trim().to_lowercase();
        self.name.to_lowercase() == t || self.aliases.iter().any(|a| a.to_lowercase() == t)
    }
}

/// Input for skills.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SkillInput {
    pub name: String,
    pub aliases: Vec<String>,
    pub experience_ids: Vec<String>,
    pub project_ids: Vec<String>,
}

/// Link or publication.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub link_type: LinkType,
    pub title: String,
    pub url: String,
    pub note: Option<String>,
    pub revision: i64,
}

/// Input for links.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinkInput {
    pub link_type: LinkType,
    pub title: String,
    pub url: String,
    pub note: Option<String>,
}

/// Spoken language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LanguageItem {
    pub id: String,
    pub name: String,
    pub level: Option<LanguageLevel>,
    pub revision: i64,
}

/// Input for languages.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LanguageInput {
    pub name: String,
    pub level: Option<LanguageLevel>,
}

/// Certification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Certification {
    pub id: String,
    pub name: String,
    pub issuer: Option<String>,
    pub year: Option<i32>,
    pub url: Option<String>,
    pub revision: i64,
}

/// Input for certifications.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CertificationInput {
    pub name: String,
    pub issuer: Option<String>,
    pub year: Option<i32>,
    pub url: Option<String>,
}

/// Volunteer work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Volunteer {
    pub id: String,
    pub role: String,
    pub org: Option<String>,
    pub period: Option<String>,
    pub revision: i64,
}

/// Input for volunteer work.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VolunteerInput {
    pub role: String,
    pub org: Option<String>,
    pub period: Option<String>,
}

/// The whole profile.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub identity: Identity,
    /// Current first, then by start date descending.
    pub experiences: Vec<Experience>,
    pub education: Vec<Education>,
    pub projects: Vec<Project>,
    pub skills: Vec<Skill>,
    pub links: Vec<Link>,
    pub languages: Vec<LanguageItem>,
    pub certifications: Vec<Certification>,
    pub volunteer: Vec<Volunteer>,
}

impl Profile {
    /// Experience by id.
    pub fn experience(&self, id: &str) -> Option<&Experience> {
        self.experiences.iter().find(|e| e.id == id)
    }
    /// Project by id.
    pub fn project(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|e| e.id == id)
    }
    /// Skill by id.
    pub fn skill(&self, id: &str) -> Option<&Skill> {
        self.skills.iter().find(|e| e.id == id)
    }
    /// Skill whose name or alias equals `text` (case-insensitive).
    pub fn skill_named(&self, text: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.answers_to(text))
    }
    /// Current revision of a referenced item, `None` if it no longer exists.
    pub fn revision_of(&self, source: &SourceRef) -> Option<i64> {
        let id = source.id.as_str();
        match source.kind {
            ProfileItemKind::Identity => Some(self.identity.revision),
            ProfileItemKind::Experience => self.experience(id).map(|x| x.revision),
            ProfileItemKind::Education => self.education.iter().find(|x| x.id == id).map(|x| x.revision),
            ProfileItemKind::Project => self.project(id).map(|x| x.revision),
            ProfileItemKind::Skill => self.skill(id).map(|x| x.revision),
            ProfileItemKind::Link => self.links.iter().find(|x| x.id == id).map(|x| x.revision),
            ProfileItemKind::Language => self.languages.iter().find(|x| x.id == id).map(|x| x.revision),
            ProfileItemKind::Certification => {
                self.certifications.iter().find(|x| x.id == id).map(|x| x.revision)
            }
            ProfileItemKind::Volunteer => self.volunteer.iter().find(|x| x.id == id).map(|x| x.revision),
        }
    }
    /// Skill vocabulary (names + aliases) for the comparator.
    pub fn vocab(&self) -> Vec<apply_nook_ats::SkillVocab> {
        self.skills
            .iter()
            .map(|s| apply_nook_ats::SkillVocab {
                name: s.name.clone(),
                aliases: s.aliases.clone(),
            })
            .collect()
    }
    /// Preferred names of all confirmed skills.
    pub fn skill_names(&self) -> Vec<String> {
        self.skills.iter().map(|s| s.name.clone()).collect()
    }
}

/// Duration of an experience in whole years and months.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceDuration {
    pub years: u32,
    pub months: u32,
}

/// Duration from start to end (inclusive months), or to the current month when `current`.
pub fn experience_duration(exp: &Experience, today: NaiveDate) -> ExperienceDuration {
    let end = if exp.current {
        YearMonth::of(today)
    } else {
        exp.end.unwrap_or_else(|| YearMonth::of(today))
    };
    let total = exp.start.months_through(end).max(0) as u32;
    ExperienceDuration {
        years: total / 12,
        months: total % 12,
    }
}

// ---------------------------------------------------------------------------
// Loading

fn ids_for(ctx: &Ctx<'_>, sql: &str, id: &str) -> Result<Vec<String>> {
    query_vec(ctx, sql, [id], |r| Ok(r.get::<_, String>(0)?))
}

pub(crate) fn identity(ctx: &Ctx<'_>) -> Result<Identity> {
    query_opt(ctx, "SELECT * FROM profile_identity WHERE id = ?1", [IDENTITY_ID], |r| {
        Ok(Identity {
            display_name: r.get("display_name")?,
            headline: r.get("headline")?,
            email: r.get("email")?,
            phone: r.get("phone")?,
            location: r.get("location")?,
            revision: r.get("revision")?,
        })
    })
    .map(Option::unwrap_or_default)
}

fn experiences(ctx: &Ctx<'_>) -> Result<Vec<Experience>> {
    let mut list = query_vec(ctx, "SELECT * FROM experiences ORDER BY position", [], |r| {
        Ok(Experience {
            id: r.get("id")?,
            role: r.get("role")?,
            org: r.get("org")?,
            location: r.get("location")?,
            start: r.get::<_, String>("start_month")?.parse()?,
            end: r
                .get::<_, Option<String>>("end_month")?
                .map(|s| s.parse())
                .transpose()?,
            current: r.flag("current")?,
            bullets: r.json("bullets")?,
            skill_ids: Vec::new(),
            revision: r.get("revision")?,
        })
    })?;
    for e in &mut list {
        e.skill_ids = ids_for(
            ctx,
            "SELECT es.skill_id FROM experience_skills es JOIN skills s ON s.id = es.skill_id
             WHERE es.experience_id = ?1 ORDER BY s.position",
            &e.id,
        )?;
    }
    list.sort_by(|a, b| (b.current, b.start).cmp(&(a.current, a.start)));
    Ok(list)
}

fn education(ctx: &Ctx<'_>) -> Result<Vec<Education>> {
    let mut list = query_vec(ctx, "SELECT * FROM education ORDER BY position", [], |r| {
        Ok(Education {
            id: r.get("id")?,
            course: r.get("course")?,
            institution: r.get("institution")?,
            start_year: r.get("start_year")?,
            end_year: r.get("end_year")?,
            status: r.get("status")?,
            level: r.get("level")?,
            level_other: r.get("level_other")?,
            revision: r.get("revision")?,
        })
    })?;
    list.sort_by_key(|e| std::cmp::Reverse(e.end_year.or(e.start_year)));
    Ok(list)
}

fn projects(ctx: &Ctx<'_>) -> Result<Vec<Project>> {
    let mut list = query_vec(ctx, "SELECT * FROM projects ORDER BY position", [], |r| {
        Ok(Project {
            id: r.get("id")?,
            name: r.get("name")?,
            context: r.get("context")?,
            period: r.get("period")?,
            description: r.get("description")?,
            link: r.get("link")?,
            skill_ids: Vec::new(),
            revision: r.get("revision")?,
        })
    })?;
    for p in &mut list {
        p.skill_ids = ids_for(
            ctx,
            "SELECT ps.skill_id FROM project_skills ps JOIN skills s ON s.id = ps.skill_id
             WHERE ps.project_id = ?1 ORDER BY s.position",
            &p.id,
        )?;
    }
    Ok(list)
}

fn skills(ctx: &Ctx<'_>) -> Result<Vec<Skill>> {
    let mut list = query_vec(ctx, "SELECT * FROM skills ORDER BY position", [], |r| {
        Ok(Skill {
            id: r.get("id")?,
            name: r.get("name")?,
            aliases: r.json("aliases")?,
            experience_ids: Vec::new(),
            project_ids: Vec::new(),
            revision: r.get("revision")?,
        })
    })?;
    for s in &mut list {
        s.experience_ids = ids_for(
            ctx,
            "SELECT experience_id FROM experience_skills WHERE skill_id = ?1",
            &s.id,
        )?;
        s.project_ids = ids_for(ctx, "SELECT project_id FROM project_skills WHERE skill_id = ?1", &s.id)?;
    }
    Ok(list)
}

pub(crate) fn load(ctx: &Ctx<'_>) -> Result<Profile> {
    Ok(Profile {
        identity: identity(ctx)?,
        experiences: experiences(ctx)?,
        education: education(ctx)?,
        projects: projects(ctx)?,
        skills: skills(ctx)?,
        links: query_vec(ctx, "SELECT * FROM links ORDER BY position", [], |r| {
            Ok(Link {
                id: r.get("id")?,
                link_type: r.get("link_type")?,
                title: r.get("title")?,
                url: r.get("url")?,
                note: r.get("note")?,
                revision: r.get("revision")?,
            })
        })?,
        languages: query_vec(ctx, "SELECT * FROM languages ORDER BY position", [], |r| {
            Ok(LanguageItem {
                id: r.get("id")?,
                name: r.get("name")?,
                level: r.get("level")?,
                revision: r.get("revision")?,
            })
        })?,
        certifications: query_vec(ctx, "SELECT * FROM certifications ORDER BY position", [], |r| {
            Ok(Certification {
                id: r.get("id")?,
                name: r.get("name")?,
                issuer: r.get("issuer")?,
                year: r.get("year")?,
                url: r.get("url")?,
                revision: r.get("revision")?,
            })
        })?,
        volunteer: query_vec(ctx, "SELECT * FROM volunteer ORDER BY position", [], |r| {
            Ok(Volunteer {
                id: r.get("id")?,
                role: r.get("role")?,
                org: r.get("org")?,
                period: r.get("period")?,
                revision: r.get("revision")?,
            })
        })?,
    })
}

// ---------------------------------------------------------------------------
// Writing helpers

fn next_position(ctx: &Ctx<'_>, kind: ProfileItemKind) -> Result<i64> {
    Ok(ctx.query_row(
        &format!("SELECT COALESCE(MAX(position), 0) + 1 FROM {}", kind.table()),
        [],
        |r| r.get(0),
    )?)
}

fn current_revision(ctx: &Ctx<'_>, source: &SourceRef) -> Result<i64> {
    query_opt(
        ctx,
        &format!("SELECT revision FROM {} WHERE id = ?1", source.kind.table()),
        [&source.id],
        |r| Ok(r.get::<_, i64>(0)?),
    )?
    .ok_or_else(|| CoreError::not_found("profile item", source.id.clone()))
}

fn check_revision(ctx: &Ctx<'_>, source: &SourceRef, expected: Option<i64>) -> Result<i64> {
    let current = current_revision(ctx, source)?;
    match expected {
        Some(e) if e != current => Err(CoreError::Conflict {
            entity: "profile item",
            id: source.id.clone(),
            expected: e,
            current,
        }),
        _ => Ok(current),
    }
}

/// Bumps the revision of a changed item and withdraws approvals that used it.
fn bump(ctx: &Ctx<'_>, source: &SourceRef) -> Result<()> {
    ctx.execute(
        &format!(
            "UPDATE {} SET revision = revision + 1, updated_at = ?2 WHERE id = ?1",
            source.kind.table()
        ),
        params![source.id, ts(ctx.now())],
    )?;
    crate::resumes::invalidate_approvals_using(
        ctx,
        source,
        InvalidationReason::ProfileItemChanged,
        &Origin::Ui,
    )?;
    Ok(())
}

fn delete_item(ctx: &Ctx<'_>, source: &SourceRef) -> Result<()> {
    current_revision(ctx, source)?;
    crate::resumes::invalidate_approvals_using(
        ctx,
        source,
        InvalidationReason::ProfileItemDeleted,
        &Origin::Ui,
    )?;
    ctx.execute(
        &format!("DELETE FROM {} WHERE id = ?1", source.kind.table()),
        [&source.id],
    )?;
    Ok(())
}

fn dedup_lines(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect()
}

fn unique(ids: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    ids.iter().filter(|i| seen.insert((*i).clone())).cloned().collect()
}

fn ensure_exist(ctx: &Ctx<'_>, kind: ProfileItemKind, ids: &[String]) -> Result<()> {
    for id in ids {
        current_revision(ctx, &SourceRef::new(kind, id.clone()))?;
    }
    Ok(())
}

/// Replaces the skill links of an experience or project.
fn set_item_skills(ctx: &Ctx<'_>, kind: ProfileItemKind, item_id: &str, skill_ids: &[String]) -> Result<()> {
    ensure_exist(ctx, ProfileItemKind::Skill, skill_ids)?;
    let (table, col) = link_table(kind);
    ctx.execute(&format!("DELETE FROM {table} WHERE {col} = ?1"), [item_id])?;
    for sid in unique(skill_ids) {
        ctx.execute(
            &format!("INSERT INTO {table} ({col}, skill_id) VALUES (?1, ?2)"),
            params![item_id, sid],
        )?;
    }
    Ok(())
}

fn link_table(kind: ProfileItemKind) -> (&'static str, &'static str) {
    match kind {
        ProfileItemKind::Project => ("project_skills", "project_id"),
        _ => ("experience_skills", "experience_id"),
    }
}

fn validate_experience(input: &ExperienceInput) -> Result<(String, String, YearMonth, Option<YearMonth>)> {
    let role = required(&input.role, "role")?;
    let org = required(&input.org, "org")?;
    let start = input.start.ok_or_else(|| CoreError::required("start"))?;
    let end = if input.current { None } else { input.end };
    if let Some(e) = end {
        if e < start {
            return Err(CoreError::invalid("end"));
        }
    }
    Ok((role, org, start, end))
}

/// Checks that none of `names` belongs to another skill; returns the lower-cased keys.
fn check_skill_names(ctx: &Ctx<'_>, names: &[String], own_id: Option<&str>) -> Result<Vec<String>> {
    let mut keys = Vec::new();
    for name in names {
        let key = name.trim().to_lowercase();
        if key.is_empty() || keys.contains(&key) {
            continue;
        }
        let owner: Option<(String, String)> = query_opt(
            ctx,
            "SELECT s.id, s.name FROM skill_names n JOIN skills s ON s.id = n.skill_id WHERE n.name_key = ?1",
            [&key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if let Some((existing_id, existing_name)) = owner {
            if Some(existing_id.as_str()) != own_id {
                return Err(CoreError::NameTaken {
                    name: name.trim().to_owned(),
                    existing_id,
                    existing_name,
                });
            }
        }
        keys.push(key);
    }
    Ok(keys)
}

fn write_skill_names(ctx: &Ctx<'_>, skill_id: &str, keys: &[String]) -> Result<()> {
    ctx.execute("DELETE FROM skill_names WHERE skill_id = ?1", [skill_id])?;
    for k in keys {
        ctx.execute(
            "INSERT INTO skill_names (name_key, skill_id) VALUES (?1, ?2)",
            params![k, skill_id],
        )?;
    }
    Ok(())
}

fn clean_aliases(name: &str, aliases: &[String]) -> Vec<String> {
    let mut seen = vec![name.to_lowercase()];
    let mut out = Vec::new();
    for a in aliases {
        let t = a.trim();
        if !t.is_empty() && !seen.contains(&t.to_lowercase()) {
            seen.push(t.to_lowercase());
            out.push(t.to_owned());
        }
    }
    out
}

fn set_skill_evidence(ctx: &Ctx<'_>, skill_id: &str, input: &SkillInput) -> Result<()> {
    ensure_exist(ctx, ProfileItemKind::Experience, &input.experience_ids)?;
    ensure_exist(ctx, ProfileItemKind::Project, &input.project_ids)?;
    ctx.execute("DELETE FROM experience_skills WHERE skill_id = ?1", [skill_id])?;
    ctx.execute("DELETE FROM project_skills WHERE skill_id = ?1", [skill_id])?;
    for e in unique(&input.experience_ids) {
        ctx.execute(
            "INSERT INTO experience_skills (experience_id, skill_id) VALUES (?1, ?2)",
            params![e, skill_id],
        )?;
    }
    for p in unique(&input.project_ids) {
        ctx.execute(
            "INSERT INTO project_skills (project_id, skill_id) VALUES (?1, ?2)",
            params![p, skill_id],
        )?;
    }
    Ok(())
}

/// Adds a project inside a transaction (name required).
pub(crate) fn add_project_in(ctx: &Ctx<'_>, input: ProjectInput) -> Result<Project> {
    let id = new_id();
    ctx.execute(
        "INSERT INTO projects (id, name, context, period, description, link, position,
             created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![
            id,
            required(&input.name, "name")?,
            clean_opt(input.context.clone()),
            clean_opt(input.period.clone()),
            clean_opt(input.description.clone()),
            clean_opt(input.link.clone()),
            next_position(ctx, ProfileItemKind::Project)?,
            ts(ctx.now())
        ],
    )?;
    set_item_skills(ctx, ProfileItemKind::Project, &id, &input.skill_ids)?;
    find_project(ctx, &id)
}

/// Appends bullets to an experience and links more skills to it (existing links are kept).
/// A bullet already there is skipped. The revision is bumped only when something changed, which
/// withdraws the approval of resumes that use the experience (like any edit of a used fact).
pub(crate) fn add_bullets_in(ctx: &Ctx<'_>, experience_id: &str, bullets: &[String], skill_ids: &[String]) -> Result<Experience> {
    let source = SourceRef::new(ProfileItemKind::Experience, experience_id);
    let before = find_experience(ctx, experience_id)?;
    let mut merged = before.bullets.clone();
    for b in dedup_lines(bullets.to_vec()) {
        let words = |line: &str| crate::markdown::activity_line(line).1.to_lowercase();
        if !merged.iter().any(|m| words(m) == words(&b)) {
            merged.push(b);
        }
    }
    let mut skills = before.skill_ids.clone();
    for s in skill_ids {
        if !skills.contains(s) {
            skills.push(s.clone());
        }
    }
    if merged == before.bullets && sorted(&skills) == sorted(&before.skill_ids) {
        return Ok(before);
    }
    ctx.execute("UPDATE experiences SET bullets = ?2 WHERE id = ?1", params![experience_id, to_json(&merged)?])?;
    set_item_skills(ctx, ProfileItemKind::Experience, experience_id, &skills)?;
    bump(ctx, &source)?;
    find_experience(ctx, experience_id)
}

pub(crate) fn add_skill_in(ctx: &Ctx<'_>, input: SkillInput) -> Result<Skill> {
    let name = required(&input.name, "name")?;
    let aliases = clean_aliases(&name, &input.aliases);
    let mut all_names = vec![name.clone()];
    all_names.extend(aliases.iter().cloned());
    let keys = check_skill_names(ctx, &all_names, None)?;
    let id = new_id();
    let now = ts(ctx.now());
    ctx.execute(
        "INSERT INTO skills (id, name, aliases, position, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, name, to_json(&aliases)?, next_position(ctx, ProfileItemKind::Skill)?, now],
    )?;
    write_skill_names(ctx, &id, &keys)?;
    set_skill_evidence(ctx, &id, &input)?;
    get_skill(ctx, &id)
}

/// Adds other names to a skill, leaving out the ones it already has or that belong to
/// another skill. Returns the names added.
pub(crate) fn add_aliases_in(ctx: &Ctx<'_>, skill_id: &str, aliases: &[String]) -> Result<Vec<String>> {
    let skill = get_skill(ctx, skill_id)?;
    let mut all = skill.aliases.clone();
    let mut added = Vec::new();
    for alias in clean_aliases(&skill.name, aliases) {
        let key = alias.to_lowercase();
        let taken: bool = ctx.query_row("SELECT EXISTS (SELECT 1 FROM skill_names WHERE name_key = ?1)", [&key], |r| r.get(0))?;
        if !taken {
            ctx.execute("INSERT INTO skill_names (name_key, skill_id) VALUES (?1, ?2)", params![key, skill_id])?;
            all.push(alias.clone());
            added.push(alias);
        }
    }
    if !added.is_empty() {
        ctx.execute("UPDATE skills SET aliases = ?2, updated_at = ?3 WHERE id = ?1", params![skill_id, to_json(&all)?, ts(ctx.now())])?;
    }
    Ok(added)
}

pub(crate) fn get_skill(ctx: &Ctx<'_>, id: &str) -> Result<Skill> {
    skills(ctx)?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| CoreError::not_found("skill", id))
}

/// Adds `source` (experience or project) as evidence of `skill_id`.
pub(crate) fn link_evidence_in(ctx: &Ctx<'_>, skill_id: &str, source: &SourceRef) -> Result<Skill> {
    let skill = get_skill(ctx, skill_id)?;
    let mut ids = match source.kind {
        ProfileItemKind::Experience => skill.experience_ids.clone(),
        ProfileItemKind::Project => skill.project_ids.clone(),
        _ => return Err(CoreError::invalid("source")),
    };
    current_revision(ctx, source)?;
    if !ids.contains(&source.id) {
        ids.push(source.id.clone());
    }
    let mut input = SkillInput {
        name: skill.name.clone(),
        aliases: skill.aliases.clone(),
        experience_ids: skill.experience_ids.clone(),
        project_ids: skill.project_ids.clone(),
    };
    match source.kind {
        ProfileItemKind::Experience => input.experience_ids = ids,
        _ => input.project_ids = ids,
    }
    set_skill_evidence(ctx, skill_id, &input)?;
    get_skill(ctx, skill_id)
}

impl Store {
    /// The whole profile.
    pub fn get_profile(&self) -> Result<Profile> {
        self.read(load)
    }

    /// Updates identification and contact (display name required).
    pub fn update_identity(&self, input: IdentityInput, expected_revision: Option<i64>) -> Result<Identity> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Identity, IDENTITY_ID);
            check_revision(ctx, &source, expected_revision)?;
            let before = identity(ctx)?;
            let after = Identity {
                display_name: required(&input.display_name, "display_name")?,
                headline: clean_opt(input.headline),
                email: clean_opt(input.email),
                phone: clean_opt(input.phone),
                location: clean_opt(input.location),
                revision: before.revision,
            };
            if after == before {
                return Ok(before);
            }
            ctx.execute(
                "UPDATE profile_identity SET display_name = ?2, headline = ?3, email = ?4, phone = ?5,
                     location = ?6 WHERE id = ?1",
                params![IDENTITY_ID, after.display_name, after.headline, after.email, after.phone, after.location],
            )?;
            bump(ctx, &source)?;
            identity(ctx)
        })
    }

    /// Adds an experience (role, org and start required).
    pub fn add_experience(&self, input: ExperienceInput) -> Result<Experience> {
        self.write(|ctx| {
            let (role, org, start, end) = validate_experience(&input)?;
            let id = new_id();
            let now = ts(ctx.now());
            ctx.execute(
                "INSERT INTO experiences (id, role, org, location, start_month, end_month, current,
                     bullets, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                params![
                    id,
                    role,
                    org,
                    clean_opt(input.location.clone()),
                    start.to_string(),
                    end.map(|e| e.to_string()),
                    input.current,
                    to_json(&dedup_lines(input.bullets.clone()))?,
                    next_position(ctx, ProfileItemKind::Experience)?,
                    now
                ],
            )?;
            set_item_skills(ctx, ProfileItemKind::Experience, &id, &input.skill_ids)?;
            find_experience(ctx, &id)
        })
    }

    /// Edits an experience. The revision is bumped only when its content changed.
    pub fn update_experience(
        &self,
        id: &str,
        input: ExperienceInput,
        expected_revision: Option<i64>,
    ) -> Result<Experience> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Experience, id);
            check_revision(ctx, &source, expected_revision)?;
            let before = find_experience(ctx, id)?;
            let (role, org, start, end) = validate_experience(&input)?;
            let location = clean_opt(input.location.clone());
            let bullets = dedup_lines(input.bullets.clone());
            ctx.execute(
                "UPDATE experiences SET role = ?2, org = ?3, location = ?4, start_month = ?5,
                     end_month = ?6, current = ?7, bullets = ?8 WHERE id = ?1",
                params![
                    id,
                    role,
                    org,
                    location,
                    start.to_string(),
                    end.map(|e| e.to_string()),
                    input.current,
                    to_json(&bullets)?
                ],
            )?;
            set_item_skills(ctx, ProfileItemKind::Experience, id, &input.skill_ids)?;
            let after = find_experience(ctx, id)?;
            if (&before.role, &before.org, &before.location, before.start, before.end, before.current, &before.bullets)
                != (&after.role, &after.org, &after.location, after.start, after.end, after.current, &after.bullets)
                || sorted(&before.skill_ids) != sorted(&after.skill_ids)
            {
                bump(ctx, &source)?;
            }
            find_experience(ctx, id)
        })
    }

    /// Adds an education entry (course and institution required).
    pub fn add_education(&self, input: EducationInput) -> Result<Education> {
        self.write(|ctx| {
            let id = new_id();
            ctx.execute(
                "INSERT INTO education (id, course, institution, start_year, end_year, status, position,
                     created_at, updated_at, level, level_other)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, ?10)",
                params![
                    id,
                    required(&input.course, "course")?,
                    required(&input.institution, "institution")?,
                    input.start_year,
                    input.end_year,
                    input.status,
                    next_position(ctx, ProfileItemKind::Education)?,
                    ts(ctx.now()),
                    input.level,
                    input.other_text()?
                ],
            )?;
            find_education(ctx, &id)
        })
    }

    /// Edits an education entry.
    pub fn update_education(
        &self,
        id: &str,
        input: EducationInput,
        expected_revision: Option<i64>,
    ) -> Result<Education> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Education, id);
            check_revision(ctx, &source, expected_revision)?;
            let before = find_education(ctx, id)?;
            ctx.execute(
                "UPDATE education SET course = ?2, institution = ?3, start_year = ?4, end_year = ?5,
                     status = ?6, level = ?7, level_other = ?8 WHERE id = ?1",
                params![
                    id,
                    required(&input.course, "course")?,
                    required(&input.institution, "institution")?,
                    input.start_year,
                    input.end_year,
                    input.status,
                    input.level,
                    input.other_text()?
                ],
            )?;
            let after = find_education(ctx, id)?;
            if before != after {
                bump(ctx, &source)?;
            }
            find_education(ctx, id)
        })
    }

    /// Adds a project (name required).
    pub fn add_project(&self, input: ProjectInput) -> Result<Project> {
        self.write(|ctx| add_project_in(ctx, input))
    }

    /// Edits a project.
    pub fn update_project(&self, id: &str, input: ProjectInput, expected_revision: Option<i64>) -> Result<Project> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Project, id);
            check_revision(ctx, &source, expected_revision)?;
            let before = find_project(ctx, id)?;
            ctx.execute(
                "UPDATE projects SET name = ?2, context = ?3, period = ?4, description = ?5, link = ?6
                 WHERE id = ?1",
                params![
                    id,
                    required(&input.name, "name")?,
                    clean_opt(input.context.clone()),
                    clean_opt(input.period.clone()),
                    clean_opt(input.description.clone()),
                    clean_opt(input.link.clone())
                ],
            )?;
            set_item_skills(ctx, ProfileItemKind::Project, id, &input.skill_ids)?;
            let mut after = find_project(ctx, id)?;
            after.skill_ids = sorted(&after.skill_ids);
            let mut b = before.clone();
            b.skill_ids = sorted(&b.skill_ids);
            if b != after {
                bump(ctx, &source)?;
            }
            find_project(ctx, id)
        })
    }

    /// Adds a skill. The name and aliases must not be used by another skill
    /// (case-insensitive), otherwise [`CoreError::NameTaken`] names the existing skill.
    pub fn add_skill(&self, input: SkillInput) -> Result<Skill> {
        self.write(|ctx| add_skill_in(ctx, input))
    }

    /// Adds a list of skills at once (see [`parse_skill_list`]). Names that already exist, as
    /// a name or as another name of a skill, are left as they are and reported.
    pub fn add_skills(&self, names: &[String]) -> Result<AddSkillsOutcome> {
        self.write(|ctx| {
            let mut out = AddSkillsOutcome::default();
            for name in names.iter().filter(|n| !n.trim().is_empty()) {
                match add_skill_in(ctx, SkillInput { name: name.clone(), ..Default::default() }) {
                    Ok(skill) => out.added.push(skill),
                    Err(CoreError::NameTaken { .. }) => out.existing.push(name.trim().to_owned()),
                    Err(e) => return Err(e),
                }
            }
            Ok(out)
        })
    }

    /// Edits a skill (name, aliases and evidence links in both directions).
    pub fn update_skill(&self, id: &str, input: SkillInput, expected_revision: Option<i64>) -> Result<Skill> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Skill, id);
            check_revision(ctx, &source, expected_revision)?;
            let before = get_skill(ctx, id)?;
            let name = required(&input.name, "name")?;
            let aliases = clean_aliases(&name, &input.aliases);
            let mut all_names = vec![name.clone()];
            all_names.extend(aliases.iter().cloned());
            let keys = check_skill_names(ctx, &all_names, Some(id))?;
            ctx.execute(
                "UPDATE skills SET name = ?2, aliases = ?3 WHERE id = ?1",
                params![id, name, to_json(&aliases)?],
            )?;
            write_skill_names(ctx, id, &keys)?;
            set_skill_evidence(ctx, id, &input)?;
            // Other names never appear in a resume: changing only them keeps the approvals.
            if before.name != name {
                bump(ctx, &source)?;
            }
            get_skill(ctx, id)
        })
    }

    /// Finds the skill whose name or alias equals `name` (case-insensitive).
    pub fn find_skill_by_name(&self, name: &str) -> Result<Option<Skill>> {
        self.read(|ctx| {
            let owner: Option<String> = query_opt(
                ctx,
                "SELECT skill_id FROM skill_names WHERE name_key = ?1",
                [name.trim().to_lowercase()],
                |r| Ok(r.get(0)?),
            )?;
            owner.map(|id| get_skill(ctx, &id)).transpose()
        })
    }

    /// Links an experience or project as evidence of a skill (both directions).
    pub fn link_skill_evidence(&self, skill_id: &str, source: &SourceRef) -> Result<Skill> {
        self.write(|ctx| link_evidence_in(ctx, skill_id, source))
    }

    /// Adds a link (title and URL required).
    pub fn add_link(&self, input: LinkInput) -> Result<Link> {
        self.write(|ctx| {
            let id = new_id();
            ctx.execute(
                "INSERT INTO links (id, link_type, title, url, note, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![
                    id,
                    input.link_type,
                    required(&input.title, "title")?,
                    required(&input.url, "url")?,
                    clean_opt(input.note.clone()),
                    next_position(ctx, ProfileItemKind::Link)?,
                    ts(ctx.now())
                ],
            )?;
            Ok(load(ctx)?.links.into_iter().find(|l| l.id == id).expect("inserted"))
        })
    }

    /// Edits a link.
    pub fn update_link(&self, id: &str, input: LinkInput, expected_revision: Option<i64>) -> Result<Link> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Link, id);
            check_revision(ctx, &source, expected_revision)?;
            let changed = ctx.execute(
                "UPDATE links SET link_type = ?2, title = ?3, url = ?4, note = ?5
                 WHERE id = ?1 AND NOT (link_type IS ?2 AND title IS ?3 AND url IS ?4 AND note IS ?5)",
                params![
                    id,
                    input.link_type,
                    required(&input.title, "title")?,
                    required(&input.url, "url")?,
                    clean_opt(input.note.clone())
                ],
            )?;
            if changed > 0 {
                bump(ctx, &source)?;
            }
            Ok(load(ctx)?.links.into_iter().find(|l| l.id == id).expect("exists"))
        })
    }

    /// Adds a spoken language.
    pub fn add_language(&self, input: LanguageInput) -> Result<LanguageItem> {
        self.write(|ctx| {
            let id = new_id();
            ctx.execute(
                "INSERT INTO languages (id, name, level, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![
                    id,
                    required(&input.name, "name")?,
                    input.level,
                    next_position(ctx, ProfileItemKind::Language)?,
                    ts(ctx.now())
                ],
            )?;
            Ok(load(ctx)?.languages.into_iter().find(|l| l.id == id).expect("inserted"))
        })
    }

    /// Edits a spoken language.
    pub fn update_language(&self, id: &str, input: LanguageInput, expected_revision: Option<i64>) -> Result<LanguageItem> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Language, id);
            check_revision(ctx, &source, expected_revision)?;
            let changed = ctx.execute(
                "UPDATE languages SET name = ?2, level = ?3 WHERE id = ?1 AND NOT (name IS ?2 AND level IS ?3)",
                params![id, required(&input.name, "name")?, input.level],
            )?;
            if changed > 0 {
                bump(ctx, &source)?;
            }
            Ok(load(ctx)?.languages.into_iter().find(|l| l.id == id).expect("exists"))
        })
    }

    /// Adds a certification.
    pub fn add_certification(&self, input: CertificationInput) -> Result<Certification> {
        self.write(|ctx| {
            let id = new_id();
            ctx.execute(
                "INSERT INTO certifications (id, name, issuer, year, url, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![
                    id,
                    required(&input.name, "name")?,
                    clean_opt(input.issuer.clone()),
                    input.year,
                    clean_opt(input.url.clone()),
                    next_position(ctx, ProfileItemKind::Certification)?,
                    ts(ctx.now())
                ],
            )?;
            Ok(load(ctx)?.certifications.into_iter().find(|l| l.id == id).expect("inserted"))
        })
    }

    /// Edits a certification.
    pub fn update_certification(
        &self,
        id: &str,
        input: CertificationInput,
        expected_revision: Option<i64>,
    ) -> Result<Certification> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Certification, id);
            check_revision(ctx, &source, expected_revision)?;
            let changed = ctx.execute(
                "UPDATE certifications SET name = ?2, issuer = ?3, year = ?4, url = ?5
                 WHERE id = ?1 AND NOT (name IS ?2 AND issuer IS ?3 AND year IS ?4 AND url IS ?5)",
                params![
                    id,
                    required(&input.name, "name")?,
                    clean_opt(input.issuer.clone()),
                    input.year,
                    clean_opt(input.url.clone())
                ],
            )?;
            if changed > 0 {
                bump(ctx, &source)?;
            }
            Ok(load(ctx)?.certifications.into_iter().find(|l| l.id == id).expect("exists"))
        })
    }

    /// Adds volunteer work.
    pub fn add_volunteer(&self, input: VolunteerInput) -> Result<Volunteer> {
        self.write(|ctx| {
            let id = new_id();
            ctx.execute(
                "INSERT INTO volunteer (id, role, org, period, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    id,
                    required(&input.role, "role")?,
                    clean_opt(input.org.clone()),
                    clean_opt(input.period.clone()),
                    next_position(ctx, ProfileItemKind::Volunteer)?,
                    ts(ctx.now())
                ],
            )?;
            Ok(load(ctx)?.volunteer.into_iter().find(|l| l.id == id).expect("inserted"))
        })
    }

    /// Edits volunteer work.
    pub fn update_volunteer(&self, id: &str, input: VolunteerInput, expected_revision: Option<i64>) -> Result<Volunteer> {
        self.write(|ctx| {
            let source = SourceRef::new(ProfileItemKind::Volunteer, id);
            check_revision(ctx, &source, expected_revision)?;
            let changed = ctx.execute(
                "UPDATE volunteer SET role = ?2, org = ?3, period = ?4
                 WHERE id = ?1 AND NOT (role IS ?2 AND org IS ?3 AND period IS ?4)",
                params![
                    id,
                    required(&input.role, "role")?,
                    clean_opt(input.org.clone()),
                    clean_opt(input.period.clone())
                ],
            )?;
            if changed > 0 {
                bump(ctx, &source)?;
            }
            Ok(load(ctx)?.volunteer.into_iter().find(|l| l.id == id).expect("exists"))
        })
    }

    /// Deletes a profile item (identity cannot be deleted). Deleting a skill removes its
    /// evidence links. Approvals of resumes that used the item are withdrawn.
    pub fn delete_profile_item(&self, source: &SourceRef) -> Result<()> {
        if source.kind == ProfileItemKind::Identity {
            return Err(CoreError::invalid("kind"));
        }
        self.write(|ctx| delete_item(ctx, source))
    }

    /// Current revision of every item, keyed by reference (used to detect stale sources).
    pub fn profile_revisions(&self) -> Result<HashMap<SourceRef, i64>> {
        self.read(|ctx| Ok(revisions(&load(ctx)?)))
    }
}

/// Revisions of every profile item.
pub(crate) fn revisions(p: &Profile) -> HashMap<SourceRef, i64> {
    let mut m = HashMap::new();
    m.insert(SourceRef::new(ProfileItemKind::Identity, IDENTITY_ID), p.identity.revision);
    for x in &p.experiences {
        m.insert(SourceRef::new(ProfileItemKind::Experience, &x.id), x.revision);
    }
    for x in &p.education {
        m.insert(SourceRef::new(ProfileItemKind::Education, &x.id), x.revision);
    }
    for x in &p.projects {
        m.insert(SourceRef::new(ProfileItemKind::Project, &x.id), x.revision);
    }
    for x in &p.skills {
        m.insert(SourceRef::new(ProfileItemKind::Skill, &x.id), x.revision);
    }
    for x in &p.links {
        m.insert(SourceRef::new(ProfileItemKind::Link, &x.id), x.revision);
    }
    for x in &p.languages {
        m.insert(SourceRef::new(ProfileItemKind::Language, &x.id), x.revision);
    }
    for x in &p.certifications {
        m.insert(SourceRef::new(ProfileItemKind::Certification, &x.id), x.revision);
    }
    for x in &p.volunteer {
        m.insert(SourceRef::new(ProfileItemKind::Volunteer, &x.id), x.revision);
    }
    m
}

fn sorted(v: &[String]) -> Vec<String> {
    let mut v = v.to_vec();
    v.sort();
    v
}

fn find_experience(ctx: &Ctx<'_>, id: &str) -> Result<Experience> {
    experiences(ctx)?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| CoreError::not_found("experience", id))
}

fn find_education(ctx: &Ctx<'_>, id: &str) -> Result<Education> {
    education(ctx)?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| CoreError::not_found("education", id))
}

fn find_project(ctx: &Ctx<'_>, id: &str) -> Result<Project> {
    projects(ctx)?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| CoreError::not_found("project", id))
}

