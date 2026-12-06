//! Developer-only component catalogue (`--screenshot components`).

use std::rc::Rc;

use crate::ctx::AppCtx;
use crate::AppWindow;

pub fn bind(_app: &AppWindow, _ctx: &Rc<AppCtx>) {}

pub fn refresh(_app: &AppWindow, _ctx: &Rc<AppCtx>) {}
