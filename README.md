# COSMIC System Monitor Applet (Pop!_OS 24.04)

Lightweight native Rust COSMIC top-panel applet displaying real-time CPU usage, RAM usage, and Download/Upload speed by reading `/proc` directly every 2 seconds.

## Quick Install (from GitHub Releases)

1. Download the latest `cosmic-applet-sysmon-v*-popos-24.04-x86_64.tar.gz` from **Releases**.
2. Extract and run:
   ```bash
   tar -xzf cosmic-applet-sysmon-*.tar.gz
   cd cosmic-applet-sysmon-*
   ./install.sh
```
3. Enable in **Settings -> Desktop -> Panel -> Configure panel applets -> Add applet -> System Monitor**.

## Build from Source

```bash
sudo apt install -y build-essential pkg-config libxkbcommon-dev libwayland-dev
cargo build --release
./install.sh target/release/cosmic-applet-sysmon
```
