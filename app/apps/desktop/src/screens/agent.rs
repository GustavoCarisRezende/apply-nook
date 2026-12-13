//! Agente e MCP (14-agente-e-mcp.md, 04-integracao-mcp.md): local service card driven by
//! `service_status().effective_state(now)`, client connections with scopes, revocation and
//! the generation queue. The install/uninstall of the service binary runs through
//! `service_ctl` on a worker thread.
//!
//! Also hosts the pieces shared with Primeiro uso (first_run.rs): the install runner, the
//! connection session (token shown once, polling for the first access) and their texts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use apply_nook_core::generation::{CancelOutcome, CancelReason, JobStage, JobState, Verdict};
use apply_nook_core::mcp::{ClientKind, Connection, Scope, ServiceState, ServiceStatus};
use apply_nook_core::{CoreError, Origin};
use chrono::{DateTime, NaiveDateTime, Utc};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::{self, plural, Lang};
use crate::service_ctl::{self, Action, Event, Failure, Progress, Step, StepView, CLIENTS};
use crate::{AgentConn, AgentJob, AgentState, AppWindow, Nav, NavParams, Page, ProgressStep, StepState, SvcState};

/// Scopes in the order of the check boxes.
pub(crate) const SCOPES: [Scope; 5] =
    [Scope::ReadApplications, Scope::EditApplications, Scope::ReadProfile, Scope::PrepareResumes, Scope::GeneratePdf];

/// How long "Testar a conexão" waits for the client's first access.
const TEST_ATTEMPTS: u32 = 45;
const TEST_INTERVAL: Duration = Duration::from_secs(1);

// ------------------------------------------------------------------ shared pieces

/// Progress of the last install run of a screen.
#[derive(Default, Clone)]
pub(crate) struct InstallView {
    pub running: bool,
    pub last: Option<Progress>,
    pub failure: Option<Failure>,
}

impl InstallView {
    /// Shown while running or after a failure.
    pub fn visible(&self) -> bool {
        self.running || self.failure.is_some()
    }
}

/// Connection being set up in the connect drawer / first run step 2b.
#[derive(Clone)]
pub(crate) struct ConnectSession {
    pub kind: ClientKind,
    pub connection_id: String,
    pub token: String,
    /// 0 not tested, 1 waiting, 2 received, 3 timed out.
    pub phase: i32,
}

thread_local! {
    /// The app context, for completions arriving from worker threads (fn pointers only).
    static CTX: RefCell<Option<Rc<AppCtx>>> = const { RefCell::new(None) };
    /// Invalidates running connection polls.
    static POLL_GEN: Cell<u64> = const { Cell::new(0) };
    static LOCAL: RefCell<Local> = RefCell::new(Local::default());
}

/// UI state of this screen that is not stored in the database.
#[derive(Default)]
struct Local {
    install: InstallView,
    busy: bool,
    message: String,
    message_danger: bool,
    notes: [String; 3],
    queue_note: String,
    session: Option<ConnectSession>,
    connect_error: String,
}

/// The app context registered by `bind` (for callbacks that cannot capture it).
pub(crate) fn app_ctx() -> Option<Rc<AppCtx>> {
    CTX.with(|c| c.borrow().clone())
}

fn local<R>(f: impl FnOnce(&mut Local) -> R) -> R {
    LOCAL.with(|l| f(&mut l.borrow_mut()))
}

fn kind_index(kind: ClientKind) -> usize {
    CLIENTS.iter().position(|k| *k == kind).unwrap_or(0)
}

/// Friendly text for an unexpected core error (never the raw error).
pub(crate) fn error_text(lang: Lang, e: &CoreError) -> String {
    match e {
        CoreError::NotFound { .. } => lang.pick("Este registro não existe mais. A tela foi atualizada.", "This record no longer exists. The screen was updated."),
        CoreError::Conflict { .. } => lang.pick("Os dados mudaram enquanto você fazia a alteração. Confira e tente de novo.", "The data changed while you were editing. Check and try again."),
        _ => lang.pick("Não foi possível concluir agora. Tente de novo.", "This could not be completed now. Please try again."),
    }
    .to_string()
}

/// Runs a service command, delivering its events to `handler` on the UI thread.
pub(crate) fn run_service(app: &AppWindow, action: Action, handler: fn(&AppWindow, &Rc<AppCtx>, Event)) {
    let weak = app.as_weak();
    service_ctl::spawn(action, move |event| {
        let Some(app) = weak.upgrade() else { return };
        if let Some(ctx) = CTX.with(|c| c.borrow().clone()) {
            handler(&app, &ctx, event);
        }
    });
}

/// Store bookkeeping before an install: marks the service `Installing` and returns the
/// state to restore if the install fails.
pub(crate) fn begin_install(ctx: &AppCtx) -> ServiceState {
    let prev = ctx.store.service_status().map(|s| s.state).unwrap_or(ServiceState::NotInstalled);
    let _ = ctx.store.set_service_state(ServiceState::Installing, None);
    if prev == ServiceState::Installing {
        ServiceState::NotInstalled
    } else {
        prev
    }
}

/// Store bookkeeping after an install: on success the service is `Active` (its heartbeat
/// decides whether it is really running); on failure the previous state comes back.
pub(crate) fn end_install(ctx: &AppCtx, ok: bool, prev: ServiceState) {
    let current = ctx.store.service_status().map(|s| s.state).unwrap_or(ServiceState::Installing);
    if current != ServiceState::Installing {
        return;
    }
    let _ = ctx.store.set_service_state(if ok { ServiceState::Active } else { prev }, None);
}

/// The five install steps for `ProgressSteps`.
pub(crate) fn install_steps(lang: Lang, view: &InstallView) -> ModelRc<ProgressStep> {
    let mut states = service_ctl::step_views(view.last.as_ref());
    if let Some(f) = &view.failure {
        // A failure without a failed line (binary missing, crash): mark the current step.
        if !states.contains(&StepView::Failed) {
            let i = match f {
                Failure::Failed { step: Some(s), .. } => s.index(),
                _ => states.iter().position(|s| *s == StepView::Current).unwrap_or(0),
            };
            states[i] = StepView::Failed;
        }
    }
    let steps: Vec<ProgressStep> = Step::ALL
        .iter()
        .zip(states)
        .map(|(step, view)| {
            let mut text = step_text(lang, *step).to_string();
            if view == StepView::Failed && *step == Step::Test {
                text.push_str(lang.pick(": sem resposta", ": no response"));
            }
            ProgressStep {
                text: text.into(),
                state: match view {
                    StepView::Pending => StepState::Pending,
                    StepView::Current => StepState::Current,
                    StepView::Done => StepState::Done,
                    StepView::Failed => StepState::Failed,
                },
            }
        })
        .collect();
    ModelRc::new(VecModel::from(steps))
}

