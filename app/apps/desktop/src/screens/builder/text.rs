//! Texts shared by the Montagem and the Revisão de currículo: item titles and supporting
//! data from the profile, section names, list joining, accent-insensitive search and the
//! labels of the comparator codes. Pure functions (unit-tested below).

use apply_nook_core::ats::{ReqKind, SelectionStatus};
use apply_nook_core::profile::{education_level_text, EducationStatus, LanguageLevel, Profile, ProfileItemKind, SourceRef};
use apply_nook_core::resumes::{format_experience_period, ResumeSection};
use chrono::{DateTime, Utc};

use crate::i18n::{self, Lang};

/// Core language matching the interface language (period formatting).
pub fn core_lang(lang: Lang) -> apply_nook_core::Lang {
    match lang {
        Lang::PtBr => apply_nook_core::Lang::PtBr,
        Lang::EnUs => apply_nook_core::Lang::EnUs,
    }
}

/// Section index used by the Slint side (0 Experiências … 4 Idiomas); others → -1.
pub fn section_index(s: ResumeSection) -> i32 {
    match s {
        ResumeSection::Experience => 0,
        ResumeSection::Projects => 1,
        ResumeSection::Skills => 2,
        ResumeSection::Education => 3,
        ResumeSection::Languages => 4,
        _ => -1,
    }
}

/// Inverse of [`section_index`].
pub fn section_from_index(i: i32) -> Option<ResumeSection> {
    ResumeSection::DEFAULT_ORDER.get(usize::try_from(i).ok()?).copied()
}

/// Plural section name used in the interface ("Experiências").
pub fn section_title(s: ResumeSection, lang: Lang) -> &'static str {
    match s {
        ResumeSection::Experience => lang.pick("Experiências", "Experience"),
        ResumeSection::Projects => lang.pick("Projetos", "Projects"),
        ResumeSection::Skills => lang.pick("Competências", "Skills"),
        ResumeSection::Education => lang.pick("Formação", "Education"),
        ResumeSection::Languages => lang.pick("Idiomas", "Languages"),
        ResumeSection::Certifications => lang.pick("Certificações", "Certifications"),
        ResumeSection::Volunteer => lang.pick("Trabalho voluntário", "Volunteer work"),
    }
}

/// "1 de 2 selecionadas" / "1 of 2 selected" (feminine for experiências and formações).
pub fn count_text(s: ResumeSection, n: usize, total: usize, lang: Lang) -> String {
    match lang {
        Lang::EnUs => format!("{n} of {total} selected"),
        Lang::PtBr => {
            let fem = matches!(s, ResumeSection::Experience | ResumeSection::Education | ResumeSection::Skills);
            let word = match (fem, n == 1) {
                (true, true) => "selecionada",
                (true, false) => "selecionadas",
                (false, true) => "selecionado",
                (false, false) => "selecionados",
            };
            format!("{n} de {total} {word}")
        }
    }
}

/// "React, TypeScript e Acessibilidade" / "React, TypeScript and Accessibility".
pub fn join_names(items: &[String], lang: Lang) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), lang.pick("e", "and")),
    }
}

/// Lower case without accents, for the skill search ("Ação" → "acao").
pub fn fold(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// True when the folded `query` is part of the name or of one of the aliases.
pub fn skill_matches(name: &str, aliases: &[String], query: &str) -> bool {
    let q = fold(query);
    q.is_empty() || std::iter::once(name).chain(aliases.iter().map(String::as_str)).any(|t| fold(t).contains(&q))
}

pub fn education_status(s: EducationStatus, lang: Lang) -> &'static str {
    match s {
        EducationStatus::Completed => lang.pick("Concluído", "Completed"),
        EducationStatus::InProgress => lang.pick("Em andamento", "In progress"),
        EducationStatus::Paused => lang.pick("Trancado", "Paused"),
        EducationStatus::Incomplete => lang.pick("Incompleto", "Incomplete"),
    }
}

pub fn language_level(l: LanguageLevel, lang: Lang) -> &'static str {
    match l {
        LanguageLevel::Basic => lang.pick("Básico", "Basic"),
        LanguageLevel::Intermediate => lang.pick("Intermediário", "Intermediate"),
        LanguageLevel::Advanced => lang.pick("Avançado", "Advanced"),
        LanguageLevel::Fluent => lang.pick("Fluente", "Fluent"),
        LanguageLevel::Native => lang.pick("Nativo", "Native"),
    }
}

/// Name of a resume language ("Português (Brasil)").
pub fn resume_lang_name(l: apply_nook_core::Lang, lang: Lang) -> &'static str {
    match l {
        apply_nook_core::Lang::PtBr => lang.pick("Português (Brasil)", "Portuguese (Brazil)"),
        apply_nook_core::Lang::EnUs => lang.pick("Inglês (EUA)", "English (US)"),
    }
}

