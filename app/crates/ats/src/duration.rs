//! Experience duration from explicit date ranges and declarations.

use std::sync::OnceLock;

use regex::Regex;

use crate::text::{fold, year_phrases};
use crate::Mention;

/// A month as `year * 12 + (month - 1)`.
pub(crate) type MonthIndex = i32;

/// Month index of the reference "today" used for open ranges ("atual", "present").
pub(crate) fn month_index(year: i32, month: u32) -> MonthIndex {
    year * 12 + month as i32 - 1
}

const MONTHS: &[(&str, u32)] = &[
    ("janeiro", 1), ("january", 1), ("jan", 1), ("fevereiro", 2), ("february", 2), ("fev", 2), ("feb", 2),
    ("marco", 3), ("march", 3), ("mar", 3), ("abril", 4), ("april", 4), ("abr", 4), ("apr", 4), ("maio", 5),
    ("may", 5), ("mai", 5), ("junho", 6), ("june", 6), ("jun", 6), ("julho", 7), ("july", 7), ("jul", 7),
    ("agosto", 8), ("august", 8), ("ago", 8), ("aug", 8), ("setembro", 9), ("september", 9), ("sept", 9),
    ("set", 9), ("sep", 9), ("outubro", 10), ("october", 10), ("out", 10), ("oct", 10), ("novembro", 11),
    ("november", 11), ("nov", 11), ("dezembro", 12), ("december", 12), ("dez", 12), ("dec", 12),
];

const PRESENT: &str = r"atualmente|atual|presente|o momento|hoje|present|current|currently|now|today";

fn range_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let month = MONTHS.iter().map(|(m, _)| *m).collect::<Vec<_>>().join("|");
        let point = format!(r"(?:(?:{month})\.?(?:\s+de\s+|\s*/\s*|\s+)\d{{4}}|\d{{1,2}}/\d{{4}}|\d{{4}})");
        let pattern = format!(
            r"\b(?:(?P<a>{point})\s*(?:-|–|—|\ba\b|\bate\b|\bto\b|\buntil\b|\bthrough\b)\s*(?P<b>{point}|{PRESENT})|(?:desde|since)\s+(?P<c>{point}))\b"
        );
        Regex::new(&pattern).expect("valid date regex")
    })
}

/// Parses one date point. `end` selects the exclusive end of the period.
fn parse_point(s: &str, end: bool, today: MonthIndex) -> Option<MonthIndex> {
    let s = s.trim();
    if PRESENT.split('|').any(|p| p == s) {
        return Some(today + 1);
    }
    let year: i32 = s[s.len().checked_sub(4)?..].parse().ok()?;
    if !(1950..=2100).contains(&year) {
        return None;
    }
    let month = if let Some((m, _)) = s.split_once('/').filter(|(m, _)| m.chars().all(|c| c.is_ascii_digit())) {
        m.parse::<u32>().ok().filter(|m| (1..=12).contains(m))
    } else {
        MONTHS.iter().find(|(name, _)| s.starts_with(name)).map(|(_, n)| *n)
    };
    Some(match (month, end) {
        (Some(m), false) => month_index(year, m),
        (Some(m), true) => month_index(year, m) + 1,
        // A bare year counts from January to January (conservative).
        (None, _) => month_index(year, 1),
    })
}

/// Explicit date ranges in a line, as half-open month intervals.
pub(crate) fn periods(line: &str, today: MonthIndex) -> Vec<(MonthIndex, MonthIndex)> {
    let f = fold(line);
    range_regex()
        .captures_iter(&f)
        .filter_map(|c| {
            let (start, end) = match (c.name("a"), c.name("b"), c.name("c")) {
                (Some(a), Some(b), _) => (parse_point(a.as_str(), false, today)?, parse_point(b.as_str(), true, today)?),
                (_, _, Some(c)) => (parse_point(c.as_str(), false, today)?, today + 1),
                _ => return None,
            };
            (end > start).then_some((start, end))
        })
        .collect()
}

/// Section titles that end an entry block (pt-BR and en-US).
const SECTION_TITLES: &[&str] = &[
    "experiencia", "experiencias", "experiencia profissional", "experience", "work experience", "projetos", "projects",
    "competencias", "skills", "formacao", "education", "idiomas", "languages", "certificacoes", "certifications",
    "trabalho voluntario", "volunteer work", "links", "resumo", "summary",
];

/// A block of lines that belongs to one entry, with its byte range.
struct Block {
    start: usize,
    end: usize,
    periods: Vec<(MonthIndex, MonthIndex)>,
}

/// Splits the text into entry blocks: a section title closes a block and a
/// line with a date range starts a new one (the template puts the period on
/// the entry's first line). Blank lines do not close blocks: pdf-extract emits
/// them between the lines of one entry.
fn blocks(text: &str, today: MonthIndex) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut offset = 0;
    let mut open = false;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim();
        let folded = fold(trimmed);
        if trimmed.is_empty() {
            if let Some(last) = out.last_mut().filter(|_| open) {
                last.end = offset;
            }
            continue;
        }
        if SECTION_TITLES.contains(&folded.as_str()) {
            open = false;
            continue;
        }
        let found = periods(trimmed, today);
        if !found.is_empty() || !open {
            out.push(Block { start, end: offset, periods: found });
            open = true;
        } else if let Some(last) = out.last_mut() {
            last.end = offset;
        }
    }
    out
}

