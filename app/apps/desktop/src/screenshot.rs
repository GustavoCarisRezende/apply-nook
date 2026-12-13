//! Headless screenshots with Slint's software renderer — no display server needed.
//!
//!   apply-nook --screenshot <page> <out.png> [--light] [--lang en-US] [--width N] [--height N]
//!              [--scale F] [--hover X,Y]... [--click X,Y]... [--type TEXT]... [--key enter|tab|esc|space|up|down|left|right]...
//!              [--pie N] [--week N] [--update VERSION] [--appimage]
//!
//! <page>: first-run (first-run-2|install|fail|client|done|skip), home, notifications, applications, detail, profile, builder, review,
//! analysis, archived, agent (agent-none|installing|unavailable|disabled|queue|connect|info|revoke|disable), settings, settings-backup, components, components-dialog,
//! components-drawer, components-drawer2, startup-error-<newer|damaged|unreadable>. Coordinates are logical pixels. Set
//! `APPLY_NOOK_TODAY=YYYY-MM-DD` for a fixed "today".

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};

use apply_nook_core::dashboard::ListQuery;
use apply_nook_core::db::LATEST_SCHEMA_VERSION;
use apply_nook_core::CoreError;
use apply_nook_core::pdf_engine::{FakeBehavior, FakeEngine, HelperEngine};

use crate::ctx::{AppCtx, StoreSource};
use crate::i18n::Lang;
use crate::{app, arg_value, nav, AppWindow, CatalogState, HomeState, NavParams, Page};

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

