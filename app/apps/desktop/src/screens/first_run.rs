//! Primeiro uso (03-primeiro-uso.md): 1 Boas-vindas → 2 Agente de IA (2a installation,
//! 2b connect a client) → 3 Pronto. Shown at startup while `first_run_completed` is false;
//! reaching step 3 or leaving the flow marks it completed.
//!
//! The install runner and the connection session are shared with Agente e MCP
//! (`super::agent`).

use std::cell::RefCell;
use std::rc::Rc;

use slint::ComponentHandle;

use super::agent::{self, ConnectSession, InstallView};
use super::settings;
use crate::ctx::AppCtx;
use crate::i18n::Lang;
use crate::service_ctl::{self, Action, Event, CLIENTS};
use crate::{nav, AppWindow, FirstRunState, Page};

/// Steps of `FirstRunState.step`.
const WELCOME: i32 = 0;
const AGENT: i32 = 1;
const INSTALLING: i32 = 2;
const CLIENT: i32 = 3;
const DONE: i32 = 4;
const IMPORT: i32 = 5;

#[derive(Default)]
struct Local {
    install: InstallView,
    prev_state: Option<apply_nook_core::mcp::ServiceState>,
    session: Option<ConnectSession>,
    /// Client connected in 2b (None = service ready without agent).
    connected: Option<&'static str>,
    /// "Agora não" / "Continuar sem o agente".
    skipped: bool,
    error: String,
}

thread_local! {
    static LOCAL: RefCell<Local> = RefCell::new(Local::default());
}

fn local<R>(f: impl FnOnce(&mut Local) -> R) -> R {
    LOCAL.with(|l| f(&mut l.borrow_mut()))
}

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<FirstRunState>();
    let weak = app.as_weak();
    let ctx = ctx.clone();
    let on = move |f: fn(&AppWindow, &Rc<AppCtx>)| {
        let weak = weak.clone();
        let ctx = ctx.clone();
        move || {
            if let Some(app) = weak.upgrade() {
                f(&app, &ctx);
                refresh(&app, &ctx);
            }
        }
    };
    st.on_start(on(|app, _| go_step(app, AGENT)));
    st.on_install(on(start_install));
    st.on_skip(on(|app, ctx| {
        drop_session(ctx);
        local(|l| l.skipped = true);
        finish_steps(app, ctx);
    }));
    st.on_choose_import(on(|app, ctx| {
        if settings::choose_file(app, ctx) {
            go_step(app, IMPORT);
        }
    }));
    st.on_import(on(settings::import_chosen));
    st.on_cancel_import(on(|app, _| go_step(app, WELCOME)));
    st.on_open_config_folder(on(|_, ctx| {
        let err = agent::open_config_folder(ctx.lang()).unwrap_or_default();
        local(|l| l.error = err);
    }));
    st.on_proceed(on(|app, ctx| {
        let name = local(|l| l.session.take()).map(|s| service_ctl::client_name(s.kind));
        agent::stop_polls();
        local(|l| {
            l.connected = name;
            l.skipped = false;
        });
        finish_steps(app, ctx);
    }));
    st.on_later(on(|app, ctx| {
        drop_session(ctx);
        local(|l| {
            l.connected = None;
            l.skipped = false;
        });
        finish_steps(app, ctx);
    }));
    let weak = app.as_weak();
    st.on_choose_client(move |i| {
        let Some(app) = weak.upgrade() else { return };
        let Some(ctx) = ctx_of() else { return };
        choose_client(&ctx, i);
        wait_connection(&app);
        refresh(&app, &ctx);
    });
    let weak = app.as_weak();
    st.on_finish(move |to_profile| {
        let Some(app) = weak.upgrade() else { return };
        let Some(ctx) = ctx_of() else { return };
        leave(&app, &ctx, match (to_profile, app.global::<FirstRunState>().get_imported()) {
            (true, false) => Page::ProfileSetup,
            (true, true) => Page::Profile,
            (false, _) => Page::Home,
        });
    });
}

