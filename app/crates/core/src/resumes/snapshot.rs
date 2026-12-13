//! Frozen copy of an approved revision and conversion into the PDF document.

use super::content::{DraftContent, ResumeSection};
use crate::error::{CoreError, Result};
use crate::model::{Lang, YearMonth};
use crate::profile::{education_level_text, EducationLevel, EducationStatus, LanguageLevel, Profile, SourceRef};
use apply_nook_pdf_model::{section_title, DocEntry, DocSection, ResumeDoc};
use serde::{Deserialize, Serialize};

/// Resolved content of one selected item, copied from the profile at approval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SnapshotEntry {
    Experience {
        role: String,
        org: String,
        location: Option<String>,
        start: YearMonth,
        end: Option<YearMonth>,
        current: bool,
        bullets: Vec<String>,
        adjusted: bool,
        /// True when "- " in a line marks it as a list item. Copies approved before
        /// that rule have no markers and draw every line as an item.
        #[serde(default)]
        marked: bool,
    },
    Project {
        name: String,
        context: Option<String>,
        period: Option<String>,
        text: Option<String>,
        link: Option<String>,
        adjusted: bool,
    },
    Skill {
        name: String,
    },
    Education {
        course: String,
        institution: String,
        start_year: Option<i32>,
        end_year: Option<i32>,
        status: Option<EducationStatus>,
        // Absent in copies approved before the type existed.
        #[serde(default)]
        level: Option<EducationLevel>,
        #[serde(default)]
        level_other: Option<String>,
    },
    Language {
        name: String,
        level: Option<LanguageLevel>,
    },
    Certification {
        name: String,
        issuer: Option<String>,
        year: Option<i32>,
        url: Option<String>,
    },
    Volunteer {
        role: String,
        org: Option<String>,
        period: Option<String>,
    },
}

/// A section of the frozen copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotSection {
    pub kind: ResumeSection,
    pub entries: Vec<SnapshotEntry>,
}

/// Frozen content of an approval: everything needed to rebuild the same PDF later,
/// independent of later profile edits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeSnapshot {
    pub name: String,
    pub headline: Option<String>,
    /// Email, phone, location and link URLs, in order.
    pub contact: Vec<String>,
    pub sections: Vec<SnapshotSection>,
    /// Sources and their profile revisions at approval time.
    pub sources: Vec<(SourceRef, i64)>,
}

impl ResumeSnapshot {
    /// True when the snapshot used `source`.
    pub fn uses(&self, source: &SourceRef) -> bool {
        self.sources.iter().any(|(s, _)| s == source)
    }
}

fn resolve_entry(profile: &Profile, item: &super::content::DraftItem) -> Result<SnapshotEntry> {
    let id = item.source.id.as_str();
    let missing = || CoreError::not_found("profile item", id.to_owned());
    let lines = |t: &str| -> Vec<String> {
        t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect()
    };
    Ok(match item.source.kind {
        crate::profile::ProfileItemKind::Experience => {
            let e = profile.experience(id).ok_or_else(missing)?;
            SnapshotEntry::Experience {
                role: e.role.clone(),
                org: e.org.clone(),
                location: e.location.clone(),
                start: e.start,
                end: e.end,
                current: e.current,
                bullets: item.adjusted_text.as_deref().map(lines).unwrap_or_else(|| e.bullets.clone()),
                adjusted: item.adjusted_text.is_some(),
                marked: true,
            }
        }
        crate::profile::ProfileItemKind::Project => {
            let p = profile.project(id).ok_or_else(missing)?;
            SnapshotEntry::Project {
                name: p.name.clone(),
                context: p.context.clone(),
                period: p.period.clone(),
                text: item.adjusted_text.clone().or_else(|| p.description.clone()),
                link: p.link.clone(),
                adjusted: item.adjusted_text.is_some(),
            }
        }
        crate::profile::ProfileItemKind::Skill => SnapshotEntry::Skill {
            name: profile.skill(id).ok_or_else(missing)?.name.clone(),
        },
        crate::profile::ProfileItemKind::Education => {
            let e = profile.education.iter().find(|x| x.id == id).ok_or_else(missing)?;
            SnapshotEntry::Education {
                course: e.course.clone(),
                institution: e.institution.clone(),
                start_year: e.start_year,
                end_year: e.end_year,
                status: e.status,
                level: e.level,
                level_other: e.level_other.clone(),
            }
        }
        crate::profile::ProfileItemKind::Language => {
            let l = profile.languages.iter().find(|x| x.id == id).ok_or_else(missing)?;
            SnapshotEntry::Language {
                name: l.name.clone(),
                level: l.level,
            }
        }
        crate::profile::ProfileItemKind::Certification => {
            let c = profile.certifications.iter().find(|x| x.id == id).ok_or_else(missing)?;
            SnapshotEntry::Certification {
                name: c.name.clone(),
                issuer: c.issuer.clone(),
                year: c.year,
                url: c.url.clone(),
            }
        }
        crate::profile::ProfileItemKind::Volunteer => {
            let v = profile.volunteer.iter().find(|x| x.id == id).ok_or_else(missing)?;
            SnapshotEntry::Volunteer {
                role: v.role.clone(),
                org: v.org.clone(),
                period: v.period.clone(),
            }
        }
        _ => return Err(CoreError::invalid("sections")),
    })
}

