//! Input masks: format while the person types and ignore anything that is not a digit.
//! Separators only appear once the digit after them exists, so backspace never gets stuck.
//!
//! **Dates** get their "/" ("03/2022", "05/12/2026"; the order follows the language, the mask
//! is the same). Typing "3/" completes the zero: "03". **Years** stop at four digits.
//!
//! **Phones.** Without "+", the number is Brazilian, with or without the extra 9 of mobile numbers:
//! "(41) 3333-4444" or "(41) 93333-4444". With "+55" it gets the same mask after the country
//! code, and any other "+" number keeps only its digits.

use crate::InputMask;

/// Longest international number (E.164).
const MAX_INTERNATIONAL: usize = 15;

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Area code and number.
fn national(d: &str) -> String {
    let d = &d[..d.len().min(11)];
    match d.len() {
        0 => String::new(),
        1..=2 => format!("({d}"),
        n => {
            let (area, number) = d.split_at(2);
            let head = if n == 11 { 5 } else { 4 };
            if number.len() <= head {
                format!("({area}) {number}")
            } else {
                format!("({area}) {}-{}", &number[..head], &number[head..])
            }
        }
    }
}

/// Applies `kind` to what was typed or pasted, with the cursor at byte `at`. Returns the text
/// to show and the new cursor.
pub fn apply(kind: InputMask, typed: &str, at: usize) -> (String, usize) {
    let groups: &[usize] = match kind {
        InputMask::None => return (typed.to_owned(), at),
        InputMask::Phone => {
            let masked = phone(typed);
            let at = cursor(typed, at, &masked);
            return (masked, at);
        }
        InputMask::Month => &[2, 4],
        InputMask::Date => &[2, 2, 4],
        InputMask::Year => &[4],
    };
    let (before, after) = typed.split_at_checked(at).unwrap_or((typed, ""));
    // A "/" just typed, or a pasted date, closes its group: "3/" means "03". Corrections in
    // the middle only move digits.
    let closes_group = groups.len() > 1 && (before.ends_with('/') || after.is_empty());
    let before = if closes_group { pad_groups(before) } else { before.to_owned() };
    let typed = format!("{before}{after}");
    let masked = date(&typed, groups);
    let at = cursor(&typed, before.len(), &masked);
    (masked, at)
}

/// "3/5/2022" -> "03/05/2022": completes every one-digit group followed by "/".
fn pad_groups(text: &str) -> String {
    let parts: Vec<&str> = text.split('/').collect();
    let last = parts.len() - 1;
    let padded = parts.iter().enumerate().map(|(i, p)| if i < last && digits(p).len() == 1 { format!("0{}", digits(p)) } else { (*p).to_owned() });
    padded.collect::<Vec<_>>().join("/")
}

/// Digits split in `groups` with "/" between them.
fn date(text: &str, groups: &[usize]) -> String {
    let d = digits(text);
    let mut rest = d.as_str();
    let mut out = String::new();
    for &size in groups {
        if rest.is_empty() {
            break;
        }
        if !out.is_empty() {
            out.push('/');
        }
        let (group, next) = rest.split_at(rest.len().min(size));
        out.push_str(group);
        rest = next;
    }
    out
}

/// Phone number as it should be shown.
fn phone(text: &str) -> String {
    let d = digits(text);
    if !text.trim_start().starts_with('+') {
        return national(&d);
    }
    match d.strip_prefix("55") {
        Some("") | None => format!("+{}", &d[..d.len().min(MAX_INTERNATIONAL)]),
        Some(rest) => format!("+55 {}", national(rest)),
    }
}

/// Cursor (byte offset) in `masked` that keeps the same digits before it as in `typed`.
fn cursor(typed: &str, at: usize, masked: &str) -> usize {
    let before = typed.get(..at).unwrap_or(typed);
    let wanted = digits(before).len();
    if wanted == digits(typed).len() {
        return masked.len();
    }
    if wanted == 0 {
        return usize::from(before.contains('+') && masked.starts_with('+'));
    }
    masked.char_indices().filter(|(_, c)| c.is_ascii_digit()).nth(wanted - 1).map_or(masked.len(), |(i, _)| i + 1)
}

