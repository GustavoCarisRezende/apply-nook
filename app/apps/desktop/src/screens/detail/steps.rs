//! Steps: the list (order rules, toggling, "Etapa concluída" comment dialog) and the
//! "Gerenciar etapas" drawer, edited as a draft and saved at once with `save_steps`.

use std::rc::Rc;

use apply_nook_core::dashboard::ApplicationDetail;
use apply_nook_core::steps::{StepEdit, Step};
use apply_nook_core::Origin;
use chrono::NaiveDate;
use slint::ComponentHandle;

use super::fill::model;
use super::format as fmt;
use super::{app_id, confirm, done, local, report};
use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{AppWindow, DetailDraftStep, DetailState, DetailStep};

/// One item of the drawer draft.
#[derive(Clone, Debug, Default)]
pub(super) struct DraftItem {
    edit: StepEdit,
    is_new: bool,
    /// Done when the drawer opened: such steps never move.
    orig_done: bool,
}

/// The drawer's working copy and its expanded item.
#[derive(Default)]
pub(super) struct Draft {
    items: Vec<DraftItem>,
    expanded: Option<usize>,
}

impl Draft {
    fn first_pending(&self) -> usize {
        self.items.iter().position(|i| !i.edit.done).unwrap_or(self.items.len())
    }
    fn movable(&self, i: usize) -> bool {
        self.items.get(i).is_some_and(|it| !it.edit.done && !it.orig_done)
    }
    /// Can item `i` move by `delta` (±1)? Only pending items, never past a done one.
    fn can_move(&self, i: usize, delta: isize) -> bool {
        let j = i as isize + delta;
        j >= 0 && self.movable(i) && self.movable(j as usize)
    }
    /// Toggles "Etapa concluída" with the order rule; marking fills today's date.
    fn toggle_done(&mut self, i: usize, today: NaiveDate) {
        let fp = self.first_pending();
        let Some(it) = self.items.get_mut(i) else { return };
        if it.edit.done && i + 1 == fp {
            it.edit.done = false;
            it.edit.done_on = None;
        } else if !it.edit.done && i == fp {
            it.edit.done = true;
            it.edit.done_on = Some(today);
        }
    }
    fn swap(&mut self, i: usize, delta: isize) {
        if !self.can_move(i, delta) {
            return;
        }
        let j = (i as isize + delta) as usize;
        self.items.swap(i, j);
        self.expanded = self.expanded.map(|e| if e == i { j } else if e == j { i } else { e });
    }
    fn remove(&mut self, i: usize) {
        if !self.movable(i) {
            return;
        }
        self.items.remove(i);
        self.expanded = match self.expanded {
            Some(e) if e == i => None,
            Some(e) if e > i => Some(e - 1),
            e => e,
        };
    }
}

pub(super) fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    on!(app, ctx, on_toggle_step, |a, c, id, check| toggle_step(a, c, &id, check));
    on!(app, ctx, on_save_comment, |a, c| save_comment(a, c));
    on!(app, ctx, on_open_steps, |a, c| open_drawer(a, c));
    on!(app, ctx, on_draft_toggle, |a, c, i| edit_draft(a, c, |d, _| {
        d.expanded = if d.expanded == Some(i as usize) { None } else { Some(i as usize) };
    }));
    on!(app, ctx, on_draft_move, |a, c, i, delta| edit_draft(a, c, |d, _| d.swap(i as usize, delta as isize)));
    on!(app, ctx, on_draft_remove, |a, c, i| edit_draft(a, c, |d, _| d.remove(i as usize)));
    on!(app, ctx, on_draft_add, |a, c| edit_draft(a, c, |d, _| {
        d.items.push(DraftItem { is_new: true, ..Default::default() });
        d.expanded = Some(d.items.len() - 1);
    }));
    on!(app, ctx, on_draft_done, |a, c, i| edit_draft(a, c, |d, today| d.toggle_done(i as usize, today)));
    on!(app, ctx, on_save_steps, |a, c| save_drawer(a, c));
}

/// Locked-hint of a step in the list.
fn lock_hint(done: bool, lang: Lang) -> &'static str {
    if done {
        lang.pick("Desmarque antes as etapas seguintes.", "Unmark the following steps first.")
    } else {
        lang.pick("Conclua antes as etapas anteriores.", "Complete the previous steps first.")
    }
}

pub(super) fn fill_steps(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let lang = ctx.lang();
    let steps = &d.steps;
    let fp = steps.iter().position(|s| !s.done).unwrap_or(steps.len());
    let rows: Vec<DetailStep> = steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let locked = if s.done { i + 1 != fp } else { i != fp };
            DetailStep {
                id: s.id.clone().into(),
                number: i as i32 + 1,
                name: fmt::step_title(&s.title, lang).into(),
                meta: fmt::step_meta(s.done, s.done_on, s.planned_date, s.planned_time, d.today, lang).into(),
                desc: s.description.clone().unwrap_or_default().into(),
                comment: s.comment.clone().unwrap_or_default().into(),
                done: s.done,
                current: i == fp,
                locked,
                hint: if locked { lock_hint(s.done, lang) } else { "" }.into(),
            }
        })
        .collect();
    app.global::<DetailState>().set_steps(model(rows));
}

