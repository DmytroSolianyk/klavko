#!/usr/bin/env bash
# Fails if the version in Cargo.toml and macos/Resources/Info.plist differ.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo_v=$(scripts/version.sh)
plist_v=$(grep 'CFBundleShortVersionString' macos/Resources/Info.plist | sed -E 's/.*<string>([^<]*)<\/string>.*/\1/')
if [[ "$cargo_v" != "$plist_v" ]]; then
  echo "Version mismatch: Cargo.toml=$cargo_v Info.plist=$plist_v (use scripts/bump-version.sh)" >&2
  exit 1
fi
echo "Version $cargo_v"
