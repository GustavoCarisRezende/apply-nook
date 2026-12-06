//! Skill mentions in a text, with word boundaries, symbols and negation.

use crate::text::{fold, words, Folded};
use crate::{Lang, Mention, SkillVocab};

/// Common words that are also skill names: matched only with the vocabulary's
/// capitalization (or in upper case), e.g. `Go`, `REST`, `Swift`.
const STRICT_WORDS: &[&str] = &["go", "rest", "swift", "express", "rails", "react", "spark", "dart", "node", "vue", "c"];

/// A compiled alias.
struct Pattern {
    skill: usize,
    chars: Vec<char>,
    strict: bool,
}

impl Pattern {
    fn new(skill: usize, alias: &str) -> Option<Self> {
        let alias = alias.trim();
        if alias.is_empty() {
            return None;
        }
        let folded = fold(alias);
        let strict = (alias.chars().count() <= 2 && alias.chars().all(char::is_alphabetic))
            || STRICT_WORDS.contains(&folded.as_str());
        let chars = if strict { alias.chars().collect() } else { folded.chars().collect() };
        Some(Pattern { skill, chars, strict })
    }

    /// Length in chars of the match starting at `i`, if any.
    fn match_at(&self, text: &Folded, i: usize) -> Option<usize> {
        let upper: Vec<char> = if self.strict { self.chars.iter().flat_map(|c| c.to_uppercase()).collect() } else { Vec::new() };
        self.match_with(text, i, &self.chars).or_else(|| if self.strict { self.match_with(text, i, &upper) } else { None })
    }

    fn match_with(&self, text: &Folded, i: usize, pat: &[char]) -> Option<usize> {
        let src = if self.strict { &text.orig } else { &text.folded };
        let mut j = i;
        for &p in pat {
            if p == ' ' {
                let start = j;
                while j < src.len() && (src[j].is_whitespace() || src[j] == '-') {
                    j += 1;
                }
                if j == start {
                    return None;
                }
            } else if j < src.len() && src[j] == p {
                j += 1;
            } else {
                return None;
            }
        }
        boundary_after(text, j, self.strict).then_some(j - i)
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}

fn boundary_before(text: &Folded, i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = text.folded[i - 1];
    if is_word(prev) || prev == '@' || prev == '_' {
        return false;
    }
    // `ASP.NET`, `foo.js`: a dot glued to a word is not a boundary.
    !(prev == '.' && i >= 2 && is_word(text.folded[i - 2]) && is_word(text.folded[i]))
}

fn boundary_after(text: &Folded, j: usize, strict: bool) -> bool {
    let Some(&next) = text.folded.get(j) else { return true };
    if is_word(next) || matches!(next, '+' | '#' | '@' | '_') {
        return false;
    }
    let after = text.folded.get(j + 1).copied();
    if next == '.' && after.is_some_and(is_word) {
        return false;
    }
    // `Go-to-market`, `REST-like`: strict words glued by a hyphen are prose.
    !(strict && next == '-' && after.is_some_and(is_word))
}

/// Compiled vocabulary: patterns sorted longest first.
pub(crate) struct Matcher<'a> {
    vocab: &'a [SkillVocab],
    patterns: Vec<Pattern>,
}

impl<'a> Matcher<'a> {
    pub fn new(vocab: &'a [SkillVocab]) -> Self {
        let mut patterns: Vec<Pattern> = vocab
            .iter()
            .enumerate()
            .flat_map(|(i, v)| std::iter::once(&v.name).chain(v.aliases.iter()).filter_map(move |a| Pattern::new(i, a)))
            .collect();
        // Stable sort keeps vocabulary order (profile first) among equal lengths.
        patterns.sort_by_key(|p| std::cmp::Reverse(p.chars.len()));
        Matcher { vocab, patterns }
    }