fn find_step(id: &str) -> Option<Step> {
    local(|l| l.detail.as_ref().and_then(|d| d.steps.iter().find(|s| s.id == id).cloned()))
}

/// Checkbox zone of the list: completing opens the comment dialog; unmarking does not.
fn toggle_step(app: &AppWindow, ctx: &Rc<AppCtx>, id: &str, check: bool) {
    let result = if check { ctx.store.complete_step(id, &Origin::Ui) } else { ctx.store.uncomplete_step(id, &Origin::Ui) };
    match result {
        Ok(step) => {
            done(app, ctx);
            if check {
                open_comment(app, ctx, &step);
            }
        }
        Err(e) => report(app, ctx, &e),
    }
}

/// Opens "Etapa concluída" for `step`, prefilled with its comment.
pub(super) fn open_comment(app: &AppWindow, ctx: &AppCtx, step: &Step) {
    let st = app.global::<DetailState>();
    st.set_comment_step_name(fmt::step_title(&step.title, ctx.lang()).into());
    st.set_comment_text(step.comment.clone().unwrap_or_default().into());
    local(|l| l.comment_step = Some(step.id.clone()));
    st.set_comment_open(true);
}

fn save_comment(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<DetailState>();
    let Some(id) = local(|l| l.comment_step.take()) else {
        st.set_comment_open(false);
        return;
    };
    let text = st.get_comment_text().trim().to_string();
    let existing = find_step(&id).and_then(|s| s.comment).unwrap_or_default();
    st.set_comment_open(false);
    if text == existing {
        return;
    }
    match ctx.store.set_step_comment(&id, (!text.is_empty()).then_some(text)) {
        Ok(_) => done(app, ctx),
        Err(e) => report(app, ctx, &e),
    }
}

// ------------------------------------------------------------------ drawer

fn open_drawer(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let items = local(|l| {
        l.detail.as_ref().map(|d| {
            d.steps.iter().map(|s| DraftItem { edit: StepEdit::from(s), is_new: false, orig_done: s.done }).collect::<Vec<_>>()
        })
    });
    let Some(items) = items else { return };
    local(|l| l.draft = Draft { items, expanded: None });
    let st = app.global::<DetailState>();
    st.set_draft_error("".into());
    st.set_ed_time_error("".into());
    push_draft(app, ctx);
    st.set_steps_open(true);
}

/// Copies the expanded item's fields (DetailState.ed-*) back into the draft.
/// Fails (with a visible message) when a date or time is invalid.
fn commit(app: &AppWindow, ctx: &AppCtx) -> bool {
    let st = app.global::<DetailState>();
    let lang = ctx.lang();
    let Some(i) = local(|l| l.draft.expanded) else { return true };
    let parse_date = |t: &str| -> Result<Option<NaiveDate>, ()> {
        if t.trim().is_empty() { Ok(None) } else { i18n::parse_date(t, lang, false).map(Some).ok_or(()) }
    };
    let done_item = local(|l| l.draft.items.get(i).map(|it| it.edit.done)).unwrap_or(false);
    let time = fmt::parse_time(&st.get_ed_time());
    let date = parse_date(&st.get_ed_date());
    let done_on = parse_date(&st.get_ed_done_date());
    st.set_ed_time_error(if time.is_err() && !done_item { lang.pick("Use o formato 15:00.", "Use the 15:00 format.") } else { "" }.into());
    let bad = if done_item { done_on.is_err() } else { time.is_err() || date.is_err() };
    if bad {
        let msg = match lang {
            Lang::PtBr => format!("Corrija a data ou o horário da etapa {} antes de continuar.", i + 1),
            Lang::EnUs => format!("Fix the date or time of step {} before continuing.", i + 1),
        };
        st.set_draft_error(msg.into());
        return false;
    }
    st.set_draft_error("".into());
    local(|l| {
        if let Some(it) = l.draft.items.get_mut(i) {
            let e = &mut it.edit;
            e.title = st.get_ed_title().trim().to_string();
            e.description = Some(st.get_ed_desc().trim().to_string()).filter(|s| !s.is_empty());
            e.comment = Some(st.get_ed_comment().trim().to_string()).filter(|s| !s.is_empty());
            if e.done {
                e.done_on = done_on.ok().flatten().or(e.done_on);
            } else {
                e.planned_date = date.ok().flatten();
                e.planned_time = time.ok().flatten();
            }
        }
    });
    true
}

/// Commit the open fields, apply `f` to the draft, reload the fields and the model.
fn edit_draft(app: &AppWindow, ctx: &Rc<AppCtx>, f: impl FnOnce(&mut Draft, NaiveDate)) {
    if !commit(app, ctx) {
        return;
    }
    let today = ctx.today();
    local(|l| f(&mut l.draft, today));
    load_expanded(app, ctx);
    push_draft(app, ctx);
}