fn parse_point(s: &str) -> Option<LogicalPosition> {
    let (x, y) = s.split_once(',')?;
    Some(LogicalPosition::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

pub fn run(page_name: &str, out: &str, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let width: u32 = arg_value(args, "--width").and_then(|v| v.parse().ok()).unwrap_or(1440);
    let height: u32 = arg_value(args, "--height").and_then(|v| v.parse().ok()).unwrap_or(960);
    let scale: f32 = arg_value(args, "--scale").and_then(|v| v.parse().ok()).unwrap_or(1.0);

    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), start: Instant::now() }))
        .map_err(|e| format!("set_platform: {e:?}"))?;
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    let (pw, ph) = ((width as f32 * scale) as u32, (height as f32 * scale) as u32);
    window.set_size(PhysicalSize::new(pw, ph));

    // startup-error-<newer|damaged|unreadable>: the window shown instead of the app.
    if let Some(kind) = page_name.strip_prefix("startup-error-") {
        let lang = arg_value(args, "--lang").map(|l| Lang::from_code(&l)).unwrap_or_default();
        let error = match kind {
            "newer" => CoreError::SchemaMismatch { found: LATEST_SCHEMA_VERSION + 1, expected: LATEST_SCHEMA_VERSION },
            "damaged" => CoreError::Corrupt("file is not a database".into()),
            "unreadable" => CoreError::Io(std::io::ErrorKind::PermissionDenied.into()),
            _ => return Err(format!("unknown page '{page_name}'").into()),
        };
        let path = std::path::Path::new("/home/marina/.local/share/apply-nook/apply-nook.db");
        let ui = crate::startup_error::build(lang, path, &error)?;
        ui.set_can_open(true); // the made-up folder does not exist
        ui.global::<crate::Theme>().set_dark(!args.iter().any(|a| a == "--light"));
        ui.show()?;
        let mut buffer = vec![Rgb8Pixel::default(); (pw * ph) as usize];
        render(&window, &mut buffer, pw, 6);
        return save(out, &buffer, pw, ph);
    }

    // Screenshots always use a throw-away in-memory database with the demo data, so they
    // are reproducible (set APPLY_NOOK_TODAY for a fixed "today").
    let ctx = Rc::new(AppCtx::open(StoreSource::Memory, !args.iter().any(|a| a == "--empty"))?);
    {
        let mut prefs = ctx.prefs.borrow_mut();
        prefs.dark = !args.iter().any(|a| a == "--light");
        prefs.lang = arg_value(args, "--lang").map(|l| Lang::from_code(&l)).unwrap_or_default();
    }

    let (base, variant) = match page_name.strip_prefix("first-run-") {
        Some(v) => ("first-run", v),
        None => match page_name.split_once('-') {
            Some((b, v)) if nav::page_from_name(b).is_some() && nav::page_from_name(page_name).is_none() => (b, v),
            _ => (page_name, ""),
        },
    };
    let page = nav::page_from_name(base).ok_or_else(|| format!("unknown page '{page_name}'"))?;
    let mut params = demo_params(&ctx, page, variant);
    if page == Page::Settings && variant.starts_with("backup") {
        params.tab = 1;
    }
    let ui = app::create(&ctx, page, params)?;
    // --update VERSION: the notice as if that version had been published.
    if let Some(version) = arg_value(args, "--update") {
        crate::updates::show(&ui, Some(crate::updates::Release { version, url: String::new() }));
    }
    // --appimage: the menu entry option, which only shows when running from one.
    if args.iter().any(|a| a == "--appimage") {
        ui.global::<crate::SettingsState>().set_from_appimage(true);
    }
    // settings-backup-<chosen|invalid|running|done|failed|copied>
    if let Some(state) = variant.strip_prefix("backup-").filter(|_| page == Page::Settings) {
        crate::screens::settings::screenshot_state(&ui, &ctx, state);
    }
    if page == Page::Catalog {
        let st = ui.global::<CatalogState>();
        match variant {
            "dialog" => st.set_dialog_open(true),
            "drawer" => st.set_drawer_open(true),
            "drawer2" => {
                st.set_drawer_open(true);
                st.set_sub_drawer_open(true);
            }
            _ => {}
        }
    }
    if let Some(n) = arg_value(args, "--pie").and_then(|v| v.parse().ok()) {
        ui.global::<HomeState>().set_debug_slice(n);
    }
    if let Some(n) = arg_value(args, "--week").and_then(|v| v.parse().ok()) {
        ui.global::<HomeState>().set_debug_week(n);
    }
    if page == Page::Agent {
        crate::screens::agent::debug_variant(&ui, &ctx, variant);
    }
    if page == Page::Analysis && !variant.is_empty() {
        analysis_variant(&ui, &ctx, variant)?;
    }
    // profile-setup --step N: presses "Continuar" N times.
    if page == Page::ProfileSetup {
        for _ in 0..arg_value(args, "--step").and_then(|v| v.parse().ok()).unwrap_or(0) {
            ui.global::<crate::ProfileState>().invoke_setup_next();
        }
    }
    if page == Page::FirstRun {
        crate::screens::first_run::demo_step(&ui, &ctx, variant);
    }
    if page == Page::Profile {
        crate::screens::profile::debug_variant(&ui, &ctx, variant);
    }
    ui.show()?;

    let mut buffer = vec![Rgb8Pixel::default(); (pw * ph) as usize];
    let mut frame = |n: usize| render(&window, &mut buffer, pw, n);
    frame(4);

    // Pointer and keyboard actions, in command-line order.
    let mut i = 0;
    while i < args.len() {
        let key_text = |k: &str| -> Option<slint::SharedString> {
            Some(match k {
                "enter" | "return" => slint::platform::Key::Return.into(),
                "tab" => slint::platform::Key::Tab.into(),
                "backtab" => slint::platform::Key::Backtab.into(),
                "esc" | "escape" => slint::platform::Key::Escape.into(),
                "space" => " ".into(),
                "down" => slint::platform::Key::DownArrow.into(),
                "up" => slint::platform::Key::UpArrow.into(),
                "left" => slint::platform::Key::LeftArrow.into(),
                "right" => slint::platform::Key::RightArrow.into(),
                _ => return None,
            })
        };
        if args[i] == "--type" || args[i] == "--key" {
            let texts: Vec<slint::SharedString> = match (args[i].as_str(), args.get(i + 1)) {
                ("--type", Some(t)) => t.chars().map(|c| c.to_string().into()).collect(),
                ("--key", Some(k)) => key_text(k).into_iter().collect(),
                _ => Vec::new(),
            };
            for text in texts {
                window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
                window.dispatch_event(WindowEvent::KeyReleased { text });
            }
            frame(3);
        } else if let Some(p) = args.get(i + 1).and_then(|v| parse_point(v)) {
            match args[i].as_str() {
                "--hover" => window.dispatch_event(WindowEvent::PointerMoved { position: p }),
                "--click" => {
                    window.dispatch_event(WindowEvent::PointerMoved { position: p });
                    window.dispatch_event(WindowEvent::PointerPressed { position: p, button: PointerEventButton::Left });
                    window.dispatch_event(WindowEvent::PointerReleased { position: p, button: PointerEventButton::Left });
                }
                _ => {}
            }
            frame(3);
        }
        i += 1;
    }
    // let animations (150 ms) settle
    frame(10);
    window.request_redraw();
    frame(1);

    save(out, &buffer, pw, ph)?;
    drop(ui);
    Ok(())
}

