# apply-nook-desktop

Desktop interface of Apply Nook (Rust + Slint 1.19). Binary: `apply-nook`.
Design rules: `docs/planning/interface/` (tokens and components in `02-padroes-de-design.md`).

## Run

```sh
# from app/ — software renderer only (no Skia download), recommended while developing
CARGO_TARGET_DIR=target-desktop cargo run -p apply-nook-desktop --no-default-features --features software
# options: --page applications|settings|... --light --lang en-US
# production build: Skia + software fallback (SLINT_BACKEND=winit-software forces the fallback)
cargo run -p apply-nook-desktop --release
cargo test -p apply-nook-desktop --no-default-features --features software   # charts + i18n
```

## Screenshots (headless, no display needed)

```sh
APPLY_NOOK_TODAY=2025-12-03 target-desktop/debug/apply-nook --screenshot home /tmp/home.png \
    [--light] [--lang en-US] [--width 1440] [--height 960] [--scale 1] \
    [--hover X,Y] [--click X,Y] [--type TEXT] [--key enter|tab|esc|space|up|down|left|right] \
    [--pie N] [--week N]
```

Pages: `first-run home notifications applications detail profile builder review analysis archived
agent settings settings-backup components components-dialog components-drawer components-drawer2`.
Actions run in command-line order (logical px). It uses Slint's software renderer on a custom
headless platform (`src/screenshot.rs`), so it works in CI and in agent sandboxes. Use
`--height 2000` for long pages. `components` is the component catalogue (`ui/screens/catalog.slint`).

## Layout of the crate

```
ui/
  app.slint            AppWindow: shell, routing (one `if` per Page), window-level overlay hosts
  theme.slint          global Theme — every token of 02-padroes-de-design.md (same names, no `--`)
  icons.slint          global Icons — one `image` per ui/icons/*.svg (Icons.trash, Icons.bell, ...)
  nav.slint            enum Page, struct NavParams, global Nav (navigate/back/go/open-*)
  types.slint          shared types: AppStatus, WhenTone, PieSlice, LineSeries
  l10n.slint           L10n (status/filter labels via @tr), Locale.lang, Util (Rust helpers)
  shell.slint          Sidebar, TopBar (< 820px), global Shell (badge, MCP service box)
  components/*.slint   component library (import everything from components/lib.slint)
  screens/<screen>.slint   one file per screen: XxxScreen + global XxxState + XxxOverlays
src/
  main.rs  app.rs  ctx.rs (AppCtx)  nav.rs  i18n.rs  charts.rs  screenshot.rs  mock.rs (temporary)
  screens/mod.rs + screens/<screen>.rs   bind() / refresh() per screen
lang/en_US/LC_MESSAGES/apply-nook-desktop.po   en-US catalogue (source strings are pt-BR)
fonts/  Inter + Space Grotesk (OFL), embedded in the binary
```

## The screen pattern (rules for screen agents)

1. **Own your files only**: `ui/screens/<screen>.slint` and `src/screens/<screen>.rs`. Shared files
   (components, theme, app.slint, nav, mod.rs, the .po) are edited only to *add* things; tell the
   foundation owner when you need a new shared component instead of forking one.
2. **Slint file** exports exactly:
   - `export global XxxState { ... }` — every property/model/callback of the screen. Inputs from
     Rust are `in property`; UI state that must survive an `if` rebuild (typed text, open
     drawer, selected tab) is `in-out property` here, **never** a local property inside an `if`.
     Screen-specific structs live in the same file (export them; app.slint re-exports the global).
   - `export component XxxScreen inherits VerticalLayout { in property <length> avail; ... }` —
     the page body (the window gives padding and vertical scroll). All breakpoints and column
     widths derive from `avail`; never from a component's own width (binding loops).
   - `export component XxxOverlays inherits OverlayLayer { ... }` — its dialogs and drawers.
