//! Pure text helpers of the Perfil profissional screen: periods, durations, evidence
//! summaries, labels of the profile enums and parsing of the drawer inputs.

use apply_nook_core::profile::{EducationLevel, EducationStatus, ExperienceDuration, LanguageLevel, LinkType};
use apply_nook_core::YearMonth;

use crate::i18n::{self, Lang};

const MONTHS_PT: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
const MONTHS_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "mar 2022" / "Mar 2022".
pub fn month_label(ym: YearMonth, lang: Lang) -> String {
    let i = (ym.month.clamp(1, 12) - 1) as usize;
    let m = match lang {
        Lang::PtBr => MONTHS_PT[i],
        Lang::EnUs => MONTHS_EN[i],
    };
    format!("{m} {}", ym.year)
}

/// Value of a month field ("03/2022"; the same "mm/aaaa" order in both languages).
pub fn month_input(ym: YearMonth) -> String {
    format!("{:02}/{}", ym.month, ym.year)
}

/// Parses a month field ("03/2022" or "mar 2022").
pub fn parse_month(text: &str, lang: Lang) -> Option<YearMonth> {
    i18n::parse_date(text, lang, true).map(YearMonth::of)
}

/// "3 anos e 10 meses", "1 ano", "5 meses" / "3 years 10 months". Empty for zero.
pub fn duration_text(d: ExperienceDuration, lang: Lang) -> String {
    let (y, m) = (d.years as i64, d.months as i64);
    let years = match lang {
        Lang::PtBr => format!("{y} {}", i18n::plural(y, "ano", "anos")),
        Lang::EnUs => format!("{y} {}", i18n::plural(y, "year", "years")),
    };
    let months = match lang {
        Lang::PtBr => format!("{m} {}", i18n::plural(m, "mês", "meses")),
        Lang::EnUs => format!("{m} {}", i18n::plural(m, "month", "months")),
    };
    match (y > 0, m > 0) {
        (true, true) => format!("{years}{}{months}", lang.pick(" e ", " ")),
        (true, false) => years,
        (false, true) => months,
        (false, false) => String::new(),
    }
}

/// "mar 2022 – atual".
pub fn experience_range(start: YearMonth, end: Option<YearMonth>, current: bool, lang: Lang) -> String {
    let end = match (current, end) {
        (false, Some(e)) => month_label(e, lang),
        _ => lang.pick("atual", "present").to_owned(),
    };
    format!("{} – {end}", month_label(start, lang))
}

/// "mar 2022 – atual · 3 anos e 10 meses".
pub fn experience_period(
    start: YearMonth,
    end: Option<YearMonth>,
    current: bool,
    duration: ExperienceDuration,
    lang: Lang,
) -> String {
    let mut out = experience_range(start, end, current, lang);
    let dur = duration_text(duration, lang);
    if !dur.is_empty() {
        out.push_str(" · ");
        out.push_str(&dur);
    }
    out
}

/// "2015 – 2019", "2015" or "" (years only, without the status).
pub fn education_years(start: Option<i32>, end: Option<i32>) -> String {
    match (start, end) {
        (Some(s), Some(e)) => format!("{s} – {e}"),
        (Some(s), None) => s.to_string(),
        (None, Some(e)) => e.to_string(),
        (None, None) => String::new(),
    }
}

/// "2015 – 2019 · Concluído"; parts that are missing are left out.
pub fn education_period(start: Option<i32>, end: Option<i32>, status: Option<EducationStatus>, lang: Lang) -> String {
    join_dot([education_years(start, end), status.map(|s| education_status(s, lang).to_owned()).unwrap_or_default()])
}