    /// All skill mentions, non-overlapping, longest alias first.
    pub fn mentions(&self, text: &str, lang: Lang) -> Vec<Mention> {
        let f = Folded::new(text);
        let mut out = Vec::new();
        let mut i = 0;
        while i < f.len() {
            let found = boundary_before(&f, i)
                .then(|| self.patterns.iter().find_map(|p| p.match_at(&f, i).map(|n| (p.skill, n))))
                .flatten();
            match found {
                Some((skill, n)) => {
                    out.push(Mention {
                        skill: self.vocab[skill].name.clone(),
                        start: f.offsets[i],
                        end: f.offsets[i + n],
                        negated: false,
                    });
                    i += n;
                }
                None => i += 1,
            }
        }
        mark_negations(text, lang, &mut out);
        out
    }
}

/// Finds the skills of the vocabulary mentioned in a text.
///
/// Matching is case- and accent-insensitive for words, preserves symbols
/// (`C++` ≠ `C`, `C#`, `.NET`), respects word boundaries and prefers the
/// longest alias. Mentions in a negative context ("sem experiência em AWS",
/// "no AWS experience") have `negated = true`.
pub fn find_mentions(text: &str, lang: Lang, vocab: &[SkillVocab]) -> Vec<Mention> {
    Matcher::new(vocab).mentions(text, lang)
}

/// Negation cues valid anywhere in the clause window before the mention.
const STRONG_CUES: &[&str] = &["nao", "nunca", "nenhum", "nenhuma", "jamais", "not", "never", "lack", "lacks", "lacking", "unfamiliar", "nor", "nem"];
/// Cues that negate only when followed by the skill or by experience words.
const WEAK_CUES_PT: &[&str] = &["sem"];
const WEAK_CUES_EN: &[&str] = &["without", "no"];
/// Words allowed between a weak cue and the skill ("sem experiência prévia em").
const FILLER: &[&str] = &[
    "experiencia", "experiencias", "conhecimento", "conhecimentos", "contato", "vivencia", "pratica", "previa", "previo",
    "profissional", "solida", "em", "com", "de", "do", "da", "experience", "knowledge", "exposure", "prior", "previous",
    "professional", "hands", "on", "with", "in", "of", "any", "using", "real", "commercial",
];
/// Words after a strong cue that cancel it ("não só", "not only").
const CANCEL_AFTER: &[&str] = &["so", "apenas", "somente", "only", "just", "limited"];
/// Words that start a new clause.
const CONTRAST: &[&str] = &["mas", "porem", "contudo", "entretanto", "but", "however", "although", "though", "while"];
/// Words allowed between items of a negated list.
const LIST_GLUE: &[&str] = &["e", "ou", "and", "or", "nor", "nem"];
/// Words looked at before a mention.
const WINDOW: usize = 7;

fn mark_negations(text: &str, lang: Lang, mentions: &mut [Mention]) {
    for k in 0..mentions.len() {
        let negated = is_negated(text, lang, mentions[k].start)
            || (k > 0 && mentions[k - 1].negated && is_list_gap(&text[mentions[k - 1].end..mentions[k].start]));
        mentions[k].negated = negated;
    }
}

fn clause_before(text: &str, start: usize) -> &str {
    let before = &text[..start];
    let cut = before
        .char_indices()
        .filter(|(i, c)| match c {
            ';' | ':' | '!' | '?' | '\n' | '(' | ')' | ',' => true,
            '.' => before[i + 1..].chars().next().is_none_or(char::is_whitespace),
            _ => false,
        })
        .map(|(i, c)| i + c.len_utf8())
        .next_back()
        .unwrap_or(0);
    &before[cut..]
}