3. **Rust module** `src/screens/<screen>.rs`:
   - `pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>)` registers `XxxState` callbacks (once). Use
     `app.as_weak()` + `ctx.clone()` in closures.
   - `pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>)` fills `XxxState` from the data. It runs
     on navigation (before the page shows), on language change and when the data changed
     (2 s timer + `ctx.change_token()`, e.g. edits by the MCP service). It must not clear form
     state the person is typing. Read navigation params with `app.global::<Nav>().get_params()`.
   - After a write, call `crate::app::refresh_current(app, ctx)`.
   - Data access: `ctx.store` once core lands (`// TODO(core)` markers); until then keep mock
     data inside your module (Home/Applications use `src/mock.rs`, which will be deleted).
4. **Navigation**: in Slint `Nav.go(Page.profile)`, `Nav.open-application(id, from-archived)`,
   `Nav.open-list(focus)`, `Nav.navigate(Page.review, { application-id: id, revision-id: r })`,
   `Nav.back()`. Review/Analysis/Builder/Detail highlight "Candidaturas"; Detail with
   `from-archived: true` highlights "Arquivadas" (`Nav.menu-page`).
5. **Texts**: static texts with `@tr("…")` in pt-BR, and add the en-US entry to the `.po`
   (`msgid`/`msgstr`). Texts built in Rust use `ctx.lang().pick("pt", "en")` and the helpers in
   `i18n.rs` (`long_date`, `short_date`, `weekday_date`, `relative_day`, `relative_datetime`,
   `due_text`, `plural`, `status_label`). Uppercase labels (table headers) are written uppercase
   inside `@tr`. Data typed by the person is never translated.
6. **Visual check**: screenshot your page in dark/light, pt-BR/en-US, 1440 and ~900 px.

## Overlay mechanism (dialogs, drawers)

Slint has no z-index across parents, so overlays are drawn at **window level**: `app.slint` puts
the current screen's `XxxOverlays` as the last child of the window, covering sidebar and content.
Inside it, render `Dialog`/`Drawer` behind a flag of your global:

```slint
export component DetailOverlays inherits OverlayLayer {
    if DetailState.steps-open: Drawer {
        // left edge on the divider between the 5/8 and 3/8 columns
        left-edge: root.content-x + (root.avail - 24px) * 5 / 8 + 12px;
        title: @tr("Gerenciar etapas");
        primary-text: @tr("Salvar alterações");
        closed => { DetailState.steps-open = false; }
        primary => { DetailState.save-steps(); }
        Field { label: @tr("Nome"); autofocus: true; text <=> DetailState.step-name; }
    }
    if DetailState.confirm-delete: Dialog { ... secondary => { DetailState.confirm-delete = false; } }
}
```

- `OverlayLayer` gives `content-x` (window x of the content column), `avail`, `pad`, `compact`.
- `Scrim` (inside Dialog/Drawer) dims the window, swallows clicks (→ close/secondary) and the
  mouse wheel (page scroll lock). Esc closes (focus is moved into the overlay on open; give the
  first field `autofocus: true`).
- Stacked drawer: a second `Drawer { max-panel-width: 460px; }` declared after the first; its
  scrim veils the lower one. Closing it returns to the lower one with its state intact.
- Small anchored popups (Select list, HelpButton tip, TooltipText) use `PopupWindow`.
- Native file dialogs: `rfd` (dependency available) from Rust callbacks.

## Component catalogue (`ui/components`, import from `components/lib.slint`)

