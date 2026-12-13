//! Legibility analysis: compares the structured document with the text
//! extracted from the generated PDF (03-curriculos-e-ats.md, "Requisitos do PDF").

use crate::text::{compact, dehyphenate, fold, has_accents, has_symbol_term, normalize_for_match, skeleton};
use crate::{CheckCode, CheckStatus, Extraction, LegibilityCheck, LegibilityReport, LegibilityVerdict, ResumeDoc};

/// Role of an expected fragment in the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Name,
    Headline,
    Contact,
    SectionTitle,
    EntryTitle,
    EntrySubtitle,
    Period,
    Text,
    Bullet,
    Tag,
}

impl Role {
    /// Check that reports a problem with a fragment of this role.
    fn check(self) -> CheckCode {
        match self {
            Role::Name | Role::Headline | Role::Contact => CheckCode::ContactPresent,
            Role::SectionTitle | Role::EntryTitle | Role::EntrySubtitle | Role::Text | Role::Tag => {
                CheckCode::SectionsPresent
            }
            Role::Period => CheckCode::Dates,
            Role::Bullet => CheckCode::Bullets,
        }
    }

    /// Whether moving this fragment out of order changes the meaning.
    fn is_structural(self) -> bool {
        matches!(self, Role::Name | Role::SectionTitle | Role::EntryTitle)
    }

    /// Whether the fragment takes part in the reading-order check.
    fn is_ordered(self) -> bool {
        !matches!(self, Role::Contact | Role::Tag | Role::Headline)
    }
}

/// An expected fragment with its role.
#[derive(Debug, Clone)]
struct Fragment {
    text: String,
    role: Role,
}

/// How well a fragment was found in the extracted text, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum MatchLevel {
    /// Same text, whitespace normalized.
    Exact,
    /// Found only when ignoring whitespace (words joined or split).
    Spacing,
    /// Found only when ignoring case and accents.
    Folded,
    /// Found only when ignoring symbols and punctuation.
    Skeleton,
    /// Not found.
    Missing,
}

/// Extracted text prepared in the representations used for matching.
struct Haystack {
    spaced: Vec<String>,
    compact: Vec<String>,
    folded: Vec<String>,
    skeleton: String,
}

impl Haystack {
    fn new(raw: &str) -> Self {
        let variants = [raw.to_string(), dehyphenate(raw)];
        let spaced: Vec<String> = variants.iter().map(|v| normalize_for_match(v)).collect();
        let compact: Vec<String> = spaced.iter().map(|v| compact(v)).collect();
        let folded = compact.iter().map(|v| fold(v)).collect();
        let skeleton = skeleton(&spaced[0]);
        Haystack { spaced, compact, folded, skeleton }
    }

    fn level(&self, fragment: &str) -> MatchLevel {
        let spaced = normalize_for_match(fragment);
        if spaced.is_empty() {
            return MatchLevel::Exact;
        }
        let compacted = compact(&spaced);
        if self.spaced.iter().any(|h| contains_word(h, &spaced)) {
            MatchLevel::Exact
        } else if self.compact.iter().any(|h| h.contains(&compacted)) {
            MatchLevel::Spacing
        } else if self.folded.iter().any(|h| h.contains(&fold(&compacted))) {
            MatchLevel::Folded
        } else if self.skeleton.contains(&skeleton(&spaced)) {
            MatchLevel::Skeleton
        } else {
            MatchLevel::Missing
        }
    }
}

/// Whether `needle` occurs in `hay` without being glued to adjacent letters
/// or digits (so a tag `Java` inside `JavaC#SQL` is not an exact match).
fn contains_word(hay: &str, needle: &str) -> bool {
    let glued = |c: Option<char>, edge: Option<char>| {
        matches!((c, edge), (Some(c), Some(e)) if c.is_alphanumeric() && e.is_alphanumeric())
    };
    hay.match_indices(needle).any(|(i, m)| {
        let before = hay[..i].chars().next_back();
        let after = hay[i + m.len()..].chars().next();
        !glued(before, needle.chars().next()) && !glued(after, needle.chars().next_back())
    })
}

