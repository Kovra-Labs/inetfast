#!/usr/bin/env bash
# Print the release notes for a version (default: app version) from CHANGELOG.md and
# CHANGELOG.id.md. The app shows the part after "<!-- lang:id -->" to Indonesian users.
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:-$(grep -m1 '^version' src-tauri/Cargo.toml | cut -d'"' -f2)}"

section() { # file version
  awk -v head="## [$2]" '
    index($0, head) == 1 { on = 1; next }
    on && /^## \[/ { exit }
    on { print }
  ' "$1" | sed -e '/./,$!d' | sed -e ':a' -e '/^\n*$/{$d;N;ba' -e '}'
}

en=$(section CHANGELOG.md "$version")
id=$(section CHANGELOG.id.md "$version")
[ -n "$en" ] || { echo "CHANGELOG.md has no section for $version" >&2; exit 1; }
[ -n "$id" ] || { echo "CHANGELOG.id.md has no section for $version" >&2; exit 1; }

printf '%s\n\n' "$en"
printf '<!-- lang:id -->\n**Bahasa Indonesia**\n\n%s\n' "$id"
