#!/usr/bin/env bash
# Builds Setup.exe and the Velopack update packages for each Windows build.
# Usage: scripts/package-velopack.sh <version> <out-dir> <arch>=<path to klavko.exe>...
#   e.g. scripts/package-velopack.sh 0.4.0 releases x64=target/release/klavko.exe
# Each arch is its own Velopack channel (win-x64, win-arm64): an installed copy
# only ever updates to its own architecture. Needs `vpk` (dotnet tool).
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# -ge 3 ]] || { sed -n '2,6p' "$0"; exit 2; }
version=$1 out=$2
shift 2
mkdir -p "$out"
out=$(cd "$out" && pwd)
for build in "$@"; do
  arch=${build%%=*}
  exe=${build#*=}
  [[ -f "$exe" ]] || { echo "no $exe" >&2; exit 1; }
  stage=$(mktemp -d)
  cp "$exe" "$stage/klavko.exe"
  cp LICENSE "$stage/LICENSE.txt"
  vpk pack --packId Klavko --packVersion "$version" --packDir "$stage" \
    --mainExe klavko.exe --packTitle Klavko --packAuthors Klavko \
    --icon windows/klavko.ico --runtime "win-$arch" --channel "win-$arch" \
    --noPortable --outputDir "$stage/out"
  # Setup.exe gets the arch in its name; the rest must not clash between
  # channels, since all of them go into the same GitHub release.
  for f in "$stage"/out/*; do
    name=$(basename "$f")
    [[ "$name" == *Setup.exe ]] && name="Klavko-win-$arch-Setup.exe"
    [[ -e "$out/$name" ]] && { echo "$name is made by two channels" >&2; exit 1; }
    cp "$f" "$out/$name"
  done
  rm -rf "$stage"
done
ls -l "$out"
