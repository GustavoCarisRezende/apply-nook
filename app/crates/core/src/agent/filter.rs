//! Filtering of protected data (identity, contact data) in free texts returned to agents.
//!
//! Exact protected values (name, e-mail, phone, profile links) and any e-mail address or
//! phone number are replaced by [`REDACTED`]. What happens next depends on whose text it is:
//!
//! - texts about the person ([`Redactor::filter`]: profile facts, resume wording, feedback,
//!   comments, next actions) also have the person's location replaced, and are hidden
//!   (`None`) when the first name or two parts of the name together are still there;
//! - the job's own texts ([`Redactor::filter_job`]: description, requirements, steps) keep
//!   places, which are often the person's city too, and are hidden only when two parts of
//!   the name stand together. A lone surname is often a place or an ordinary word.
//!
//! Numbers count as phones only in phone shapes, so that year ranges, dates and salaries
//! stay as written.

use crate::profile::Profile;
use crate::util::normalize;

/// Replacement for a filtered value.
pub const REDACTED: &str = "[protected]";

const NAME_PARTICLES: &[&str] = &["da", "de", "do", "das", "dos", "del", "della", "van", "von", "la", "le", "e"];

/// Filters free texts with the identity and contact data of the profile.
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// Lower-case protected values, replaced in every text.
    exact: Vec<Vec<char>>,
    /// Lower-case location of the person, replaced in texts about the person.
    location: Option<Vec<char>>,
    /// Normalized parts of the person's name, the first name first.
    name_tokens: Vec<String>,
    /// Digits of the person's phone, with whatever country and area code it was typed.
    phone_digits: String,
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn lower_chars(v: &str) -> Vec<char> {
    v.trim().chars().map(lower).collect()
}

impl Redactor {
    /// Builds the filter from the profile's identity and links.
    pub fn from_profile(p: &Profile) -> Self {
        let id = &p.identity;
        let mut values: Vec<String> = Vec::new();
        values.extend(id.email.clone());
        values.extend(id.phone.clone());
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
        let mut r = Self::new(values, &id.display_name);
        r.location = id.location.as_deref().map(lower_chars).filter(|l| l.len() >= 4);
        r.phone_digits = id.phone.as_deref().unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
        r
    }

    /// Filter with explicit protected values and the person's name.
    pub fn new(values: Vec<String>, name: &str) -> Self {
        let name_tokens: Vec<String> = name_words(name)
            .into_iter()
            .filter(|t| t.chars().count() >= 3 && !NAME_PARTICLES.contains(&t.as_str()))
            .collect();
        let mut exact: Vec<Vec<char>> = values.iter().map(|v| lower_chars(v)).filter(|v| v.len() >= 3).collect();
        // A one-word name is too often an ordinary word to be replaced everywhere; it is
        // still caught in texts about the person.
        if name_tokens.len() >= 2 {
            exact.push(lower_chars(name));
        }
        // Longest first so that a full value wins over its parts.
        exact.sort_by_key(|v| std::cmp::Reverse(v.len()));
        exact.dedup();
        Redactor { exact, location: None, name_tokens, phone_digits: String::new() }
    }

    /// Filters a text about the person. `None` means the excerpt must be hidden.
    pub fn filter(&self, text: &str) -> Option<String> {
        let mut chars: Vec<char> = text.chars().collect();
        if let Some(location) = &self.location {
            chars = replace_ci(&chars, location);
        }
        let s = self.redact(chars);
        let words = name_words(&s);
        let first = self.name_tokens.first().is_some_and(|f| words.contains(f));
        (!first && !self.names_together(&words)).then_some(s)
    }

    /// Filters a text of the job itself. `None` means the excerpt must be hidden.
    pub fn filter_job(&self, text: &str) -> Option<String> {
        let s = self.redact(text.chars().collect());
        (!self.names_together(&name_words(&s))).then_some(s)
    }

    /// Filters an optional text about the person.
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

    fn redact(&self, mut chars: Vec<char>) -> String {
        for value in &self.exact {
            chars = replace_ci(&chars, value);
        }
        redact_tokens(&chars, &self.phone_digits)
    }

    /// Two different parts of the name side by side (particles between them do not count).
    fn names_together(&self, words: &[String]) -> bool {
        let words: Vec<&String> = words.iter().filter(|w| !NAME_PARTICLES.contains(&w.as_str()) || w.as_str() == "e").collect();
        words
            .windows(2)
            .any(|w| w[0] != w[1] && self.name_tokens.contains(w[0]) && self.name_tokens.contains(w[1]))
    }
}

