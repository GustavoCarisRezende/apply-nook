# Development and architecture

[Português (Brasil)](../pt-BR/DEVELOPMENT.md) · [Index](README.md)

## Requirements

- Rust 1.96 or newer (CI uses 1.99.1).
- Linux: `libfontconfig1-dev libfreetype-dev libxkbcommon-dev pkg-config` (or your distribution's equivalents).
- Windows: the MSVC build tools.

This repository uses Git's SHA-256 object format.

## Build and run

From `app/`:

```bash
cargo build --release
```

The three programs in `target/release/` must stay in the same folder: `apply-nook` (app), `apply-nook-pdf` (PDF generator) and `apply-nook-mcp` (AI clients and service).

While working on the interface, `scripts/dev.sh` uses the software renderer, a separate target folder and a 16 GB memory cap (Linux, through `systemd-run`):

```bash
scripts/dev.sh check                 # Slint and Rust errors only
scripts/dev.sh run --memory --demo   # opens the app with sample data, saving nothing
scripts/dev.sh shot detail           # renders one screen to screenshots-out/
scripts/dev.sh test                  # desktop tests
```

`dev.sh` builds only the desktop. Build the helpers once: `CARGO_TARGET_DIR=$PWD/target-desktop cargo build -p apply-nook-pdf -p apply-nook-mcp`.

## Test

```bash
cargo test --workspace
python3 scripts/check-translations.py
```

CI runs the tests on Linux and Windows and the translation check on Linux, checks the MCP handshake and renders the main screens.

## Screenshots

`apply-nook --screenshot <page> <out.png> [--light] [--lang en-US] [--width N] [--height N] [--click X,Y] [--update VERSION] [--appimage]`, with `APPLY_NOOK_TODAY=2025-12-03` for a fixed date. It needs no display. The README images come from `scripts/screenshots.sh`.

## Environment variables

| Variable | Use |
|---|---|
| `APPLY_NOOK_DATA_DIR` | Another data folder |
| `APPLY_NOOK_PDF_BIN`, `APPLY_NOOK_MCP_BIN` | Where the helpers are |
| `APPLY_NOOK_MCP_TOKEN` | Token of an MCP connection, instead of `--token` |
| `APPLY_NOOK_TODAY` | Fixed “today” for tests and screenshots |

## Architecture

```text
app/
├── crates/core        domain, SQLite, rules and services (the only place with business rules)
├── crates/pdf-model   resume document, helper protocol, legibility analysis (pure)
├── crates/ats         language, job requirements, comparator (pure)
├── apps/desktop       Slint interface: binary apply-nook
├── apps/mcp           MCP adapter, background service and its installer
└── apps/pdf           Typst template and text extraction: binary apply-nook-pdf
```

- The desktop and the MCP service call `core`; they do not talk to each other. The desktop notices writes by the service through SQLite's change counter.
- `core` does not depend on Typst: PDFs come from the helper, run as a child process.
- Database migrations are in `crates/core/src/db/migrations/` and are applied by the desktop when it opens, after it saves a copy of the database (`crates/core/src/db/migration_copy.rs`). The MCP service refuses a schema it does not know.
- Each screen has a Slint file and state (`ui/screens/`) and a Rust module (`src/screens/`). Component list and screen pattern: [`apps/desktop/README.md`](../../app/apps/desktop/README.md).
- Module contracts in detail (Portuguese): [`app/ARCHITECTURE.md`](../../app/ARCHITECTURE.md).

## Conventions

- Code and comments in English. Interface texts are written in pt-BR inside `@tr()` with an en-US entry in the `.po`; texts built in Rust use `lang.pick("pt", "en")`.
- `cargo fmt` style. No `unsafe`, except the single Windows call that closes the service's console.
- Text that comes from job postings or agents is data: only the small Markdown subset is drawn, links are not opened.
- A schema change needs a migration; a change of behavior needs a test.
