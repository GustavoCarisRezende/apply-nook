//! Requirement extraction from a job description.

use crate::mentions::Matcher;
use crate::text::{fold, words, year_phrases};
use crate::vocab::{builtin_dependencies, canonical_key};
use crate::{Condition, Lang, Mention, ReqKind, Requirement, SkillVocab};

/// Section of the job text the current line belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// No header seen yet.
    Unknown,
    Required,
    Preferred,
    /// Company description, benefits, responsibilities...
    Ignored,
}

const PREFERRED_HEADERS: &[&str] = &[
    "desejavel", "desejaveis", "diferenciais", "diferencial", "nice to have", "nice-to-have", "preferred", "bonus",
    "pluses", "good to have", "extras", "plus",
];
const REQUIRED_HEADERS: &[&str] = &[
    "requisitos", "requisito", "obrigatorio", "obrigatorios", "qualificacoes", "o que buscamos", "o que esperamos",
    "o que voce precisa", "voce precisa", "pre-requisitos", "requirements", "required", "qualifications", "must have",
    "must-have", "what you need", "what we're looking for", "what we are looking for", "what you bring", "you have",
    "you should have", "about you", "sobre voce", "perfil", "competencias",
];
const IGNORED_HEADERS: &[&str] = &[
    "sobre", "beneficios", "responsabilidades", "atividades", "o que voce vai fazer", "o que oferecemos", "about",
    "benefits", "perks", "responsibilities", "what you'll do", "what you will do", "the role", "who we are",
    "compensation", "salary", "salario", "location", "local", "we offer", "what we offer", "how to apply", "como se candidatar",
];

const PREFERRED_CUES: &[&str] = &[
    "desejavel", "diferencial", "nice to have", "is a plus", "a plus", "preferred", "preferably", "preferencialmente",
    "bonus", "sera um plus", "e um plus", "good to have",
];
const REQUIRED_CUES: &[&str] = &[
    "obrigatorio", "obrigatoria", "required", "must", "essencial", "imprescindivel", "necessario", "necessaria",
    "mandatory", "requisito",
];
const REQUIREMENT_WORDS: &[&str] = &[
    "experiencia", "conhecimento", "conhecimentos", "dominio", "vivencia", "proficiencia", "familiaridade", "anos",
    "experience", "knowledge", "proficiency", "proficient", "familiarity", "familiar", "years", "solid", "strong",
    "solida", "expertise",
];
/// Sentences about the job itself, not about the person ("Você vai trabalhar com…").
const DUTY_STARTS: &[&str] = &["voce vai ", "voce ira ", "voce sera ", "you will ", "you'll "];
const ANY_CUES: &[&str] = &["um dos", "uma das", "alguma das", "algum dos", "one of", "any of", "either"];
const OR_WORDS: &[&str] = &["ou", "or"];
const AND_WORDS: &[&str] = &["e", "and", "&", "plus"];

/// Extracts the requirements of a job description.
///
/// Splits the text into lines and sentences, tracks the priority from section
/// headers ("Requisitos", "Diferenciais", "Required", "Nice to have") and
/// inline cues ("obrigatório", "desejável", "is a plus"), builds the condition
/// from the skills mentioned (`All` for "e/and" and comma lists, `Any` for
/// "ou/or/um dos/one of", `Unsupported` for mixed connectors or no known skill),
/// reads minimum years and appends suggested dependencies (Spring Boot → Java).
/// Company prose, benefits and responsibilities are ignored.
pub fn extract_requirements(job_text: &str, lang: Lang, vocab: &[SkillVocab]) -> Vec<Requirement> {
    let matcher = Matcher::new(vocab);
    let mut section = Section::Unknown;
    let mut out: Vec<Requirement> = Vec::new();
    for raw_line in job_text.lines() {
        let line = strip_bullet(raw_line);
        if line.is_empty() {
            continue;
        }
        let (header, rest) = split_header(line, &|t| !matcher.mentions(t, lang).is_empty());
        if let Some(s) = header {
            section = s;
            if rest.is_empty() {
                continue;
            }
        }
        for sentence in sentences(rest) {
            if is_duty(sentence) && matcher.mentions(sentence, lang).is_empty() {
                continue;
            }
            if let Some((kind, condition, min_years)) = analyze_sentence(sentence, section, lang, &matcher) {
                out.push(Requirement { id: out.len() as u32 + 1, kind, excerpt: sentence.to_string(), condition, min_years });
            }
        }
    }
    add_dependencies(&mut out, vocab);
    out
}