/// Resolves draft content against the profile into a frozen snapshot.
pub fn resolve(profile: &Profile, content: &DraftContent) -> Result<ResumeSnapshot> {
    let id = &profile.identity;
    let mut contact = Vec::new();
    if content.contact.email {
        contact.extend(id.email.clone());
    }
    if content.contact.phone {
        contact.extend(id.phone.clone());
    }
    if content.contact.location {
        contact.extend(id.location.clone());
    }
    for link_id in &content.contact.link_ids {
        let link = profile
            .links
            .iter()
            .find(|l| &l.id == link_id)
            .ok_or_else(|| CoreError::not_found("link", link_id.clone()))?;
        contact.push(link.url.clone());
    }
    let mut sections = Vec::new();
    for s in &content.sections {
        let entries = s
            .items
            .iter()
            .map(|i| resolve_entry(profile, i))
            .collect::<Result<Vec<_>>>()?;
        sections.push(SnapshotSection { kind: s.kind, entries });
    }
    let sources = content
        .sources()
        .into_iter()
        .map(|s| {
            let rev = profile.revision_of(&s).unwrap_or_default();
            (s, rev)
        })
        .collect();
    Ok(ResumeSnapshot {
        name: id.display_name.clone(),
        headline: id.headline.clone(),
        contact,
        sections,
        sources,
    })
}

const MONTHS_PT: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
const MONTHS_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "mar 2022" / "Mar 2022".
pub fn format_month(ym: YearMonth, lang: Lang) -> String {
    let names = match lang {
        Lang::PtBr => MONTHS_PT,
        Lang::EnUs => MONTHS_EN,
    };
    format!("{} {}", names[(ym.month - 1) as usize], ym.year)
}

/// "mar 2022 – atual" / "Mar 2022 – Present".
pub fn format_experience_period(start: YearMonth, end: Option<YearMonth>, current: bool, lang: Lang) -> String {
    let end = match (current, end) {
        (true, _) | (false, None) => match lang {
            Lang::PtBr => "atual".to_owned(),
            Lang::EnUs => "Present".to_owned(),
        },
        (false, Some(e)) => format_month(e, lang),
    };
    format!("{} – {}", format_month(start, lang), end)
}

fn year_period(start: Option<i32>, end: Option<i32>) -> Option<String> {
    match (start, end) {
        (Some(s), Some(e)) if s != e => Some(format!("{s} – {e}")),
        (Some(s), Some(_)) | (Some(s), None) => Some(s.to_string()),
        (None, Some(e)) => Some(e.to_string()),
        (None, None) => None,
    }
}

fn level_label(level: LanguageLevel, lang: Lang) -> &'static str {
    use LanguageLevel::*;
    match (level, lang) {
        (Basic, Lang::PtBr) => "Básico",
        (Intermediate, Lang::PtBr) => "Intermediário",
        (Advanced, Lang::PtBr) => "Avançado",
        (Fluent, Lang::PtBr) => "Fluente",
        (Native, Lang::PtBr) => "Nativo",
        (Basic, Lang::EnUs) => "Basic",
        (Intermediate, Lang::EnUs) => "Intermediate",
        (Advanced, Lang::EnUs) => "Advanced",
        (Fluent, Lang::EnUs) => "Fluent",
        (Native, Lang::EnUs) => "Native",
    }
}

fn education_status_label(status: EducationStatus, lang: Lang) -> Option<&'static str> {
    use EducationStatus::*;
    match (status, lang) {
        (Completed, _) => None,
        (InProgress, Lang::PtBr) => Some("em andamento"),
        (InProgress, Lang::EnUs) => Some("in progress"),
        (Paused, Lang::PtBr) => Some("trancado"),
        (Paused, Lang::EnUs) => Some("on hold"),
        (Incomplete, Lang::PtBr) => Some("incompleto"),
        (Incomplete, Lang::EnUs) => Some("incomplete"),
    }
}

