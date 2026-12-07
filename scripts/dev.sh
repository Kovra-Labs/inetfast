#!/usr/bin/env bash
# Run iNetFast in development mode (no bundling). Dev builds install nothing:
# no desktop entry, autostart or browser registration (use Settings → Browser → Register to test the extension).
set -euo pipefail
cd "$(dirname "$0")/.."
if command -v cargo-tauri >/dev/null 2>&1; then
  exec cargo tauri dev
else
  exec cargo run -p inetfast
fi