/// Fragments that the renderer must place in the PDF, in reading order.
///
/// Name, headline, contact items, section titles, entry titles, subtitles,
/// periods, paragraphs, bullets and tags, each with whitespace normalized.
pub fn expected_fragments(doc: &ResumeDoc) -> Vec<String> {
    fragments(doc).into_iter().map(|f| f.text).collect()
}

fn fragments(doc: &ResumeDoc) -> Vec<Fragment> {
    let mut out = Vec::new();
    let mut push = |text: &str, role: Role| {
        let text = normalize_for_match(text);
        if !text.is_empty() {
            out.push(Fragment { text, role });
        }
    };
    push(&doc.name, Role::Name);
    if let Some(h) = &doc.headline {
        push(h, Role::Headline);
    }
    doc.contact.iter().for_each(|c| push(c, Role::Contact));
    for section in &doc.sections {
        if section.entries.is_empty() {
            continue;
        }
        push(&section.title, Role::SectionTitle);
        for entry in &section.entries {
            // Same order as the template: "Title · period", then the subtitle.
            push(&entry.title, Role::EntryTitle);
            if let Some(p) = &entry.period {
                push(p, Role::Period);
            }
            if let Some(s) = &entry.subtitle {
                push(s, Role::EntrySubtitle);
            }
            if let Some(t) = &entry.text {
                push(t, Role::Text);
            }
            for (i, b) in entry.bullets.iter().enumerate() {
                push(b, if entry.unmarked.contains(&i) { Role::Text } else { Role::Bullet });
            }
            entry.tags.iter().for_each(|t| push(t, Role::Tag));
        }
    }
    out
}

/// Analyzes the legibility of the extracted text against the document.
///
/// - A completed extraction that returns empty text for a document with
///   expected content proves loss: `Failed`.
/// - An extraction error or timeout without other evidence of loss: `Inconclusive`.
/// - A relevant fragment missing, a technical term with its symbols lost or a
///   reading order that changes the meaning: `Failed`.
/// - Minor issues (spacing, accents, bullet glyphs) are `Warn` checks that keep
///   the verdict `Legible`.
pub fn analyze_legibility(doc: &ResumeDoc, extraction: &Extraction) -> LegibilityReport {
    let fragments = fragments(doc);
    match extraction {
        Extraction::Error { message } => inconclusive(Some(message.clone())),
        Extraction::TimedOut => inconclusive(None),
        Extraction::Ok { text } if text.trim().is_empty() && !fragments.is_empty() => LegibilityReport {
            verdict: LegibilityVerdict::Failed,
            checks: vec![check(CheckCode::TextExtracted, CheckStatus::Fail, None)],
            lost_fragments: fragments.into_iter().map(|f| f.text).collect(),
        },
        Extraction::Ok { text } => analyze_text(&fragments, text),
    }
}

fn inconclusive(detail: Option<String>) -> LegibilityReport {
    LegibilityReport {
        verdict: LegibilityVerdict::Inconclusive,
        checks: vec![check(CheckCode::TextExtracted, CheckStatus::Warn, detail)],
        lost_fragments: Vec::new(),
    }
}

fn check(code: CheckCode, status: CheckStatus, detail: Option<String>) -> LegibilityCheck {
    LegibilityCheck { code, status, detail }
}

/// Accumulates the worst status and the fragments involved for each check.
struct Checks {
    entries: Vec<(CheckCode, CheckStatus, Vec<String>)>,
}

impl Checks {
    const ORDER: [CheckCode; 8] = [
        CheckCode::TextExtracted,
        CheckCode::ContactPresent,
        CheckCode::SectionsPresent,
        CheckCode::ReadingOrder,
        CheckCode::Accents,
        CheckCode::TechnicalTerms,
        CheckCode::Bullets,
        CheckCode::Dates,
    ];

    fn new() -> Self {
        Checks { entries: Self::ORDER.iter().map(|c| (*c, CheckStatus::Pass, Vec::new())).collect() }
    }