fn step_text(lang: Lang, step: Step) -> &'static str {
    match step {
        Step::Download => lang.pick("Baixar o pacote do serviço", "Download the service package"),
        Step::Verify => lang.pick("Verificar a autenticidade do pacote", "Verify the package authenticity"),
        Step::Install => lang.pick("Instalar no seu usuário", "Install for your user"),
        Step::Register => lang.pick("Registrar para iniciar com o sistema", "Register to start with the system"),
        Step::Test => lang.pick("Testar se o serviço responde", "Test that the service responds"),
    }
}

/// Why nothing happened to the service in a demonstration or with another database.
fn isolated_text(lang: Lang) -> &'static str {
    lang.pick(
        "Modo de demonstração ou outro banco de dados: o serviço deste computador não é alterado.",
        "Demonstration mode or another database: the service of this computer is left unchanged.",
    )
}

/// Explanation of an install failure (03-primeiro-uso.md, 2a).
pub(crate) fn install_failure_text(lang: Lang, f: &Failure) -> String {
    let again = lang.pick(
        " Repetir a instalação nunca cria uma segunda cópia do serviço.",
        " Repeating the installation never creates a second copy of the service.",
    );
    let head = match f {
        Failure::NotFound => lang.pick(
            "O componente do serviço MCP não foi encontrado nesta instalação do Apply Nook.",
            "The MCP service component was not found in this Apply Nook installation.",
        ),
        Failure::Busy => lang.pick("Outra instalação já está em andamento. Aguarde e tente de novo.", "Another installation is already running. Wait and try again."),
        Failure::Isolated => isolated_text(lang),
        Failure::Failed { step: Some(Step::Download | Step::Verify), .. } => lang.pick(
            "Não foi possível obter um pacote do serviço confiável.",
            "A trusted service package could not be obtained.",
        ),
        Failure::Failed { step: Some(Step::Install | Step::Register), .. } => lang.pick(
            "Não foi possível instalar o serviço no seu usuário.",
            "The service could not be installed for your user.",
        ),
        Failure::Failed { step: Some(Step::Test), .. } => lang.pick(
            "O serviço foi instalado, mas não respondeu ao teste. Tentar de novo costuma resolver.",
            "The service was installed but did not respond to the test. Trying again usually fixes it.",
        ),
        Failure::Failed { step: None, .. } => lang.pick("A instalação foi interrompida.", "The installation was interrupted."),
    };
    format!("{head}{again}")
}

/// Applies one install event to `view`; returns `Some(ok)` when the run finished.
pub(crate) fn apply_install_event(view: &mut InstallView, event: Event) -> Option<bool> {
    match event {
        Event::Progress(p) => {
            view.last = Some(p);
            None
        }
        Event::Finished(Ok(())) => {
            view.running = false;
            view.failure = None;
            Some(true)
        }
        Event::Finished(Err(f)) => {
            view.running = false;
            view.failure = Some(f);
            Some(false)
        }
    }
}

/// Creates the connection for `kind` (all five scopes, token shown once).
pub(crate) fn begin_connection(ctx: &AppCtx, kind: ClientKind) -> Result<ConnectSession, CoreError> {
    let created = ctx.store.create_connection(kind, service_ctl::client_name(kind))?;
    Ok(ConnectSession { kind, connection_id: created.connection.id, token: created.token, phase: 0 })
}

/// Drops a session that never received the client's access: its token is revoked so an
/// abandoned credential never stays valid.
pub(crate) fn discard_connection(ctx: &AppCtx, session: &ConnectSession) {
    stop_polls();
    let seen = ctx.store.get_connection(&session.connection_id).map(|c| c.last_seen_at.is_some()).unwrap_or(true);
    if !seen {
        let _ = ctx.store.revoke_connection(&session.connection_id);
    }
}

/// Stops every running connection poll.
pub(crate) fn stop_polls() {
    POLL_GEN.with(|g| g.set(g.get() + 1));
}

/// Waits until the client reaches the MCP server with this connection's credential
/// (`last_seen_at`) and calls `done(app, ctx, true)`. After a while without news it also calls
/// `done(app, ctx, false)` once, to show what to check, and keeps waiting.
pub(crate) fn poll_connection(app: &AppWindow, connection_id: String, done: fn(&AppWindow, &Rc<AppCtx>, bool)) {
    stop_polls();
    let generation = POLL_GEN.with(|g| g.get());
    schedule_poll(app.as_weak(), connection_id, done, generation, 0);
}

fn schedule_poll(
    weak: slint::Weak<AppWindow>,
    id: String,
    done: fn(&AppWindow, &Rc<AppCtx>, bool),
    generation: u64,
    attempt: u32,
) {
    slint::Timer::single_shot(TEST_INTERVAL, move || {
        if POLL_GEN.with(|g| g.get()) != generation {
            return;
        }
        let (Some(app), Some(ctx)) = (weak.upgrade(), CTX.with(|c| c.borrow().clone())) else { return };
        let seen = ctx.store.get_connection(&id).map(|c| c.last_seen_at.is_some()).unwrap_or(false);
        if seen || attempt + 1 == TEST_ATTEMPTS {
            done(&app, &ctx, seen);
        }
        if !seen {
            schedule_poll(weak, id, done, generation, attempt.saturating_add(1));
        }
    });
}

/// Texts of the connection guide of a client.
pub(crate) struct GuideTexts {
    pub intro: String,
    pub step1: String,
    pub command: String,
    pub config_path: String,
    pub step2: String,
}