fn is_duty(sentence: &str) -> bool {
    let f = fold(sentence);
    DUTY_STARTS.iter().any(|s| f.starts_with(s))
}

fn strip_bullet(line: &str) -> &str {
    let t = line.trim();
    let t = t.trim_start_matches(['-', '*', '•', '·', '◦', '▪', '–', '—', '>']);
    let digits = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    let t = if digits > 0 && t[digits..].starts_with(['.', ')']) { &t[digits + 1..] } else { t };
    t.trim()
}

/// Recognizes a header line ("Requisitos:", "Nice to have") or an inline
/// header ("Requisitos: Java e SQL"); returns the section and the remaining text.
/// A line that mentions a known skill is content, never a header.
fn split_header<'a>(line: &'a str, has_skill: &dyn Fn(&str) -> bool) -> (Option<Section>, &'a str) {
    if let Some((head, rest)) = line.split_once(':') {
        if let Some(s) = header_section(head).filter(|_| !has_skill(head)) {
            return (Some(s), rest.trim());
        }
    }
    match header_section(line).filter(|_| !has_skill(line)) {
        Some(s) => (Some(s), ""),
        None => (None, line),
    }
}

fn header_section(text: &str) -> Option<Section> {
    let f = fold(text.trim().trim_end_matches([':', '.', '!']));
    if f.is_empty() || words(&f).len() > 6 || text.trim_end().ends_with(['.', ';', ',']) {
        return None;
    }
    let longest = |list: &[&str]| list.iter().filter(|k| contains_phrase(&f, k)).map(|k| k.len()).max();
    if longest(PREFERRED_HEADERS).is_some() {
        return Some(Section::Preferred);
    }
    // "About you" (requirements) beats "About" (company prose): longest phrase wins.
    match (longest(REQUIRED_HEADERS), longest(IGNORED_HEADERS)) {
        (Some(r), Some(i)) if r >= i => Some(Section::Required),
        (_, Some(_)) => Some(Section::Ignored),
        (Some(_), None) => Some(Section::Required),
        (None, None) => None,
    }
}