    fn flag(&mut self, code: CheckCode, status: CheckStatus, fragment: &str) {
        let entry = self.entries.iter_mut().find(|e| e.0 == code).expect("known check");
        entry.1 = entry.1.max_status(status);
        if !entry.2.iter().any(|f| f == fragment) {
            entry.2.push(fragment.to_string());
        }
    }

    fn into_checks(self) -> Vec<LegibilityCheck> {
        self.entries
            .into_iter()
            .map(|(code, status, frags)| {
                let detail = (!frags.is_empty()).then(|| summarize(&frags));
                check(code, status, detail)
            })
            .collect()
    }
}

trait MaxStatus {
    fn max_status(self, other: CheckStatus) -> CheckStatus;
}

impl MaxStatus for CheckStatus {
    fn max_status(self, other: CheckStatus) -> CheckStatus {
        let rank = |s: CheckStatus| match s {
            CheckStatus::Pass => 0,
            CheckStatus::Warn => 1,
            CheckStatus::Fail => 2,
        };
        if rank(other) > rank(self) {
            other
        } else {
            self
        }
    }
}

fn summarize(fragments: &[String]) -> String {
    const MAX: usize = 5;
    let mut shown: Vec<String> = fragments.iter().take(MAX).map(|f| truncate(f, 60)).collect();
    if fragments.len() > MAX {
        shown.push(format!("+{}", fragments.len() - MAX));
    }
    shown.join(" | ")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}…")
    }
}

fn analyze_text(fragments: &[Fragment], text: &str) -> LegibilityReport {
    let hay = Haystack::new(text);
    let mut checks = Checks::new();
    let mut lost = Vec::new();

    for fragment in fragments {
        let level = hay.level(&fragment.text);
        classify_fragment(fragment, level, &mut checks, &mut lost);
    }
    check_reading_order(fragments, &hay, &mut checks);
    check_bullet_glyphs(fragments, text, &mut checks);

    let checks = checks.into_checks();
    let failed = checks.iter().any(|c| c.status == CheckStatus::Fail);
    LegibilityReport {
        verdict: if failed { LegibilityVerdict::Failed } else { LegibilityVerdict::Legible },
        checks,
        lost_fragments: lost,
    }
}

fn classify_fragment(fragment: &Fragment, level: MatchLevel, checks: &mut Checks, lost: &mut Vec<String>) {
    let text = fragment.text.as_str();
    let symbols = has_symbol_term(text);
    match level {
        MatchLevel::Exact => {}
        MatchLevel::Spacing => checks.flag(fragment.role.check(), CheckStatus::Warn, text),
        MatchLevel::Folded if has_accents(text) => checks.flag(CheckCode::Accents, CheckStatus::Warn, text),
        MatchLevel::Folded => checks.flag(fragment.role.check(), CheckStatus::Warn, text),
        MatchLevel::Skeleton if symbols => {
            checks.flag(CheckCode::TechnicalTerms, CheckStatus::Fail, text);
            lost.push(text.to_string());
        }
        MatchLevel::Skeleton => checks.flag(fragment.role.check(), CheckStatus::Warn, text),
        MatchLevel::Missing => {
            checks.flag(fragment.role.check(), CheckStatus::Fail, text);
            if symbols {
                checks.flag(CheckCode::TechnicalTerms, CheckStatus::Fail, text);
            }
            if has_accents(text) {
                checks.flag(CheckCode::Accents, CheckStatus::Fail, text);
            }
            lost.push(text.to_string());
        }
    }
}

/// Fragments shorter than this (in skeleton characters) are checked but do
/// not move the reading cursor, to avoid anchoring on an accidental match.
const ANCHOR_MIN_LEN: usize = 12;

fn check_reading_order(fragments: &[Fragment], hay: &Haystack, checks: &mut Checks) {
    let mut cursor = 0;
    for fragment in fragments.iter().filter(|f| f.role.is_ordered()) {
        let needle = skeleton(&fragment.text);
        if needle.is_empty() || !hay.skeleton.contains(&needle) {
            continue;
        }
        match hay.skeleton[cursor..].find(&needle) {
            Some(rel) => {
                if fragment.role.is_structural() || needle.len() >= ANCHOR_MIN_LEN {
                    cursor += rel;
                }
            }
            None => {
                let status = if fragment.role.is_structural() { CheckStatus::Fail } else { CheckStatus::Warn };
                checks.flag(CheckCode::ReadingOrder, status, &fragment.text);
            }
        }
    }
}

