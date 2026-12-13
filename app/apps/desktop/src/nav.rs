//! Navigation: `Nav.navigate(page, params)` and `Nav.back()` from the UI land here.
//! The target screen is refreshed (with its params) BEFORE `Nav.page` switches, so it
//! never shows stale data.

use std::rc::Rc;

use slint::ComponentHandle;

use crate::ctx::AppCtx;
use crate::{AppWindow, Nav, NavParams, Page};

const MAX_HISTORY: usize = 50;

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let nav = app.global::<Nav>();
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        nav.on_navigate(move |page, params| {
            if let Some(app) = weak.upgrade() {
                go(&app, &ctx, page, params, true);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        nav.on_back(move || {
            if let Some(app) = weak.upgrade() {
                back(&app, &ctx);
            }
        });
    }
}

/// Empty params (same as `Nav.go(page)` in Slint).
pub fn no_params() -> NavParams {
    NavParams::default()
}

/// Show `page` with `params`; `push` records the current page in the back stack.
pub fn go(app: &AppWindow, ctx: &Rc<AppCtx>, page: Page, params: NavParams, push: bool) {
    let nav = app.global::<Nav>();
    if push {
        let mut h = ctx.history.borrow_mut();
        h.push((nav.get_page(), nav.get_params()));
        if h.len() > MAX_HISTORY {
            h.remove(0);
        }
    }
    nav.set_params(params.clone());
    crate::screens::enter(app, ctx, page, &params);
    nav.set_page(page);
    nav.set_can_go_back(!ctx.history.borrow().is_empty());
}

pub fn back(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let prev = ctx.history.borrow_mut().pop();
    if let Some((page, params)) = prev {
        go(app, ctx, page, params, false);
    }
}

/// Page names used on the command line (`--page`, `--screenshot`).
pub fn page_from_name(name: &str) -> Option<Page> {
    Some(match name {
        "first-run" => Page::FirstRun,
        "profile-setup" => Page::ProfileSetup,
        "home" => Page::Home,
        "notifications" => Page::Notifications,
        "applications" => Page::Applications,
        "detail" => Page::Detail,
        "profile" => Page::Profile,
        "builder" => Page::Builder,
        "review" => Page::Review,
        "analysis" => Page::Analysis,
        "archived" => Page::Archived,
        "agent" => Page::Agent,
        "tips" => Page::Tips,
        "settings" => Page::Settings,
        "components" | "catalog" => Page::Catalog,
        _ => return None,
    })
}
