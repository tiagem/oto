#!/usr/bin/env bash
# Writes the Homebrew cask for a zip made by `scripts/bundle.sh --zip`. The release workflow puts
# it in tiagem/homebrew-tap.
#
#   scripts/cask.sh dist/Oto-0.1.0.zip > oto.rb
set -euo pipefail
zip=${1:?usage: scripts/cask.sh ZIP}
version=$(basename "$zip" .zip)
version=${version#Oto-}
sha=$(shasum -a 256 "$zip" | cut -d' ' -f1)

cat <<RUBY
cask "oto" do
  version "$version"
  sha256 "$sha"

  url "https://github.com/tiagem/oto/releases/download/v#{version}/Oto-#{version}.zip"
  name "Oto"
  desc "Control for Sony headphones, around a 3D model of them"
  homepage "https://github.com/tiagem/oto"

  depends_on arch: :arm64
  depends_on macos: :sonoma

  app "Oto.app"

  uninstall quit: "io.github.tiagem.oto"

  zap trash: "~/Library/Preferences/io.github.tiagem.oto.plist"

  caveats <<~EOS
    Oto isn't notarized by Apple, so macOS blocks it the first time. Open it once, then
    press Open Anyway in System Settings > Privacy & Security.
  EOS
end
RUBY