/// Fills DetailState.ed-* with the expanded item.
fn load_expanded(app: &AppWindow, ctx: &AppCtx) {
    let st = app.global::<DetailState>();
    let lang = ctx.lang();
    let item = local(|l| l.draft.expanded.and_then(|i| l.draft.items.get(i).cloned()));
    let Some(it) = item else { return };
    let e = &it.edit;
    st.set_ed_title(e.title.clone().into());
    st.set_ed_desc(e.description.clone().unwrap_or_default().into());
    st.set_ed_comment(e.comment.clone().unwrap_or_default().into());
    st.set_ed_date(e.planned_date.map(|d| fmt::date_input(d, lang)).unwrap_or_default().into());
    st.set_ed_time(e.planned_time.map(fmt::time_input).unwrap_or_default().into());
    st.set_ed_done_date(e.done_on.map(|d| fmt::date_input(d, lang)).unwrap_or_default().into());
    st.set_ed_time_error("".into());
}

/// Rebuilds the drawer model (a new model recreates the items, so checkboxes follow the data).
fn push_draft(app: &AppWindow, ctx: &AppCtx) {
    let lang = ctx.lang();
    let today = ctx.today();
    let (rows, total, done_n) = local(|l| {
        let d = &l.draft;
        let fp = d.first_pending();
        let rows: Vec<DetailDraftStep> = d
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let e = &it.edit;
                let done_enabled = if e.done { i + 1 == fp } else { i == fp };
                let hint = match (e.done, done_enabled) {
                    (true, true) => lang.pick("Desmarque para voltar a etapa para pendente.", "Uncheck to make the step pending again."),
                    (true, false) => lang.pick("Para desmarcar, desmarque antes as etapas seguintes.", "To uncheck it, uncheck the following steps first."),
                    (false, true) => lang.pick("Marque quando esta etapa terminar.", "Check it when this step is over."),
                    (false, false) => lang.pick("Conclua antes as etapas anteriores.", "Complete the previous steps first."),
                };
                let title = fmt::step_title(&e.title, lang);
                let label = if e.title.trim().is_empty() {
                    format!("{} {}", lang.pick("etapa", "step"), i + 1)
                } else {
                    e.title.trim().to_string()
                };
                DetailDraftStep {
                    number: i as i32 + 1,
                    title: title.into(),
                    summary: fmt::draft_summary(e, it.is_new, today, lang).into(),
                    done: e.done,
                    expanded: d.expanded == Some(i),
                    up_enabled: d.can_move(i, -1),
                    down_enabled: d.can_move(i, 1),
                    remove_enabled: d.movable(i),
                    done_enabled,
                    done_hint: hint.into(),
                    label: label.into(),
                }
            })
            .collect();
        let done_n = d.items.iter().filter(|i| i.edit.done).count();
        (rows, d.items.len(), done_n)
    });
    let st = app.global::<DetailState>();
    st.set_draft(model(rows));
    st.set_draft_summary(fmt::steps_count(total, done_n, lang).into());
}

fn save_drawer(app: &AppWindow, ctx: &Rc<AppCtx>) {
    if !commit(app, ctx) {
        return;
    }
    let edits: Vec<StepEdit> = local(|l| l.draft.items.iter().map(|i| i.edit.clone()).collect());
    match ctx.store.save_steps(&app_id(), edits, &Origin::Ui) {
        Ok(_) => {
            app.global::<DetailState>().set_steps_open(false);
            let lang = ctx.lang();
            confirm(app, lang.pick("Etapas salvas.", "Steps saved."), lang.pick("As alterações entraram no histórico.", "The changes are in the history."));
            done(app, ctx);
        }
        Err(e) => {
            if matches!(e, apply_nook_core::CoreError::Conflict { .. } | apply_nook_core::CoreError::NotFound { .. }) {
                app.global::<DetailState>().set_steps_open(false);
                report(app, ctx, &e);
            } else {
                app.global::<DetailState>().set_draft_error(fmt::error_text(&e, ctx.lang()).into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(done: bool) -> DraftItem {
        DraftItem { edit: StepEdit { done, ..Default::default() }, is_new: false, orig_done: done }
    }

    #[test]
    fn draft_order_rules() {
        let today = NaiveDate::from_ymd_opt(2025, 12, 3).unwrap();
        let mut d = Draft { items: vec![item(true), item(true), item(false), item(false)], expanded: Some(2) };
        assert!(!d.can_move(2, -1), "pending cannot pass a done step");
        assert!(d.can_move(2, 1));
        assert!(!d.can_move(0, 1), "done steps keep their position");
        d.swap(2, 1);
        assert_eq!(d.expanded, Some(3));
        // Only the current step can be checked, only the last done unchecked.
        d.toggle_done(3, today);
        assert!(!d.items[3].edit.done);
        d.toggle_done(0, today);
        assert!(d.items[0].edit.done);
        d.toggle_done(2, today);
        assert!(d.items[2].edit.done && d.items[2].edit.done_on == Some(today));
        d.toggle_done(2, today);
        assert!(!d.items[2].edit.done);
        d.remove(0);
        assert_eq!(d.items.len(), 4, "done steps cannot be removed");
        d.remove(3);
        assert_eq!(d.items.len(), 3);
        assert_eq!(d.expanded, None);
    }
}
