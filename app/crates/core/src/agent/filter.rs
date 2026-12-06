//! Filtering of protected data (identity, contact data) in free texts returned to agents.
//!
//! Exact protected values (name, e-mail, phone, location, profile links) and any e-mail
//! address or phone-like number are replaced by [`REDACTED`]. When a part of the person's
//! name is still present afterwards the filtering is considered inconclusive and the
//! whole excerpt is hidden (`None`).

use crate::profile::Profile;
use crate::util::normalize;

/// Replacement for a filtered value.
pub const REDACTED: &str = "[protected]";

const NAME_PARTICLES: &[&str] = &["da", "de", "do", "das", "dos", "del", "della", "van", "von", "la", "le", "e"];

/// Filters free texts with the identity and contact data of the profile.
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// Lower-case protected values.
    exact: Vec<Vec<char>>,
    /// Normalized tokens of the person's name.
    name_tokens: Vec<String>,
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

impl Redactor {
    /// Builds the filter from the profile's identity and links.
    pub fn from_profile(p: &Profile) -> Self {
        let id = &p.identity;
        let mut values: Vec<String> = vec![id.display_name.clone()];
        values.extend(id.email.clone());
        values.extend(id.phone.clone());
        values.extend(id.location.clone().filter(|l| l.trim().chars().count() >= 4));
        for l in &p.links {
            values.push(l.url.clone());
            let bare = l
                .url
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .trim_start_matches("www.")
                .trim_end_matches('/')
                .to_owned();
            values.push(bare);
        }
        Self::new(values, &id.display_name)
    }

    /// Filter with explicit protected values and the person's name.
    pub fn new(values: Vec<String>, name: &str) -> Self {
        let mut exact: Vec<Vec<char>> = values
            .into_iter()
            .map(|v| v.trim().chars().map(lower).collect::<Vec<char>>())
            .filter(|v| v.len() >= 3)
            .collect();
        // Longest first so that a full value wins over its parts.
        exact.sort_by_key(|v| std::cmp::Reverse(v.len()));
        exact.dedup();
        let name_tokens = normalize(name)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| t.chars().count() >= 3 && !NAME_PARTICLES.contains(t))
            .map(str::to_owned)
            .collect();
        Redactor { exact, name_tokens }
    }

    /// Filters a text. `None` means the excerpt must be hidden.
    pub fn filter(&self, text: &str) -> Option<String> {
        let mut chars: Vec<char> = text.chars().collect();
        for value in &self.exact {
            chars = replace_ci(&chars, value);
        }
        let s: String = chars.into_iter().collect();
        let s = redact_tokens(&s);
        if self.mentions_name(&s) {
            return None;
        }
        Some(s)
    }

    /// Filters an optional text.
    pub fn filter_opt(&self, text: Option<&str>) -> Option<String> {
        text.and_then(|t| self.filter(t))
    }

    /// Filters a list, dropping hidden items. Returns the kept items and how many were hidden.
    pub fn filter_list<'s>(&self, items: impl IntoIterator<Item = &'s String>) -> (Vec<String>, usize) {
        let mut kept = Vec::new();
        let mut hidden = 0;
        for i in items {
            match self.filter(i) {
                Some(t) => kept.push(t),
                None => hidden += 1,
            }
        }
        (kept, hidden)
    }

    fn mentions_name(&self, text: &str) -> bool {
        if self.name_tokens.is_empty() {
            return false;
        }
        let n = normalize(text);
        n.split(|c: char| !c.is_alphanumeric())
            .any(|w| self.name_tokens.iter().any(|t| t == w))
    }
}

fn replace_ci(text: &[char], value: &[char]) -> Vec<char> {
    if value.is_empty() || text.len() < value.len() {
        return text.to_vec();
    }
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if i + value.len() <= text.len()
            && text[i..i + value.len()].iter().zip(value).all(|(a, b)| lower(*a) == *b)
        {
            out.extend(REDACTED.chars());
            i += value.len();
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

/// Replaces e-mail addresses and phone-like numbers (8+ digits) by [`REDACTED`].
fn redact_tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let is_phone_char = |c: char| c.is_ascii_digit() || matches!(c, '+' | '(' | ')' | '-' | '.' | ' ');
    while i < chars.len() {
        // Phone-like run: starts with a digit, '+' or '('.
        if chars[i].is_ascii_digit() || chars[i] == '+' || chars[i] == '(' {
            let mut j = i;
            while j < chars.len() && is_phone_char(chars[j]) {
                j += 1;
            }
            // Do not swallow trailing separators.
            let mut end = j;
            while end > i && !chars[end - 1].is_ascii_digit() && chars[end - 1] != ')' {
                end -= 1;
            }
            let digits = chars[i..end].iter().filter(|c| c.is_ascii_digit()).count();
            let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
            if digits >= 8 && starts_word {
                out.push_str(REDACTED);
                i = end;
                continue;
            }
        }
        // E-mail: a whitespace-delimited token containing '@' followed by a dot.
        if !chars[i].is_whitespace() && (i == 0 || chars[i - 1].is_whitespace()) {
            let mut j = i;
            while j < chars.len() && !chars[j].is_whitespace() {
                j += 1;
            }
            let token: String = chars[i..j].iter().collect();
            let core = token.trim_matches(|c: char| !c.is_alphanumeric());
            if let Some(at) = core.find('@') {
                if at > 0 && core[at + 1..].contains('.') {
                    let start = token.find(core).unwrap_or(0);
                    out.push_str(&token[..start]);
                    out.push_str(REDACTED);
                    out.push_str(&token[start + core.len()..]);
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> Redactor {
        Redactor::new(
            vec![
                "Marina Duarte".into(),
                "marina@example.com".into(),
                "+55 11 90000-0000".into(),
                "github.com/marina".into(),
            ],
            "Marina Duarte",
        )
    }

    #[test]
    fn replaces_exact_values_and_contacts() {
        let out = r().filter("Contato: MARINA DUARTE, marina@example.com, tel +55 11 90000-0000.").unwrap();
        assert!(!out.to_lowercase().contains("marina"), "{out}");
        assert!(!out.contains("90000"), "{out}");
        assert_eq!(r().filter("Reduzi o tempo em 40% em 2023").unwrap(), "Reduzi o tempo em 40% em 2023");
        let out = r().filter("Escreva para rh@empresa.com.br hoje").unwrap();
        assert_eq!(out, format!("Escreva para {REDACTED} hoje"));
    }

    #[test]
    fn hides_when_inconclusive() {
        assert_eq!(r().filter("Projeto da Marina com React"), None);
        assert!(r().filter("Liderei a migração do checkout").is_some());
    }
}
