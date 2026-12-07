//! Interface language, bundled translation switch and texts built in Rust.
//!
//! `@tr()` covers the static texts in `.slint` (pt-BR source, en-US in
//! `lang/en_US/LC_MESSAGES/apply-nook-desktop.po`). Texts composed in Rust (dates,
//! relative deadlines, plurals with values, labels passed inside models) are built here
//! with [`Lang::pick`] — data typed by the person is never translated.

// Helpers are shared with the screen modules; some are not used yet.
#![allow(dead_code)]

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike, Weekday};
use slint::ComponentHandle;

use crate::{AppStatus, AppWindow, Locale, Util, WhenTone};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    PtBr,
    EnUs,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::PtBr => "pt-BR",
            Lang::EnUs => "en-US",
        }
    }
    pub fn from_code(code: &str) -> Lang {
        match code {
            "en-US" | "en_US" | "en" => Lang::EnUs,
            _ => Lang::PtBr,
        }
    }
    /// Index in the Settings language select (0 pt-BR, 1 en-US).
    pub fn index(self) -> i32 {
        match self {
            Lang::PtBr => 0,
            Lang::EnUs => 1,
        }
    }
    pub fn from_index(i: i32) -> Lang {
        if i == 1 { Lang::EnUs } else { Lang::PtBr }
    }
    /// Choose the text for the current language: `lang.pick("Hoje", "Today")`.
    pub fn pick<'a>(self, pt: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::PtBr => pt,
            Lang::EnUs => en,
        }
    }
}

/// Switch the bundled translation (all @tr texts update at once) and publish the code.
pub fn apply_language(app: &AppWindow, lang: Lang) {
    // "" selects the source language (pt-BR).
    let _ = slint::select_bundled_translation(match lang {
        Lang::PtBr => "",
        Lang::EnUs => "en_US",
    });
    app.global::<Locale>().set_lang(lang.code().into());
}

/// Register the pure helpers of the `Util` global.
pub fn bind_util(app: &AppWindow, ctx: &std::rc::Rc<crate::ctx::AppCtx>) {
    let util = app.global::<Util>();
    {
        let ctx = ctx.clone();
        util.on_date_valid(move |text, month_only| parse_date(&text, ctx.lang(), month_only).is_some());
    }
    {
        let ctx = ctx.clone();
        util.on_date_placeholder(move |month_only| date_placeholder(ctx.lang(), month_only).into());
    }
    util.on_mask_text(|mask, typed, at| crate::mask::apply(mask, &typed, at.max(0) as usize).0.into());
    util.on_mask_cursor(|mask, typed, at| crate::mask::apply(mask, &typed, at.max(0) as usize).1 as i32);
    util.on_slice_at(|slices, angle| {
        use slint::Model;
        let ends: Vec<f32> = slices.iter().map(|s| s.start + s.sweep).collect();
        crate::charts::slice_at(&ends, angle)
    });
    util.on_dashed_path(|w, h, radius, dash, gap| crate::charts::dashed_path(w, h, radius, dash, gap).into());
    util.on_line_path(|values, y_max, w, h| {
        use slint::Model;
        let v: Vec<i32> = values.iter().collect();
        crate::charts::line_path(&v, y_max, w, h).into()
    });
}

// ------------------------------------------------------------------ names

const MONTHS_PT: [&str; 12] = [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro",
    "outubro", "novembro", "dezembro",
];
const MONTHS_PT_SHORT: [&str; 12] =
    ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];
const MONTHS_EN_SHORT: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn weekday_long(w: Weekday, lang: Lang) -> &'static str {
    let i = w.num_days_from_monday() as usize;
    match lang {
        Lang::PtBr => ["Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado", "Domingo"][i],
        Lang::EnUs => ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][i],
    }
}

fn weekday_short(w: Weekday, lang: Lang) -> &'static str {
    let i = w.num_days_from_monday() as usize;
    match lang {
        Lang::PtBr => ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"][i],
        Lang::EnUs => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][i],
    }
}

fn month_short(m: u32, lang: Lang) -> &'static str {
    let i = (m - 1) as usize;
    match lang {
        Lang::PtBr => MONTHS_PT_SHORT[i],
        Lang::EnUs => MONTHS_EN_SHORT[i],
    }
}

// ------------------------------------------------------------------ formatting

/// Plural helper: `plural(n, "dia", "dias")`.
pub fn plural<'a>(n: i64, one: &'a str, many: &'a str) -> &'a str {
    if n == 1 { one } else { many }
}