/// Whether the folded text contains the phrase on word boundaries.
pub(crate) fn contains_phrase(folded: &str, phrase: &str) -> bool {
    folded.match_indices(phrase).any(|(i, _)| {
        let before = folded[..i].chars().next_back();
        let after = folded[i + phrase.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// Splits a line into sentences at `. `, `; `, `! ` and `? ` (not inside `.NET` or `Node.js`).
fn sentences(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes: Vec<(usize, char)> = line.char_indices().collect();
    for (k, (i, c)) in bytes.iter().enumerate() {
        let next_ws = bytes.get(k + 1).is_none_or(|(_, n)| n.is_whitespace());
        if matches!(c, '.' | ';' | '!' | '?') && next_ws {
            push_sentence(&mut out, &line[start..i + c.len_utf8()]);
            start = i + c.len_utf8();
        }
    }
    push_sentence(&mut out, &line[start..]);
    out
}

fn push_sentence<'a>(out: &mut Vec<&'a str>, s: &'a str) {
    let s = s.trim();
    if s.chars().filter(|c| c.is_alphanumeric()).count() >= 2 {
        out.push(s);
    }
}

fn analyze_sentence(sentence: &str, section: Section, lang: Lang, matcher: &Matcher) -> Option<(ReqKind, Condition, Option<f32>)> {
    if section == Section::Ignored {
        return None;
    }
    let f = fold(sentence);
    let preferred_cue = PREFERRED_CUES.iter().any(|c| contains_phrase(&f, c));
    let required_cue = REQUIRED_CUES.iter().any(|c| contains_phrase(&f, c));
    let mentions: Vec<Mention> = matcher.mentions(sentence, lang).into_iter().filter(|m| !m.negated).collect();
    let looks_like_requirement = REQUIREMENT_WORDS.iter().any(|w| contains_phrase(&f, w));
    let kind = match (section, preferred_cue, required_cue) {
        (_, true, _) => ReqKind::Preferred,
        (_, false, true) => ReqKind::Required,
        (Section::Preferred, ..) => ReqKind::Preferred,
        (Section::Required, ..) => ReqKind::Required,
        _ if !mentions.is_empty() && looks_like_requirement => ReqKind::Required,
        _ => return None,
    };
    let min_years = year_phrases(&f).into_iter().map(|(_, n)| n).reduce(f32::min);
    Some((kind, build_condition(sentence, &mentions), min_years))
}

/// Connector found between two consecutive mentions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gap {
    Or,
    And,
    Neutral,
}

fn classify_gap(gap: &str) -> Gap {
    let f = fold(gap).replace("e/ou", " ou ").replace("and/or", " or ");
    let ws = words(&f);
    if f.contains('/') || ws.iter().any(|w| OR_WORDS.contains(w)) {
        Gap::Or
    } else if f.contains('&') || ws.iter().any(|w| AND_WORDS.contains(w)) || contains_phrase(&f, "bem como") || contains_phrase(&f, "as well as") {
        Gap::And
    } else {
        Gap::Neutral
    }
}

fn build_condition(sentence: &str, mentions: &[Mention]) -> Condition {
    let mut skills: Vec<&str> = Vec::new();
    let mut gaps: Vec<Gap> = Vec::new();
    let mut prev_end: Option<usize> = None;
    for m in mentions {
        if skills.contains(&m.skill.as_str()) {
            prev_end = Some(m.end);
            continue;
        }
        if let Some(end) = prev_end {
            gaps.push(classify_gap(&sentence[end..m.start]));
        }
        skills.push(&m.skill);
        prev_end = Some(m.end);
    }
    match skills.len() {
        0 => Condition::Unsupported(sentence.to_string()),
        1 => Condition::Skill(skills[0].to_string()),
        _ => {
            let first = mentions.first().map_or(0, |m| m.start);
            let any_cue = ANY_CUES.iter().any(|c| contains_phrase(&fold(&sentence[..first]), c));
            let has_or = any_cue || gaps.contains(&Gap::Or);
            let has_and = gaps.contains(&Gap::And);
            let leaves = skills.iter().map(|s| Condition::Skill(s.to_string())).collect();
            match (has_or, has_and) {
                (true, true) => Condition::Unsupported(sentence.to_string()),
                (true, false) => Condition::Any(leaves),
                _ => Condition::All(leaves),
            }
        }
    }
}

/// Skills referenced by a condition (canonical names, in order).
pub(crate) fn condition_skills(c: &Condition) -> Vec<String> {
    match c {
        Condition::Skill(s) => vec![s.clone()],
        Condition::All(v) | Condition::Any(v) => v.iter().flat_map(condition_skills).collect(),
        Condition::Unsupported(_) => Vec::new(),
    }
}

fn add_dependencies(reqs: &mut Vec<Requirement>, vocab: &[SkillVocab]) {
    let asked: Vec<(String, String)> = reqs
        .iter()
        .flat_map(|r| condition_skills(&r.condition).into_iter().map(move |s| (canonical_key(&s, vocab), r.excerpt.clone())))
        .collect();
    let mut added: Vec<String> = Vec::new();
    for (skill, dep) in builtin_dependencies() {
        let skill_key = canonical_key(skill, vocab);
        let dep_key = canonical_key(dep, vocab);
        let Some((_, excerpt)) = asked.iter().find(|(k, _)| *k == skill_key) else { continue };
        if asked.iter().any(|(k, _)| *k == dep_key) || added.contains(&dep_key) {
            continue;
        }
        added.push(dep_key.clone());
        let name = vocab.iter().find(|v| canonical_key(&v.name, vocab) == dep_key).map_or(dep.to_string(), |v| v.name.clone());
        reqs.push(Requirement {
            id: reqs.len() as u32 + 1,
            kind: ReqKind::SuggestedDependency,
            excerpt: excerpt.clone(),
            condition: Condition::Skill(name),
            min_years: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin_vocab;

    fn reqs(text: &str, lang: Lang) -> Vec<Requirement> {
        extract_requirements(text, lang, &builtin_vocab())
    }

    fn skill(s: &str) -> Condition {
        Condition::Skill(s.into())
    }

    #[test]
    fn sections_and_priorities() {
        let text = "Sobre nós\nSomos uma fintech que usa Java desde 2010.\n\nRequisitos\n- Experiência com Java e SQL\n- Inglês avançado\n\nDiferenciais\n- Docker\n";
        let r = reqs(text, Lang::PtBr);
        assert_eq!(r.len(), 3, "{r:#?}");
        assert_eq!(r[0].kind, ReqKind::Required);
        assert_eq!(r[0].condition, Condition::All(vec![skill("Java"), skill("SQL")]));
        assert!(matches!(r[1].condition, Condition::Unsupported(_)));
        assert_eq!(r[2].kind, ReqKind::Preferred);
        assert_eq!(r[2].condition, skill("Docker"));
    }

    #[test]
    fn or_lists_and_one_of() {
        let r = reqs("Requirements:\n- Java, Kotlin or Scala\n- One of: Python, Go\n- Java/Kotlin", Lang::EnUs);
        assert!(matches!(&r[0].condition, Condition::Any(v) if v.len() == 3));
        assert_eq!(r[1].condition, Condition::Any(vec![skill("Python"), skill("Go")]));
        assert_eq!(r[2].condition, Condition::Any(vec![skill("Java"), skill("Kotlin")]));
    }

    #[test]
    fn mixed_connectors_are_unsupported() {
        let r = reqs("Requisitos:\n- Java ou Kotlin e SQL", Lang::PtBr);
        assert!(matches!(r[0].condition, Condition::Unsupported(_)));
    }

    #[test]
    fn min_years_pt_en() {
        let r = reqs("Requisitos\n- Pelo menos três anos de experiência com Java", Lang::PtBr);
        assert_eq!(r[0].min_years, Some(3.0));
        let r = reqs("Requirements\n- At least three years of Java experience\n- 5+ years with Python", Lang::EnUs);
        assert_eq!(r[0].min_years, Some(3.0));
        assert_eq!(r[1].min_years, Some(5.0));
    }

    #[test]
    fn inline_cues_without_headers() {
        let text = "We are a fast-growing startup.\nExperience with Go is required. Knowledge of Kubernetes is a plus.";
        let r = reqs(text, Lang::EnUs);
        assert_eq!(r.len(), 2, "{r:#?}");
        assert_eq!((r[0].kind, &r[0].condition), (ReqKind::Required, &skill("Go")));
        assert_eq!((r[1].kind, &r[1].condition), (ReqKind::Preferred, &skill("Kubernetes")));
    }

    #[test]
    fn suggested_dependency() {
        let r = reqs("Requisitos:\n- Experiência com Spring Boot", Lang::PtBr);
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].kind, ReqKind::SuggestedDependency);
        assert_eq!(r[1].condition, skill("Java"));
        let r = reqs("Requisitos:\n- Spring Boot\n- Java", Lang::PtBr);
        assert!(r.iter().all(|x| x.kind != ReqKind::SuggestedDependency));
    }

    #[test]
    fn inline_header_with_content() {
        let r = reqs("Requisitos: Java e SQL. Desejável: Docker.", Lang::PtBr);
        assert_eq!(r[0].condition, Condition::All(vec![skill("Java"), skill("SQL")]));
    }
}