/// Language name inside a sentence ("a vaga está em português").
pub fn lang_in_sentence(l: apply_nook_core::Lang, lang: Lang) -> &'static str {
    match l {
        apply_nook_core::Lang::PtBr => lang.pick("português", "Portuguese"),
        apply_nook_core::Lang::EnUs => lang.pick("inglês", "English"),
    }
}

fn join_dot(parts: &[Option<String>]) -> String {
    parts
        .iter()
        .flatten()
        .filter(|p| !p.trim().is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Title and supporting line of a profile item (montagem rows).
pub fn item_title_meta(profile: &Profile, source: &SourceRef, lang: Lang) -> Option<(String, String)> {
    let id = source.id.as_str();
    Some(match source.kind {
        ProfileItemKind::Experience => {
            let e = profile.experience(id)?;
            let period = format_experience_period(e.start, e.end, e.current, core_lang(lang));
            (e.role.clone(), join_dot(&[Some(e.org.clone()), e.location.clone(), Some(period)]))
        }
        ProfileItemKind::Project => {
            let p = profile.project(id)?;
            (p.name.clone(), join_dot(&[p.context.clone(), p.period.clone()]))
        }
        ProfileItemKind::Education => {
            let e = profile.education.iter().find(|x| x.id == id)?;
            let years = match (e.start_year, e.end_year) {
                (Some(a), Some(b)) => Some(format!("{a} – {b}")),
                (None, Some(b)) => Some(b.to_string()),
                (Some(a), None) => Some(format!("{a} –")),
                (None, None) => None,
            };
            let status = e.status.map(|s| education_status(s, lang).to_string());
            let core_lang = lang.code().parse().unwrap_or(apply_nook_core::Lang::PtBr);
            let level = education_level_text(e.level, e.level_other.as_deref(), core_lang);
            (e.course.clone(), join_dot(&[level, Some(e.institution.clone()), years, status]))
        }
        ProfileItemKind::Language => {
            let l = profile.languages.iter().find(|x| x.id == id)?;
            (l.name.clone(), l.level.map(|v| language_level(v, lang).to_string()).unwrap_or_default())
        }
        ProfileItemKind::Skill => (profile.skill(id)?.name.clone(), String::new()),
        _ => return None,
    })
}

/// Short name of an item for the "Fonte" line (organisation for experiences).
pub fn item_source_name(profile: &Profile, source: &SourceRef) -> Option<String> {
    let id = source.id.as_str();
    Some(match source.kind {
        ProfileItemKind::Experience => profile.experience(id)?.org.clone(),
        ProfileItemKind::Project => profile.project(id)?.name.clone(),
        ProfileItemKind::Education => profile.education.iter().find(|x| x.id == id)?.course.clone(),
        ProfileItemKind::Language => profile.languages.iter().find(|x| x.id == id)?.name.clone(),
        ProfileItemKind::Skill => profile.skill(id)?.name.clone(),
        _ => return None,
    })
}

/// Ids of the profile items a section can hold, in profile order.
pub fn profile_ids(profile: &Profile, s: ResumeSection) -> Vec<String> {
    match s {
        ResumeSection::Experience => profile.experiences.iter().map(|x| x.id.clone()).collect(),
        ResumeSection::Projects => profile.projects.iter().map(|x| x.id.clone()).collect(),
        ResumeSection::Skills => profile.skills.iter().map(|x| x.id.clone()).collect(),
        ResumeSection::Education => profile.education.iter().map(|x| x.id.clone()).collect(),
        ResumeSection::Languages => profile.languages.iter().map(|x| x.id.clone()).collect(),
        ResumeSection::Certifications => profile.certifications.iter().map(|x| x.id.clone()).collect(),
        ResumeSection::Volunteer => profile.volunteer.iter().map(|x| x.id.clone()).collect(),
    }
}

/// "REQUISITO" / "DIFERENCIAL" kind label (upper case, as the canvas).
pub fn req_kind(k: ReqKind, lang: Lang) -> &'static str {
    match k {
        ReqKind::Required => lang.pick("REQUISITO", "REQUIREMENT"),
        ReqKind::Preferred => lang.pick("DIFERENCIAL", "NICE TO HAVE"),
        ReqKind::SuggestedDependency => lang.pick("DEPENDÊNCIA SUGERIDA", "SUGGESTED DEPENDENCY"),
    }
}

/// Gap type in the review ("Requisito" / "Diferencial").
pub fn gap_kind(k: ReqKind, lang: Lang) -> &'static str {
    match k {
        ReqKind::Required => lang.pick("REQUISITO", "REQUIREMENT"),
        ReqKind::Preferred => lang.pick("DIFERENCIAL", "NICE TO HAVE"),
        ReqKind::SuggestedDependency => lang.pick("DEPENDÊNCIA SUGERIDA", "SUGGESTED DEPENDENCY"),
    }
}