| Component | Notes |
| --- | --- |
| `Icon` | tinted SVG (`source: Icons.x; tint: Theme.link`), 18px default |
| `FocusRing`, `DashedBorder`, `ButtonBase` | building blocks: keyboard focus ring (2px `focus`), dashed outline, focusable clickable base (Enter/Space, a11y, disabled 35%) |
| `PrimaryButton` | 44px `primary`, text + optional icon |
| `SecondaryButton` | 40px outline `border-strong` |
| `DangerButton` | secondary in `danger` (`strong` = danger outline) |
| `LinkButton` | `link` text, 600, underline on hover |
| `IconButton` | 36px (or `size: 40px`) outlined icon button, `label` required, `danger` |
| `InfoButton` | round 32px italic "i", opens an explanation drawer |
| `AddButton` | dashed full-width "+ Adicionar …" |
| `Field` | label above, required `*`, placeholder, `hint`/`error`, `autofocus` |
| `TextBox` | bare 44px input (used by Field/Search/Date) |
| `TextArea` | multi-line, grows from `min-lines` |
| `SearchField` | magnifier, clear button, Esc clears, `helper` line, `clear()` + `focus()` for ping-pong |
| `DateField` | dd/mm/aaaa (en-US mm/dd/yyyy) or `month-only` (mm/aaaa, "mar 2022"); validation via `Util` |
| `Select` | dropdown in a `PopupWindow`; Up/Down change value |
| `CheckBox` | 20px box + label (+ `description`), disabled 45% |
| `RadioButton`, `RadioGroup` | vertical radios (`RadioOption {text, description, enabled}`) |
| `Segmented` | 260px segmented control (theme selector), `SegmentItem {text, icon}` |
| `Card`, `Panel`, `PanelHeader` | surface card; panel with padding 22/24 and optional title; header with actions slot |
| `PageHeader` | overline + Space Grotesk 30px title + subtitle, right-side children |
| `BlockTitle`, `Overline`, `MutedText`, `Divider`, `IconBox`, `FactRow` | typography and small layout helpers |
| `PillTabs` | status tabs (pills with counts, `TabItem {text, count, pending, hide-count}`) |
| `FilterButtons` | next-action filters (label + outlined buttons; children appended, e.g. "Limpar filtros") |
| `SectionTabs` | underline tabs, counts, pending pill, arrows/Home/End |
| `Tag` | 26px skill tag (`tone`, `note`, `dashed`, `struck` for review marks) |
| `SelectableTag` | 36px multi-select ✓; `kind: job` (amber + target) / `create` (dashed "+") |
| `Badge` | 24px pill `info`/`neutral`/`danger`/`ok` |
| `CountPill` | 20px primary counter, sidebar badge, or X/Y fraction |
| `StatusDot` | 8px queue/service state marker |
| `EmptyValue` | "Não informado" italic muted |
| `StatusCell` | status + X/Y, Offer money icon, Closed check icon |
| `Notice` | info/danger banner with icon, title, text and action children |
| `ConfirmationStrip` | check + message + link + Fechar |
| `StepCircle`, `StepItem` | 28px numbered step, step row with current/locked state and 136px check zone |
| `ProgressSteps` | 24px numbered progress list (done/current/pending/failed) |
| `TimelineItem` | date column, ring marker, connecting line |
| `CheckListItem` | ok/warn/fail verification row with screen-reader prefix |
| `CopyableReference` | mono text in dashed box, Copiar → Copiada (Slint clipboard) |
| `OverlayLayer`, `Scrim`, `Dialog`, `Drawer` | overlay host and modal surfaces (see above) |
| `HelpButton` | round "?" with tooltip (`tone: job` amber) |
| `TooltipText` | elided text that shows its full content on hover (takes hover from a clickable parent row) |
| `TableBox`, `TableHeader`, `HeaderCell`, `TableRow`, `TableEmpty` | table in a card with horizontal scroll, sortable headers, hover rows |
| `PieChart`, `LineChart` | charts with cross-highlight legend, tooltips; geometry in `charts.rs` |

## Known limitations

- No blur behind overlays (Slint has no backdrop filter): dim only.
- Dashed borders are drawn with small rectangles (straight edges, no dashed rounded corners).
- No focus trap inside dialogs/drawers: Tab can reach elements behind the scrim.
- Preferences (theme, language) are in memory until `core::settings` exists (`TODO(core)`).
- Chart tooltips stay inside the chart's bounds (no z-order across sibling cards).
