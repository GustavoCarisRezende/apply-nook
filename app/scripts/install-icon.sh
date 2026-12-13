#!/usr/bin/env bash
# Puts the Apply Nook icon and menu entry in your user folder (~/.local/share), so the
# taskbar shows the icon of a build run from source. Nothing needs administrator rights.
#   app/scripts/install-icon.sh [path of the apply-nook program]
#   app/scripts/install-icon.sh --remove
set -euo pipefail

assets="$(cd "$(dirname "${BASH_SOURCE[0]}")/../apps/desktop/assets" && pwd)"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
entry="$data/applications/apply-nook.desktop"

if [[ "${1:-}" == "--remove" ]]; then
  rm -f "$entry" "$data"/icons/hicolor/*/apps/apply-nook.png "$data/icons/hicolor/scalable/apps/apply-nook.svg"
  echo "Removed."
  exit 0
fi

program="${1:-$(cd "$assets/../../.." && pwd)/target-desktop/debug/apply-nook}"
for size in 16 32 48 64 128 256 512; do
  install -Dm644 "$assets/icon-$size.png" "$data/icons/hicolor/${size}x${size}/apps/apply-nook.png"
done
install -Dm644 "$assets/app-icon.svg" "$data/icons/hicolor/scalable/apps/apply-nook.svg"
mkdir -p "$data/applications"
sed "s|^Exec=.*|Exec=\"$program\"|" "$assets/apply-nook.desktop" > "$entry"
echo "Installed: $entry (runs $program)"
