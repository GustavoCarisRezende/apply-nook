//! Apply Nook desktop app (Slint).
//!
//!   apply-nook                         interactive
//!   apply-nook --page <name>           start on a page (home, applications, settings, ...)
//!   apply-nook --light | --lang en-US  start with the light theme / another language
//!   apply-nook --demo                  seed demonstration data (only into an empty database)
//!   apply-nook --memory [--demo]       throw-away in-memory database
//!   apply-nook --db <file>             use another database file
//!   apply-nook --screenshot <page> <out.png> [--light] [--lang en-US] [--width N] [--height N]
//!              [--scale F] [--hover X,Y] [--click X,Y] [--type TEXT] [--key enter]   headless render
// Release builds are a windowed program on Windows, without a console behind the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

slint::include_modules!();

mod app;
mod charts;
mod ctx;
mod i18n;
mod markdown_view;
mod menu_entry;
mod mask;
mod nav;
mod screens;
mod service_ctl;
mod startup_error;
mod updates;
#[cfg(feature = "software")]
mod screenshot;

use std::rc::Rc;

pub(crate) fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(i) = args.iter().position(|a| a == "--screenshot") {
        #[cfg(feature = "software")]
        {
            let page = args.get(i + 1).cloned().ok_or("--screenshot <page> <out.png>")?;
            let out = args.get(i + 2).cloned().ok_or("--screenshot <page> <out.png>")?;
            return screenshot::run(&page, &out, &args);
        }
        #[cfg(not(feature = "software"))]
        {
            let _ = i;
            return Err("--screenshot needs the `software` feature".into());
        }
    }

    let source = if args.iter().any(|a| a == "--memory") {
        ctx::StoreSource::Memory
    } else if let Some(db) = arg_value(&args, "--db") {
        ctx::StoreSource::File(db.into())
    } else {
        ctx::StoreSource::Default
    };
    let demo = args.iter().any(|a| a == "--demo");
    let db_path = match &source {
        ctx::StoreSource::Memory => None,
        ctx::StoreSource::File(path) => Some(path.clone()),
        ctx::StoreSource::Default => Some(apply_nook_core::db::default_db_path()),
    };
    let ctx = match ctx::AppCtx::open(source, demo) {
        Ok(ctx) => Rc::new(ctx),
        Err(e) => {
            if let Some(path) = &db_path {
                if let Err(ui) = startup_error::show(&args, path, &e) {
                    eprintln!("startup: could not show the error window: {ui}");
                }
            }
            return Err(e.into());
        }
    };
    {
        let mut prefs = ctx.prefs.borrow_mut();
        if args.iter().any(|a| a == "--light") {
            prefs.dark = false;
        }
        if let Some(l) = arg_value(&args, "--lang") {
            prefs.lang = i18n::Lang::from_code(&l);
        }
    }
    let start = arg_value(&args, "--page")
        .and_then(|p| nav::page_from_name(&p))
        .unwrap_or_else(|| {
            // First opening: the welcome flow (03-primeiro-uso.md) until it is finished.
            let done = ctx.store.settings().map(|s| s.first_run_completed).unwrap_or(true);
            if done { Page::Home } else { Page::FirstRun }
        });
    app::run(ctx, start)?;
    Ok(())
}
