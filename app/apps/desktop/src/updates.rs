//! Update notice: reads `stable.json` from the project's `updates` branch and says when a
//! newer version exists. It only points to the release page: nothing is downloaded or
//! installed, and no data is sent beyond the request itself.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::ComponentHandle;

use crate::ctx::AppCtx;
use crate::{AppWindow, Updates};

const FEED: &str = "https://raw.githubusercontent.com/GustavoCarisRezende/apply-nook/updates/stable.json";
/// The only place the app will point to: the feed is a plain file, so its address is not
/// trusted beyond this.
const RELEASES: &str = "https://github.com/GustavoCarisRezende/apply-nook/releases/";
const FEED_LIMIT: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Release {
    pub version: String,
    pub url: String,
}

thread_local! {
    static FOUND: RefCell<Option<Release>> = const { RefCell::new(None) };
}

/// "1.2.3" as numbers, plus whether it is a pre-release ("1.2.3-beta.1").
fn parse(version: &str) -> Option<([u64; 3], bool)> {
    let (core, pre) = match version.split_once('-') {
        Some((core, pre)) => (core, !pre.is_empty()),
        None => (version, false),
    };
    let mut numbers = core.split('.').map(|n| n.parse::<u64>().ok());
    let out = [numbers.next()??, numbers.next()??, numbers.next()??];
    numbers.next().is_none().then_some((out, pre))
}

/// The release announced by `feed`, when it is newer than `current` and points to the
/// project's releases. Pre-releases are never announced.
pub fn newer_release(current: &str, feed: &str) -> Option<Release> {
    let release: Release = serde_json::from_str(feed).ok()?;
    let ((now, now_is_pre), (new, new_is_pre)) = (parse(current)?, parse(&release.version)?);
    // The address reaches a shell on Windows (`cmd /C start`): plain characters only.
    let path = release.url.strip_prefix(RELEASES)?;
    let plain = path.chars().all(|c| c.is_ascii_alphanumeric() || "./-_".contains(c)) && !path.contains("..");
    let newer = new > now || (new == now && now_is_pre);
    (plain && !new_is_pre && newer).then_some(release)
}

fn fetch(url: &str) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(10)))
        .user_agent("ApplyNook")
        .build()
        .into();
    agent.get(url).call().ok()?.body_mut().with_config().limit(FEED_LIMIT).read_to_string().ok()
}

/// Shows (or clears) the notice.
pub fn show(app: &AppWindow, release: Option<Release>) {
    app.global::<Updates>().set_version(release.as_ref().map(|r| r.version.as_str()).unwrap_or_default().into());
    FOUND.with(|f| *f.borrow_mut() = release);
}

/// Asks once, in the background. Silent on any failure (offline, nothing published yet).
/// Only the installed app asks: never development builds, `--memory` or `--db` runs.
pub fn check(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let own = ctx.store.path() == Some(apply_nook_core::db::default_db_path().as_path());
    if cfg!(debug_assertions) || !own || !ctx.store.settings().is_ok_and(|s| s.check_updates) {
        return;
    }
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let Some(release) = fetch(FEED).and_then(|feed| newer_release(env!("CARGO_PKG_VERSION"), &feed)) else { return };
        let _ = weak.upgrade_in_event_loop(move |app| {
            // Turned off while the answer was on its way.
            if app.global::<Updates>().get_enabled() {
                show(&app, Some(release));
            }
        });
    });
}

fn open_page() {
    let Some(url) = FOUND.with(|f| f.borrow().as_ref().map(|r| r.url.clone())) else { return };
    #[cfg(windows)]
    let result = apply_nook_core::util::quiet_command("cmd").args(["/C", "start", "", &url]).spawn();
    #[cfg(not(windows))]
    let result = std::process::Command::new("xdg-open").arg(&url).spawn();
    if let Err(e) = result {
        eprintln!("updates: could not open the page: {e}");
    }
}

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let global = app.global::<Updates>();
    global.set_enabled(ctx.store.settings().map(|s| s.check_updates).unwrap_or(true));
    global.on_open_page(open_page);
    let (weak, ctx) = (app.as_weak(), ctx.clone());
    global.on_set_enabled(move |on| {
        let Some(app) = weak.upgrade() else { return };
        if let Err(e) = ctx.store.set_check_updates(on) {
            eprintln!("updates: could not save the choice: {e}");
        }
        app.global::<Updates>().set_enabled(on);
        if on {
            check(&app, &ctx);
        } else {
            show(&app, None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(version: &str, url: &str) -> String {
        format!(r#"{{"version":"{version}","url":"{url}"}}"#)
    }

    #[test]
    fn only_newer_final_versions_from_the_project_are_announced() {
        let page = format!("{RELEASES}tag/v1.1.0");
        let announced = |current: &str, version: &str| newer_release(current, &feed(version, &page)).is_some();
        assert!(announced("1.0.0", "1.1.0"));
        assert!(announced("1.9.0", "1.10.0"));
        assert!(announced("1.1.0-beta.1", "1.1.0"));
        assert!(!announced("1.1.0", "1.1.0"));
        assert!(!announced("1.2.0", "1.1.0"));
        assert!(!announced("1.0.0", "1.1.0-beta.1"));
        assert!(!announced("1.0.0", "1.1"));
    }

    #[test]
    fn other_addresses_and_broken_feeds_are_ignored() {
        for url in [
            "https://example.com/releases/tag/v2.0.0".to_owned(),
            "https://github.com/someone/apply-nook/releases/tag/v2.0.0".to_owned(),
            format!("{RELEASES}tag/v2.0.0&calc"),
            format!("{RELEASES}../../../other"),
        ] {
            assert_eq!(newer_release("1.0.0", &feed("2.0.0", &url)), None, "{url}");
        }
        assert_eq!(newer_release("1.0.0", "not json"), None);
        assert_eq!(newer_release("1.0.0", r#"{"version":"2.0.0"}"#), None);
    }

    /// Needs the network: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn reads_a_file_over_https() {
        let text = fetch("https://raw.githubusercontent.com/GustavoCarisRezende/apply-nook/main/LICENSE").unwrap();
        assert!(text.contains("Apache License"));
    }
}
