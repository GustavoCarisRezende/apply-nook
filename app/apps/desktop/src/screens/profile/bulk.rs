//! "Adicionar várias competências": a pasted list becomes skills, skipping the ones the
//! profile already has (by name or other name).

use std::rc::Rc;

use apply_nook_core::profile::{parse_skill_list, Profile};
use slint::ComponentHandle;

use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{AppWindow, ProfileState};

/// Existing names listed in full before "e mais N".
const SHOWN: usize = 6;

pub(super) fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ProfileState>();
    let on = |f: fn(&AppWindow, &Rc<AppCtx>)| {
        let (weak, ctx) = (app.as_weak(), ctx.clone());
        move || {
            if let Some(app) = weak.upgrade() {
                f(&app, &ctx);
            }
        }
    };
    st.on_open_bulk(on(|app, ctx| {
        let st = app.global::<ProfileState>();
        st.set_bulk_text("".into());
        st.set_bulk_result("".into());
        preview(app, ctx);
        st.set_bulk_open(true);
    }));
    st.on_bulk_edited(on(preview));
    st.on_bulk_save(on(save));
}

/// Splits the pasted names into new and already in the profile.
fn split(profile: &Profile, text: &str) -> (Vec<String>, Vec<String>) {
    parse_skill_list(text).into_iter().partition(|n| profile.skill_named(n).is_none())
}

fn preview(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ProfileState>();
    let Ok(profile) = ctx.store.get_profile() else { return };
    let (new, existing) = split(&profile, &st.get_bulk_text());
    st.set_bulk_new(new.len() as i32);
    st.set_bulk_summary(summary(new.len(), &existing, false, ctx.lang()).into());
}

fn save(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ProfileState>();
    match ctx.store.add_skills(&parse_skill_list(&st.get_bulk_text())) {
        Ok(out) => {
            st.set_bulk_open(false);
            // The new skills must be visible.
            st.set_skill_query("".into());
            st.set_bulk_result(summary(out.added.len(), &out.existing, true, ctx.lang()).into());
            crate::app::refresh_current(app, ctx);
        }
        Err(e) => {
            eprintln!("profile: could not add the skills: {e}");
            st.set_bulk_summary(ctx.lang().pick("Não foi possível adicionar. Nada mudou; tente de novo.", "Could not add them. Nothing changed; try again.").into());
        }
    }
}

/// "8 novas. Já existem: React, Vue." / "8 competências adicionadas. Já existiam: React, Vue."
fn summary(new: usize, existing: &[String], done: bool, lang: Lang) -> String {
    if new == 0 && existing.is_empty() {
        return String::new();
    }
    let n = new as i64;
    let head = match (done, lang) {
        (false, Lang::PtBr) => format!("{n} {}.", i18n::plural(n, "nova", "novas")),
        (false, Lang::EnUs) => format!("{n} new."),
        (true, Lang::PtBr) => format!("{n} {}.", i18n::plural(n, "competência adicionada", "competências adicionadas")),
        (true, Lang::EnUs) => format!("{n} {} added.", i18n::plural(n, "skill", "skills")),
    };
    if existing.is_empty() {
        return head;
    }
    let mut names = existing[..existing.len().min(SHOWN)].join(", ");
    if existing.len() > SHOWN {
        names += &format!(" {} {}", lang.pick("e mais", "and"), existing.len() - SHOWN);
        names += lang.pick("", " more");
    }
    let label = match (done, lang) {
        (false, Lang::PtBr) => "Já existem:",
        (true, Lang::PtBr) => "Já existiam:",
        (_, Lang::EnUs) => "Already in the profile:",
    };
    format!("{head} {label} {names}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries() {
        let e = |n: usize| (1..=n).map(|i| format!("S{i}")).collect::<Vec<_>>();
        assert_eq!(summary(0, &[], false, Lang::PtBr), "");
        assert_eq!(summary(1, &[], false, Lang::PtBr), "1 nova.");
        assert_eq!(summary(8, &e(2), true, Lang::PtBr), "8 competências adicionadas. Já existiam: S1, S2.");
        assert_eq!(summary(0, &e(8), false, Lang::EnUs), "0 new. Already in the profile: S1, S2, S3, S4, S5, S6 and 2 more.");
    }
}
