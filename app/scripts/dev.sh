#!/usr/bin/env bash
# Fast development loop for the desktop app. Run from anywhere:
#   app/scripts/dev.sh check            # Slint + Rust errors only (seconds, no binary)
#   app/scripts/dev.sh build            # debug build with the software renderer
#   app/scripts/dev.sh shot <page> [out.png] [screenshot options...]
#                                       # builds if needed, then renders a page headless
#   app/scripts/dev.sh run [args...]    # builds and opens the window
#   app/scripts/dev.sh preview          # live .slint preview (needs `cargo install slint-viewer`)
#   app/scripts/dev.sh test             # unit tests of the desktop crate
#   app/scripts/dev.sh timings          # build with an HTML timing report
#
# Every cargo call runs inside a systemd scope capped at DEV_MEM_MAX (default 16G, no swap) so
# a runaway compile cannot fill the machine's RAM. Set DEV_MEM_MAX=0 to disable the cap.
# The target directory is target-desktop/ (git-ignored) unless CARGO_TARGET_DIR is set.
set -euo pipefail

app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$app_dir"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$app_dir/target-desktop}"
bin="$CARGO_TARGET_DIR/debug/apply-nook"
jobs="${DEV_JOBS:-8}"
mem="${DEV_MEM_MAX:-16G}"

capped() {
  if [[ "$mem" != "0" ]] && command -v systemd-run >/dev/null 2>&1; then
    systemd-run --user --scope --quiet -p MemoryMax="$mem" -p MemorySwapMax=0 \
      env CARGO_TARGET_DIR="$CARGO_TARGET_DIR" "$@"
  else
    "$@"
  fi
}

cmd="${1:-check}"
[[ $# -gt 0 ]] && shift

case "$cmd" in
  check)   capped cargo dcheck -j "$jobs" "$@" ;;
  build)   capped cargo dbuild -j "$jobs" "$@" ;;
  test)    capped cargo dtest -j "$jobs" "$@" ;;
  timings) capped cargo dbuild -j "$jobs" --timings "$@"
           echo "Report: $CARGO_TARGET_DIR/cargo-timings/cargo-timing.html" ;;
  run)     capped cargo dbuild -j "$jobs"; exec "$bin" "$@" ;;
  shot)
    page="${1:?usage: dev.sh shot <page> [out.png] [options]}"; shift
    out="${1:-$app_dir/screenshots-out/$page.png}"; [[ $# -gt 0 ]] && shift
    mkdir -p "$(dirname "$out")"
    capped cargo dbuild -j "$jobs"
    APPLY_NOOK_TODAY="${APPLY_NOOK_TODAY:-2025-12-03}" "$bin" --screenshot "$page" "$out" "$@"
    ;;
  preview)
    if ! command -v slint-viewer >/dev/null 2>&1; then
      echo "slint-viewer not found. Install it once with: cargo install slint-viewer" >&2
      echo "(It shows the .slint files with default data and reloads on save; lists filled by Rust stay empty.)" >&2
      exit 1
    fi
    exec slint-viewer --auto-reload apps/desktop/ui/app.slint "$@"
    ;;
  *) echo "unknown command: $cmd (check|build|test|timings|run|shot|preview)" >&2; exit 2 ;;
esac