/// Draws `n` frames, letting timers and animations advance in between.
fn render(window: &MinimalSoftwareWindow, buffer: &mut [Rgb8Pixel], width: u32, n: usize) {
    for _ in 0..n {
        slint::platform::update_timers_and_animations();
        window.draw_if_needed(|renderer| {
            renderer.render(buffer, width as usize);
        });
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn save(out: &str, buffer: &[Rgb8Pixel], pw: u32, ph: u32) -> Result<(), Box<dyn std::error::Error>> {
    let bytes: Vec<u8> = buffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let file = std::fs::File::create(out)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pw, ph);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&bytes)?;
    eprintln!("saved {out} ({pw}x{ph})");
    Ok(())
}

/// Route params that open the pages which need a record on the demo Rota Fintech application
/// (`detail-archived` opens the first archived one).
fn demo_params(ctx: &AppCtx, page: Page, variant: &str) -> NavParams {
    let mut params = NavParams::default();
    if !matches!(page, Page::Detail | Page::Builder | Page::Review | Page::Analysis) {
        return params;
    }
    let store = &ctx.store;
    let id = if variant == "archived" {
        params.from_archived = true;
        store.list_archived("").ok().and_then(|rows| rows.into_iter().next().map(|r| r.id))
    } else {
        let query = ListQuery { search: "Rota Fintech".into(), ..Default::default() };
        store.list_applications(&query).ok().and_then(|l| l.rows.into_iter().next().map(|r| r.id))
    };
    let Some(id) = id else { return params };
    if page == Page::Review {
        if let Some(rev) = store.list_revisions(&id).ok().and_then(|r| r.into_iter().next()) {
            params.revision_id = rev.id.into();
        }
    }
    if page == Page::Analysis {
        if let Some(g) = store.list_generations(&id).ok().and_then(|g| g.into_iter().max_by_key(|g| g.number)) {
            params.generation_id = g.id.into();
        }
    }
    params.application_id = id.into();
    params
}

/// `analysis-new` renders with the real PDF helper, `analysis-<inconclusive|failed|render>` with
/// a fake engine, and the remaining variants show a download state.
fn analysis_variant(ui: &AppWindow, ctx: &Rc<AppCtx>, variant: &str) -> Result<(), Box<dyn std::error::Error>> {
    use crate::screens::analysis;
    let behavior = match variant {
        "new" => {
            analysis::generate_now(ui, ctx, &HelperEngine::locate()?, false);
            return Ok(());
        }
        "inconclusive" => FakeBehavior::Inconclusive,
        "failed" => FakeBehavior::FailedLegibility,
        "render" => FakeBehavior::RenderFailure,
        _ => {
            analysis::debug_download_state(ui, ctx, variant);
            return Ok(());
        }
    };
    analysis::generate_now(ui, ctx, &FakeEngine::new(behavior), false);
    Ok(())
}