fn join_opt(parts: &[Option<&str>]) -> Option<String> {
    let v: Vec<&str> = parts.iter().flatten().copied().filter(|s| !s.is_empty()).collect();
    (!v.is_empty()).then(|| v.join(" · "))
}

/// Lines without markup for the PDF, plus which of them are not list items.
fn doc_lines<'a>(lines: impl Iterator<Item = &'a str>) -> (Vec<String>, Vec<usize>) {
    let mut out = Vec::new();
    let mut unmarked = Vec::new();
    for (item, words) in lines.map(crate::markdown::activity_line).filter(|(_, w)| !w.is_empty()) {
        if !item {
            unmarked.push(out.len());
        }
        out.push(words);
    }
    (out, unmarked)
}

fn entry_to_doc(entry: &SnapshotEntry, lang: Lang) -> DocEntry {
    match entry {
        SnapshotEntry::Experience { role, org, location, start, end, current, bullets, marked, .. } => {
            let (bullets, unmarked) = if *marked { doc_lines(bullets.iter().map(String::as_str)) } else { (bullets.clone(), Vec::new()) };
            DocEntry {
                title: role.clone(),
                subtitle: join_opt(&[Some(org), location.as_deref()]),
                period: Some(format_experience_period(*start, *end, *current, lang)),
                bullets,
                unmarked,
                ..Default::default()
            }
        }
        SnapshotEntry::Project { name, context, period, text, link, .. } => {
            let mut entry = DocEntry {
                title: name.clone(),
                subtitle: join_opt(&[context.as_deref(), link.as_deref()]),
                period: period.clone(),
                ..Default::default()
            };
            if let Some(t) = text {
                if t.lines().any(|l| crate::markdown::activity_line(l).0) {
                    (entry.bullets, entry.unmarked) = doc_lines(t.lines());
                } else {
                    entry.text = Some(crate::markdown::unformatted(t));
                }
            }
            entry
        }
        SnapshotEntry::Skill { name } => DocEntry {
            tags: vec![name.clone()],
            ..Default::default()
        },
        SnapshotEntry::Education { course, institution, start_year, end_year, status, level, level_other } => DocEntry {
            title: course.clone(),
            subtitle: join_opt(&[education_level_text(*level, level_other.as_deref(), lang).as_deref(), Some(institution), status.and_then(|s| education_status_label(s, lang))]),
            period: year_period(*start_year, *end_year),
            ..Default::default()
        },
        SnapshotEntry::Language { name, level } => DocEntry {
            title: name.clone(),
            subtitle: level.map(|l| level_label(l, lang).to_owned()),
            ..Default::default()
        },
        SnapshotEntry::Certification { name, issuer, year, url } => DocEntry {
            title: name.clone(),
            subtitle: join_opt(&[issuer.as_deref(), url.as_deref()]),
            period: year.map(|y| y.to_string()),
            ..Default::default()
        },
        SnapshotEntry::Volunteer { role, org, period } => DocEntry {
            title: role.clone(),
            subtitle: org.clone(),
            period: period.clone(),
            ..Default::default()
        },
    }
}

/// Builds the PDF document of a snapshot in the resume language. Empty sections are
/// omitted; the Skills section is a single entry of tags.
pub fn build_doc(snapshot: &ResumeSnapshot, lang: Lang) -> ResumeDoc {
    let doc_lang = lang.to_doc();
    let sections = snapshot
        .sections
        .iter()
        .filter(|s| !s.entries.is_empty())
        .map(|s| {
            let entries = if s.kind == ResumeSection::Skills {
                vec![DocEntry {
                    tags: s
                        .entries
                        .iter()
                        .filter_map(|e| match e {
                            SnapshotEntry::Skill { name } => Some(name.clone()),
                            _ => None,
                        })
                        .collect(),
                    ..Default::default()
                }]
            } else {
                s.entries.iter().map(|e| entry_to_doc(e, lang)).collect()
            };
            DocSection {
                kind: s.kind.doc_kind(),
                title: section_title(s.kind.doc_kind(), doc_lang).to_owned(),
                entries,
            }
        })
        .collect();
    ResumeDoc {
        lang: doc_lang,
        name: snapshot.name.clone(),
        headline: snapshot.headline.clone(),
        contact: snapshot.contact.clone(),
        sections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_follow_resume_language() {
        let s = YearMonth::new(2022, 3).unwrap();
        assert_eq!(format_experience_period(s, None, true, Lang::PtBr), "mar 2022 – atual");
        assert_eq!(
            format_experience_period(s, YearMonth::new(2024, 1), false, Lang::EnUs),
            "Mar 2022 – Jan 2024"
        );
        assert_eq!(year_period(Some(2015), Some(2019)).as_deref(), Some("2015 – 2019"));
    }
}
