#!/usr/bin/env bash
# Build the browser extension packages into dist/:
#   dist/chrome/   + inetfast-extension-chrome-<v>.zip   (keeps "key" so "Load unpacked" gets the fixed ID)
#   dist/firefox/  + inetfast-extension-firefox-<v>.zip  (no "key"/service_worker, for addons.mozilla.org)
set -euo pipefail
cd "$(dirname "$0")/.."
command -v jq >/dev/null || { echo "jq is required" >&2; exit 1; }
version=$(jq -r .version extension/manifest.json)
rm -rf dist/chrome dist/firefox
mkdir -p dist/chrome dist/firefox
cp -r extension/. dist/chrome/
cp -r extension/. dist/firefox/
jq 'del(.key) | del(.background.service_worker)' extension/manifest.json > dist/firefox/manifest.json
for target in chrome firefox; do
  out="$PWD/dist/inetfast-extension-$target-$version.zip"
  rm -f "$out"
  (cd "dist/$target" && zip -qr "$out" . -x '*.DS_Store')
  echo "$out"
done
