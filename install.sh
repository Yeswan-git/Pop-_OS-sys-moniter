#!/usr/bin/env bash
set -euo pipefail

BIN_SRC="${1:-./cosmic-applet-sysmon}"
DESKTOP_SRC="./io.github.local.CosmicAppletSysmon.desktop"
[ -f "./data/io.github.local.CosmicAppletSysmon.desktop" ] && DESKTOP_SRC="./data/io.github.local.CosmicAppletSysmon.desktop"

sudo install -Dm755 "$BIN_SRC" /usr/local/bin/cosmic-applet-sysmon
install -Dm644 "$DESKTOP_SRC" "$HOME/.local/share/applications/io.github.local.CosmicAppletSysmon.desktop"
update-desktop-database "$HOME/.local/share/applications/" || true

echo "Installed. Restarting COSMIC panel..."
pkill cosmic-panel || true
echo "Done! Add 'System Monitor' in Settings -> Desktop -> Panel -> Configure panel applets."
