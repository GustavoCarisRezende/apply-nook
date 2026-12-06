//! Technical log: operation, date, origin and operational ids only (never personal data).
//! Written to stderr and to `<data dir>/logs/apply-nook-mcp.log`. Never to stdout, which
//! belongs to the MCP protocol.

use std::io::Write;

fn log_path() -> std::path::PathBuf {
    apply_nook_core::db::default_data_dir().join("logs").join("apply-nook-mcp.log")
}

/// Logs one line: `<utc time> <component> <operation> origin=<connection|-> k=v…`.
pub fn log(component: &str, operation: &str, origin: Option<&str>, ids: &[(&str, &str)]) {
    let mut line = format!(
        "{} {component} {operation} origin={}",
        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        origin.unwrap_or("-")
    );
    for (k, v) in ids {
        line.push_str(&format!(" {k}={v}"));
    }
    eprintln!("{line}");
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{line}");
    }
}