/// The shared context (registered by agent::bind at startup).
fn ctx_of() -> Option<Rc<AppCtx>> {
    agent::app_ctx()
}

fn go_step(app: &AppWindow, step: i32) {
    app.global::<FirstRunState>().set_step(step);
}

/// Step 3 "Pronto": the flow counts as finished from here.
fn finish_steps(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let _ = ctx.store.set_first_run_completed(true);
    go_step(app, DONE);
}

/// Leaves the first run for `page`, without a way "back" into it.
fn leave(app: &AppWindow, ctx: &Rc<AppCtx>, page: Page) {
    drop_session(ctx);
    let _ = ctx.store.set_first_run_completed(true);
    ctx.history.borrow_mut().clear();
    nav::go(app, ctx, page, nav::no_params(), false);
    crate::app::update_shell(app, ctx);
}

/// The chosen copy was restored: the person skips the manual filling and goes on to the
/// optional agent step (connections are never part of a copy).
pub(crate) fn imported(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let _ = ctx.store.set_first_run_completed(true);
    app.global::<FirstRunState>().set_imported(true);
    go_step(app, AGENT);
    refresh(app, ctx);
}

fn drop_session(ctx: &Rc<AppCtx>) {
    if let Some(s) = local(|l| l.session.take()) {
        agent::discard_connection(ctx, &s);
    }
}

fn start_install(app: &AppWindow, ctx: &Rc<AppCtx>) {
    if service_ctl::busy() {
        return;
    }
    let prev = agent::begin_install(ctx);
    local(|l| {
        l.install = InstallView { running: true, ..Default::default() };
        l.prev_state = Some(prev);
    });
    go_step(app, INSTALLING);
    agent::run_service(app, Action::Install, on_install_event);
}

fn on_install_event(app: &AppWindow, ctx: &Rc<AppCtx>, event: Event) {
    let finished = local(|l| agent::apply_install_event(&mut l.install, event));
    if let Some(ok) = finished {
        let prev = local(|l| l.prev_state.take()).unwrap_or(apply_nook_core::mcp::ServiceState::NotInstalled);
        agent::end_install(ctx, ok, prev);
        if ok && app.global::<FirstRunState>().get_step() == INSTALLING {
            go_step(app, CLIENT);
        }
        crate::app::update_shell(app, ctx);
    }
    refresh(app, ctx);
}

fn choose_client(ctx: &Rc<AppCtx>, index: i32) {
    let Some(kind) = CLIENTS.get(index.max(0) as usize).copied() else { return };
    if local(|l| l.session.as_ref().is_some_and(|s| s.kind == kind)) {
        return;
    }
    drop_session(ctx);
    let result = agent::begin_connection(ctx, kind);
    local(|l| match result {
        Ok(s) => {
            l.session = Some(s);
            l.error.clear();
        }
        Err(e) => l.error = agent::error_text(ctx.lang(), &e),
    });
}

/// Starts waiting for the chosen client (already received connections stay as they are).
fn wait_connection(app: &AppWindow) {
    let Some(id) = local(|l| {
        let s = l.session.as_mut().filter(|s| s.phase == 0)?;
        s.phase = 1;
        Some(s.connection_id.clone())
    }) else {
        return;
    };
    agent::poll_connection(app, id, |app, ctx, seen| {
        local(|l| {
            if let Some(s) = l.session.as_mut() {
                s.phase = if seen { 2 } else { 3 };
            }
        });
        refresh(app, ctx);
    });
}

