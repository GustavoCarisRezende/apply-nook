//! Perfil passo a passo (03-primeiro-uso.md): fills the profile one section at a time after
//! the first run. Each step is the editor's form for one kind of item and saves straight to
//! the profile, so leaving halfway keeps everything already saved.

use std::rc::Rc;

use slint::{ComponentHandle, Model};

use super::editor::{self, Shared};
use super::{mini, model};
use crate::ctx::AppCtx;
use crate::{nav, AppWindow, EditKind, MiniRow, Page, ProfileState};

/// One kind of item per step; the step after the last one is the final message.
const STEPS: [EditKind; 7] = [
    EditKind::Identity,
    EditKind::Experience,
    EditKind::Project,
    EditKind::Education,
    EditKind::Skill,
    EditKind::Language,
    EditKind::Link,
];

pub(super) fn bind(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared) {
    let st = app.global::<ProfileState>();
    macro_rules! on {
        ($setter:ident, |$app:ident, $ctx:ident, $ed:ident $(, $arg:ident)*| $body:expr) => {{
            let weak = app.as_weak();
            let ($ctx, $ed) = (ctx.clone(), ed.clone());
            st.$setter(move |$($arg),*| {
                if let Some($app) = weak.upgrade() {
                    $body
                }
            });
        }};
    }
    on!(on_setup_next, |app, ctx, ed| if commit(&app, &ctx, &ed) {
        go_to(&app, &ctx, &ed, step(&app) + 1);
    });
    on!(on_setup_back, |app, ctx, ed| if commit(&app, &ctx, &ed) {
        go_to(&app, &ctx, &ed, step(&app) - 1);
    });
    on!(on_setup_add, |app, ctx, ed| if editor::save(&app, &ctx, &ed) {
        go_to(&app, &ctx, &ed, step(&app));
    });
    on!(on_setup_clear, |app, ctx, ed| go_to(&app, &ctx, &ed, step(&app)));
    on!(on_setup_edit, |app, ctx, ed, id| if commit(&app, &ctx, &ed) {
        edit(&app, &ctx, &ed, &id);
    });
    on!(on_setup_start, |app, ctx, _ed| nav::go(&app, &ctx, Page::ProfileSetup, nav::no_params(), false));
    on!(on_setup_leave, |app, ctx, ed, to_profile| leave(&app, &ctx, &ed, to_profile));
}

/// Opens the first step; called every time the page is entered.
pub fn start(app: &AppWindow) {
    let st = app.global::<ProfileState>();
    st.set_setup_step(0);
    st.invoke_open_editor(STEPS[0], "".into());
}

fn step(app: &AppWindow) -> i32 {
    app.global::<ProfileState>().get_setup_step()
}

fn go_to(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared, to: i32) {
    let st = app.global::<ProfileState>();
    let to = to.clamp(0, STEPS.len() as i32);
    st.set_setup_step(to);
    match STEPS.get(to as usize) {
        Some(kind) => editor::open(app, ctx, ed, *kind, ""),
        None => st.set_ed_kind(EditKind::None),
    }
    refresh(app);
}

fn edit(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared, id: &str) {
    let kind = STEPS[step(app) as usize % STEPS.len()];
    editor::open(app, ctx, ed, kind, id);
    if app.global::<ProfileState>().get_ed_kind() == EditKind::None {
        // Removed meanwhile by another window: back to an empty form.
        go_to(app, ctx, ed, step(app));
    }
}

/// Saves what was typed. An empty new form has nothing to save; only the name is required.
fn commit(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared) -> bool {
    let st = app.global::<ProfileState>();
    (st.get_ed_new() && editor::is_blank(&st)) || editor::save(app, ctx, ed)
}

/// "Preencher depois" and the final buttons. A valid form is saved; an incomplete one never
/// holds the person back.
fn leave(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared, to_profile: bool) {
    let st = app.global::<ProfileState>();
    if st.get_ed_kind() != EditKind::None && !editor::is_blank(&st) {
        editor::save(app, ctx, ed);
    }
    st.set_ed_kind(EditKind::None);
    st.set_sub_open(false);
    ctx.history.borrow_mut().clear();
    let page = if to_profile { Page::Profile } else { Page::Home };
    nav::go(app, ctx, page, nav::no_params(), false);
    crate::app::update_shell(app, ctx);
}

/// Items already saved in the current section, from the lists filled by `profile::refresh`.
pub(super) fn refresh(app: &AppWindow) {
    let st = app.global::<ProfileState>();
    let rows: Vec<MiniRow> = match STEPS.get(step(app) as usize) {
        Some(EditKind::Experience) => {
            st.get_experiences().iter().map(|e| mini(&e.id, &e.role, format!("{} · {}", e.org_line, e.period))).collect()
        }
        Some(EditKind::Project) => st.get_projects().iter().map(|p| mini(&p.id, &p.name, p.meta.into())).collect(),
        Some(EditKind::Education) => {
            let meta = |e: &crate::EduRow| super::format::join_dot([e.institution.to_string(), e.period.to_string()]);
            st.get_education().iter().map(|e| mini(&e.id, &e.course, meta(&e))).collect()
        }
        Some(EditKind::Skill) => st.get_skills().iter().map(|s| mini(&s.id, &s.name, String::new())).collect(),
        Some(EditKind::Language) => st.get_languages().iter().collect(),
        Some(EditKind::Link) => st.get_links().iter().map(|l| mini(&l.id, &l.title, l.url_label.into())).collect(),
        _ => Vec::new(),
    };
    st.set_setup_rows(model(rows));
}
