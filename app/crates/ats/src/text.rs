//! Character-level folding with offsets back into the original text.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Lowercases and strips diacritics from one character.
pub(crate) fn fold_char(c: char) -> char {
    let c = match c {
        '’' | '‘' | '`' => '\'',
        '‐' | '‑' | '‒' | '−' => '-',
        '\u{00A0}' | '\u{2009}' | '\u{202F}' => ' ',
        c => c,
    };
    let base = c.nfd().find(|d| !is_combining_mark(*d)).unwrap_or(c);
    base.to_lowercase().next().unwrap_or(base)
}

/// Folds a whole string (lowercase, no diacritics).
pub(crate) fn fold(s: &str) -> String {
    s.nfc().map(fold_char).collect()
}

/// A text as parallel arrays of original chars, folded chars and byte offsets.
pub(crate) struct Folded {
    /// Original characters.
    pub orig: Vec<char>,
    /// Folded characters, one per original character.
    pub folded: Vec<char>,
    /// Byte offset of each character in the original text, plus the total length.
    pub offsets: Vec<usize>,
}

impl Folded {
    pub fn new(text: &str) -> Self {
        let mut orig = Vec::new();
        let mut offsets = Vec::new();
        for (i, c) in text.char_indices() {
            orig.push(c);
            offsets.push(i);
        }
        offsets.push(text.len());
        let folded = orig.iter().map(|c| fold_char(*c)).collect();
        Folded { orig, folded, offsets }
    }

    pub fn len(&self) -> usize {
        self.orig.len()
    }
}

/// Splits a folded text into words made of letters, digits and `+#.'` inner symbols.
pub(crate) fn words(folded: &str) -> Vec<&str> {
    folded
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '+' | '#' | '\'')))
        .filter(|w| !w.is_empty())
        .collect()
}

/// Parses a number written with digits or as a word (pt/en, one to ten).
pub(crate) fn parse_number(word: &str) -> Option<f32> {
    let w = word.trim_matches(|c: char| c == '+' || c == '-');
    if let Ok(n) = w.parse::<f32>() {
        return Some(n);
    }
    if let Some((a, _)) = w.split_once('-') {
        return a.parse::<f32>().ok();
    }
    const WORDS: &[(&str, f32)] = &[
        ("um", 1.0), ("uma", 1.0), ("one", 1.0), ("dois", 2.0), ("duas", 2.0), ("two", 2.0),
        ("tres", 3.0), ("three", 3.0), ("quatro", 4.0), ("four", 4.0), ("cinco", 5.0), ("five", 5.0),
        ("seis", 6.0), ("six", 6.0), ("sete", 7.0), ("seven", 7.0), ("oito", 8.0), ("eight", 8.0),
        ("nove", 9.0), ("nine", 9.0), ("dez", 10.0), ("ten", 10.0),
    ];
    WORDS.iter().find(|(name, _)| *name == w).map(|(_, n)| *n)
}

/// Finds "N anos" / "N years" phrases in a folded text and returns
/// `(char_index_of_number, years)` for each one.
pub(crate) fn year_phrases(folded: &str) -> Vec<(usize, f32)> {
    let tokens = tokens_with_pos(folded);
    let mut out = Vec::new();
    for (j, (_, tok)) in tokens.iter().enumerate() {
        if !matches!(tok.as_str(), "anos" | "ano" | "years" | "year" | "yrs" | "yr") {
            continue;
        }
        for k in (j.saturating_sub(4)..j).rev() {
            let (pos, t) = &tokens[k];
            if let Some(n) = parse_number(t) {
                out.push((*pos, n));
                break;
            }
            if !matches!(t.as_str(), "ou" | "or" | "mais" | "more" | "+" | "de" | "a" | "to" | "-") {
                break;
            }
        }
    }
    out
}

/// Tokens (with their char index) for number/unit scanning; keeps `+` and `-` inside numbers.
fn tokens_with_pos(folded: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut start = 0;
    for (i, c) in folded.chars().enumerate() {
        let inner = c.is_alphanumeric() || ((c == '+' || c == '-') && !cur.is_empty() && cur.chars().all(|d| d.is_ascii_digit() || d == '-'));
        let lead_plus = c == '+' && cur.is_empty();
        if inner || lead_plus {
            if cur.is_empty() {
                start = i;
            }
            cur.push(c);
        } else {
            if !cur.is_empty() {
                out.push((start, std::mem::take(&mut cur)));
            }
            if c == '+' || c == '-' {
                out.push((i, c.to_string()));
            }
        }
    }
    if !cur.is_empty() {
        out.push((start, cur));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_accents_and_case() {
        assert_eq!(fold("Experiência em AÇÃO"), "experiencia em acao");
    }

    #[test]
    fn year_phrases_cover_digits_words_and_plus() {
        let y = |s: &str| year_phrases(&fold(s)).into_iter().map(|p| p.1).collect::<Vec<_>>();
        assert_eq!(y("pelo menos três anos de Java"), vec![3.0]);
        assert_eq!(y("3+ anos"), vec![3.0]);
        assert_eq!(y("+5 years"), vec![5.0]);
        assert_eq!(y("mínimo de 2 anos"), vec![2.0]);
        assert_eq!(y("at least three years"), vec![3.0]);
        assert_eq!(y("two or more years"), vec![2.0]);
        assert_eq!(y("3-5 years"), vec![3.0]);
        assert_eq!(y("sem anos"), Vec::<f32>::new());
    }
}
