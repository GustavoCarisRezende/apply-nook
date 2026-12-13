# apply-nook-pdf

Helper executable that renders a resume (`ResumeDoc`) with embedded Typst
0.15.1, extracts the text back from the same bytes with `pdf-extract` 0.12.1
and runs `apply_nook_pdf_model::analyze_legibility`.

```
apply-nook-pdf generate                  # GenerateRequest (stdin) -> GenerateResponse (stdout)
apply-nook-pdf --version                 # EngineVersions JSON
apply-nook-pdf render <in.json> <out.pdf> # dev helper: ResumeDoc or GenerateRequest; report on stderr
```

The crate is also a library (`apply_nook_pdf::generate`, `render`,
`extract_text`) for tests and tools.

## Design

- **Sandboxed world** (`src/world.rs`): the only source is the template
  (`template/classic.typ`, id `classic-2`). The resume is serialized to JSON and
  exposed as the virtual file `/data.json`, which the template reads with
  `json(...)`. Person text is only inserted as strings, never evaluated as
  markup (covered by the `person_text_is_never_evaluated_as_markup` test).
  No file system, no packages, no network. `today()` returns `None`, and the
  PDF has no timestamp, so the same input gives the same bytes and hash.
- **Fonts**: Inter Regular, SemiBold and Bold (OFL, `fonts/LICENSE.txt`),
  embedded with `include_bytes!`.
- **Template**: A4, one column, contact in the body (not in a header/footer),
  section headings as bold text plus a rule, plain `•` bullets only on lines written
  with `- ` (other lines are paragraphs), no tables,
  columns, icons or text boxes, links as text. Name 19 pt, body 10.5 pt.
  Ligatures and hyphenation are off. Entry headers are `sticky` so they never
  stay alone at the bottom of a page.
- **Extraction** runs in its own thread with `catch_unwind`; a panic or error is
  `Extraction::Error`, going past `extraction_timeout_ms` is
  `Extraction::TimedOut` (the thread is abandoned; the helper process exits
  right after).

## What we found when extracting Typst PDFs with pdf-extract

1. **Lines glued together.** With Typst output, pdf-extract does not advance
   the x position inside a text run, so its "moved left" newline rule only fires
   when a run starts left of the previous run's start. Otherwise it emits a newline
   only when the baseline moves more than **1.5x the font size** of the new
   character. With the default line metrics (cap height to baseline, leading
   0.5em) consecutive lines were glued: `Ana Conceição AraújoEngenheira de
   software…`, `São Paulo • Migração…`, and the tags glued to the paragraph
   above them.
   **Fix:** `set text(top-edge: "ascender", bottom-edge: "descender")` with
   `par(leading: 0.36em)` makes every baseline step about 1.57em, so every
   line (including wrapped lines) becomes a newline. The text reads as line
   height about 1.55.
2. **Blank lines inside an entry.** As a side effect, pdf-extract emits blank
   lines between the lines of one entry (title, subtitle, bullets). The ATS
   duration rule in `apply-nook-ats` therefore splits entry blocks at date-range
   lines and section titles, not at blank lines.
3. **Links broken at `/`.** Typst may break a long contact line after `/`
   (`github.com/` + newline + `anaaraujo`). Contact items are wrapped in
   `box` so each item stays on one line.
4. **Spacing noise.** Wrapped lines sometimes get a stray leading or doubled
   space (`de  transporte`, `sênior  · jan`). The legibility comparison
   normalizes whitespace (and, as a fallback, ignores it, reporting a `Warn`).
5. **Characters that survive as-is**: accents (ç, ã, é, ê, ú), `C++`, `C#`,
   `.NET`, `–`, `—`, `·`, `•`, URLs and `+55 11 …`. No ligature code points
   appear (ligatures are off). The comparison still applies NFKC (ﬁ → fi), NFC,
   hyphenation at line breaks and quote/dash normalization for robustness.
6. **Page breaks**: a paragraph split across pages comes out in order (page 1
   text, then page 2 text). Short list items are kept whole by Typst.

## Measurements (dev machine, debug build of the tests)

- Two-page pt-BR resume: generation + extraction + analysis about 21 ms
  (48 KB PDF). One-page en-US resume: about 11 ms.
