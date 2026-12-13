//! Window creation and wiring: globals, navigation, preferences, refresh timer.

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use apply_nook_core::settings::Theme as ThemePref;

use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::markdown_view;
use crate::{nav, screens};
use crate::{AppWindow, Nav, NavParams, Page, ServiceTone, Shell, Theme};

/// How often the current screen checks for changes made outside the window
/// (MCP service, agents). Only refreshes when the change token moved.
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(2);

/// Create the window, bind every global and show `start` (not yet running the event loop).
pub fn create(ctx: &Rc<AppCtx>, start: Page, params: NavParams) -> Result<AppWindow, slint::PlatformError> {
    crate::service_ctl::set_isolated(ctx.store.path() != Some(apply_nook_core::db::default_db_path().as_path()));
    let app = AppWindow::new()?;
    i18n::bind_util(&app, ctx);
    bind_focus_trap(&app);
    nav::bind(&app, ctx);
    markdown_view::bind(&app);
    crate::updates::bind(&app, ctx);
    screens::bind_all(&app, ctx);

    let prefs = ctx.prefs.borrow().clone();
    app.global::<Theme>().set_dark(prefs.dark);
    i18n::apply_language(&app, prefs.lang);
    update_shell(&app, ctx);
    nav::go(&app, ctx, start, params, false);
    ctx.seen_token.set(ctx.change_token());
    Ok(app)
}

/// Dialogs and drawers keep the keyboard focus (see FocusTrap in overlays.slint): when a
/// guard at one edge is reached, the Tab is replayed from the other edge, after the current
/// key event has been handled.
fn bind_focus_trap(app: &AppWindow) {
    let weak = app.as_weak();
    app.global::<crate::FocusTrap>().on_wrap(move |forward| {
        let weak = weak.clone();
        Timer::single_shot(Duration::ZERO, move || {
            let Some(app) = weak.upgrade() else { return };
            let key: slint::SharedString = if forward { slint::platform::Key::Tab } else { slint::platform::Key::Backtab }.into();
            app.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: key.clone() });
            app.window().dispatch_event(slint::platform::WindowEvent::KeyReleased { text: key });
        });
    });
}

/// Starts the periodic refresh. Keep the returned Timer alive.
pub fn start_refresh_timer(app: &AppWindow, ctx: &Rc<AppCtx>) -> Timer {
    let timer = Timer::default();
    let weak = app.as_weak();
    let ctx = ctx.clone();
    timer.start(TimerMode::Repeated, REFRESH_INTERVAL, move || {
        let Some(app) = weak.upgrade() else { return };
        let token = ctx.change_token();
        if token != ctx.seen_token.get() {
            ctx.seen_token.set(token);
            refresh_current(&app, &ctx);
        }
    });
    timer
}

/// Re-fill the current screen and the shell (after a data change or a language switch).
pub fn refresh_current(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let page = app.global::<Nav>().get_page();
    screens::refresh(app, ctx, page);
    update_shell(app, ctx);
    ctx.seen_token.set(ctx.change_token());
}

/// Sidebar badge and MCP service box, read from the store on every refresh.
pub fn update_shell(app: &AppWindow, ctx: &Rc<AppCtx>) {
    use apply_nook_core::mcp::ServiceState;
    let shell = app.global::<Shell>();
    let lang = ctx.lang();
    let store = &ctx.store;
    shell.set_notification_count(store.pending_notification_count().unwrap_or(0) as i32);

    let now = store.clock().now();
    let state = store
        .service_status()
        .map(|s| s.effective_state(now))
        .unwrap_or(ServiceState::NotInstalled);
    let open_jobs = store
        .list_jobs(50)
        .map(|jobs| jobs.iter().filter(|j| j.state.is_open()).count())
        .unwrap_or(0);
    let clients: Vec<String> = store
        .list_connections()
        .map(|cs| cs.into_iter().filter(|c| c.revoked_at.is_none() && c.last_seen_at.is_some()).map(|c| c.display_name).collect())
        .unwrap_or_default();
    let (tone, title, detail) = service_box(lang, state, &clients, open_jobs);
    shell.set_service_tone(tone);
    shell.set_service_title(title.into());
    shell.set_service_detail(detail.into());
}

