#!/usr/bin/env bash
# Usage: scripts/bump-version.sh X.Y.Z
# Sets the version in Cargo.toml, Cargo.lock and Info.plist.
set -euo pipefail
cd "$(dirname "$0")/.."
new=${1:-}
if [[ ! "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
  echo "Usage: $0 X.Y.Z   (current: $(scripts/version.sh))" >&2
  exit 1
fi
old=$(scripts/version.sh)
# Cargo.toml: only the version line inside [workspace.package]
awk -v v="$new" '/^\[workspace.package\]/{f=1} /^\[/&&!/workspace.package/{f=0} f && /^version *=/{$0="version = \"" v "\""} {print}' \
  Cargo.toml > Cargo.toml.tmp && mv Cargo.toml.tmp Cargo.toml
# Info.plist: marketing version and build number
sed -i '' -E "/CFBundleShortVersionString/s#<string>[^<]*</string>#<string>$new</string>#" macos/Resources/Info.plist
build=$(git rev-list --count HEAD 2>/dev/null || echo 1)
sed -i '' -E "/CFBundleVersion</s#<string>[^<]*</string>#<string>$build</string>#" macos/Resources/Info.plist
cargo update --workspace -q
scripts/check-version.sh
echo "Bumped $old -> $new"
