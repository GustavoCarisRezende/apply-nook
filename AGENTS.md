# Instructions for AI agents

Read [docs/en-US/AI_AGENTS.md](docs/en-US/AI_AGENTS.md) before changing anything ([em português](docs/pt-BR/AI_AGENTS.md)).

**Never compile without the person's explicit authorization for that build**: it can freeze their computer. This covers every command that compiles (`cargo build`, `check`, `test`, `clippy`, `run`, and `scripts/dev.sh`, except `preview`). Work with the programs already compiled first; when only a build can answer, say which one and why, and wait for the yes.

The essentials: business rules live in `app/crates/core`; never test on the person's real data (`--memory --demo`); before a change is done, `python3 scripts/check-translations.py` and, once authorized, `cargo test --workspace` pass from `app/`; commit messages carry no co-author or “generated with” lines; do not push, tag or publish unless asked.