/// "Quarta, 3 de dezembro" / "Wednesday, December 3".
pub fn long_date(d: NaiveDate, lang: Lang) -> String {
    match lang {
        Lang::PtBr => format!("{}, {} de {}", weekday_long(d.weekday(), lang), d.day(), MONTHS_PT[d.month0() as usize]),
        Lang::EnUs => format!("{}, {} {}", weekday_long(d.weekday(), lang), MONTHS_EN[d.month0() as usize], d.day()),
    }
}

/// "5 dez" / "Dec 5"; adds the year when it differs from `today`'s ("18 nov 2025" / "Nov 18, 2025").
pub fn short_date(d: NaiveDate, today: NaiveDate, lang: Lang) -> String {
    let same_year = d.year() == today.year();
    match (lang, same_year) {
        (Lang::PtBr, true) => format!("{} {}", d.day(), month_short(d.month(), lang)),
        (Lang::PtBr, false) => format!("{} {} {}", d.day(), month_short(d.month(), lang), d.year()),
        (Lang::EnUs, true) => format!("{} {}", month_short(d.month(), lang), d.day()),
        (Lang::EnUs, false) => format!("{} {}, {}", month_short(d.month(), lang), d.day(), d.year()),
    }
}

/// "Sex, 5 dez" / "Fri, Dec 5".
pub fn weekday_date(d: NaiveDate, lang: Lang) -> String {
    match lang {
        Lang::PtBr => format!("{}, {} {}", weekday_short(d.weekday(), lang), d.day(), month_short(d.month(), lang)),
        Lang::EnUs => format!("{}, {} {}", weekday_short(d.weekday(), lang), month_short(d.month(), lang), d.day()),
    }
}

/// "15:00" / "3:00 PM".
pub fn time(t: NaiveDateTime, lang: Lang) -> String {
    match lang {
        Lang::PtBr => format!("{:02}:{:02}", t.hour(), t.minute()),
        Lang::EnUs => {
            let (pm, h) = t.hour12();
            format!("{}:{:02} {}", h, t.minute(), if pm { "PM" } else { "AM" })
        }
    }
}

/// Day relative to today: "Hoje" / "Ontem" / "20 nov" ("Today" / "Yesterday" / "Nov 20").
pub fn relative_day(d: NaiveDate, today: NaiveDate, lang: Lang) -> String {
    match (today - d).num_days() {
        0 => lang.pick("Hoje", "Today").into(),
        1 => lang.pick("Ontem", "Yesterday").into(),
        _ => short_date(d, today, lang),
    }
}

/// Instant relative to today: "Hoje, 15:00", "Ontem, 09:10", "Sex, 5 dez, 15:00".
pub fn relative_datetime(t: NaiveDateTime, today: NaiveDate, lang: Lang) -> String {
    let d = t.date();
    let day = match (today - d).num_days() {
        0 => lang.pick("Hoje", "Today").to_string(),
        1 => lang.pick("Ontem", "Yesterday").to_string(),
        -1 => lang.pick("Amanhã", "Tomorrow").to_string(),
        _ => weekday_date(d, lang),
    };
    format!("{day}, {}", time(t, lang))
}

/// Deadline of a next action and its tone (red overdue, blue today, neutral otherwise):
/// "Vencida há 2 dias" / "Overdue by 2 days", "Hoje" (+ time), "Sex, 5 dez".
pub fn due_text(due: NaiveDate, at: Option<NaiveDateTime>, today: NaiveDate, lang: Lang) -> (String, WhenTone) {
    let days = (today - due).num_days();
    if days > 0 {
        let s = match lang {
            Lang::PtBr => format!("Vencida há {} {}", days, plural(days, "dia", "dias")),
            Lang::EnUs => format!("Overdue by {} {}", days, plural(days, "day", "days")),
        };
        (s, WhenTone::Overdue)
    } else if days == 0 {
        let s = match at {
            Some(t) => format!("{}, {}", lang.pick("Hoje", "Today"), time(t, lang)),
            None => lang.pick("Hoje", "Today").to_string(),
        };
        (s, WhenTone::Today)
    } else {
        (weekday_date(due, lang), WhenTone::Neutral)
    }
}

/// Status names for texts built in Rust (chart legends). Same words as the @tr in l10n.slint.
pub fn status_label(s: AppStatus, lang: Lang) -> &'static str {
    match s {
        AppStatus::Saved => lang.pick("Salva", "Saved"),
        AppStatus::Preparing => lang.pick("Em preparação", "Preparing"),
        AppStatus::Sent => lang.pick("Enviada", "Submitted"),
        AppStatus::InProcess => lang.pick("Em processo", "In process"),
        AppStatus::Offer => lang.pick("Oferta", "Offer"),
        AppStatus::Closed => lang.pick("Encerrada", "Closed"),
    }
}

// ------------------------------------------------------------------ date input

