#!/usr/bin/env bash
# =============================================================================
# setup-waveshare-2ch-canfd.sh
#
# Configure a Raspberry Pi (Raspberry Pi OS Bookworm, 64-bit recommended) for
# the Waveshare "2-CH CAN FD HAT":
#   https://www.waveshare.com/wiki/2-CH_CAN_FD_HAT
#
# The HAT exposes two MCP2518FD CAN-FD controllers over SPI0 with INT lines on
# GPIO25 (CAN0) and GPIO24 (CAN1) and a 40 MHz oscillator. The in-tree
# `mcp251xfd` driver supports it directly — no out-of-tree modules required.
#
# What this script does
# ---------------------
#   1. Installs `can-utils` (candump, cansend, …).
#   2. Patches /boot/firmware/config.txt to:
#        - enable SPI
#        - load two `mcp251xfd` overlays on spi0-0 / spi0-1
#        - remove any conflicting mcp2515 / 2xMCP2517FD overlays
#      A timestamped backup of config.txt is made on first run.
#   3. Writes a systemd-networkd unit that brings can0 + can1 up at boot.
#   4. Enables systemd-networkd.
#
# It is idempotent — re-running won't duplicate config lines.
#
# Usage
# -----
#   chmod +x setup-waveshare-2ch-canfd.sh
#   ./setup-waveshare-2ch-canfd.sh
#   sudo reboot
#
# Overridable env vars (with defaults):
#   CAN0_BITRATE   500000     arbitration bitrate for can0 (bit/s)
#   CAN1_BITRATE   500000     arbitration bitrate for can1 (bit/s)
#   CAN0_DBITRATE  2000000    CAN-FD data bitrate for can0 (bit/s)
#   CAN1_DBITRATE  2000000    CAN-FD data bitrate for can1 (bit/s)
#   FD_MODE        yes        yes = enable CAN FD, no = classic CAN only
#
# Examples
#   # Classic CAN @ 250k on both channels
#   FD_MODE=no CAN0_BITRATE=250000 CAN1_BITRATE=250000 \
#       ./setup-waveshare-2ch-canfd.sh
#
# After reboot, verify with:
#   dmesg | grep mcp251xfd
#   ip -details link show can0
#   ip -details link show can1
#   candump can0
#
# Termination
# -----------
# The HAT has on-board 120 Ω terminators selectable per channel via jumpers.
# Enable termination only on devices physically at the ends of the CAN bus —
# this script cannot configure that, it's hardware.
# =============================================================================

set -euo pipefail

# ---------------------------------------------------------------------------
# Resolve firmware config path (Bookworm uses /boot/firmware, older: /boot)
# ---------------------------------------------------------------------------
CONFIG=/boot/firmware/config.txt
if [[ ! -f $CONFIG ]]; then
    CONFIG=/boot/config.txt
fi
if [[ ! -f $CONFIG ]]; then
    echo "error: could not find Raspberry Pi config.txt (looked in /boot/firmware and /boot)" >&2
    exit 1
fi

CAN0_BITRATE=${CAN0_BITRATE:-500000}
CAN1_BITRATE=${CAN1_BITRATE:-500000}
CAN0_DBITRATE=${CAN0_DBITRATE:-2000000}
CAN1_DBITRATE=${CAN1_DBITRATE:-2000000}
FD_MODE=${FD_MODE:-yes}

# Sanity check sudo up-front so the script doesn't ask for a password mid-way.
if ! sudo -v; then
    echo "error: sudo privileges are required" >&2
    exit 1
fi

# ---------------------------------------------------------------------------
# 1. Packages
# ---------------------------------------------------------------------------
echo "[1/5] Installing can-utils ..."
sudo apt-get update -qq
sudo apt-get install -y -qq can-utils

# ---------------------------------------------------------------------------
# 2. Patch config.txt
# ---------------------------------------------------------------------------
echo "[2/5] Patching $CONFIG ..."

# Back up once per run; the -n flag in cp would only copy if dest doesn't
# exist, but we want timestamped backups to avoid losing earlier states.
sudo cp "$CONFIG" "${CONFIG}.bak.$(date +%Y%m%d-%H%M%S)"

ensure_line() {
    local line=$1
    if ! sudo grep -qxF "$line" "$CONFIG"; then
        echo "$line" | sudo tee -a "$CONFIG" >/dev/null
    fi
}

# Strip overlays that would clash with the in-tree mcp251xfd driver.
sudo sed -i -E '/^\s*dtoverlay=(mcp2515|2xMCP2517FD)([, ].*)?$/d' "$CONFIG"

ensure_line ""
ensure_line "# --- Waveshare 2-CH CAN FD HAT (MCP2518FD x2, 40 MHz) ---"
ensure_line "dtparam=spi=on"
ensure_line "dtoverlay=mcp251xfd,spi0-0,interrupt=25"
ensure_line "dtoverlay=mcp251xfd,spi0-1,interrupt=24"

# ---------------------------------------------------------------------------
# 3. systemd-networkd unit (persistent link config)
# ---------------------------------------------------------------------------
echo "[3/5] Writing /etc/systemd/network/80-can.network ..."
sudo mkdir -p /etc/systemd/network
sudo tee /etc/systemd/network/80-can0.network >/dev/null <<EOF
[Match]
Name=can0

[CAN]
BitRate=$CAN0_BITRATE
DataBitRate=$CAN0_DBITRATE
FDMode=$FD_MODE
EOF

sudo tee /etc/systemd/network/80-can1.network >/dev/null <<EOF
[Match]
Name=can1

[CAN]
BitRate=$CAN1_BITRATE
DataBitRate=$CAN1_DBITRATE
FDMode=$FD_MODE
EOF

# Remove the combined unit from older runs of this script (replaced by the
# per-interface files above) so settings don't apply twice.
sudo rm -f /etc/systemd/network/80-can.network

# ---------------------------------------------------------------------------
# 4. Enable systemd-networkd
# ---------------------------------------------------------------------------
echo "[4/5] Enabling systemd-networkd ..."
sudo systemctl enable --now systemd-networkd >/dev/null

# ---------------------------------------------------------------------------
# 5. Done
# ---------------------------------------------------------------------------
echo "[5/5] Configuration complete."
echo
echo "A reboot is required for the new device-tree overlays to load:"
echo "    sudo reboot"
echo
echo "After reboot, verify with:"
echo "    dmesg | grep -i mcp251xfd"
echo "    ip -details link show can0"
echo "    ip -details link show can1"
echo "    candump can0    # in one terminal"
echo "    cansend can0 123#1122334455667788   # in another"