/// Years of experience with a skill supported by the text, or `None` when no
/// positive mention has an explicit period or declaration.
///
/// Uses explicit declarations near the mention ("5 anos de Java", "5 years of
/// Java") and the date ranges of the entry blocks that mention the skill,
/// merging overlapping intervals.
pub(crate) fn skill_years(text: &str, mentions: &[&Mention], today: MonthIndex) -> Option<f32> {
    let blocks = blocks(text, today);
    let mut intervals = Vec::new();
    let mut declared: Option<f32> = None;
    for m in mentions.iter().filter(|m| !m.negated) {
        if let Some(b) = blocks.iter().find(|b| b.start <= m.start && m.start < b.end) {
            intervals.extend(b.periods.iter().copied());
        }
        if let Some(y) = declared_years(text, m) {
            declared = Some(declared.map_or(y, |d: f32| d.max(y)));
        }
    }
    let merged = (!intervals.is_empty()).then(|| merged_months(intervals) as f32 / 12.0);
    match (merged, declared) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// Words between a "N anos/years" phrase and the mention for it to count.
const DECLARATION_WINDOW: usize = 6;

fn declared_years(text: &str, m: &Mention) -> Option<f32> {
    let sentence_start = text[..m.start].rfind(['.', '\n', ';']).map_or(0, |i| i + 1);
    let sentence_end = text[m.end..].find(['\n', ';']).map_or(text.len(), |i| m.end + i);
    let sentence = &text[sentence_start..sentence_end];
    let folded = fold(sentence);
    let mention_char = text[sentence_start..m.start].chars().count();
    year_phrases(&folded)
        .into_iter()
        .filter(|(pos, _)| {
            let (a, b) = if *pos < mention_char { (*pos, mention_char) } else { (mention_char, *pos) };
            folded.chars().skip(a).take(b - a).filter(|c| c.is_whitespace()).count() <= DECLARATION_WINDOW
        })
        .map(|(_, y)| y)
        .reduce(f32::max)
}

/// Total months covered by the intervals, counting overlaps once.
pub(crate) fn merged_months(mut intervals: Vec<(MonthIndex, MonthIndex)>) -> i32 {
    intervals.sort_unstable();
    let mut total = 0;
    let mut current: Option<(MonthIndex, MonthIndex)> = None;
    for (s, e) in intervals {
        current = match current {
            Some((cs, ce)) if s <= ce => Some((cs, ce.max(e))),
            Some((cs, ce)) => {
                total += ce - cs;
                Some((s, e))
            }
            None => Some((s, e)),
        };
    }
    total + current.map_or(0, |(s, e)| e - s)
}

/// Whether a text contains a date range (used to judge lost fragments).
pub(crate) fn has_period(text: &str, today: MonthIndex) -> bool {
    !periods(text, today).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{builtin_vocab, find_mentions, Lang};

    const TODAY: MonthIndex = 2026 * 12 + 11;

    fn months(line: &str) -> Vec<i32> {
        periods(line, TODAY).into_iter().map(|(s, e)| e - s).collect()
    }

    #[test]
    fn parses_common_formats() {
        assert_eq!(months("Dev · jan 2019 – mar 2021"), vec![27]);
        assert_eq!(months("janeiro de 2019 a março de 2021"), vec![27]);
        assert_eq!(months("2019–2021"), vec![24]);
        assert_eq!(months("03/2019 - 02/2020"), vec![12]);
        assert_eq!(months("Jan 2025 – Present"), vec![24]);
        assert_eq!(months("dez 2025 - atual"), vec![13]);
        assert_eq!(months("since 2025"), vec![24]);
        assert!(months("CEP 01310-100, 2000 funcionários").is_empty());
    }

    #[test]
    fn overlaps_count_once() {
        assert_eq!(merged_months(vec![(0, 24), (12, 36)]), 36);
        assert_eq!(merged_months(vec![(0, 12), (24, 36)]), 24);
    }

    fn years(text: &str, skill: &str) -> Option<f32> {
        let m = find_mentions(text, Lang::PtBr, &builtin_vocab());
        let refs: Vec<&Mention> = m.iter().filter(|x| x.skill == skill).collect();
        skill_years(text, &refs, TODAY)
    }

    #[test]
    fn durations_from_blocks_and_declarations() {
        let text = "Experiência\nDev Java · jan 2018 – dez 2019\nEmpresa A\n• APIs\nDev · jan 2019 – dez 2020\nEmpresa B\n• Java e Kotlin\n\nCompetências\nPython";
        assert_eq!(years(text, "Java"), Some(3.0));
        assert_eq!(years(text, "Kotlin"), Some(2.0));
        assert_eq!(years(text, "Python"), None);
        assert_eq!(years("Tenho 5 anos de experiência com Go", "Go"), Some(5.0));
    }
}
