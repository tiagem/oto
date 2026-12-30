#!/usr/bin/env bash
# Builds Oto.app into dist/. macOS only lets a program use Bluetooth from an app bundle
# that says why it needs it.
#
#   scripts/bundle.sh          Release build
#   scripts/bundle.sh --debug  Development build
#   scripts/bundle.sh --zip    Release build, also zipped for sharing
#
# Signs ad hoc unless CODESIGN_IDENTITY names a certificate.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"

profile=release
flags=(--release)
zip=false
for arg in "$@"; do
  case $arg in
    --debug) profile=debug flags=() ;;
    --zip) zip=true ;;
    *) echo "unknown option: $arg" >&2; exit 1 ;;
  esac
done

cargo build ${flags[@]+"${flags[@]}"}
binary="${CARGO_TARGET_DIR:-target}/$profile/oto"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="dist/Oto.app"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/"
cp assets/Assets.car assets/AppIcon.icns assets/Oto.sdef "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>io.github.tiagem.oto</string>
  <key>CFBundleName</key><string>Oto</string>
  <key>CFBundleExecutable</key><string>oto</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleIconName</key><string>AppIcon</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleScriptEnabled</key><true/>
  <key>OSAScriptingDefinition</key><string>Oto.sdef</string>
  <key>NSBluetoothAlwaysUsageDescription</key><string>Oto uses Bluetooth to read and change your headphones' settings.</string>
</dict>
</plist>
PLIST
# What macOS says for Oto, in its other language.
mkdir "$app/Contents/Resources/pt-PT.lproj"
cat > "$app/Contents/Resources/pt-PT.lproj/InfoPlist.strings" <<STRINGS
"NSBluetoothAlwaysUsageDescription" = "O Oto usa o Bluetooth para ler e alterar as definições dos seus auscultadores.";
STRINGS
codesign --force --options runtime --entitlements scripts/entitlements.plist --sign "${CODESIGN_IDENTITY:--}" "$app"
echo "Built $app"

if $zip; then
  ditto -c -k --keepParent "$app" "dist/Oto-$version.zip"
  echo "Zipped dist/Oto-$version.zip"
fi
