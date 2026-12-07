#!/usr/bin/env bash
# Run iNetFast in development mode (no bundling).
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Linux ]] && ./scripts/install-dev-desktop-entry.sh >/dev/null
if command -v cargo-tauri >/dev/null 2>&1; then
  exec cargo tauri dev
else
  exec cargo run -p inetfast
fi