pub(crate) fn guide_texts(lang: Lang, session: &ConnectSession) -> GuideTexts {
    let name = service_ctl::client_name(session.kind);
    let command = service_ctl::instructions(session.kind, &service_ctl::display_path(), &session.token);
    let desktop = session.kind == ClientKind::ClaudeDesktop;
    let (intro, step1) = if desktop {
        (
            lang.pick("Pelo arquivo de configuração do Claude Desktop.", "Through Claude Desktop's configuration file.").to_string(),
            lang.pick(
                "Abra o arquivo de configuração do Claude Desktop e acrescente o trecho abaixo. Se já houver outros servidores em \"mcpServers\", inclua só o item \"apply-nook\".",
                "Open Claude Desktop's configuration file and add the snippet below. If \"mcpServers\" already lists other servers, add only the \"apply-nook\" entry.",
            )
            .to_string(),
        )
    } else {
        (
            lang.pick("Pelo comando de servidores MCP do cliente.", "Through the client's MCP server command.").to_string(),
            match lang {
                Lang::PtBr => format!("Abra um terminal e rode o comando abaixo. Ele registra o Apply Nook como servidor MCP local do {name}."),
                Lang::EnUs => format!("Open a terminal and run the command below. It registers Apply Nook as a local MCP server of {name}."),
            },
        )
    };
    let step2 = match session.kind {
        ClientKind::ClaudeDesktop => lang.pick(
            "Salve o arquivo e reinicie o Claude Desktop para ele carregar o Apply Nook.",
            "Save the file and restart Claude Desktop so it loads Apply Nook.",
        ),
        ClientKind::ClaudeCode => lang.pick(
            "Abra uma sessão nova do Claude Code. Se já houver uma aberta, feche e abra de novo.",
            "Open a new Claude Code session. If one is already open, close and reopen it.",
        ),
        _ => lang.pick(
            "Abra uma sessão nova do Codex. Se já houver uma aberta, feche e abra de novo.",
            "Open a new Codex session. If one is already open, close and reopen it.",
        ),
    };
    let config_path = if desktop {
        service_ctl::claude_desktop_config_path().map(|p| p.display().to_string()).unwrap_or_default()
    } else {
        String::new()
    };
    GuideTexts { intro, step1, command, config_path, step2: step2.to_string() }
}

/// "Ainda não recebemos…" (test timed out).
pub(crate) fn timeout_text(lang: Lang, kind: ClientKind) -> String {
    let name = service_ctl::client_name(kind);
    match lang {
        Lang::PtBr => format!("Ainda não recebemos a conexão do {name}. Confira se o passo 1 foi feito e feche e abra o cliente de novo. Continuamos esperando."),
        Lang::EnUs => format!("No connection from {name} yet. Check that step 1 was done, then close and reopen the client. We keep waiting."),
    }
}

/// Opens the folder of Claude Desktop's configuration; returns an error text on failure.
pub(crate) fn open_config_folder(lang: Lang) -> Option<String> {
    let dir = service_ctl::claude_desktop_config_path().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    match dir {
        Some(d) if service_ctl::open_folder(&d) => None,
        _ => Some(
            lang.pick(
                "A pasta da configuração ainda não existe. Instale e abra o Claude Desktop uma vez e tente de novo.",
                "The configuration folder does not exist yet. Install and open Claude Desktop once, then try again.",
            )
            .to_string(),
        ),
    }
}

/// Local time of an instant, in the store's time zone.
pub(crate) fn local_time(ctx: &AppCtx, t: DateTime<Utc>) -> NaiveDateTime {
    t.with_timezone(&ctx.store.clock().local_offset()).naive_local()
}

/// "hoje às 14:31", "ontem às 18:40", "em 1 dez às 9:00" (lower case, to follow a word).
fn when(ctx: &AppCtx, t: DateTime<Utc>, lang: Lang) -> String {
    let t = local_time(ctx, t);
    let today = ctx.today();
    let time = i18n::time(t, lang);
    match ((today - t.date()).num_days(), lang) {
        (0, Lang::PtBr) => format!("hoje às {time}"),
        (0, Lang::EnUs) => format!("today at {time}"),
        (1, Lang::PtBr) => format!("ontem às {time}"),
        (1, Lang::EnUs) => format!("yesterday at {time}"),
        (_, Lang::PtBr) => format!("em {} às {time}", i18n::short_date(t.date(), today, lang)),
        (_, Lang::EnUs) => format!("on {} at {time}", i18n::short_date(t.date(), today, lang)),
    }
}

/// "agora" / "há 3 minutos" / "há 2 horas" or a date (for "Última verificação").
fn ago(ctx: &AppCtx, t: DateTime<Utc>, lang: Lang) -> String {
    let mins = (ctx.store.clock().now() - t).num_minutes().max(0);
    match (mins, lang) {
        (0, _) => lang.pick("agora", "just now").to_string(),
        (m @ 1..=59, Lang::PtBr) => format!("há {m} {}", plural(m, "minuto", "minutos")),
        (m @ 1..=59, Lang::EnUs) => format!("{m} {} ago", plural(m, "minute", "minutes")),
        (m @ 60..=1439, Lang::PtBr) => format!("há {} {}", m / 60, plural(m / 60, "hora", "horas")),
        (m @ 60..=1439, Lang::EnUs) => format!("{} {} ago", m / 60, plural(m / 60, "hour", "hours")),
        _ => when(ctx, t, lang),
    }
}

fn shared(s: impl Into<SharedString>) -> SharedString {
    s.into()
}