/// Title and text of step 3.
fn done_texts(lang: Lang, skipped: bool, connected: Option<&str>) -> (String, String) {
    if skipped {
        return (
            lang.pick("Tudo certo, sem agente por enquanto", "All set, no agent for now").into(),
            lang.pick(
                "Você pode fazer tudo pela interface: cadastrar vagas, montar, revisar e baixar currículos. Para conectar um agente depois, abra Agente e MCP no menu.",
                "You can do everything from the interface: add jobs, build, review and download resumes. To connect an agent later, open Agent and MCP in the menu.",
            )
            .into(),
        );
    }
    let text = match (connected, lang) {
        (Some(n), Lang::PtBr) => format!("O {n} foi conectado sem permissões. Escolha o que ele pode acessar em Agente e MCP quando quiser usá-lo."),
        (Some(n), Lang::EnUs) => format!("{n} was connected without permissions. Choose what it can access in Agent and MCP when you want to use it."),
        (None, _) => lang
            .pick(
                "O serviço está ativo. Conecte um agente quando quiser em Agente e MCP.",
                "The service is running. Connect an agent whenever you want in Agent and MCP.",
            )
            .into(),
    };
    (lang.pick("Serviço MCP pronto", "MCP service ready").into(), text)
}

pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<FirstRunState>();
    let lang = ctx.lang();
    let (install, session, connected, skipped, error) =
        local(|l| (l.install.clone(), l.session.clone(), l.connected, l.skipped, l.error.clone()));
    st.set_install_steps(agent::install_steps(lang, &install));
    st.set_install_error(install.failure.as_ref().map(|f| agent::install_failure_text(lang, f)).unwrap_or_default().into());
    match &session {
        Some(s) => {
            let g = agent::guide_texts(lang, s);
            let name = service_ctl::client_name(s.kind);
            st.set_client(CLIENTS.iter().position(|k| *k == s.kind).unwrap_or(0) as i32);
            st.set_client_name(name.into());
            st.set_guide_desktop(s.kind == apply_nook_core::mcp::ClientKind::ClaudeDesktop);
            st.set_guide_step1(g.step1.into());
            st.set_guide_command(g.command.into());
            st.set_guide_config_path(g.config_path.into());
            st.set_guide_step2(g.step2.into());
            st.set_test_phase(s.phase);
            st.set_test_result(
                if s.phase == 3 {
                    agent::timeout_text(lang, s.kind)
                } else {
                    format!("{}{name}.", lang.pick("Conexão recebida do ", "Connection received from "))
                }
                .into(),
            );
        }
        None => {
            st.set_client(-1);
            st.set_test_phase(0);
        }
    }
    st.set_guide_error(error.into());
    let (title, text) = done_texts(lang, skipped, connected);
    st.set_done_title(title.into());
    st.set_done_text(text.into());
}

/// Screenshot support: open the flow on a given step ("first-run-2", "-install", "-client", "-done").
#[cfg(feature = "software")]
pub(crate) fn demo_step(app: &AppWindow, ctx: &Rc<AppCtx>, variant: &str) {
    use crate::service_ctl::{Failure, Progress, Step, StepStatus};
    match variant {
        "2" => go_step(app, AGENT),
        "install" | "fail" => {
            local(|l| {
                l.install = if variant == "fail" {
                    InstallView {
                        running: false,
                        last: Some(Progress { step: Step::Test, status: StepStatus::Failed, message: None }),
                        failure: Some(Failure::Failed { step: Some(Step::Test), detail: String::new() }),
                    }
                } else {
                    InstallView { running: true, last: Some(Progress { step: Step::Install, status: StepStatus::Running, message: None }), failure: None }
                }
            });
            go_step(app, INSTALLING);
        }
        "client" => {
            choose_client(ctx, 1);
            go_step(app, CLIENT);
        }
        "done" => {
            local(|l| l.connected = Some("Claude Code"));
            go_step(app, DONE);
        }
        "skip" => {
            local(|l| l.skipped = true);
            go_step(app, DONE);
        }
        _ => go_step(app, WELCOME),
    }
    refresh(app, ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn done_texts_variants() {
        assert_eq!(done_texts(Lang::PtBr, true, None).0, "Tudo certo, sem agente por enquanto");
        let (t, x) = done_texts(Lang::PtBr, false, Some("Codex"));
        assert_eq!(t, "Serviço MCP pronto");
        assert!(x.starts_with("O Codex foi conectado sem permissões."));
        assert!(done_texts(Lang::PtBr, false, None).1.starts_with("O serviço está ativo."));
    }
}
