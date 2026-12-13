//! Desktop-side control of the optional MCP service binary (`apply-nook-mcp`).
//!
//! The binary owns the OS integration (systemd `--user` unit on Linux, logon task on
//! Windows). The desktop only:
//!   * locates it ([`locate`]);
//!   * runs `install` / `uninstall` / `status` on a worker thread, streaming the JSON
//!     progress lines of `install` back to the UI ([`spawn`]);
//!   * builds the per-client connection instructions ([`instructions`]).
//!
//! CLI contract: `apply-nook-mcp install` prints one JSON object per line
//! (`{"step":"download|verify|install|register|test","status":"running|done|failed","message":..}`)
//! and exits 0 on success; `uninstall` and `status` exit 0 on success.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use apply_nook_core::mcp::ClientKind;

/// Overrides the location of the service binary.
pub const MCP_BIN_ENV: &str = "APPLY_NOOK_MCP_BIN";

/// Only one install/uninstall runs at a time (both screens share it).
static BUSY: AtomicBool = AtomicBool::new(false);

/// Set when the app is not on the person's own database (`--memory`, `--db`). The service
/// of this computer belongs to that database, so nothing here runs or copies it.
static ISOLATED: AtomicBool = AtomicBool::new(false);

/// Tells whether the open database is the person's own. Call before any screen exists.
pub fn set_isolated(isolated: bool) {
    ISOLATED.store(isolated, Ordering::SeqCst);
}

/// File name of the service binary on this OS.
pub fn exe_name() -> &'static str {
    if cfg!(windows) {
        "apply-nook-mcp.exe"
    } else {
        "apply-nook-mcp"
    }
}

/// Finds the service binary: `$APPLY_NOOK_MCP_BIN`, next to the current executable, or
/// (development) in a Cargo profile directory of this or a sibling `target*` directory.
pub fn locate() -> Option<PathBuf> {
    candidates().into_iter().find(|p| p.is_file())
}

fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = std::env::var_os(MCP_BIN_ENV) {
        out.push(PathBuf::from(p));
    }
    let profiles = ["debug", "release"];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            out.push(dir.join(exe_name()));
            // <workspace>/<target dir>/<profile>/apply-nook: look in every sibling target dir.
            if let Some(workspace) = dir.parent().and_then(Path::parent) {
                if let Ok(entries) = std::fs::read_dir(workspace) {
                    let mut targets: Vec<PathBuf> = entries
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("target")))
                        .collect();
                    targets.sort();
                    for t in targets {
                        for profile in profiles {
                            out.push(t.join(profile).join(exe_name()));
                        }
                    }
                }
            }
        }
    }
    if let Some(t) = std::env::var_os("CARGO_TARGET_DIR") {
        for profile in profiles {
            out.push(Path::new(&t).join(profile).join(exe_name()));
        }
    }
    out
}

/// The AppImage file this app runs from, if it does. Everything inside it is mounted in a
/// temporary folder that goes away when the app closes.
pub fn appimage() -> Option<PathBuf> {
    // Both variables are inherited by child processes (an app started from another
    // AppImage sees them), so they only count when this program runs from that mount.
    let image = PathBuf::from(std::env::var_os("APPIMAGE")?);
    let mount = PathBuf::from(std::env::var_os("APPDIR")?).canonicalize().ok()?;
    let exe = std::env::current_exe().ok()?;
    (image.is_file() && exe.starts_with(mount)).then_some(image)
}

/// The programs shipped next to the app that are copied to the data folder.
fn shipped_programs() -> Vec<(PathBuf, PathBuf)> {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) else { return Vec::new() };
    let bin = apply_nook_core::db::default_data_dir().join("bin");
    let pdf = format!("apply-nook-pdf{}", std::env::consts::EXE_SUFFIX);
    [exe_name().to_string(), pdf]
        .into_iter()
        .map(|name| (dir.join(&name), bin.join(&name)))
        .filter(|(from, _)| from.is_file())
        .collect()
}

/// Copies the shipped programs that differ from the copies in the data folder, through a
/// temporary file so a failure never leaves a truncated program.
fn copy_shipped() -> std::io::Result<()> {
    for (from, to) in shipped_programs() {
        if std::fs::read(&from).ok() == std::fs::read(&to).ok() {
            continue;
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = to.with_extension("new");
        std::fs::copy(&from, &tmp)?;
        std::fs::rename(&tmp, &to)?;
    }
    Ok(())
}

/// The path shown in the client instructions: the installed copy (it stays put when the app
/// moves), else the located binary, else its bare name. From an AppImage the copy is made
/// first, so an agent is never pointed at the temporary mount.
pub fn display_path() -> String {
    if appimage().is_some() && !ISOLATED.load(Ordering::SeqCst) {
        if let Err(e) = copy_shipped() {
            eprintln!("service: could not copy the programs out of the AppImage: {e}");
        }
    }
    let installed = apply_nook_core::db::default_data_dir().join("bin").join(exe_name());
    Some(installed)
        .filter(|p| p.is_file())
        .or_else(locate).map(|p| p.display().to_string()).unwrap_or_else(|| exe_name().to_string())
}

// ------------------------------------------------------------------ install progress

/// The five installation steps, in order (07-proposta-tecnica.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Download,
    Verify,
    Install,
    Register,
    Test,
}

impl Step {
    pub const ALL: [Step; 5] = [Step::Download, Step::Verify, Step::Install, Step::Register, Step::Test];

    /// Position in [`Step::ALL`].
    pub fn index(self) -> usize {
        Step::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    fn from_code(code: &str) -> Option<Step> {
        Some(match code {
            "download" => Step::Download,
            "verify" => Step::Verify,
            "install" => Step::Install,
            "register" => Step::Register,
            "test" => Step::Test,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Running,
    Done,
    Failed,
}

/// One progress line of `apply-nook-mcp install`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub step: Step,
    pub status: StepStatus,
    pub message: Option<String>,
}

/// Parses a progress line; anything else (logs, blank lines) is ignored.
pub fn parse_progress(line: &str) -> Option<Progress> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let step = Step::from_code(v.get("step")?.as_str()?)?;
    let status = match v.get("status")?.as_str()? {
        "running" => StepStatus::Running,
        "done" => StepStatus::Done,
        "failed" => StepStatus::Failed,
        _ => return None,
    };
    let message = v.get("message").and_then(|m| m.as_str()).filter(|m| !m.is_empty()).map(str::to_string);
    Some(Progress { step, status, message })
}

/// State of each step after applying the progress seen so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepView {
    Pending,
    Current,
    Done,
    Failed,
}

/// Step states for the UI: before any line, the first step is current.
pub fn step_views(last: Option<&Progress>) -> [StepView; 5] {
    let mut out = [StepView::Pending; 5];
    let Some(p) = last else {
        out[0] = StepView::Current;
        return out;
    };
    let i = p.step.index();
    for v in out.iter_mut().take(i) {
        *v = StepView::Done;
    }
    match p.status {
        StepStatus::Running => out[i] = StepView::Current,
        StepStatus::Failed => out[i] = StepView::Failed,
        StepStatus::Done => {
            out[i] = StepView::Done;
            if i + 1 < out.len() {
                out[i + 1] = StepView::Current;
            }
        }
    }
    out
}

// ------------------------------------------------------------------ running the binary

/// A command of the service binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Uninstall,
    Status,
}

impl Action {
    fn arg(self) -> &'static str {
        match self {
            Action::Install => "install",
            Action::Uninstall => "uninstall",
            Action::Status => "status",
        }
    }
}

/// Why a command failed (mapped to friendly texts by the screens).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The binary is not part of this installation.
    NotFound,
    /// Another install/uninstall is running.
    Busy,
    /// A demonstration or another database: the computer's service is left alone.
    Isolated,
    /// The process could not start or exited with an error (technical detail kept for logs).
    Failed { step: Option<Step>, detail: String },
}

/// Event delivered to the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Progress(Progress),
    Finished(Result<(), Failure>),
}

/// Runs `action` on a worker thread; `on_event` is called on the Slint event loop for every
/// progress line and once at the end with the result.
pub fn spawn<F>(action: Action, on_event: F)
where
    F: Fn(Event) + Send + Sync + 'static,
{
    let on_event = std::sync::Arc::new(on_event);
    let deliver = move |e: Event| {
        let f = on_event.clone();
        let _ = slint::invoke_from_event_loop(move || f(e));
    };
    if ISOLATED.load(Ordering::SeqCst) {
        deliver(Event::Finished(Err(Failure::Isolated)));
        return;
    }
    let exclusive = action != Action::Status;
    if exclusive && BUSY.swap(true, Ordering::SeqCst) {
        deliver(Event::Finished(Err(Failure::Busy)));
        return;
    }
    let Some(bin) = locate() else {
        if exclusive {
            BUSY.store(false, Ordering::SeqCst);
        }
        deliver(Event::Finished(Err(Failure::NotFound)));
        return;
    };
    std::thread::spawn(move || {
        let result = run(&bin, action, &deliver);
        if exclusive {
            BUSY.store(false, Ordering::SeqCst);
        }
        deliver(Event::Finished(result));
    });
}

/// Keeps the installed service at the version shipped with this app: when the installed copy
/// differs from the binary next to the app, the (idempotent) installation runs again in the
/// background. Without this, an app update that changes the database would leave the agents
/// with a service that refuses it. Only for a service the person installed and left enabled.
pub fn update_installed(store: std::sync::Arc<apply_nook_core::Store>) {
    use apply_nook_core::mcp::ServiceState;
    use apply_nook_core::db::{default_data_dir, default_db_path};
    let enabled = store.service_status().is_ok_and(|s| matches!(s.state, ServiceState::Active | ServiceState::Unavailable));
    if store.path() != Some(default_db_path().as_path()) {
        return;
    }
    if !enabled {
        // An agent connected from an AppImage runs the copy: keep it in step with the app.
        if appimage().is_some() && default_data_dir().join("bin").join(exe_name()).is_file() {
            std::thread::spawn(|| {
                if let Err(e) = copy_shipped() {
                    eprintln!("service: could not update the copied programs: {e}");
                }
            });
        }
        return;
    }
    let installed = default_data_dir().join("bin").join(exe_name());
    let Some(shipped) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(exe_name()))) else { return };
    std::thread::spawn(move || {
        let (Ok(new), Ok(old)) = (std::fs::read(&shipped), std::fs::read(&installed)) else { return };
        if new == old || BUSY.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Err(e) = run(&shipped, Action::Install, &|_| {}) {
            eprintln!("service: could not update the installed service: {e:?}");
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Removes the service and waits for it (call from a worker thread). Nothing to do when the
/// binary is not part of this installation.
pub fn uninstall_blocking() -> Result<(), Failure> {
    if ISOLATED.load(Ordering::SeqCst) {
        return Err(Failure::Isolated);
    }
    let Some(bin) = locate() else { return Ok(()) };
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err(Failure::Busy);
    }
    let result = run(&bin, Action::Uninstall, &|_| {});
    BUSY.store(false, Ordering::SeqCst);
    result
}

/// True while an install/uninstall runs.
pub fn busy() -> bool {
    BUSY.load(Ordering::SeqCst)
}

fn run(bin: &Path, action: Action, deliver: &dyn Fn(Event)) -> Result<(), Failure> {
    let mut child = apply_nook_core::util::quiet_command(bin)
        .arg(action.arg())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Failure::Failed { step: None, detail: e.to_string() })?;
    let mut failed_step = None;
    let mut last_message = String::new();
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(p) = parse_progress(&line) {
                if p.status == StepStatus::Failed {
                    failed_step = Some(p.step);
                    last_message = p.message.clone().unwrap_or_default();
                }
                deliver(Event::Progress(p));
            }
        }
    }
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let status = child.wait().map_err(|e| Failure::Failed { step: None, detail: e.to_string() })?;
    if status.success() && failed_step.is_none() {
        Ok(())
    } else {
        let detail = if last_message.is_empty() { err.trim().to_string() } else { last_message };
        Err(Failure::Failed { step: failed_step, detail })
    }
}

// ------------------------------------------------------------------ client instructions

/// The three supported clients, in screen order.
pub const CLIENTS: [ClientKind; 3] = [ClientKind::ClaudeDesktop, ClientKind::ClaudeCode, ClientKind::Codex];

/// Display name of a client.
pub fn client_name(kind: ClientKind) -> &'static str {
    match kind {
        ClientKind::ClaudeDesktop => "Claude Desktop",
        ClientKind::ClaudeCode => "Claude Code",
        ClientKind::Codex => "Codex",
        ClientKind::Other => "MCP",
    }
}

/// Initials shown in the client icon box.
pub fn client_initials(kind: ClientKind) -> &'static str {
    match kind {
        ClientKind::ClaudeDesktop => "CD",
        ClientKind::ClaudeCode => "CC",
        ClientKind::Codex => "CX",
        ClientKind::Other => "AI",
    }
}

/// What the person copies to connect a client: a shell command (Claude Code, Codex) or a
/// JSON snippet for `claude_desktop_config.json` (Claude Desktop).
pub fn instructions(kind: ClientKind, bin: &str, token: &str) -> String {
    match kind {
        ClientKind::ClaudeCode => format!("claude mcp add apply-nook -- \"{bin}\" stdio --token {token}"),
        ClientKind::Codex => format!("codex mcp add apply-nook -- \"{bin}\" stdio --token {token}"),
        _ => {
            let v = serde_json::json!({
                "mcpServers": { "apply-nook": { "command": bin, "args": ["stdio", "--token", token] } }
            });
            serde_json::to_string_pretty(&v).unwrap_or_default()
        }
    }
}

/// Location of Claude Desktop's configuration file on this OS.
pub fn claude_desktop_config_path() -> Option<PathBuf> {
    let file = "claude_desktop_config.json";
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Claude").join(file))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/Claude").join(file))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|d| d.join("Claude").join(file))
    }
}

/// Opens a folder in the system file manager. Returns false when it does not exist or the
/// file manager could not be started.
pub fn open_folder(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program).arg(dir).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_lines() {
        let p = parse_progress(r#"{"step":"verify","status":"done","message":"ok"}"#).unwrap();
        assert_eq!(p.step, Step::Verify);
        assert_eq!(p.status, StepStatus::Done);
        assert_eq!(p.message.as_deref(), Some("ok"));
        assert!(parse_progress("installing...").is_none());
        assert!(parse_progress(r#"{"step":"other","status":"done"}"#).is_none());
    }

    #[test]
    fn an_isolated_database_never_runs_the_service_program() {
        set_isolated(true);
        let result = uninstall_blocking();
        set_isolated(false);
        assert_eq!(result, Err(Failure::Isolated));
    }

    #[test]
    fn step_views_follow_progress() {
        assert_eq!(step_views(None)[0], StepView::Current);
        let p = Progress { step: Step::Install, status: StepStatus::Done, message: None };
        let v = step_views(Some(&p));
        assert_eq!(v, [StepView::Done, StepView::Done, StepView::Done, StepView::Current, StepView::Pending]);
        let p = Progress { step: Step::Test, status: StepStatus::Failed, message: None };
        assert_eq!(step_views(Some(&p))[4], StepView::Failed);
    }

    #[test]
    fn builds_client_instructions() {
        let cmd = instructions(ClientKind::ClaudeCode, "/opt/a b/apply-nook-mcp", "ank_x");
        assert_eq!(cmd, "claude mcp add apply-nook -- \"/opt/a b/apply-nook-mcp\" stdio --token ank_x");
        assert!(instructions(ClientKind::Codex, "m", "t").starts_with("codex mcp add apply-nook -- \"m\""));
        let json = instructions(ClientKind::ClaudeDesktop, "C:\\x\\apply-nook-mcp.exe", "t");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["mcpServers"]["apply-nook"]["command"], "C:\\x\\apply-nook-mcp.exe");
        assert_eq!(v["mcpServers"]["apply-nook"]["args"][2], "t");
    }
}
