//! Headless screenshots with Slint's software renderer — no display server needed.
//!
//!   apply-nook --screenshot <page> <out.png> [--light] [--lang en-US] [--width N] [--height N]
//!              [--scale F] [--hover X,Y]... [--click X,Y]... [--type TEXT]... [--key enter|tab|esc|space|up|down|left|right]...
//!              [--pie N] [--week N]
//!
//! <page>: first-run (first-run-2|install|fail|client|done|skip), home, notifications, applications, detail, profile, builder, review,
//! analysis, archived, agent (agent-none|installing|unavailable|disabled|queue|connect|info|revoke|disable), settings, settings-backup, components, components-dialog,
//! components-drawer, components-drawer2. Coordinates are logical pixels. Set
//! `APPLY_NOOK_TODAY=YYYY-MM-DD` for a fixed "today".

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};

use crate::ctx::{AppCtx, StoreSource};
use crate::i18n::Lang;
use crate::{app, arg_value, nav, CatalogState, HomeState, NavParams, Page};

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
    let mut params = NavParams::default();
    if page == Page::Settings && variant.starts_with("backup") {
        params.tab = 1;
    }
    let ui = app::create(&ctx, page, params)?;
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
    if page == Page::FirstRun {
        crate::screens::first_run::demo_step(&ui, &ctx, variant);
    }
    if page == Page::Profile {
        crate::screens::profile::debug_variant(&ui, &ctx, variant);
    }
    ui.show()?;

    let mut buffer = vec![Rgb8Pixel::default(); (pw * ph) as usize];
    let mut frame = |n: usize| {
        for _ in 0..n {
            slint::platform::update_timers_and_animations();
            window.draw_if_needed(|renderer| {
                renderer.render(&mut buffer, pw as usize);
            });
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    frame(4);

    // Pointer and keyboard actions, in command-line order.
    let mut i = 0;
    while i < args.len() {
        let key_text = |k: &str| -> Option<slint::SharedString> {
            Some(match k {
                "enter" | "return" => slint::platform::Key::Return.into(),
                "tab" => slint::platform::Key::Tab.into(),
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

    let bytes: Vec<u8> = buffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let file = std::fs::File::create(out)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pw, ph);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&bytes)?;
    eprintln!("saved {out} ({pw}x{ph})");
    drop(ui);
    Ok(())
}