// ------------------------------------------------------------------ bind

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
    let st = app.global::<AgentState>();
    let weak = app.as_weak();
    let ctx = ctx.clone();
    // Every callback: upgrade the window, run `f`, refresh.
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
    st.on_install(on(|app, ctx| start_install(app, ctx, false)));
    st.on_reinstall(on(|app, ctx| start_install(app, ctx, true)));
    st.on_test_service(on(test_service));
    st.on_disable_service(on(disable_service));
    st.on_close_connect(on(close_connect));
    st.on_finish_connect(on(finish_connect));
    st.on_open_config_folder(on(|app, ctx| {
        let err = open_config_folder(ctx.lang()).unwrap_or_default();
        local(|l| l.connect_error = err);
        let _ = app;
    }));
    {
        let weak = app.as_weak();
        st.on_open_connect(move |kind| {
            let (Some(app), Some(ctx)) = (weak.upgrade(), CTX.with(|c| c.borrow().clone())) else { return };
            open_connect(&app, &ctx, kind);
            refresh(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        st.on_set_scope(move |kind, scope, on| {
            let (Some(app), Some(ctx)) = (weak.upgrade(), CTX.with(|c| c.borrow().clone())) else { return };
            set_scope(&ctx, kind as usize, scope as usize, on);
            crate::app::refresh_current(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        st.on_revoke(move |kind| {
            let (Some(app), Some(ctx)) = (weak.upgrade(), CTX.with(|c| c.borrow().clone())) else { return };
            revoke(&ctx, kind as usize);
            crate::app::refresh_current(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        st.on_cancel_job(move |id| {
            let (Some(app), Some(ctx)) = (weak.upgrade(), CTX.with(|c| c.borrow().clone())) else { return };
            cancel_job(&ctx, &id);
            crate::app::refresh_current(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        st.on_open_analysis(move |generation, application| {
            let Some(app) = weak.upgrade() else { return };
            let params = NavParams { generation_id: generation, application_id: application, ..Default::default() };
            app.global::<Nav>().invoke_navigate(Page::Analysis, params);
        });
    }
}

// ------------------------------------------------------------------ service actions

fn start_install(app: &AppWindow, ctx: &Rc<AppCtx>, reinstall: bool) {
    if service_ctl::busy() {
        return;
    }
    local(|l| {
        l.install = InstallView { running: true, ..Default::default() };
        l.message.clear();
        l.busy = true;
    });
    let prev = begin_install(ctx);
    PREV_STATE.with(|p| p.set(Some(prev)));
    if reinstall {
        // Uninstall first; the install follows when it finishes (even if it failed).
        run_service(app, Action::Uninstall, |app, _ctx, event| {
            if matches!(event, Event::Finished(_)) {
                run_service(app, Action::Install, on_install_event);
            }
        });
    } else {
        run_service(app, Action::Install, on_install_event);
    }
}

thread_local! {
    static PREV_STATE: Cell<Option<ServiceState>> = const { Cell::new(None) };
}

fn on_install_event(app: &AppWindow, ctx: &Rc<AppCtx>, event: Event) {
    let finished = local(|l| apply_install_event(&mut l.install, event));
    if let Some(ok) = finished {
        let prev = PREV_STATE.with(|p| p.take()).unwrap_or(ServiceState::NotInstalled);
        end_install(ctx, ok, prev);
        local(|l| {
            l.busy = false;
            if ok {
                l.message = ctx.lang().pick("Serviço instalado e iniciado.", "Service installed and started.").into();
                l.message_danger = false;
            }
        });
        crate::app::refresh_current(app, ctx);
    } else if app.global::<Nav>().get_page() == Page::Agent {
        refresh(app, ctx);
    }
}

fn test_service(app: &AppWindow, _ctx: &Rc<AppCtx>) {
    local(|l| {
        l.busy = true;
        l.message.clear();
    });
    run_service(app, Action::Status, |app, ctx, event| {
        let Event::Finished(result) = event else { return };
        let lang = ctx.lang();
        let now = ctx.store.clock().now();
        let active = ctx.store.service_status().map(|s| s.effective_state(now) == ServiceState::Active).unwrap_or(false);
        let (text, danger) = match result {
            Ok(()) if active => (lang.pick("Teste concluído agora: o serviço respondeu.", "Test finished just now: the service responded."), false),
            Err(Failure::Isolated) => (isolated_text(lang), false),
            Err(Failure::NotFound) => (
                lang.pick("O componente do serviço não foi encontrado. Reinstale o serviço.", "The service component was not found. Reinstall the service."),
                true,
            ),
            _ => (
                lang.pick("O serviço não respondeu ao teste. Tente de novo ou reinstale.", "The service did not respond to the test. Try again or reinstall."),
                true,
            ),
        };
        local(|l| {
            l.busy = false;
            l.message = text.into();
            l.message_danger = danger;
        });
        crate::app::refresh_current(app, ctx);
    });
}

/// "Desativar o serviço": cancels the queue and marks `Disabled` (one transaction in core),
/// then stops and unregisters the service process.
fn disable_service(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    if let Err(e) = ctx.store.disable_service() {
        local(|l| {
            l.message = error_text(lang, &e);
            l.message_danger = true;
        });
        return;
    }
    local(|l| {
        l.busy = true;
        l.message.clear();
    });
    run_service(app, Action::Uninstall, |app, ctx, event| {
        let Event::Finished(result) = event else { return };
        let lang = ctx.lang();
        local(|l| {
            l.busy = false;
            if let Err(f) = result {
                l.message_danger = f != Failure::Isolated;
                l.message = match f {
                    Failure::Isolated => isolated_text(lang),
                    Failure::NotFound => lang.pick(
                        "O serviço foi desativado aqui, mas o componente não foi encontrado para encerrá-lo.",
                        "The service was disabled here, but its component was not found to stop it.",
                    ),
                    _ => lang.pick(
                        "O serviço foi desativado aqui, mas não foi possível encerrar o processo. Ele não aceita pedidos novos.",
                        "The service was disabled here, but its process could not be stopped. It accepts no new requests.",
                    ),
                }
                .into();
            }
        });
        crate::app::refresh_current(app, ctx);
    });
    crate::app::update_shell(app, ctx);
}

// ------------------------------------------------------------------ connections

fn open_connect(app: &AppWindow, ctx: &Rc<AppCtx>, kind: i32) {
    let Some(kind) = CLIENTS.get(kind.max(0) as usize).copied() else { return };
    if let Some(old) = local(|l| l.session.take()) {
        discard_connection(ctx, &old);
    }
    match begin_connection(ctx, kind) {
        Ok(session) => local(|l| {
            l.session = Some(session);
            l.connect_error.clear();
            l.notes[kind_index(kind)].clear();
        }),
        Err(e) => {
            let text = error_text(ctx.lang(), &e);
            local(|l| l.notes[kind_index(kind)] = text);
            return;
        }
    }
    app.global::<AgentState>().set_connect_kind(kind_index(kind) as i32);
    test_connection(app, ctx);
}

fn close_connect(app: &AppWindow, ctx: &Rc<AppCtx>) {
    if let Some(session) = local(|l| l.session.take()) {
        discard_connection(ctx, &session);
    }
    app.global::<AgentState>().set_connect_kind(-1);
}

fn test_connection(app: &AppWindow, _ctx: &Rc<AppCtx>) {
    let Some(id) = local(|l| {
        let s = l.session.as_mut()?;
        s.phase = 1;
        Some(s.connection_id.clone())
    }) else {
        return;
    };
    poll_connection(app, id, |app, ctx, seen| {
        local(|l| {
            if let Some(s) = l.session.as_mut() {
                s.phase = if seen { 2 } else { 3 };
            }
        });
        if app.global::<Nav>().get_page() == Page::Agent {
            refresh(app, ctx);
        }
    });
}

fn finish_connect(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let Some(session) = local(|l| l.session.take()) else { return };
    stop_polls();
    local(|l| {
        l.notes[kind_index(session.kind)] = ctx
            .lang()
            .pick(
                "Conexão criada com as cinco permissões. Desmarque as que este agente não deve ter.",
                "Connection created with all five permissions. Uncheck the ones this agent should not have.",
            )
            .into();
    });
    app.global::<AgentState>().set_connect_kind(-1);
    crate::app::update_shell(app, ctx);
}

/// Newest active (not revoked) connection of a client, ignoring the one being set up.
fn active_connection<'a>(conns: &'a [Connection], kind: ClientKind, pending: Option<&str>) -> Option<&'a Connection> {
    conns
        .iter()
        .filter(|c| c.client_kind == kind && c.revoked_at.is_none() && Some(c.id.as_str()) != pending)
        .max_by_key(|c| c.created_at)
}

fn set_scope(ctx: &Rc<AppCtx>, kind: usize, scope: usize, on: bool) {
    let lang = ctx.lang();
    let (Some(kind_v), Some(scope_v)) = (CLIENTS.get(kind).copied(), SCOPES.get(scope).copied()) else { return };
    let pending = local(|l| l.session.as_ref().map(|s| s.connection_id.clone()));
    let conns = ctx.store.list_connections().unwrap_or_default();
    let Some(conn) = active_connection(&conns, kind_v, pending.as_deref()) else { return };
    let mut scopes: Vec<Scope> = conn.scopes.iter().copied().filter(|s| *s != scope_v).collect();
    if on {
        scopes.push(scope_v);
    }
    let note = match ctx.store.set_scopes(&conn.id, &scopes) {
        Ok(out) if !on => scope_removed_note(lang, scope_label(lang, scope_v), out.cancelled_jobs, out.cancelled_intakes),
        Ok(_) => String::new(),
        Err(e) => error_text(lang, &e),
    };
    local(|l| l.notes[kind] = note);
}

/// Name of a scope, as on the check boxes.
pub(crate) fn scope_label(lang: Lang, s: Scope) -> &'static str {
    match s {
        Scope::ReadApplications => lang.pick("Ler candidaturas", "Read applications"),
        Scope::EditApplications => lang.pick("Editar candidaturas", "Edit applications"),
        Scope::ReadProfile => lang.pick("Ler perfil", "Read profile"),
        Scope::PrepareResumes => lang.pick("Preparar currículos", "Prepare resumes"),
        Scope::GeneratePdf => lang.pick("Gerar PDF", "Generate PDF"),
    }
}

/// Notice after removing a scope that cancelled work (14-agente-e-mcp.md).
fn scope_removed_note(lang: Lang, label: &str, jobs: usize, intakes: usize) -> String {
    let mut parts = Vec::new();
    if jobs > 0 {
        let n = jobs as i64;
        parts.push(match lang {
            Lang::PtBr => format!(
                "{n} {} por esta conexão {} porque a permissão {label} foi retirada. Marcar de novo não {}",
                plural(n, "geração pedida", "gerações pedidas"),
                plural(n, "foi cancelada", "foram canceladas"),
                plural(n, "retoma esse pedido.", "retoma esses pedidos.")
            ),
            Lang::EnUs => format!(
                "{n} {} by this connection {} cancelled because the {label} permission was removed. Checking it again does not resume {}",
                plural(n, "generation requested", "generations requested"),
                plural(n, "was", "were"),
                plural(n, "it.", "them.")
            ),
        });
    }
    if intakes > 0 {
        let n = intakes as i64;
        parts.push(match lang {
            Lang::PtBr => format!(
                "{n} {} confirmação {}.",
                plural(n, "cadastro que aguardava", "cadastros que aguardavam"),
                plural(n, "foi cancelado", "foram cancelados")
            ),
            Lang::EnUs => format!("{n} {} confirmation {} cancelled.", plural(n, "registration awaiting", "registrations awaiting"), plural(n, "was", "were")),
        });
    }
    parts.join(" ")
}

fn revoke(ctx: &Rc<AppCtx>, kind: usize) {
    let lang = ctx.lang();
    let Some(kind_v) = CLIENTS.get(kind).copied() else { return };
    let conns = ctx.store.list_connections().unwrap_or_default();
    let Some(conn) = active_connection(&conns, kind_v, None) else { return };
    let note = match ctx.store.revoke_connection(&conn.id) {
        Ok(out) => {
            let n = out.cancelled_jobs as i64;
            let mut s = lang.pick("Acesso revogado.", "Access revoked.").to_string();
            if n > 0 {
                s.push_str(&match lang {
                    Lang::PtBr => format!(" {n} {} cancelada{}.", plural(n, "geração", "gerações"), if n == 1 { "" } else { "s" }),
                    Lang::EnUs => format!(" {n} {} cancelled.", plural(n, "generation", "generations")),
                });
            }
            s
        }
        Err(e) => error_text(lang, &e),
    };
    local(|l| l.notes[kind] = note);
}

fn cancel_job(ctx: &Rc<AppCtx>, id: &str) {
    let lang = ctx.lang();
    let note = match ctx.store.cancel_job(id) {
        Ok(CancelOutcome::Cancelled { .. }) => String::new(),
        Ok(CancelOutcome::AlreadyFinished { .. }) => lang
            .pick("Essa geração já tinha terminado; o resultado foi mantido.", "That generation had already finished; its result was kept.")
            .into(),
        Err(e) => error_text(lang, &e),
    };
    local(|l| l.queue_note = note);
}

// ------------------------------------------------------------------ refresh

/// Screen state of the service: a local install run wins over the stored state.
fn screen_state(status: Option<&ServiceStatus>, now: DateTime<Utc>, installing_here: bool) -> SvcState {
    if installing_here {
        return SvcState::Installing;
    }
    match status.map(|s| s.effective_state(now)).unwrap_or(ServiceState::NotInstalled) {
        ServiceState::NotInstalled => SvcState::NotInstalled,
        ServiceState::Installing => SvcState::Installing,
        ServiceState::Active => SvcState::Active,
        ServiceState::Unavailable => SvcState::Unavailable,
        ServiceState::Disabled => SvcState::Disabled,
    }
}

pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<AgentState>();
    let lang = ctx.lang();
    let store = &ctx.store;
    let now = store.clock().now();
    let status = store.service_status().ok();
    let (install, busy, message, message_danger, notes, queue_note, session, connect_error) = local(|l| {
        (
            l.install.clone(),
            l.busy,
            l.message.clone(),
            l.message_danger,
            l.notes.clone(),
            l.queue_note.clone(),
            l.session.clone(),
            l.connect_error.clone(),
        )
    });
    let svc = screen_state(status.as_ref(), now, install.visible());
    let jobs = store.list_jobs(50).unwrap_or_default();
    let open: Vec<_> = jobs.iter().filter(|j| j.state.is_open()).collect();
    let running = open.iter().filter(|j| j.state == JobState::Running).count() as i64;
    let pending = open.len() as i64 - running;

    // Service card
    let (title, long) = service_texts(ctx, lang, svc, status.as_ref());
    st.set_svc(svc);
    st.set_svc_title(title.into());
    st.set_svc_long(long.into());
    st.set_fact_version(shared(status.as_ref().and_then(|s| s.version.clone()).unwrap_or_else(|| "—".into())));
    st.set_fact_start(lang.pick("junto com o sistema", "with the system").into());
    let check = status.as_ref().and_then(|s| s.heartbeat_at).map(|h| format!("{}{}", ago(ctx, h, lang), lang.pick(", tudo certo", ", all good")));
    st.set_fact_check(shared(check.unwrap_or_else(|| "—".into())));
    let mut install_view = install.clone();
    if svc == SvcState::Installing && !install.visible() {
        // Stored "Installing" without a run in this window: it was interrupted.
        install_view.failure = Some(Failure::Failed { step: None, detail: String::new() });
    }
    st.set_install_steps(install_steps(lang, &install_view));
    st.set_install_running(install.running);
    st.set_install_error(shared(install_view.failure.as_ref().map(|f| install_failure_text(lang, f)).unwrap_or_default()));
    st.set_busy(busy || service_ctl::busy());
    st.set_svc_message(message.into());
    st.set_svc_message_danger(message_danger);
    st.set_disable_text(disable_text(lang, running, pending).into());

    // Connections
    st.set_profile_name(shared(store.get_profile().map(|p| p.identity.display_name).unwrap_or_default()));
    let conns = store.list_connections().unwrap_or_default();
    let pending_id = session.as_ref().map(|s| s.connection_id.as_str());
    let cards: Vec<AgentConn> = CLIENTS
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            let active = active_connection(&conns, *kind, pending_id);
            let open_of = |c: &Connection| open.iter().filter(|j| j.connection_id.as_deref() == Some(c.id.as_str())).count();
            conn_card(ctx, lang, i, *kind, active, &conns, &notes[i], active.map(open_of).unwrap_or(0))
        })
        .collect();
    st.set_conns(ModelRc::new(VecModel::from(cards)));

    // Connect drawer
    match &session {
        Some(s) => {
            let g = guide_texts(lang, s);
            let name = service_ctl::client_name(s.kind);
            st.set_connect_kind(kind_index(s.kind) as i32);
            st.set_connect_title(format!("{}{name}", lang.pick("Conectar o ", "Connect ")).into());
            st.set_connect_intro(g.intro.into());
            st.set_connect_desktop(s.kind == ClientKind::ClaudeDesktop);
            st.set_connect_step1(g.step1.into());
            st.set_connect_command(g.command.into());
            st.set_connect_config_path(g.config_path.into());
            st.set_connect_step2(g.step2.into());
            st.set_connect_phase(s.phase);
            let profile = st.get_profile_name();
            st.set_connect_result(
                if s.phase == 3 {
                    timeout_text(lang, s.kind)
                } else {
                    match lang {
                        Lang::PtBr => format!("Conexão recebida do {name}. Ela foi ligada ao perfil {profile}, com as cinco permissões."),
                        Lang::EnUs => format!("Connection received from {name}. It was linked to the {profile} profile, with all five permissions."),
                    }
                }
                .into(),
            );
            st.set_connect_error(connect_error.into());
        }
        None => st.set_connect_kind(-1),
    }

    // Queue
    let rows: Vec<AgentJob> = jobs.iter().map(|j| job_row(ctx, lang, j, &conns, svc)).collect();
    st.set_jobs(ModelRc::new(VecModel::from(rows)));
    st.set_queue_summary(queue_summary(lang, svc, running, pending).into());
    st.set_queue_note(queue_note.into());
}

fn service_texts(ctx: &AppCtx, lang: Lang, svc: SvcState, status: Option<&ServiceStatus>) -> (String, String) {
    let pick = |pt: &str, en: &str| lang.pick(pt, en).to_string();
    match svc {
        SvcState::Active => (
            pick("Serviço MCP ativo", "MCP service running"),
            pick(
                "O serviço está rodando e atende os agentes conectados. Ele termina as gerações de PDF mesmo com o app fechado.",
                "The service is running and serves the connected agents. It finishes PDF generations even with the app closed.",
            ),
        ),
        SvcState::NotInstalled => (
            pick("Serviço MCP não instalado", "MCP service not installed"),
            pick(
                "O serviço é um componente separado que roda neste computador e permite conectar um agente de IA. A instalação leva um clique e não usa terminal. Se preferir, continue só pela interface.",
                "The service is a separate component that runs on this computer and lets you connect an AI agent. Installing takes one click and no terminal. If you prefer, keep using only the interface.",
            ),
        ),
        SvcState::Installing => (
            pick("Instalando o serviço MCP", "Installing the MCP service"),
            pick(
                "Instalando no seu usuário. Repetir a instalação ou recuperar uma falha nunca cria uma segunda cópia do serviço.",
                "Installing for your user. Repeating the installation or recovering from a failure never creates a second copy of the service.",
            ),
        ),
        SvcState::Unavailable => {
            let since = status.and_then(|s| s.heartbeat_at.or(s.state_changed_at)).map(|t| when(ctx, t, lang));
            let head = match (since, lang) {
                (Some(w), Lang::PtBr) => format!("O serviço parou de responder {w}."),
                (Some(w), Lang::EnUs) => format!("The service stopped responding {w}."),
                (None, _) => pick("O serviço não está respondendo.", "The service is not responding."),
            };
            (
                pick("Serviço MCP indisponível", "MCP service unavailable"),
                format!(
                    "{head} {}",
                    lang.pick(
                        "Os pedidos da fila esperam ele voltar. Se tentar de novo não resolver, reinstale.",
                        "Queued requests wait for it to come back. If trying again does not help, reinstall.",
                    )
                ),
            )
        }
        SvcState::Disabled => {
            let at = status.and_then(|s| s.state_changed_at).map(|t| when(ctx, t, lang));
            let n = status.map(|s| s.cancelled_on_disable as i64).unwrap_or(0);
            let mut text = match (at, lang) {
                (Some(w), Lang::PtBr) => format!("Desativado {w}. "),
                (Some(w), Lang::EnUs) => format!("Disabled {w}. "),
                (None, _) => String::new(),
            };
            text.push_str(lang.pick(
                "Os agentes não acessam o Apply Nook e nenhum pedido novo é aceito.",
                "Agents cannot reach Apply Nook and no new request is accepted.",
            ));
            if n > 0 {
                text.push_str(&match lang {
                    Lang::PtBr => format!(" {n} {}", plural(n, "pedido da fila foi cancelado.", "pedidos da fila foram cancelados.")),
                    Lang::EnUs => format!(" {n} queued {}", plural(n, "request was cancelled.", "requests were cancelled.")),
                });
            }
            (pick("Serviço MCP desativado", "MCP service disabled"), text)
        }
    }
}

/// Confirmation text of "Desativar o serviço" with the jobs it cancels.
fn disable_text(lang: Lang, running: i64, pending: i64) -> String {
    let n = running + pending;
    let jobs = if n == 0 {
        String::new()
    } else {
        match lang {
            Lang::PtBr => format!(
                "{n} {} ({running} em execução, {pending} {}). ",
                plural(n, "geração da fila será cancelada", "gerações da fila serão canceladas"),
                plural(pending, "pendente", "pendentes")
            ),
            Lang::EnUs => format!(
                "{n} queued {} cancelled ({running} running, {pending} pending). ",
                plural(n, "generation will be", "generations will be")
            ),
        }
    };
    match lang {
        Lang::PtBr => format!("Os agentes deixam de acessar o Apply Nook. {jobs}Você continua gerando PDFs pela interface."),
        Lang::EnUs => format!("Agents will no longer reach Apply Nook. {jobs}You can keep generating PDFs from the interface."),
    }
}

#[allow(clippy::too_many_arguments)]
fn conn_card(
    ctx: &AppCtx,
    lang: Lang,
    index: usize,
    kind: ClientKind,
    active: Option<&Connection>,
    all: &[Connection],
    note: &str,
    open_jobs: usize,
) -> AgentConn {
    let name = service_ctl::client_name(kind);
    let meta = match active {
        Some(c) => match c.last_seen_at {
            Some(t) => format!(
                "{} · {} {}",
                lang.pick("Conectado", "Connected"),
                lang.pick("último acesso", "last access"),
                when(ctx, t, lang)
            ),
            None => format!("{} · {}", lang.pick("Conectado", "Connected"), lang.pick("nenhum acesso ainda", "no access yet")),
        },
        None => {
            let revoked = all.iter().filter(|c| c.client_kind == kind).filter_map(|c| c.revoked_at).max();
            match (revoked, lang) {
                (Some(t), Lang::PtBr) if all.iter().any(|c| c.client_kind == kind && c.last_seen_at.is_some()) => {
                    format!("Não conectado · acesso revogado {}", when(ctx, t, lang))
                }
                (Some(t), Lang::EnUs) if all.iter().any(|c| c.client_kind == kind && c.last_seen_at.is_some()) => {
                    format!("Not connected · access revoked {}", when(ctx, t, lang))
                }
                _ => lang.pick("Não conectado", "Not connected").to_string(),
            }
        }
    };
    let scopes: Vec<bool> = SCOPES.iter().map(|s| active.is_some_and(|c| c.has(*s))).collect();
    AgentConn {
        kind: index as i32,
        name: name.into(),
        initials: service_ctl::client_initials(kind).into(),
        meta: meta.into(),
        connected: active.is_some(),
        scopes: ModelRc::new(VecModel::from(scopes)),
        note: note.into(),
        revoke_text: revoke_text(lang, open_jobs as i64).into(),
    }
}

fn revoke_text(lang: Lang, n: i64) -> String {
    match lang {
        Lang::PtBr => {
            let jobs = if n > 0 {
                format!(
                    "{n} {}, assim como os cadastros que aguardam confirmação. ",
                    plural(n, "geração pedida por ela será cancelada", "gerações pedidas por ela serão canceladas")
                )
            } else {
                "Cadastros que aguardam confirmação são cancelados. ".into()
            };
            format!("A credencial desta conexão deixa de valer e todas as permissões são retiradas. {jobs}Para usar de novo, conecte outra vez: a nova conexão vem com as cinco permissões.")
        }
        Lang::EnUs => {
            let jobs = if n > 0 {
                format!(
                    "{n} {} cancelled, as well as registrations awaiting confirmation. ",
                    plural(n, "generation it requested will be", "generations it requested will be")
                )
            } else {
                "Registrations awaiting confirmation are cancelled. ".into()
            };
            format!("This connection's credential stops working and every permission is removed. {jobs}To use it again, connect once more: the new connection comes with all five permissions.")
        }
    }
}

fn job_row(ctx: &AppCtx, lang: Lang, j: &apply_nook_core::generation::GenerationJob, conns: &[Connection], svc: SvcState) -> AgentJob {
    let title = format!("{} · {} {}", j.company, lang.pick("Versão", "Version"), j.revision_number);
    let app = j.application_id.as_deref().and_then(|id| ctx.store.get_application(id).ok());
    let sub = match (&app, j.application_id.is_some()) {
        (Some(a), _) if a.archived_at.is_some() => format!("{} · {}", j.title, lang.pick("arquivada", "archived")),
        (None, false) => format!("{} · {}", j.title, lang.pick("excluída", "deleted")),
        _ => j.title.clone(),
    };
    let (origin, initials) = match &j.origin {
        Origin::Ui => (lang.pick("Interface", "Interface").to_string(), String::new()),
        Origin::Service => (lang.pick("Serviço", "Service").to_string(), String::new()),
        Origin::Mcp { connection_id, client_name } => {
            let kind = conns.iter().find(|c| &c.id == connection_id).map(|c| c.client_kind).unwrap_or(ClientKind::Other);
            (client_name.clone(), service_ctl::client_initials(kind).to_string())
        }
    };
    let (state, label) = match j.state {
        JobState::Running => (0, lang.pick("Em execução", "Running")),
        JobState::Pending => (1, lang.pick("Pendente", "Pending")),
        JobState::Done => (2, lang.pick("Concluído", "Done")),
        JobState::Failed => (3, lang.pick("Falha de geração", "Generation failed")),
        JobState::Cancelled => (4, lang.pick("Cancelado", "Cancelled")),
    };
    let waiting = j.state.is_open() && matches!(svc, SvcState::Unavailable | SvcState::Disabled | SvcState::NotInstalled);
    let detail = if waiting {
        lang.pick("Aguardando o serviço voltar", "Waiting for the service to return").to_string()
    } else {
        job_detail(ctx, lang, j)
    };
    AgentJob {
        id: j.id.clone().into(),
        generation_id: j.generation_id.clone().unwrap_or_default().into(),
        application_id: j.application_id.clone().unwrap_or_default().into(),
        title: title.into(),
        sub: sub.into(),
        origin: origin.into(),
        initials: initials.into(),
        state,
        state_label: label.into(),
        detail: detail.into(),
        can_cancel: j.state.is_open(),
        can_open: j.state == JobState::Done && j.generation_id.is_some() && j.application_id.is_some(),
    }
}

fn job_detail(ctx: &AppCtx, lang: Lang, j: &apply_nook_core::generation::GenerationJob) -> String {
    let end = j.finished_at.unwrap_or(j.updated_at);
    match j.state {
        JobState::Running => {
            let stage = match j.stage {
                Some(JobStage::Rendering) => lang.pick("Gerando o PDF", "Rendering the PDF"),
                Some(JobStage::Analyzing) => lang.pick("Analisando o texto extraído", "Analysing the extracted text"),
                Some(JobStage::Publishing) => lang.pick("Publicando o resultado", "Publishing the result"),
                _ => lang.pick("Começando", "Starting"),
            };
            format!("{stage} · {} {}", lang.pick("começou", "started"), when(ctx, j.updated_at, lang))
        }
        JobState::Pending => format!("{} {}", lang.pick("Na fila desde", "Queued since"), short_when(ctx, j.created_at, lang)),
        JobState::Done => {
            let verdict = j.generation_id.as_deref().and_then(|g| ctx.store.get_generation(g).ok()).map(|g| match g.verdict {
                Verdict::Legible => lang.pick("legível", "legible"),
                Verdict::Inconclusive => lang.pick("legibilidade inconclusiva", "legibility inconclusive"),
                Verdict::Failed => lang.pick("legibilidade reprovada", "legibility failed"),
            });
            let head = format!("{} {}", lang.pick("Concluída", "Finished"), when(ctx, end, lang));
            match verdict {
                Some(v) => format!("{head} · {v}"),
                None => head,
            }
        }
        JobState::Failed => format!(
            "{} {} · {}",
            lang.pick("Falhou", "Failed"),
            when(ctx, end, lang),
            lang.pick("tente de novo no detalhe da candidatura", "try again in the application detail")
        ),
        JobState::Cancelled => {
            let reason = match j.cancel_reason {
                Some(CancelReason::ByPerson) => lang.pick("por você", "by you"),
                Some(CancelReason::PermissionRevoked) => lang.pick("uma permissão necessária foi retirada", "a required permission was removed"),
                Some(CancelReason::ServiceDisabled) => lang.pick("o serviço foi desativado", "the service was disabled"),
                Some(CancelReason::ApplicationDeleted) => lang.pick("a candidatura foi excluída", "the application was deleted"),
                None => "",
            };
            let head = format!("{} {}", lang.pick("Cancelada", "Cancelled"), when(ctx, end, lang));
            match j.cancel_reason {
                Some(CancelReason::ByPerson) => format!("{head} {reason}"),
                Some(_) => format!("{head}: {reason}"),
                None => head,
            }
        }
    }
}

/// "14:33" today, "1 dez, 14:33" otherwise.
fn short_when(ctx: &AppCtx, t: DateTime<Utc>, lang: Lang) -> String {
    let local = local_time(ctx, t);
    let today = ctx.today();
    if local.date() == today {
        i18n::time(local, lang)
    } else {
        format!("{}, {}", i18n::short_date(local.date(), today, lang), i18n::time(local, lang))
    }
}

fn queue_summary(lang: Lang, svc: SvcState, running: i64, pending: i64) -> String {
    match svc {
        SvcState::Unavailable => lang.pick("Serviço indisponível: os pedidos esperam ele voltar.", "Service unavailable: requests wait for it to return.").into(),
        SvcState::Disabled => lang.pick("Serviço desativado: nenhum pedido novo é aceito.", "Service disabled: no new request is accepted.").into(),
        _ if running + pending == 0 => lang.pick("Nenhuma geração em andamento", "No generation in progress").into(),
        _ => {
            let mut parts = Vec::new();
            if running > 0 {
                parts.push(format!("{running} {}", lang.pick("em execução", "running")));
            }
            if pending > 0 {
                parts.push(match lang {
                    Lang::PtBr => format!("{pending} {}", plural(pending, "pendente", "pendentes")),
                    Lang::EnUs => format!("{pending} pending"),
                });
            }
            parts.join(" · ")
        }
    }
}

/// Screenshot support (`--screenshot agent-<variant>`): puts the demo store and the screen
/// in a given state.
#[cfg(feature = "software")]
pub(crate) fn debug_variant(app: &AppWindow, ctx: &Rc<AppCtx>, variant: &str) {
    let store = &ctx.store;
    let st = app.global::<AgentState>();
    match variant {
        "none" => {
            let _ = store.set_service_state(ServiceState::NotInstalled, None);
        }
        "installing" => local(|l| {
            l.install = InstallView {
                running: true,
                last: Some(Progress { step: Step::Verify, status: service_ctl::StepStatus::Done, message: None }),
                failure: None,
            };
        }),
        "unavailable" | "queue" | "disable" => {
            // Two open jobs: re-request the generated revisions (one stays pending, one runs).
            let revisions: Vec<String> = store.list_jobs(50).unwrap_or_default().into_iter().filter_map(|j| j.revision_id).collect();
            for r in revisions {
                let _ = store.request_generation(&r, None);
            }
            let _ = store.acquire_job(chrono::Duration::seconds(120));
            if variant == "unavailable" {
                let _ = store.set_service_state(ServiceState::Unavailable, None);
            }
            if variant == "disable" {
                st.set_confirm_disable(true);
            }
        }
        "disabled" => {
            let revisions: Vec<String> = store.list_jobs(50).unwrap_or_default().into_iter().filter_map(|j| j.revision_id).collect();
            for r in revisions {
                let _ = store.request_generation(&r, None);
            }
            let _ = store.disable_service();
        }
        "connect" => open_connect(app, ctx, 2),
        "connect-desktop" => open_connect(app, ctx, 0),
        "info" => st.set_info_open(true),
        "revoke" => st.set_revoke_index(1),
        _ => {}
    }
    crate::app::refresh_current(app, ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_note_counts() {
        let s = scope_removed_note(Lang::PtBr, "Gerar PDF", 2, 0);
        assert!(s.starts_with("2 gerações pedidas por esta conexão foram canceladas porque a permissão Gerar PDF"));
        assert!(s.ends_with("retoma esses pedidos."));
        assert_eq!(scope_removed_note(Lang::PtBr, "Ler perfil", 0, 0), "");
        let s = scope_removed_note(Lang::PtBr, "Editar candidaturas", 1, 1);
        assert!(s.contains("1 geração pedida") && s.contains("1 cadastro que aguardava confirmação foi cancelado."));
    }

    #[test]
    fn queue_summary_texts() {
        assert_eq!(queue_summary(Lang::PtBr, SvcState::Active, 1, 2), "1 em execução · 2 pendentes");
        assert_eq!(queue_summary(Lang::PtBr, SvcState::Active, 0, 0), "Nenhuma geração em andamento");
        assert!(queue_summary(Lang::EnUs, SvcState::Disabled, 1, 0).starts_with("Service disabled"));
    }

    #[test]
    fn disable_text_counts() {
        let s = disable_text(Lang::PtBr, 1, 1);
        assert!(s.contains("2 gerações da fila serão canceladas (1 em execução, 1 pendente)."));
        assert!(!disable_text(Lang::PtBr, 0, 0).contains("cancel"));
    }
}
