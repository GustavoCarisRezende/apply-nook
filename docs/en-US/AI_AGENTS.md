# Guide for AI contributors

[Português (Brasil)](../pt-BR/AI_AGENTS.md) · [Project README](../../README.md)

## Start here

- Read the source and tests of what you are changing. Code is authoritative; [`docs/planning`](../planning/README.md) is the design record and may be behind.
- [Development](DEVELOPMENT.md) has the commands and the architecture; [How it works](HOW_IT_WORKS.md) has the rules you must not break.

## Where things are

| You want to change | Look at |
|---|---|
| A business rule | `app/crates/core/src/` and its tests in `app/crates/core/tests/` |
| What the comparator reads | `app/crates/ats/` |
| The PDF | `app/apps/pdf/` (template `template/classic.typ`), `app/crates/pdf-model/` |
| A screen | `app/apps/desktop/ui/screens/<screen>.slint` and `src/screens/<screen>.rs` |
| What agents can do | `app/crates/core/src/agent/` (rules and filtering), `app/apps/mcp/src/` (tools and instructions) |
| Packages and CI | `app/packaging/`, `.github/workflows/` |

## Do not break

- Agents never receive contact details, private notes, the PDF or download locations. Approving, saving a PDF and confirming suggestions stay with the person.
- Never add a fact the profile does not have, and never add an overall score.
- A line is a list item only when it starts with `- ` (or `1. `).
- Schema changes need a migration that keeps existing data and approvals.
- Changing the PDF template changes `TEMPLATE_VERSION`.

## Before you say it works

```bash
cargo test --workspace
python3 scripts/check-translations.py
```

For a screen, also render it (`scripts/dev.sh shot <screen>`) in dark and light, pt-BR and en-US, wide and about 900 px, and look at the images. Never open the app on the person's real data to test: use `--memory --demo`.

Builds are slow and use a lot of memory: prefer `scripts/dev.sh check`, and do not run two builds at once.

## Commits and pull requests

- Messages like `feat(desktop): …`, `fix(mcp): …`, `docs: …`, in English.
- No co-author trailers or “generated with” lines.
- Do not push, tag, publish releases or touch the `updates` branch unless asked.
