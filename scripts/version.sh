#!/usr/bin/env bash
# Prints the project version (single source of truth: [workspace.package] in Cargo.toml).
set -euo pipefail
cd "$(dirname "$0")/.."
awk '/^\[workspace.package\]/{f=1;next} /^\[/{f=0} f && /^version *=/{gsub(/"/,"",$3); print $3; exit}' Cargo.toml
