#!/usr/bin/env bash
# Linux dev only: add a desktop entry so the dock/taskbar shows the iNetFast icon
# (GNOME on Wayland ignores window icons and needs a matching .desktop file).
set -euo pipefail
cd "$(dirname "$0")/.."
root="$(pwd)"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$apps"
cat > "$apps/inetfast-dev.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=iNetFast (dev)
Comment=Fast, open source download manager
Exec="$root/target/debug/inetfast" %U
Icon=$root/src-tauri/icons/icon.png
Categories=Network;FileTransfer;
StartupWMClass=inetfast
Terminal=false
DESKTOP
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" >/dev/null 2>&1 || true
echo "Desktop entry installed: $apps/inetfast-dev.desktop"
