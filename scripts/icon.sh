#!/usr/bin/env bash
# Draws the app's icon into assets/AppIcon.icns and docs/icon.png.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo run --quiet --release --example icon -- "$work/icon.png"
mkdir -p "$work/AppIcon.iconset" assets docs
for size in 16 32 128 256 512; do
  sips -z $size $size "$work/icon.png" --out "$work/AppIcon.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) "$work/icon.png" --out "$work/AppIcon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/AppIcon.iconset" -o assets/AppIcon.icns
sips -z 256 256 "$work/icon.png" --out docs/icon.png >/dev/null
echo "Wrote assets/AppIcon.icns and docs/icon.png"