/// Phone: empty, or a complete number: area code + 8 or 9 digits, or 8 to 15 digits after "+".
pub fn is_valid_phone(text: &str) -> bool {
    let d = digits(text);
    if !text.trim_start().starts_with('+') {
        return text.trim().is_empty() || matches!(d.len(), 10 | 11);
    }
    match d.strip_prefix("55") {
        Some(rest) => matches!(rest.len(), 10 | 11),
        None => (8..=MAX_INTERNATIONAL).contains(&d.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_with_and_without_the_extra_nine() {
        assert_eq!(phone("4133334444"), "(41) 3333-4444");
        assert_eq!(phone("41933334444"), "(41) 93333-4444");
        assert_eq!(phone("419333344449999"), "(41) 93333-4444");
        assert_eq!(phone("+5541933334444"), "+55 (41) 93333-4444");
        assert_eq!(phone("+1 415 555-0100"), "+14155550100");
    }

    /// Types `keys` one by one at the end ("<" is backspace).
    fn type_keys(kind: InputMask, keys: &str) -> String {
        let mut text = String::new();
        for k in keys.chars() {
            if k == '<' {
                text.pop();
            } else {
                text.push(k);
            }
            let (masked, at) = apply(kind, &text, text.len());
            assert_eq!(at, masked.len());
            text = masked;
        }
        text
    }

    #[test]
    fn dates_get_their_slash() {
        assert_eq!(type_keys(InputMask::Month, "032022"), "03/2022");
        assert_eq!(type_keys(InputMask::Month, "03/2022"), "03/2022");
        assert_eq!(type_keys(InputMask::Month, "3/2022"), "03/2022");
        assert_eq!(type_keys(InputMask::Month, "03a2022999"), "03/2022");
        assert_eq!(type_keys(InputMask::Date, "05122026"), "05/12/2026");
        assert_eq!(type_keys(InputMask::Date, "5/1/2026"), "05/01/2026");
        assert_eq!(type_keys(InputMask::Month, "032022<<<<<<"), "");
        assert_eq!(type_keys(InputMask::Month, "/"), "");
    }

    #[test]
    fn years_have_up_to_four_digits() {
        assert_eq!(type_keys(InputMask::Year, "2024"), "2024");
        assert_eq!(type_keys(InputMask::Year, "20245678"), "2024");
        assert_eq!(type_keys(InputMask::Year, "2a0/2-4"), "2024");
        assert_eq!(type_keys(InputMask::Year, "2024<<5"), "205");
    }

    #[test]
    fn dates_can_be_pasted_and_corrected() {
        assert_eq!(apply(InputMask::Date, "5/1/2026", 8), ("05/01/2026".into(), 10));
        // 12/2022 -> 11/2022: delete the "2", type "1".
        assert_eq!(apply(InputMask::Month, "1/2022", 1), ("12/022".into(), 1));
        assert_eq!(apply(InputMask::Month, "112/022", 2), ("11/2022".into(), 2));
    }

    #[test]
    fn drops_letters_and_symbols() {
        assert_eq!(phone("abc"), "");
        assert_eq!(phone("(41) 9a"), "(41) 9");
        assert_eq!(phone("41-3333.4444 ramal"), "(41) 3333-4444");
        assert_eq!(phone("+"), "+");
    }

    #[test]
    fn backspace_never_gets_stuck() {
        for full in ["(41) 93333-4444", "+55 (41) 3333-4444", "+14155550100"] {
            let mut text = full.to_string();
            while !text.is_empty() {
                let mut shorter = text.clone();
                shorter.pop();
                let next = phone(&shorter);
                assert!(next.len() < text.len(), "{text:?} -> {next:?}");
                text = next;
            }
        }
    }

    #[test]
    fn cursor_follows_the_digits() {
        // Typing at the end stays at the end.
        assert_eq!(cursor("(411", 4, "(41) 1"), 6);
        // Typing "9" right after the area code of a landline.
        let masked = phone("(41) 93333-4444");
        assert_eq!(cursor("(41) 93333-4444", 6, &masked), 6);
        assert_eq!(cursor("+(41", 1, "+41"), 1);
    }

    #[test]
    fn validates_complete_numbers() {
        assert!(["", "(41) 3333-4444", "(41) 93333-4444", "+55 11 98765-4321", "+14155550100"].iter().all(|t| is_valid_phone(t)));
        assert!(["(41", "(41) 3333-444", "+", "+55", "+55 (41) 3333"].iter().all(|t| !is_valid_phone(t)));
    }
}
