//! `apply-nook-mcp`: MCP adapter for AI clients, background PDF service and its installer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use apply_nook_core::db::default_db_path;
use apply_nook_mcp::store_handle::StoreHandle;
use apply_nook_mcp::{install, server, worker, TOKEN_ENV, VERSION};

const USAGE: &str = "usage: apply-nook-mcp <command>
  stdio --token <TOKEN>   MCP server over stdin/stdout (or APPLY_NOOK_MCP_TOKEN)
  service                 process the PDF queue in the background
  install [--dry-run]     install and start the service for this user
  uninstall               stop and remove the service
  status                  print the service status as JSON
  --version";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("stdio") => stdio(&args),
        Some("service") => service(),
        Some("install") => install::install(args.iter().any(|a| a == "--dry-run")),
        Some("uninstall") => install::uninstall(),
        Some("status") => install::status(),
        Some("--version") => {
            println!("apply-nook-mcp {VERSION}");
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}

fn stdio(args: &[String]) -> Result<()> {
    let token = args
        .iter()
        .position(|a| a == "--token")
        .and_then(|i| args.get(i + 1).cloned())
        .or_else(|| std::env::var(TOKEN_ENV).ok())
        .context("missing --token: copy the command shown in Apply Nook > Agente e MCP")?;
    let handle = Arc::new(StoreHandle::new(default_db_path()));
    tokio::runtime::Runtime::new()?.block_on(server::serve_stdio(handle, token))
}

/// The logon task starts this console program in the person's session: let the window go.
/// The other commands keep it, so `stdio` still talks through the pipes of the AI client.
#[cfg(windows)]
fn close_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
    }
    // SAFETY: no arguments and no memory involved; failing only leaves the window open.
    unsafe {
        FreeConsole();
    }
}

fn service() -> Result<()> {
    #[cfg(windows)]
    close_console();
    // Kept until the process ends: a second instance leaves at once.
    let Some(_lock) = install::acquire_instance_lock()? else {
        return Ok(());
    };
    let stop = Arc::new(AtomicBool::new(false));
    let runtime = tokio::runtime::Runtime::new()?;
    let flag = stop.clone();
    runtime.spawn(async move {
        shutdown_signal().await;
        flag.store(true, Ordering::SeqCst);
    });
    worker::run(&StoreHandle::new(default_db_path()), None, &stop);
    runtime.shutdown_background();
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
