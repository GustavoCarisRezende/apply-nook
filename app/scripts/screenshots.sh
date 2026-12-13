#!/usr/bin/env bash
# Regenerates the README screenshots and animations from the demo data, in both languages.
# Everything is rendered headless from a throw-away database: no real data is involved.
#   app/scripts/screenshots.sh            # writes docs/images/<locale>/
#
# Needs ImageMagick (magick). Click positions are in logical pixels of the 1440 px layout:
# check the images after changing a screen.
set -euo pipefail

app="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
root="$(cd "$app/.." && pwd)"
export APPLY_NOOK_TODAY=2025-12-03
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$app/target-desktop}"
bin="$CARGO_TARGET_DIR/debug/apply-nook"
[[ -x "$bin" ]] || "$app/scripts/dev.sh" build
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# shot <out> <page> <height> [options...]
shot() {
  local out="$1" page="$2" height="$3"
  shift 3
  "$bin" --screenshot "$page" "$out" --width 1440 --height "$height" "$@" >/dev/null
  magick "$out" -strip -define png:compression-level=9 "$out"
}

# gif <out> <frames...>: each frame stays 2.2 s.
gif() {
  local out="$1"
  shift
  magick -delay 220 -loop 0 "$@" -resize 960x -dither None -colors 128 -layers optimize "$out"
}

for lang in en-US pt-BR; do
  out="$root/docs/images/$lang"
  mkdir -p "$out"
  l=(--lang "$lang")
  shot "$out/home.png" home 1000 "${l[@]}"
  shot "$out/applications-light.png" applications 900 --light "${l[@]}"
  shot "$out/application.png" detail 900 "${l[@]}"
  shot "$out/builder.png" builder 900 "${l[@]}"
  shot "$out/review.png" review 900 "${l[@]}"
  shot "$out/analysis.png" analysis 780 "${l[@]}"
  shot "$out/profile.png" profile 900 "${l[@]}"
  shot "$out/agent.png" agent 900 "${l[@]}"
  shot "$out/tips.png" tips 900 "${l[@]}"

  # From the posting to the checked PDF. 780 px: below it, the analysis names the stand-in
  # PDF engine of the demo data.
  shot "$tmp/1.png" detail 780 "${l[@]}"
  shot "$tmp/2.png" builder 780 "${l[@]}"
  shot "$tmp/3.png" review 780 "${l[@]}"
  shot "$tmp/4.png" analysis 780 "${l[@]}"
  gif "$out/job-to-pdf.gif" "$tmp"/{1,2,3,4}.png

  # Pick a tip and copy its prompt.
  shot "$tmp/a.png" tips 700 "${l[@]}"
  shot "$tmp/b.png" tips 700 "${l[@]}" --click 431,206
  shot "$tmp/c.png" tips 700 "${l[@]}" --click 431,206 --click 715,359
  shot "$tmp/d.png" tips 700 "${l[@]}" --click 431,384
  gif "$out/tips.gif" "$tmp"/{a,b,c,d}.png
done
du -sh "$root"/docs/images/*
