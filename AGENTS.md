# Instructions for AI agents

Read [docs/en-US/AI_AGENTS.md](docs/en-US/AI_AGENTS.md) before changing anything ([em português](docs/pt-BR/AI_AGENTS.md)).

The essentials: business rules live in `app/crates/core`; never test on the person's real data (`--memory --demo`); run `cargo test --workspace` and `python3 scripts/check-translations.py` from `app/`; commit messages carry no co-author or “generated with” lines; do not push, tag or publish unless asked.
