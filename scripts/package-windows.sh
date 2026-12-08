#!/usr/bin/env bash
# Packs the Windows builds into Klavko-X.Y.Z-windows-<arch>.zip, each holding a
# Klavko folder with klavko.exe, README.txt and LICENSE.txt.
# Usage: scripts/package-windows.sh <out-dir> <arch>=<path to klavko.exe>...
#   e.g. scripts/package-windows.sh dist x64=target/release/klavko.exe
# Uses 7z (preinstalled on GitHub's Windows runners) or zip.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# -ge 2 ]] || { sed -n '2,6p' "$0"; exit 2; }
out=$1
shift
version=$(scripts/version.sh)
mkdir -p "$out"
out=$(cd "$out" && pwd)
for build in "$@"; do
  arch=${build%%=*}
  exe=${build#*=}
  [[ -f "$exe" ]] || { echo "no $exe" >&2; exit 1; }
  name="Klavko-$version-windows-$arch.zip"
  stage=$(mktemp -d)
  mkdir "$stage/Klavko"
  cp "$exe" "$stage/Klavko/klavko.exe"
  # CRLF and a UTF-8 BOM, so any Notepad shows the lines and the Cyrillic.
  { printf '\xEF\xBB\xBF'; sed 's/$/\r/' windows/README.txt; } > "$stage/Klavko/README.txt"
  sed 's/$/\r/' LICENSE > "$stage/Klavko/LICENSE.txt"
  rm -f "$out/$name"
  if command -v 7z >/dev/null; then
    (cd "$stage" && 7z a -tzip -mx=9 "$out/$name" Klavko >/dev/null)
  else
    (cd "$stage" && zip -qr9 "$out/$name" Klavko)
  fi
  rm -rf "$stage"
  echo "$out/$name"
done
