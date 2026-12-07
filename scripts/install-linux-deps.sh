#!/usr/bin/env bash
# System packages needed to build/run iNetFast in dev mode on Debian/Ubuntu/Kali.
set -euo pipefail
sudo apt-get update
sudo apt-get install -y build-essential pkgconf libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev
