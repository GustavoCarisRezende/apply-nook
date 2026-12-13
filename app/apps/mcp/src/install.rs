//! One-click, per-user installation of the background service (no terminal, no admin rights).
//!
//! The binaries are copied to `<data dir>/bin` so the service survives the app being moved,
//! and registered to start with the session: `systemd --user` on Linux (XDG autostart when
//! there is no user systemd) and a logon task on Windows. Running it again replaces the files
//! and leaves a single instance.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use apply_nook_core::db::{default_data_dir, default_db_path};
use apply_nook_core::mcp::ServiceState;
use apply_nook_core::pdf_engine::HelperEngine;
use apply_nook_core::Store;
use serde_json::json;

use crate::store_handle::open_error_message;

const UNIT: &str = "apply-nook-mcp.service";
#[cfg(windows)]
const TASK: &str = "ApplyNookMcp";
const DATA_DIR_ENV: &str = "APPLY_NOOK_DATA_DIR";

/// Where the installed copies live.
pub fn bin_dir() -> PathBuf {
    default_data_dir().join("bin")
}

fn installed(name: &str) -> PathBuf {
    bin_dir().join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

fn report(step: &str, status: &str, message: &str) {
    println!("{}", json!({ "step": step, "status": status, "message": message }));
}

/// Runs one installation step, reporting its progress as a JSON line.
fn step<T>(name: &str, f: impl FnOnce() -> Result<T>) -> Result<T> {
    report(name, "running", "");
    let out = f();
    match &out {
        Ok(_) => report(name, "done", ""),
        Err(e) => report(name, "failed", &format!("{e:#}")),
    }
    out
}

/// `apply-nook-mcp install [--dry-run]`.
pub fn install(dry_run: bool) -> Result<()> {
    let (exe, pdf) = step("download", || {
        // The service ships with the desktop: nothing is downloaded, only located.
        let exe = std::env::current_exe()?;
        let pdf = HelperEngine::locate().context("apply-nook-pdf not found")?;
        Ok((exe, pdf))
    })?;
    let store = step("verify", || {
        pdf.versions().context("the PDF helper did not answer")?;
        Store::open_no_migrate(default_db_path()).map_err(|e| anyhow::anyhow!(open_error_message(&e)))
    })?;
    if dry_run {
        for name in ["install", "register", "test"] {
            report(name, "done", "dry run: nothing changed");
        }
        eprintln!("would copy to {}:\n  {}\n  {}", bin_dir().display(), exe.display(), pdf.path().display());
        #[cfg(target_os = "linux")]
        eprintln!("would write {}:\n{}", unit_path()?.display(), unit_text(&installed("apply-nook-mcp")));
        return Ok(());
    }

    let result = install_files(&store, &exe, pdf.path());
    if result.is_err() {
        let _ = store.set_service_state(ServiceState::NotInstalled, None);
    }
    result
}

fn install_files(store: &Store, exe: &Path, pdf: &Path) -> Result<()> {
    let bin = installed("apply-nook-mcp");
    step("install", || {
        stop_running(store)?;
        fs::create_dir_all(bin_dir())?;
        replace_file(exe, &bin)?;
        replace_file(pdf, &installed("apply-nook-pdf"))
    })?;
    let started = store.clock().now();
    step("register", || {
        store.set_service_state(ServiceState::Installing, Some(crate::VERSION))?;
        register(&bin)
    })?;
    step("test", || {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if store.service_status()?.heartbeat_at.is_some_and(|h| h >= started) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        bail!("the service did not answer in 20 s")
    })
}

/// `apply-nook-mcp uninstall`: stops the service, removes the registration and cancels
/// open jobs. The desktop may have disabled it already, so its count is not overwritten.
pub fn uninstall() -> Result<()> {
    if let Ok(store) = Store::open_no_migrate(default_db_path()) {
        if store.service_status()?.state != ServiceState::Disabled {
            store.disable_service()?;
        }
    }
    unregister();
    Ok(())
}

/// `apply-nook-mcp status`.
pub fn status() -> Result<()> {
    let bin = installed("apply-nook-mcp");
    let pdf = HelperEngine::locate().ok().map(|e| e.path().display().to_string());
    let service = Store::open_no_migrate(default_db_path())
        .ok()
        .and_then(|s| s.service_status().ok().map(|st| (st.effective_state(s.clock().now()), st)));
    println!(
        "{}",
        json!({
            "version": crate::VERSION,
            "installed": bin.is_file(),
            "state": service.as_ref().map(|(state, _)| state.as_str()),
            "heartbeat_at": service.as_ref().and_then(|(_, s)| s.heartbeat_at),
            "binary": bin.display().to_string(),
            "pdf_helper": pdf,
        })
    );
    Ok(())
}

/// Holds the single-instance lock; `None` when another service already runs.
pub fn acquire_instance_lock() -> Result<Option<File>> {
    fs::create_dir_all(default_data_dir())?;
    let file = File::options().create(true).truncate(false).write(true).open(default_data_dir().join("service.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}

/// Asks a running instance to leave (it polls the stored state) and waits for its lock.
fn stop_running(store: &Store) -> Result<()> {
    if acquire_instance_lock()?.is_some() {
        return Ok(());
    }
    store.set_service_state(ServiceState::Disabled, None)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if acquire_instance_lock()?.is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    bail!("the running service did not stop")
}

/// Copies through a temporary file, so a failure never leaves a truncated binary.
fn replace_file(from: &Path, to: &Path) -> Result<()> {
    if from.canonicalize().ok() == to.canonicalize().ok() && to.exists() {
        return Ok(());
    }
    let tmp = to.with_extension("new");
    fs::copy(from, &tmp).with_context(|| format!("could not copy {}", from.display()))?;
    // Windows cannot replace a program that is running (an AI client may hold the adapter
    // open), but it can rename it out of the way.
    if cfg!(windows) && to.exists() {
        let old = to.with_extension(format!("old{}", std::process::id()));
        fs::rename(to, &old).with_context(|| format!("could not move {}", to.display()))?;
    }
    fs::rename(&tmp, to).with_context(|| format!("could not replace {}", to.display()))?;
    remove_old_copies(to);
    Ok(())
}

/// Deletes the copies moved aside by earlier updates, once nothing runs them anymore.
fn remove_old_copies(current: &Path) {
    let (Some(dir), Some(stem)) = (current.parent(), current.file_stem()) else { return };
    let prefix = format!("{}.old", stem.to_string_lossy());
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let out = apply_nook_core::util::quiet_command(program).args(args).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        bail!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

// ------------------------------------------------------------------ Linux

#[cfg(target_os = "linux")]
fn config_dir() -> Result<PathBuf> {
    dirs::config_dir().context("no configuration directory")
}

#[cfg(target_os = "linux")]
fn unit_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("systemd/user").join(UNIT))
}

#[cfg(target_os = "linux")]
fn autostart_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("autostart/apply-nook-mcp.desktop"))
}

/// Quotes a value for a systemd unit (`%` starts a specifier there).
#[cfg(target_os = "linux")]
fn unit_quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%"))
}

#[cfg(target_os = "linux")]
fn unit_text(bin: &Path) -> String {
    let env = std::env::var(DATA_DIR_ENV)
        .map(|d| format!("Environment={}\n", unit_quote(&format!("{DATA_DIR_ENV}={d}"))))
        .unwrap_or_default();
    format!(
        "[Unit]\nDescription=Apply Nook MCP service\n\n[Service]\n{env}ExecStart={} service\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=default.target\n",
        unit_quote(&bin.display().to_string())
    )
}

#[cfg(target_os = "linux")]
fn register(bin: &Path) -> Result<()> {
    let unit = unit_path()?;
    fs::create_dir_all(unit.parent().context("unit folder")?)?;
    fs::write(&unit, unit_text(bin))?;
    let systemd = run("systemctl", &["--user", "daemon-reload"])
        .and_then(|_| run("systemctl", &["--user", "enable", UNIT]))
        .and_then(|_| run("systemctl", &["--user", "restart", UNIT]));
    if systemd.is_ok() {
        let _ = fs::remove_file(autostart_path()?);
        return Ok(());
    }
    // No user systemd: start with the desktop session instead.
    let _ = fs::remove_file(&unit);
    let autostart = autostart_path()?;
    fs::create_dir_all(autostart.parent().context("autostart folder")?)?;
    fs::write(
        &autostart,
        format!("[Desktop Entry]\nType=Application\nName=Apply Nook MCP\nExec=\"{}\" service\nNoDisplay=true\n", bin.display()),
    )?;
    use std::os::unix::process::CommandExt;
    Command::new(bin).arg("service").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn()?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn unregister() {
    let _ = run("systemctl", &["--user", "disable", "--now", UNIT]);
    for path in [unit_path(), autostart_path()].into_iter().flatten() {
        let _ = fs::remove_file(path);
    }
    let _ = run("systemctl", &["--user", "daemon-reload"]);
}

// ------------------------------------------------------------------ Windows

#[cfg(windows)]
fn register(bin: &Path) -> Result<()> {
    let command = format!("\"{}\" service", bin.display());
    run("schtasks", &["/Create", "/SC", "ONLOGON", "/TN", TASK, "/TR", &command, "/F"])?;
    run("schtasks", &["/Run", "/TN", TASK])
}

#[cfg(windows)]
fn unregister() {
    let _ = run("schtasks", &["/End", "/TN", TASK]);
    let _ = run("schtasks", &["/Delete", "/TN", TASK, "/F"]);
}

#[cfg(not(any(target_os = "linux", windows)))]
fn register(_bin: &Path) -> Result<()> {
    bail!("the background service supports Linux and Windows")
}

#[cfg(not(any(target_os = "linux", windows)))]
fn unregister() {}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn unit_quotes_the_binary_path() {
        let text = unit_text(Path::new("/home/ana maria/100%/apply-nook-mcp"));
        assert!(text.contains("ExecStart=\"/home/ana maria/100%%/apply-nook-mcp\" service"));
        assert!(text.contains("Restart=on-failure"));
    }
}