/// Joins the non-empty parts with " · ".
pub fn join_dot<I: IntoIterator<Item = String>>(parts: I) -> String {
    parts.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Evidence summary of a skill: ("2 evidências", "1 experiência · 1 projeto", true), or
/// ("Sem evidência", "Ligue a uma experiência ou projeto", false).
pub fn evidence_texts(experiences: usize, projects: usize, lang: Lang) -> (String, String, bool) {
    let total = (experiences + projects) as i64;
    if total == 0 {
        return (
            lang.pick("Sem evidência", "No evidence").to_owned(),
            lang.pick("Ligue a uma experiência ou projeto", "Link it to an experience or project").to_owned(),
            false,
        );
    }
    let evidence = match lang {
        Lang::PtBr => format!("{total} {}", i18n::plural(total, "evidência", "evidências")),
        Lang::EnUs => format!("{total} {}", i18n::plural(total, "piece of evidence", "pieces of evidence")),
    };
    let (e, p) = (experiences as i64, projects as i64);
    let mut parts = Vec::new();
    if e > 0 {
        parts.push(format!("{e} {}", lang.pick(i18n::plural(e, "experiência", "experiências"), i18n::plural(e, "experience", "experiences"))));
    }
    if p > 0 {
        parts.push(format!("{p} {}", lang.pick(i18n::plural(p, "projeto", "projetos"), i18n::plural(p, "project", "projects"))));
    }
    (evidence, parts.join(" · "), true)
}

/// "Também: React.js, ReactJS" or "Sem outros nomes".
pub fn aliases_text(aliases: &[String], lang: Lang) -> String {
    if aliases.is_empty() {
        lang.pick("Sem outros nomes", "No other names").to_owned()
    } else {
        format!("{} {}", lang.pick("Também:", "Also:"), aliases.join(", "))
    }
}

/// Splits "React.js, ReactJS" into trimmed, non-empty names.
pub fn split_aliases(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// Splits a text area into trimmed, non-empty lines.
pub fn split_lines(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// Year field: empty = `Ok(None)`, a 4-digit year between 1900 and 2200 = `Ok(Some)`.
pub fn parse_year(text: &str) -> Result<Option<i32>, ()> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    match t.parse::<i32>() {
        Ok(y) if t.len() == 4 && (1900..=2200).contains(&y) => Ok(Some(y)),
        _ => Err(()),
    }
}

/// Initials of the display name: first letters of the first and last words ("MD").
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = |w: &str| w.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    match words.as_slice() {
        [] => String::new(),
        [one] => first(one),
        [a, .., b] => first(a) + &first(b),
    }
}

/// Address shown on screen: without "https://" and the trailing slash.
pub fn display_url(url: &str) -> String {
    let t = url.trim();
    let lower = t.to_lowercase();
    let t = ["https://", "http://"]
        .iter()
        .find(|p| lower.starts_with(*p))
        .map_or(t, |p| &t[p.len()..]);
    t.trim_end_matches('/').to_owned()
}

/// Address to open in the browser: only http(s); a bare address gets "https://".
/// Anything else (file:, javascript:, spaces) is refused.
pub fn browser_url(url: &str) -> Option<String> {
    let t = url.trim();
    if t.is_empty() || t.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = t.to_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(t.to_owned());
    }
    if lower.contains("://") || lower.contains(':') && !lower.contains('/') {
        return None;
    }
    Some(format!("https://{t}"))
}

pub const EDUCATION_STATUSES: [EducationStatus; 4] =
    [EducationStatus::Completed, EducationStatus::InProgress, EducationStatus::Paused, EducationStatus::Incomplete];

pub fn education_status(s: EducationStatus, lang: Lang) -> &'static str {
    match s {
        EducationStatus::Completed => lang.pick("Concluído", "Completed"),
        EducationStatus::InProgress => lang.pick("Em andamento", "In progress"),
        EducationStatus::Paused => lang.pick("Trancado", "On hold"),
        EducationStatus::Incomplete => lang.pick("Incompleto", "Incomplete"),
    }
}

/// Types of education, in the order of the Select ("Outro" last).
pub const EDUCATION_LEVELS: [EducationLevel; 9] = [
    EducationLevel::Elementary,
    EducationLevel::HighSchool,
    EducationLevel::Technical,
    EducationLevel::Undergraduate,
    EducationLevel::Postgraduate,
    EducationLevel::Masters,
    EducationLevel::Doctorate,
    EducationLevel::ShortCourse,
    EducationLevel::Other,
];

pub const LINK_TYPES: [LinkType; 6] = [
    LinkType::ProfessionalProfile,
    LinkType::CodeRepository,
    LinkType::Portfolio,
    LinkType::Publication,
    LinkType::AcademicCv,
    LinkType::Other,
];

pub fn link_type(t: LinkType, lang: Lang) -> &'static str {
    match t {
        LinkType::ProfessionalProfile => lang.pick("Perfil profissional", "Professional profile"),
        LinkType::CodeRepository => lang.pick("Repositório de código", "Code repository"),
        LinkType::Portfolio => lang.pick("Portfólio", "Portfolio"),
        LinkType::Publication => lang.pick("Artigo ou publicação", "Article or publication"),
        LinkType::AcademicCv => lang.pick("Currículo acadêmico", "Academic CV"),
        LinkType::Other => lang.pick("Outro", "Other"),
    }
}

pub const LANGUAGE_LEVELS: [LanguageLevel; 5] = [
    LanguageLevel::Basic,
    LanguageLevel::Intermediate,
    LanguageLevel::Advanced,
    LanguageLevel::Fluent,
    LanguageLevel::Native,
];

pub fn language_level(l: LanguageLevel, lang: Lang) -> &'static str {
    match l {
        LanguageLevel::Basic => lang.pick("Básico", "Basic"),
        LanguageLevel::Intermediate => lang.pick("Intermediário", "Intermediate"),
        LanguageLevel::Advanced => lang.pick("Avançado", "Advanced"),
        LanguageLevel::Fluent => lang.pick("Fluente", "Fluent"),
        LanguageLevel::Native => lang.pick("Nativo", "Native"),
    }
}