/// Status index for Slint (0 Na seleção … 4 Revisar por conta própria) and its name.
pub fn selection_status(s: SelectionStatus, lang: Lang) -> (i32, &'static str) {
    match s {
        SelectionStatus::InSelection => (0, lang.pick("Na seleção", "In the selection")),
        SelectionStatus::Partial => (1, lang.pick("Em parte", "Partly")),
        SelectionStatus::OutOfSelection => (2, lang.pick("Fora da seleção", "Not in the selection")),
        SelectionStatus::NoEvidence => (3, lang.pick("Sem evidência no perfil", "No evidence in the profile")),
        SelectionStatus::ReviewYourself => (4, lang.pick("Revisar por conta própria", "Check it yourself")),
    }
}

/// Local instant as "hoje, às 11:42" / "em 3 dez, às 11:20" ("today at 11:42 AM").
pub fn when_text(at: DateTime<Utc>, offset: chrono::FixedOffset, today: chrono::NaiveDate, lang: Lang) -> String {
    let local = at.with_timezone(&offset).naive_local();
    let time = i18n::time(local, lang);
    if local.date() == today {
        match lang {
            Lang::PtBr => format!("hoje, às {time}"),
            Lang::EnUs => format!("today at {time}"),
        }
    } else {
        let day = i18n::short_date(local.date(), today, lang);
        match lang {
            Lang::PtBr => format!("em {day}, às {time}"),
            Lang::EnUs => format!("on {day} at {time}"),
        }
    }
}

/// Maps a core error of the resume flow to a friendly sentence (never the raw error).
pub fn error_text(err: &apply_nook_core::CoreError, lang: Lang) -> String {
    use apply_nook_core::{Code, CoreError};
    match err {
        CoreError::Conflict { .. } => lang
            .pick(
                "Este rascunho mudou em outro lugar, por exemplo pelo agente. A tela foi atualizada; confira e tente de novo.",
                "This draft changed elsewhere, for example through the agent. The screen was updated; check it and try again.",
            )
            .into(),
        CoreError::NotFound { .. } => lang
            .pick(
                "Um item usado não existe mais no perfil. A tela foi atualizada; confira a seleção.",
                "An item in use no longer exists in the profile. The screen was updated; check the selection.",
            )
            .into(),
        e => match e.code() {
            Some(Code::DraftNeedsExperienceOrProject) => {
                lang.pick("Selecione pelo menos uma experiência ou um projeto.", "Select at least one experience or project.").into()
            }
            Some(Code::RevisionNotCurrent) => lang
                .pick(
                    "Existe uma versão mais nova deste currículo. Só a versão mais recente pode ser aprovada.",
                    "There is a newer version of this resume. Only the latest version can be approved.",
                )
                .into(),
            _ => lang
                .pick("Não foi possível salvar agora. Tente de novo.", "Could not save right now. Try again.")
                .into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_names_in_both_languages() {
        let v: Vec<String> = ["React", "TypeScript", "Acessibilidade"].iter().map(|s| s.to_string()).collect();
        assert_eq!(join_names(&v, Lang::PtBr), "React, TypeScript e Acessibilidade");
        assert_eq!(join_names(&v[..1], Lang::EnUs), "React");
        assert_eq!(join_names(&v[..2], Lang::EnUs), "React and TypeScript");
        assert_eq!(join_names(&[], Lang::PtBr), "");
    }

    #[test]
    fn search_ignores_case_and_accents_and_uses_aliases() {
        assert!(skill_matches("Testes automatizados", &["Jest".into()], "jest"));
        assert!(skill_matches("Ação", &[], "acao"));
        assert!(skill_matches("React", &[], ""));
        assert!(!skill_matches("React", &["React.js".into()], "vue"));
    }

    #[test]
    fn counts_agree_with_the_section_gender() {
        assert_eq!(count_text(ResumeSection::Experience, 1, 2, Lang::PtBr), "1 de 2 selecionada");
        assert_eq!(count_text(ResumeSection::Projects, 0, 2, Lang::PtBr), "0 de 2 selecionados");
        assert_eq!(count_text(ResumeSection::Languages, 2, 3, Lang::EnUs), "2 of 3 selected");
    }

    #[test]
    fn section_index_round_trips() {
        for s in ResumeSection::DEFAULT_ORDER {
            assert_eq!(section_from_index(section_index(s)), Some(s));
        }
        assert_eq!(section_from_index(7), None);
    }
}
