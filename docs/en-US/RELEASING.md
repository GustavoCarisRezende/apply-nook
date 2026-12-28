# Releasing

[Português (Brasil)](../pt-BR/RELEASING.md) · [Index](README.md)

## Packages

| System | Package | Notes |
|---|---|---|
| Linux x64 | `ApplyNook-<version>-x86_64.AppImage` | Built on Ubuntu 22.04. Uses the system's graphics, font and C++ libraries. |
| Windows x64 | `ApplyNook-<version>-x64-setup.exe` | Inno Setup, per user. Uninstalling removes the service and its program copies, not the data. Not signed: SmartScreen may warn. |

Both carry the license and third-party notices (`app/packaging/third_party_notices.py`).

## Workflows

| Workflow | When | What |
|---|---|---|
| Check | Pushes to `main`, `development`, `feat/**`, `fix/**` and pull requests to `main` or `development` | Tests, build, MCP handshake and screen renders on Linux and Windows |
| Release | Pushing a `vX.Y.Z` tag | Builds both packages and creates a **draft** release |
| Announce update | Run by hand after publishing | Writes `stable.json` to the `updates` branch |

## Publish a version

1. Set `version` in `app/Cargo.toml` (it must match the tag), run `cargo update --workspace` in `app/` so `Cargo.lock` follows (CI builds with `--locked`), and write the notes in `docs/releases/vX.Y.Z.md`. Commit the three.
2. Merge `development` into `main` and wait for Check.
3. Push the tag `vX.Y.Z`.
4. Download the packages from the draft and test them: install, open, connect a client, save a PDF.
5. Publish the release.
6. Run **Announce update** with the tag.

## Update notice

The installed app reads `https://raw.githubusercontent.com/GustavoCarisRezende/apply-nook/updates/stable.json`:

```json
{ "version": "1.0.1", "url": "https://github.com/GustavoCarisRezende/apply-nook/releases/tag/v1.0.1" }
```

It only points to this project's release pages, ignores pre-releases, and never downloads or installs. Development builds, `--memory`, `--db` and screenshot runs never ask.
