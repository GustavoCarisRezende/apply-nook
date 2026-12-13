#!/usr/bin/env bash
# Builds the AppImage from release programs already compiled.
#   packaging/linux/build-appimage.sh               # dist/ApplyNook-<version>-x86_64.AppImage
#   packaging/linux/build-appimage.sh --appdir-only # only dist/AppDir (no tools needed)
#
# BIN_DIR       folder with apply-nook, apply-nook-mcp and apply-nook-pdf (target/release)
# APPIMAGETOOL  path of appimagetool (the CI downloads a pinned copy)
# RUNTIME       path of the AppImage runtime to embed
set -euo pipefail

app="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bin_dir="${BIN_DIR:-$app/target/release}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$app/Cargo.toml" | head -1)"
dist="$app/dist"
appdir="$dist/AppDir"
assets="$app/apps/desktop/assets"

rm -rf "$appdir"
# The three programs stay side by side: the app looks for the helpers next to itself.
for program in apply-nook apply-nook-mcp apply-nook-pdf; do
  install -Dm755 "$bin_dir/$program" "$appdir/usr/bin/$program"
done
ln -s usr/bin/apply-nook "$appdir/AppRun"

install -Dm644 "$assets/apply-nook.desktop" "$appdir/usr/share/applications/apply-nook.desktop"
cp "$assets/apply-nook.desktop" "$appdir/apply-nook.desktop"
for size in 16 32 48 64 128 256 512; do
  install -Dm644 "$assets/icon-$size.png" "$appdir/usr/share/icons/hicolor/${size}x${size}/apps/apply-nook.png"
done
cp "$assets/icon-256.png" "$appdir/apply-nook.png"
cp "$assets/icon-256.png" "$appdir/.DirIcon"

install -Dm644 "$app/../LICENSE" "$appdir/usr/share/licenses/apply-nook/LICENSE"
python3 "$app/packaging/third_party_notices.py" "$appdir/usr/share/licenses/apply-nook/THIRD-PARTY.txt"

if [[ "${1:-}" == "--appdir-only" ]]; then
  echo "AppDir ready: $appdir"
  exit 0
fi

tool="${APPIMAGETOOL:?set APPIMAGETOOL to the path of appimagetool}"
out="$dist/ApplyNook-$version-x86_64.AppImage"
args=()
[[ -n "${RUNTIME:-}" ]] && args+=(--runtime-file "$RUNTIME")
ARCH=x86_64 "$tool" "${args[@]}" "$appdir" "$out"
echo "AppImage: $out"