fn is_negated(text: &str, lang: Lang, start: usize) -> bool {
    let clause = fold(clause_before(text, start)).replace("n't", " not");
    let all = words(&clause);
    let from = all.iter().rposition(|w| CONTRAST.contains(w)).map_or(0, |p| p + 1);
    let ws = &all[from..];
    let ws = &ws[ws.len().saturating_sub(WINDOW)..];
    ws.iter().enumerate().any(|(i, w)| {
        let rest = &ws[i + 1..];
        if STRONG_CUES.contains(w) {
            return !rest.first().is_some_and(|n| CANCEL_AFTER.contains(n));
        }
        let weak = WEAK_CUES_PT.contains(w) || (lang == Lang::EnUs && WEAK_CUES_EN.contains(w));
        weak && rest.iter().all(|r| FILLER.contains(r))
    })
}

fn is_list_gap(gap: &str) -> bool {
    let f = fold(gap);
    f.chars().all(|c| c.is_whitespace() || matches!(c, ',' | '/' | '&') || c.is_alphabetic())
        && words(&f).iter().all(|w| LIST_GLUE.contains(w))
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin_vocab;

    fn skills(text: &str, lang: Lang) -> Vec<(String, bool)> {
        find_mentions(text, lang, &builtin_vocab()).into_iter().map(|m| (m.skill, m.negated)).collect()
    }

    fn names(text: &str) -> Vec<String> {
        skills(text, Lang::EnUs).into_iter().map(|s| s.0).collect()
    }

    #[test]
    fn symbols_are_preserved() {
        assert_eq!(names("C++, C#, .NET and C"), vec!["C++", "C#", ".NET", "C"]);
        assert_eq!(names("ASP.NET Core"), vec!["ASP.NET"]);
        assert!(names("c++").contains(&"C++".to_string()));
        assert!(!names("Vitamin C++ fans").contains(&"C".to_string()));
    }

    #[test]
    fn aliases_and_accents() {
        assert_eq!(names("ReactJS, react.js e Node, Postgres"), vec!["React", "React", "Node.js", "PostgreSQL"]);
        assert_eq!(skills("Testes automatizados e acessibilidade", Lang::PtBr)[0].0, "Automated testing");
        assert_eq!(names("Spring  Boot"), vec!["Spring Boot"]);
    }

    #[test]
    fn word_boundaries() {
        assert!(names("javascript").contains(&"JavaScript".to_string()));
        assert!(!names("javascript").contains(&"Java".to_string()));
        assert!(names("dockerized gopher").is_empty());
    }

    #[test]
    fn go_only_in_skill_contexts() {
        assert_eq!(names("Services in Go and Golang"), vec!["Go", "Go"]);
        assert!(names("we go to market; go-to-market; Go-to-market").is_empty());
    }

    #[test]
    fn negation_pt_and_en() {
        assert_eq!(skills("Sem experiência em AWS", Lang::PtBr), vec![("AWS".into(), true)]);
        assert_eq!(skills("Não tenho experiência com Docker e Kubernetes", Lang::PtBr), vec![("Docker".into(), true), ("Kubernetes".into(), true)]);
        assert_eq!(skills("No AWS experience", Lang::EnUs), vec![("AWS".into(), true)]);
        assert_eq!(skills("I am not familiar with Kafka", Lang::EnUs), vec![("Kafka".into(), true)]);
        assert_eq!(skills("Built it without AWS, using Azure", Lang::EnUs), vec![("AWS".into(), true), ("Azure".into(), false)]);
        assert_eq!(skills("I haven't used Rust", Lang::EnUs), vec![("Rust".into(), true)]);
    }

    #[test]
    fn negation_does_not_leak() {
        assert_eq!(skills("Migrei serviços sem downtime usando Kubernetes", Lang::PtBr), vec![("Kubernetes".into(), false)]);
        assert_eq!(skills("Não só Java, mas também Kotlin", Lang::PtBr), vec![("Java".into(), false), ("Kotlin".into(), false)]);
        assert_eq!(skills("Atuei no projeto com Java", Lang::PtBr), vec![("Java".into(), false)]);
        assert_eq!(skills("Sem experiência em AWS. Uso Docker.", Lang::PtBr), vec![("AWS".into(), true), ("Docker".into(), false)]);
    }
}