/// Texts of the MCP service box in the sidebar footer (01-navegacao-e-tema.md).
fn service_box(
    lang: Lang,
    state: apply_nook_core::mcp::ServiceState,
    clients: &[String],
    open_jobs: usize,
) -> (ServiceTone, String, String) {
    use apply_nook_core::mcp::ServiceState as S;
    let jobs = match open_jobs {
        0 => String::new(),
        1 => lang.pick(" 1 geração de PDF em processamento.", " 1 PDF generation in progress.").to_string(),
        n => match lang {
            Lang::PtBr => format!(" {n} gerações de PDF em processamento."),
            Lang::EnUs => format!(" {n} PDF generations in progress."),
        },
    };
    let connected = match clients.first() {
        Some(name) => format!("{}{name}.", lang.pick("Conectado ao ", "Connected to ")),
        None => lang.pick("Nenhum agente conectado.", "No agent connected.").to_string(),
    };
    match state {
        S::Active => (
            ServiceTone::Ok,
            lang.pick("Serviço MCP ativo", "MCP service running").into(),
            format!("{connected}{jobs}"),
        ),
        S::Installing => (
            ServiceTone::Busy,
            lang.pick("Instalando o serviço MCP", "Installing the MCP service").into(),
            lang.pick("A instalação continua em segundo plano.", "Installation continues in the background.").into(),
        ),
        S::Unavailable => (
            ServiceTone::Error,
            lang.pick("Serviço MCP indisponível", "MCP service unavailable").into(),
            lang.pick("Os pedidos esperam o serviço voltar.", "Requests wait for the service to return.").into(),
        ),
        S::Disabled => (
            ServiceTone::Off,
            lang.pick("Serviço MCP desativado", "MCP service disabled").into(),
            lang.pick("A geração manual continua disponível.", "Manual generation is still available.").into(),
        ),
        S::NotInstalled => (
            ServiceTone::Off,
            lang.pick("Serviço MCP não instalado", "MCP service not installed").into(),
            lang.pick("Você pode usar tudo pela interface.", "You can do everything from the interface.").into(),
        ),
    }
}

/// Language switch from Configurações: all @tr texts change at once; Rust-built texts are
/// rebuilt by refreshing the current screen.
pub fn set_language(app: &AppWindow, ctx: &Rc<AppCtx>, lang: Lang) {
    ctx.prefs.borrow_mut().lang = lang;
    let _ = ctx.store.set_ui_language(lang.code().parse().unwrap_or(apply_nook_core::Lang::PtBr));
    i18n::apply_language(app, lang);
    refresh_current(app, ctx);
}

pub fn set_dark(app: &AppWindow, ctx: &Rc<AppCtx>, dark: bool) {
    ctx.prefs.borrow_mut().dark = dark;
    let _ = ctx.store.set_theme(if dark { ThemePref::Dark } else { ThemePref::Light });
    app.global::<Theme>().set_dark(dark);
}

/// Interactive run.
pub fn run(ctx: Rc<AppCtx>, start: Page) -> Result<(), slint::PlatformError> {
    let app = create(&ctx, start, nav::no_params())?;
    // Wayland and X11 match the window to the installed `apply-nook.desktop` (and its icon).
    // Only works once the window exists (it starts the Slint platform) and before it is shown.
    if let Err(e) = slint::set_xdg_app_id("apply-nook") {
        eprintln!("app: could not set the application id: {e}");
    }
    let _timer = start_refresh_timer(&app, &ctx);
    app.window().set_maximized(true);
    crate::service_ctl::update_installed(ctx.store.clone());
    if ctx.store.path() == Some(apply_nook_core::db::default_db_path().as_path()) {
        crate::menu_entry::sync(ctx.store.settings().is_ok_and(|s| s.menu_shortcut));
    }
    crate::updates::check(&app, &ctx);
    app.run()
}
