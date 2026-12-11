//! Detalhe da candidatura (08-detalhe-da-candidatura.md, 07-etapas-dinamicas.md):
//! header and status, next action, steps (with the comment dialog and the "Gerenciar
//! etapas" drawer), history, job description, resume versions and generation, submissions,
//! private notes (autosave) and job details. UI: ui/screens/detail.slint + detail/*.slint.
//!
//! * `fill`   — reads `ctx.store.application_detail` and fills `DetailState`.
//! * `forms`  — header actions and dialogs (status, next action, feedback, submissions…).
//! * `steps`  — step toggling, comment dialog and the drawer draft.
//! * `format` — pure text building (tested).

use std::cell::RefCell;
use std::rc::Rc;

use apply_nook_core::dashboard::ApplicationDetail;
use apply_nook_core::CoreError;
use slint::{ComponentHandle, Timer};

use crate::ctx::AppCtx;
use crate::{AppWindow, DetailState, Nav};

/// Screen-local state kept between callbacks (one window, UI thread only).
#[derive(Default)]
pub(super) struct Local {
    /// Application currently shown.
    app_id: String,
    /// Last data read (used by dialogs: versions, steps, submissions…).
    detail: Option<ApplicationDetail>,
    /// "Gerenciar etapas" draft.
    draft: steps::Draft,
    /// Step whose comment the "Etapa concluída" dialog edits.
    comment_step: Option<String>,
    /// Submission edited by the submission dialog and the documents offered.
    sub_target: Option<String>,
    sub_docs: Vec<apply_nook_core::submissions::DocumentRef>,
    /// Notes typed and not yet saved: (application id, text).
    notes_pending: Option<(String, String)>,
    notes_timer: Option<Timer>,
}

thread_local! {
    static LOCAL: RefCell<Local> = RefCell::new(Local::default());
}

/// Runs `f` with the screen-local state.
pub(super) fn local<R>(f: impl FnOnce(&mut Local) -> R) -> R {
    LOCAL.with(|l| f(&mut l.borrow_mut()))
}

/// Registers a `DetailState` callback that receives the window and the context.
macro_rules! on {
    ($app:expr, $ctx:expr, $setter:ident, |$a:ident, $c:ident $(, $arg:ident)*| $body:expr) => {{
        let weak = $app.as_weak();
        let $c = $ctx.clone();
        $app.global::<DetailState>().$setter(move |$($arg),*| {
            if let Some($a) = weak.upgrade() {
                let $a = &$a;
                let $c = &$c;
                $body;
            }
        });
    }};
}

mod fill;
mod format;
mod forms;
mod steps;

/// Register the callbacks of `DetailState` (once, at startup).
pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    forms::bind(app, ctx);
    steps::bind(app, ctx);
    on!(app, ctx, on_notes_edited, |a, c| notes_edited(a, c));
    on!(app, ctx, on_hist_changed, |a, c| local(|l| {
        if let Some(d) = &l.detail {
            fill::history(a, c, d);
        }
    }));
}

/// Fill `DetailState` from the data (on navigation, language change and every data change).
pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let id = app.global::<Nav>().get_params().application_id.to_string();
    let changed = local(|l| l.app_id != id);
    if changed {
        flush_notes(ctx);
        reset_transient(app);
        local(|l| {
            l.app_id = id.clone();
            l.notes_pending = None;
        });
    }
    fill::fill(app, ctx, &id);
}

/// Closes overlays and clears messages when another application opens.
fn reset_transient(app: &AppWindow) {
    let st = app.global::<DetailState>();
    st.set_strip_title("".into());
    st.set_strip_text("".into());
    st.set_error_text("".into());
    st.set_desc_expanded(false);
    for close in [
        DetailState::set_comment_open,
        DetailState::set_steps_open,
        DetailState::set_fb_open,
        DetailState::set_desc_view_open,
        DetailState::set_desc_edit_open,
        DetailState::set_sub_open,
        DetailState::set_det_open,
        DetailState::set_status_open,
        DetailState::set_next_open,
        DetailState::set_delete_open,
        DetailState::set_hist_open,
        DetailState::set_versions_old_open,
    ] {
        close(&st, false);
    }
}

/// Current application id.
pub(super) fn app_id() -> String {
    local(|l| l.app_id.clone())
}

/// Shows a confirmation strip ("Candidatura recuperada." + detail).
pub(super) fn confirm(app: &AppWindow, title: &str, text: &str) {
    let st = app.global::<DetailState>();
    st.set_error_text("".into());
    st.set_strip_title(title.into());
    st.set_strip_text(text.into());
}

/// Shows a core error as a friendly message; conflicts and missing records refresh first.
pub(super) fn report(app: &AppWindow, ctx: &Rc<AppCtx>, err: &CoreError) {
    if matches!(err, CoreError::Conflict { .. } | CoreError::NotFound { .. }) {
        crate::app::refresh_current(app, ctx);
    }
    let st = app.global::<DetailState>();
    st.set_strip_title("".into());
    st.set_error_text(format::error_text(err, ctx.lang()).into());
}

/// After a successful write: clear the error and refresh the screen and the shell.
pub(super) fn done(app: &AppWindow, ctx: &Rc<AppCtx>) {
    app.global::<DetailState>().set_error_text("".into());
    crate::app::refresh_current(app, ctx);
}

// ------------------------------------------------------------------ notes autosave

const NOTES_DELAY: std::time::Duration = std::time::Duration::from_millis(800);

/// Debounced autosave: each keystroke restarts an 800 ms timer.
fn notes_edited(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<DetailState>();
    let id = app_id();
    let text = st.get_notes().to_string();
    st.set_notes_status(ctx.lang().pick("Salvando…", "Saving…").into());
    let weak = app.as_weak();
    let ctx2 = ctx.clone();
    local(|l| {
        l.notes_pending = Some((id, text));
        let timer = l.notes_timer.get_or_insert_with(Timer::default);
        timer.start(slint::TimerMode::SingleShot, NOTES_DELAY, move || {
            let ok = flush_notes(&ctx2);
            if let Some(app) = weak.upgrade() {
                let lang = ctx2.lang();
                let msg = if ok {
                    lang.pick("Salvas automaticamente", "Saved automatically")
                } else {
                    lang.pick("Não foi possível salvar as notas. Continue editando para tentar de novo.", "The notes could not be saved. Keep editing to try again.")
                };
                app.global::<DetailState>().set_notes_status(msg.into());
            }
        });
    });
}

/// Saves pending notes now (on timer, or before another application opens).
fn flush_notes(ctx: &Rc<AppCtx>) -> bool {
    let Some((id, text)) = local(|l| l.notes_pending.take()) else { return true };
    ctx.store.save_notes(&id, &text).is_ok()
}

/// True while typed notes wait for the autosave (refresh must not overwrite them).
pub(super) fn notes_dirty() -> bool {
    local(|l| l.notes_pending.is_some())
}