/// Index of `value` in `all` (for a Select), -1 when absent.
pub fn index_of<T: PartialEq>(all: &[T], value: Option<T>) -> i32 {
    value.and_then(|v| all.iter().position(|x| *x == v)).map_or(-1, |i| i as i32)
}

/// Value at a Select index (`None` for -1 / out of range).
pub fn at_index<T: Copy>(all: &[T], index: i32) -> Option<T> {
    usize::try_from(index).ok().and_then(|i| all.get(i).copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ym(y: i32, m: u32) -> YearMonth {
        YearMonth::new(y, m).unwrap()
    }

    #[test]
    fn durations() {
        let d = |years, months| ExperienceDuration { years, months };
        assert_eq!(duration_text(d(3, 10), Lang::PtBr), "3 anos e 10 meses");
        assert_eq!(duration_text(d(1, 0), Lang::PtBr), "1 ano");
        assert_eq!(duration_text(d(0, 1), Lang::PtBr), "1 mês");
        assert_eq!(duration_text(d(2, 1), Lang::EnUs), "2 years 1 month");
        assert_eq!(duration_text(d(0, 0), Lang::EnUs), "");
    }

    #[test]
    fn periods() {
        let dur = ExperienceDuration { years: 3, months: 10 };
        assert_eq!(experience_period(ym(2022, 3), None, true, dur, Lang::PtBr), "mar 2022 – atual · 3 anos e 10 meses");
        let dur = ExperienceDuration { years: 2, months: 1 };
        assert_eq!(
            experience_period(ym(2020, 2), Some(ym(2022, 2)), false, dur, Lang::EnUs),
            "Feb 2020 – Feb 2022 · 2 years 1 month"
        );
        assert_eq!(education_period(Some(2015), Some(2019), Some(EducationStatus::Completed), Lang::PtBr), "2015 – 2019 · Concluído");
        assert_eq!(education_period(None, Some(2026), None, Lang::PtBr), "2026");
        assert_eq!(education_period(None, None, None, Lang::PtBr), "");
    }

    #[test]
    fn evidence() {
        assert_eq!(
            evidence_texts(1, 1, Lang::PtBr),
            ("2 evidências".into(), "1 experiência · 1 projeto".into(), true)
        );
        assert_eq!(evidence_texts(2, 0, Lang::PtBr).1, "2 experiências");
        assert_eq!(evidence_texts(0, 0, Lang::PtBr).0, "Sem evidência");
        assert!(!evidence_texts(0, 0, Lang::EnUs).2);
        assert_eq!(aliases_text(&["React.js".into(), "ReactJS".into()], Lang::PtBr), "Também: React.js, ReactJS");
    }

    #[test]
    fn inputs() {
        assert_eq!(split_aliases(" React.js, ,ReactJS "), vec!["React.js", "ReactJS"]);
        assert_eq!(split_lines("a\n\n  b \n"), vec!["a", "b"]);
        assert_eq!(parse_year(""), Ok(None));
        assert_eq!(parse_year("2018"), Ok(Some(2018)));
        assert!(parse_year("18").is_err());
        assert!(parse_year("abcd").is_err());
        assert_eq!(parse_month("03/2022", Lang::PtBr), Some(ym(2022, 3)));
        assert_eq!(parse_month("mar 2022", Lang::PtBr), Some(ym(2022, 3)));
        assert_eq!(parse_month("13/2022", Lang::PtBr), None);
        assert_eq!(month_input(ym(2022, 3)), "03/2022");
        assert_eq!(index_of(&LINK_TYPES, Some(LinkType::Portfolio)), 2);
        assert_eq!(index_of(&LANGUAGE_LEVELS, None), -1);
        assert_eq!(at_index(&LANGUAGE_LEVELS, 4), Some(LanguageLevel::Native));
        assert_eq!(at_index(&LANGUAGE_LEVELS, -1), None);
    }

    #[test]
    fn names_and_urls() {
        assert_eq!(initials("Marina Duarte"), "MD");
        assert_eq!(initials("Ana Maria Ribeiro"), "AR");
        assert_eq!(initials("ana"), "A");
        assert_eq!(initials("  "), "");
        assert_eq!(display_url("https://github.com/marinaduarte/"), "github.com/marinaduarte");
        assert_eq!(browser_url("github.com/x"), Some("https://github.com/x".into()));
        assert_eq!(browser_url("http://a.b"), Some("http://a.b".into()));
        assert_eq!(browser_url("file:///etc/passwd"), None);
        assert_eq!(browser_url("javascript:alert(1)"), None);
        assert_eq!(browser_url("a b"), None);
    }
}