/// Lower-case, accent-free words of a text.
fn name_words(text: &str) -> Vec<String> {
    normalize(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// Replaces the value where it stands as whole words.
fn replace_ci(text: &[char], value: &[char]) -> Vec<char> {
    if value.is_empty() || text.len() < value.len() {
        return text.to_vec();
    }
    let joins = |a: char, b: char| a.is_alphanumeric() && b.is_alphanumeric();
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let end = i + value.len();
        if end <= text.len()
            && text[i..end].iter().zip(value).all(|(a, b)| lower(*a) == *b)
            && (i == 0 || !joins(text[i - 1], text[i]))
            && (end == text.len() || !joins(text[end - 1], text[end]))
        {
            out.extend(REDACTED.chars());
            i = end;
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

/// A run of digits and the separators before it, inside a number as it may be typed.
struct Group {
    sep: String,
    digits: String,
    end: usize,
}

/// The digit groups starting at `from`, joined by at most two characters of ` -.()`.
/// A spaced dash (`2010 - 2012`) is three, so ranges are two separate numbers.
fn digit_groups(chars: &[char], from: usize) -> Vec<Group> {
    let mut groups = Vec::new();
    let mut i = from;
    loop {
        let sep_start = i;
        while i < chars.len() && matches!(chars[i], ' ' | '-' | '.' | '(' | ')') {
            i += 1;
        }
        let sep: String = chars[sep_start..i].iter().collect();
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if start == i || (!groups.is_empty() && sep.len() > 2) || groups.len() == 8 {
            return groups;
        }
        groups.push(Group { sep, digits: chars[start..i].iter().collect(), end: i });
    }
}

/// Whether these groups read as a phone number (or a Brazilian CPF).
fn is_phone(groups: &[Group], plus: bool, parenthesis: bool, own: &str) -> bool {
    let lens: Vec<usize> = groups.iter().map(|g| g.digits.len()).collect();
    let digits: String = groups.iter().map(|g| g.digits.as_str()).collect();
    if digits.len() >= 8 && own.ends_with(&digits) {
        return true;
    }
    if plus {
        return (8..=15).contains(&digits.len());
    }
    let seps: Vec<&str> = groups.iter().skip(1).map(|g| g.sep.as_str()).collect();
    let mobile = |i: usize| groups[i].digits.starts_with('9');
    if parenthesis {
        return lens.first().is_some_and(|l| (2..=3).contains(l))
            && seps.first().is_some_and(|s| s.contains(')'))
            && matches!(lens[1..], [4, 4] | [5, 4] | [3, 4] | [8] | [9]);
    }
    match lens[..] {
        [10..=13] => true,
        // Area code, then a landline or a mobile.
        [2, 4, 4] => seps[1] == "-",
        [2, 5, 4] => mobile(1) && matches!(seps[1], "-" | " "),
        [2, 9] => mobile(1),
        // A mobile without area code.
        [5, 4] => mobile(0) && seps[0] == "-",
        [3, 3, 4] => seps[0] == seps[1] && matches!(seps[0], "-" | "." | " "),
        [3, 3, 3, 2] => seps == [".", ".", "-"],
        _ => false,
    }
}

/// Where the phone number that starts at `i` ends.
fn phone_at(chars: &[char], i: usize, own: &str) -> Option<usize> {
    let before = i.checked_sub(1).map(|p| chars[p]);
    if before.is_some_and(char::is_alphanumeric) {
        return None;
    }
    let (plus, parenthesis, from) = match chars[i] {
        '+' if before != Some('+') => (true, false, i + 1),
        '(' => (false, true, i + 1),
        c if c.is_ascii_digit() => (false, false, i),
        _ => return None,
    };
    let groups = digit_groups(chars, from);
    // The first digit comes right after the sign that started the number.
    if groups.first().is_none_or(|g| !(g.sep.is_empty() || plus && g.sep == "(")) {
        return None;
    }
    (1..=groups.len()).rev().find(|n| is_phone(&groups[..*n], plus, parenthesis, own)).map(|n| groups[n - 1].end)
}

/// Replaces e-mail addresses and phone numbers by [`REDACTED`].
fn redact_tokens(chars: &[char], own_phone: &str) -> String {
    let mut out = String::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = phone_at(chars, i, own_phone) {
            out.push_str(REDACTED);
            i = end;
            continue;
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

    fn person(name: &str, location: &str, phone: &str) -> Redactor {
        let mut p = Profile::default();
        p.identity.display_name = name.into();
        p.identity.location = Some(location.into());
        p.identity.phone = Some(phone.into());
        Redactor::from_profile(&p)
    }

    #[test]
    fn keeps_ranges_dates_and_salaries() {
        let r = person("Marina Duarte", "São Paulo", "+55 11 98765-4321");
        for text in [
            "Empresa fundada em 2010 - 2012 (2010 - 2012).",
            "Contrato 2025-2026, de 01.02.2025 - 03.04.2026.",
            "Salário de 10.000 - 15.000, ou R$ 8000-12000 por mês.",
            "CNPJ 12.345.678/0001-90, C++17 2020.2021, 2025 2026 2027",
            "Java + 2020 2021 de experiência",
        ] {
            assert_eq!(r.filter(text).as_deref(), Some(text));
            assert_eq!(r.filter_job(text).as_deref(), Some(text));
        }
    }

    #[test]
    fn still_replaces_phone_numbers() {
        let r = person("Marina Duarte", "São Paulo", "+55 11 98765-4321");
        for phone in [
            "+55 11 98765-4321",
            "(11) 98765-4321",
            "11987654321",
            "987654321",
            "8765-4321",
            "+351 912 345 678",
            "(21) 3333-4444",
            "21 3333-4444",
            "91234-5678",
            "512-555-0142",
            "123.456.789-09",
        ] {
            let text = format!("Ligue em 2026: {phone}.");
            assert_eq!(r.filter_job(&text), Some(format!("Ligue em 2026: {REDACTED}.")), "{phone}");
        }
    }

    #[test]
    fn a_city_or_a_surname_does_not_hide_the_job() {
        let r = person("Ana Paulo Santos", "São Paulo", "+55 11 98765-4321");
        for text in ["Vaga em São Paulo, perto da baixada Santos.", "Escritório em Santos."] {
            assert_eq!(r.filter_job(text).as_deref(), Some(text));
        }
        assert_eq!(r.filter("Atendimento na baixada Santos").as_deref(), Some("Atendimento na baixada Santos"));
        assert_eq!(r.filter("Atendimento em São Paulo").as_deref(), Some("Atendimento em [protected]"));
        assert_eq!(r.filter_job("Currículo de Paulo Santos recebido"), None);
        assert_eq!(r.filter("Santos, Ana"), None);
    }

    #[test]
    fn hides_when_inconclusive() {
        assert_eq!(r().filter("Projeto da Marina com React"), None);
        assert!(r().filter("Liderei a migração do checkout").is_some());
    }
}
