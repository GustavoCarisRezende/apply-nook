//! One module per screen. Each exposes:
//!   * `bind(app, ctx)`    — registers the callbacks of its `XxxState` global (called once);
//!   * `refresh(app, ctx)` — fills `XxxState` from the data (called on navigation, language
//!                           change and whenever the data changes, e.g. by the MCP service);
//!   * optionally `enter(app, ctx, params)` — applies navigation params, then refreshes.

use std::rc::Rc;

use crate::ctx::AppCtx;
use crate::{AppWindow, NavParams, Page};

pub mod agent;
pub mod analysis;
pub mod applications;
pub mod archived;
pub mod builder;
pub mod catalog;
pub mod detail;
pub mod first_run;
pub mod home;
pub mod notifications;
pub mod profile;
pub mod review;
pub mod settings;

pub fn bind_all(app: &AppWindow, ctx: &Rc<AppCtx>) {
    first_run::bind(app, ctx);
    home::bind(app, ctx);
    notifications::bind(app, ctx);
    applications::bind(app, ctx);
    detail::bind(app, ctx);
    profile::bind(app, ctx);
    builder::bind(app, ctx);
    review::bind(app, ctx);
    analysis::bind(app, ctx);
    archived::bind(app, ctx);
    agent::bind(app, ctx);
    settings::bind(app, ctx);
    catalog::bind(app, ctx);
}

/// Called by nav.rs before `Nav.page` switches to `page` (params are already set).
pub fn enter(app: &AppWindow, ctx: &Rc<AppCtx>, page: Page, params: &NavParams) {
    match page {
        Page::Applications => applications::enter(app, ctx, params),
        Page::Archived => archived::enter(app, ctx),
        Page::Settings => settings::enter(app, ctx, params),
        Page::Builder => builder::enter(app, ctx, params),
        Page::Review => review::enter(app, ctx, params),
        Page::ProfileSetup => {
            refresh(app, ctx, page);
            profile::setup::start(app);
        }
        _ => refresh(app, ctx, page),
    }
}

pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>, page: Page) {
    match page {
        Page::FirstRun => first_run::refresh(app, ctx),
        Page::Home => home::refresh(app, ctx),
        Page::Notifications => notifications::refresh(app, ctx),
        Page::Applications => applications::refresh(app, ctx),
        Page::Detail => detail::refresh(app, ctx),
        Page::Profile | Page::ProfileSetup => profile::refresh(app, ctx),
        Page::Builder => builder::refresh(app, ctx),
        Page::Review => review::refresh(app, ctx),
        Page::Analysis => analysis::refresh(app, ctx),
        Page::Archived => archived::refresh(app, ctx),
        Page::Agent => agent::refresh(app, ctx),
        Page::Settings => settings::refresh(app, ctx),
        Page::Tips => {} // static content
        Page::Catalog => catalog::refresh(app, ctx),
    }
}
