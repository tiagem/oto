#!/usr/bin/env bash
# Turns assets/AppIcon.icon into what the app and the README use. It needs Xcode 26 or later.
#
#   scripts/icon.sh           After a change in Icon Composer
#   scripts/icon.sh --render  Also draws the layers again, in Blender (needs uv)
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

if [ "${1:-}" = --render ]; then
  cargo run --quiet --release --example mesh -- "$work/meshes"
  uv run scripts/icon.py "$work/meshes" >"$work/blender.log" 2>&1 || { tail -20 "$work/blender.log" >&2; exit 1; }
fi

# Assets.car holds every appearance, for macOS 26 and later. The .icns is for earlier versions.
xcrun actool assets/AppIcon.icon --compile "$work" --platform macosx --minimum-deployment-target 14.0 \
  --app-icon AppIcon --output-partial-info-plist "$work/partial.plist" --output-format human-readable-text >"$work/actool.log" ||
  { cat "$work/actool.log" >&2; exit 1; }
cp "$work/Assets.car" "$work/AppIcon.icns" assets/

ictool="$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool"
draw() {
  "$ictool" assets/AppIcon.icon --export-image --platform macOS --rendition "$1" --width 256 --height 256 --scale 1 --output-file "$2" >/dev/null
}
draw Default docs/icon.png
draw Dark docs/icon-dark.png
echo "Wrote assets/Assets.car, assets/AppIcon.icns, docs/icon.png and docs/icon-dark.png"