fn check_bullet_glyphs(fragments: &[Fragment], text: &str, checks: &mut Checks) {
    let has_bullets = fragments.iter().any(|f| f.role == Role::Bullet);
    let has_glyph = text.chars().any(|c| matches!(c, '•' | '◦' | '▪' | '‣' | '∙'));
    if has_bullets && !has_glyph {
        checks.flag(CheckCode::Bullets, CheckStatus::Warn, "•");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{section_title, DocEntry, DocLang, DocSection, SectionKind};

    fn doc() -> ResumeDoc {
        ResumeDoc {
            lang: DocLang::PtBr,
            name: "Ana Conceição".into(),
            headline: Some("Desenvolvedora backend".into()),
            contact: vec!["ana@example.com".into(), "São Paulo, SP".into()],
            sections: vec![
                DocSection {
                    kind: SectionKind::Experience,
                    title: section_title(SectionKind::Experience, DocLang::PtBr).into(),
                    entries: vec![
                        DocEntry {
                            title: "Engenheira de software".into(),
                            subtitle: Some("Vela Pagamentos · São Paulo".into()),
                            period: Some("jan 2021 – atual".into()),
                            bullets: vec!["Migração de serviços C++ para C# e .NET".into(), "Redução de 30% na latência".into()],
                            ..Default::default()
                        },
                        DocEntry {
                            title: "Desenvolvedora júnior".into(),
                            subtitle: Some("Atlas Logística".into()),
                            period: Some("mar 2018 – dez 2020".into()),
                            bullets: vec!["Integrações com PostgreSQL".into()],
                            ..Default::default()
                        },
                    ],
                },
                DocSection {
                    kind: SectionKind::Skills,
                    title: "Competências".into(),
                    entries: vec![DocEntry { tags: vec!["Java".into(), "C#".into(), "SQL".into()], ..Default::default() }],
                },
            ],
        }
    }

    fn render(doc: &ResumeDoc) -> String {
        let mut s = format!("{}\n{}\n{}\n", doc.name, doc.headline.as_deref().unwrap_or(""), doc.contact.join(" · "));
        for sec in &doc.sections {
            s.push_str(&format!("\n{}\n", sec.title));
            for e in &sec.entries {
                match &e.period {
                    Some(p) => s.push_str(&format!("{} · {p}\n", e.title)),
                    None => s.push_str(&format!("{}\n", e.title)),
                }
                if let Some(sub) = &e.subtitle {
                    s.push_str(&format!("{sub}\n"));
                }
                for b in &e.bullets {
                    s.push_str(&format!("• {b}\n"));
                }
                s.push_str(&e.tags.join(" · "));
                s.push('\n');
            }
        }
        s
    }

    fn analyze(text: &str) -> LegibilityReport {
        analyze_legibility(&doc(), &Extraction::Ok { text: text.into() })
    }

    fn status(report: &LegibilityReport, code: CheckCode) -> CheckStatus {
        report.checks.iter().find(|c| c.code == code).unwrap().status
    }

    #[test]
    fn faithful_extraction_is_legible() {
        let r = analyze(&render(&doc()));
        assert_eq!(r.verdict, LegibilityVerdict::Legible, "{r:#?}");
        assert!(r.lost_fragments.is_empty());
        assert!(r.checks.iter().all(|c| c.status == CheckStatus::Pass), "{r:#?}");
    }

    #[test]
    fn empty_complete_extraction_fails() {
        let r = analyze("  \n ");
        assert_eq!(r.verdict, LegibilityVerdict::Failed);
        assert_eq!(r.lost_fragments.len(), expected_fragments(&doc()).len());
    }

    #[test]
    fn error_and_timeout_are_inconclusive() {
        let e = analyze_legibility(&doc(), &Extraction::Error { message: "bad xref".into() });
        assert_eq!(e.verdict, LegibilityVerdict::Inconclusive);
        let t = analyze_legibility(&doc(), &Extraction::TimedOut);
        assert_eq!(t.verdict, LegibilityVerdict::Inconclusive);
        assert!(t.lost_fragments.is_empty());
    }

    #[test]
    fn missing_bullet_fails_and_is_listed() {
        let text = render(&doc()).replace("• Integrações com PostgreSQL\n", "");
        let r = analyze(&text);
        assert_eq!(r.verdict, LegibilityVerdict::Failed);
        assert_eq!(r.lost_fragments, vec!["Integrações com PostgreSQL".to_string()]);
        assert_eq!(status(&r, CheckCode::Bullets), CheckStatus::Fail);
    }

    #[test]
    fn lost_symbols_fail_technical_terms() {
        let text = render(&doc()).replace("C++ para C# e .NET", "C para C e NET");
        let r = analyze(&text);
        assert_eq!(r.verdict, LegibilityVerdict::Failed);
        assert_eq!(status(&r, CheckCode::TechnicalTerms), CheckStatus::Fail);
    }

    #[test]
    fn swapped_entries_fail_reading_order() {
        let full = render(&doc());
        let (head, rest) = full.split_once("Engenheira de software").unwrap();
        let (first, second_and_skills) = rest.split_once("Desenvolvedora júnior").unwrap();
        let (second, skills) = second_and_skills.split_once("\nCompetências").unwrap();
        let text = format!("{head}Desenvolvedora júnior{second}\nEngenheira de software{first}\nCompetências{skills}");
        let r = analyze(&text);
        assert_eq!(status(&r, CheckCode::ReadingOrder), CheckStatus::Fail, "{r:#?}");
        assert_eq!(r.verdict, LegibilityVerdict::Failed);
    }

    #[test]
    fn minor_issues_warn_but_stay_legible() {
        let text = render(&doc())
            .replace('•', "")
            .replace("Java · C# · SQL", "JavaC#SQL")
            .replace("Desenvolvedora backend", "Desenvolvedora back-\nend")
            .replace("ﬁ", "fi")
            .replace("Redução", "Reducao");
        let r = analyze(&text);
        assert_eq!(r.verdict, LegibilityVerdict::Legible, "{r:#?}");
        assert_eq!(status(&r, CheckCode::Bullets), CheckStatus::Warn);
        assert_eq!(status(&r, CheckCode::Accents), CheckStatus::Warn);
        assert_eq!(status(&r, CheckCode::SectionsPresent), CheckStatus::Warn);
    }

    #[test]
    fn ligatures_and_line_wraps_are_tolerated() {
        let mut d = doc();
        d.sections[0].entries[0].bullets[1] = "Profiling eficiente de filas".into();
        let text = render(&d).replace("Profiling eficiente de filas", "Pro\u{FB01}ling e\u{FB01}ciente\nde \u{FB01}las");
        let r = analyze_legibility(&d, &Extraction::Ok { text });
        assert_eq!(r.verdict, LegibilityVerdict::Legible, "{r:#?}");
    }

    #[test]
    fn expected_fragments_follow_reading_order() {
        let f = expected_fragments(&doc());
        assert_eq!(f[0], "Ana Conceição");
        let pos = |s: &str| f.iter().position(|x| x == s).unwrap();
        assert!(pos("Experiência") < pos("Engenheira de software"));
        assert!(pos("jan 2021 – atual") < pos("Desenvolvedora júnior"));
        assert!(f.contains(&"C#".to_string()));
    }

    #[test]
    fn section_titles_are_localized() {
        assert_eq!(section_title(SectionKind::Volunteer, DocLang::PtBr), "Trabalho voluntário");
        assert_eq!(section_title(SectionKind::Skills, DocLang::EnUs), "Skills");
    }

    #[test]
    fn serde_names_are_stable() {
        assert_eq!(serde_json::to_string(&DocLang::PtBr).unwrap(), "\"pt-BR\"");
        let ext = serde_json::to_value(Extraction::TimedOut).unwrap();
        assert_eq!(ext, serde_json::json!({"status": "TimedOut"}));
    }
}