pub fn date_placeholder(lang: Lang, month_only: bool) -> &'static str {
    match (lang, month_only) {
        (Lang::PtBr, false) => "dd/mm/aaaa",
        (Lang::EnUs, false) => "mm/dd/yyyy",
        (Lang::PtBr, true) => "mm/aaaa",
        (Lang::EnUs, true) => "mm/yyyy",
    }
}

/// Parse a typed date. Full: pt-BR dd/mm/aaaa, en-US mm/dd/yyyy. Month only: "mm/aaaa" or
/// "MMM aaaa" ("mar 2022", "Mar 2022"); returns the first day of the month.
pub fn parse_date(text: &str, lang: Lang, month_only: bool) -> Option<NaiveDate> {
    let t = text.trim();
    if month_only {
        if let Some((m, y)) = t.split_once('/') {
            let (m, y) = (m.trim().parse::<u32>().ok()?, y.trim().parse::<i32>().ok()?);
            return (y >= 1900).then(|| NaiveDate::from_ymd_opt(y, m, 1)).flatten();
        }
        let (m, y) = t.split_once(' ')?;
        let m = m.trim().trim_end_matches('.').to_lowercase();
        let idx = MONTHS_PT_SHORT
            .iter()
            .position(|x| *x == m)
            .or_else(|| MONTHS_EN_SHORT.iter().position(|x| x.to_lowercase() == m))?;
        let y = y.trim().parse::<i32>().ok()?;
        return (y >= 1900).then(|| NaiveDate::from_ymd_opt(y, idx as u32 + 1, 1)).flatten();
    }
    let parts: Vec<&str> = t.split('/').collect();
    if parts.len() != 3 || parts[2].len() != 4 {
        return None;
    }
    let n: Vec<u32> = parts.iter().map(|p| p.trim().parse::<u32>().ok()).collect::<Option<_>>()?;
    let (d, m) = match lang {
        Lang::PtBr => (n[0], n[1]),
        Lang::EnUs => (n[1], n[0]),
    };
    NaiveDate::from_ymd_opt(n[2] as i32, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn long_dates() {
        assert_eq!(long_date(d(2025, 12, 3), Lang::PtBr), "Quarta, 3 de dezembro");
        assert_eq!(long_date(d(2025, 12, 3), Lang::EnUs), "Wednesday, December 3");
    }

    #[test]
    fn deadlines() {
        let today = d(2025, 12, 3);
        assert_eq!(due_text(d(2025, 12, 1), None, today, Lang::PtBr), ("Vencida há 2 dias".into(), WhenTone::Overdue));
        assert_eq!(due_text(d(2025, 12, 2), None, today, Lang::EnUs), ("Overdue by 1 day".into(), WhenTone::Overdue));
        let at = d(2025, 12, 3).and_hms_opt(15, 0, 0);
        assert_eq!(due_text(today, at, today, Lang::PtBr), ("Hoje, 15:00".into(), WhenTone::Today));
        assert_eq!(due_text(today, at, today, Lang::EnUs), ("Today, 3:00 PM".into(), WhenTone::Today));
        assert_eq!(due_text(d(2025, 12, 5), None, today, Lang::PtBr), ("Sex, 5 dez".into(), WhenTone::Neutral));
        assert_eq!(due_text(d(2025, 12, 5), None, today, Lang::EnUs), ("Fri, Dec 5".into(), WhenTone::Neutral));
    }

    #[test]
    fn relative_days() {
        let today = d(2025, 12, 3);
        assert_eq!(relative_day(today, today, Lang::PtBr), "Hoje");
        assert_eq!(relative_day(d(2025, 12, 2), today, Lang::PtBr), "Ontem");
        assert_eq!(relative_day(d(2025, 11, 20), today, Lang::PtBr), "20 nov");
        assert_eq!(relative_day(d(2025, 11, 20), today, Lang::EnUs), "Nov 20");
        assert_eq!(short_date(d(2024, 11, 18), today, Lang::EnUs), "Nov 18, 2024");
    }

    #[test]
    fn date_input() {
        assert_eq!(parse_date("31/12/2026", Lang::PtBr, false), Some(d(2026, 12, 31)));
        assert_eq!(parse_date("12/31/2026", Lang::EnUs, false), Some(d(2026, 12, 31)));
        assert_eq!(parse_date("31/02/2026", Lang::PtBr, false), None);
        assert_eq!(parse_date("3/2026", Lang::PtBr, true), Some(d(2026, 3, 1)));
        assert_eq!(parse_date("mar 2022", Lang::PtBr, true), Some(d(2022, 3, 1)));
        assert_eq!(parse_date("Mar 2022", Lang::EnUs, true), Some(d(2022, 3, 1)));
        assert_eq!(parse_date("2022", Lang::PtBr, true), None);
    }
}
