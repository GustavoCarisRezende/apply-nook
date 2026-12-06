//! Text normalization used to compare expected fragments with extracted text.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Bullet and separator glyphs that extractors often drop or replace.
const DECORATIONS: &[char] = &['•', '◦', '▪', '‣', '·', '∙'];

/// Normalizes a text for whitespace-tolerant comparison.
///
/// Applies NFKC (which also expands ligatures such as `ﬁ` and `ﬂ`), maps
/// typographic quotes, dashes and non-breaking spaces to plain forms, removes
/// soft hyphens and bullet glyphs and collapses whitespace runs into one space.
/// Case and symbols are preserved so `C++`, `C#` and `.NET` stay distinct.
pub fn normalize_for_match(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut pending_space = false;
    for c in s.nfkc() {
        let c = match c {
            '\u{00AD}' => continue,
            '‘' | '’' | '‚' | '′' => '\'',
            '“' | '”' | '„' | '″' => '"',
            '‐' | '‑' | '‒' | '−' => '-',
            '—' => '–',
            c if DECORATIONS.contains(&c) => ' ',
            c => c,
        };
        if c.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(c);
    }
    out
}

/// Removes every whitespace character (tolerates spacing differences).
pub(crate) fn compact(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Joins words split by a hyphen at a line break (`desenvol-\nvimento`).
pub(crate) fn dehyphenate(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-' && i > 0 && chars[i - 1].is_alphabetic() {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() && chars[j] != '\n' {
                j += 1;
            }
            if j < chars.len() && chars[j] == '\n' {
                let mut k = j + 1;
                while k < chars.len() && chars[k].is_whitespace() {
                    k += 1;
                }
                if k < chars.len() && chars[k].is_lowercase() {
                    i = k;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Lowercases and strips diacritics (used only to qualify a mismatch).
pub(crate) fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Keeps only letters and digits, folded (used only to qualify a mismatch).
pub(crate) fn skeleton(s: &str) -> String {
    fold(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether the text contains a technical term whose meaning depends on symbols.
pub(crate) fn has_symbol_term(s: &str) -> bool {
    s.contains("++") || s.contains('#') || s.contains(".NET") || s.contains(".js")
}

/// Whether the text has characters outside ASCII letters (accents, ç, ã...).
pub(crate) fn has_accents(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic() && !c.is_ascii())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_ligatures_spaces_and_quotes() {
        assert_eq!(normalize_for_match("  e\u{FB01}ciência\u{00A0}de   “dados” "), "eficiência de \"dados\"");
    }

    #[test]
    fn keeps_symbols_and_case() {
        assert_eq!(normalize_for_match("C++ • C# · .NET"), "C++ C# .NET");
    }

    #[test]
    fn composes_decomposed_accents() {
        assert_eq!(normalize_for_match("Experie\u{0302}ncia"), "Experiência");
    }

    #[test]
    fn dehyphenates_line_breaks_only_before_lowercase() {
        assert_eq!(dehyphenate("desenvol-\nvimento"), "desenvolvimento");
        assert_eq!(dehyphenate("Front-\nEnd"), "Front-\nEnd");
        assert_eq!(dehyphenate("2019 -\n2021"), "2019 -\n2021");
    }

    #[test]
    fn skeleton_drops_symbols() {
        assert_eq!(skeleton("C++ e Ação"), "ceacao");
    }
}
