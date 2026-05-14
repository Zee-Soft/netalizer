#!/usr/bin/env bash
# =============================================================================
# flash-pi-headless.sh  —  burn + headless-provision a Netalizer Device SD card.
#
# Run this on macOS or Linux. With BURN_DEVICE set it does the whole thing:
# downloads Raspberry Pi OS Lite (64-bit) Bookworm via `rpi-imager --cli`,
# writes it, then customises the boot partition. Without BURN_DEVICE it skips
# straight to the customisation step (so you can use any other writer too).
#
# What gets customised:
#   - assigns / records a permanent serial number (NETALIZER_SERIAL)
#   - persists DEVICE_ID for the agent in /etc/netalizer/device.conf
#   - hostname / locale / timezone / keymap
#   - first-boot user with hashed password + optional SSH pubkey
#   - Wi-Fi client credentials (optional, via wpa_supplicant.conf)
#   - drops setup-waveshare-2ch-canfd.sh + setup-pi-ap.sh onto the card
#   - installs a self-deleting firstrun.sh that runs them on first boot
#   - appends a row to scripts/flashed-devices.jsonl on this host
#
# Quick usage:
#
#   # Preferred: use the Makefile (loads .env, exports vars, runs the script).
#   make flash
#   make flash BURN_DEVICE=/dev/disk4 PI_WIFI_SSID=HomeNet PI_WIFI_PASSWORD=secret
#
#   # Direct invocation also works — set every value via the environment:
#   BURN_DEVICE=/dev/disk4 \
#   NETALIZER_SERIAL=nz-pilot-001 \
#   PI_WIFI_SSID="HomeNet" PI_WIFI_PASSWORD="secret" \
#   AP_PASSWORD="netalizer-rocks" \
#   ./flash-pi-headless.sh
#
#   # Customisation only (you already wrote the OS image):
#   ./flash-pi-headless.sh
#
# This script does not read any .env file itself — that is the Makefile's job.
# Pass values via env vars, the Makefile, or your shell.
# =============================================================================

set -euo pipefail

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)

# -----------------------------------------------------------------------------
# Device identity
# -----------------------------------------------------------------------------
# The Netalizer serial number is the device's permanent identity. It is used
# as the agent's --device-id (NATS subject), the Pi's hostname (mDNS) and the
# Wi-Fi AP SSID. Paste it into the "agentId" field in the web UI.
#
# Format:  nz-YYYYMMDD-HHMMSS-XXXX  (auto-generated if NETALIZER_SERIAL unset).
: "${NETALIZER_SERIAL:=}"
if [[ -z $NETALIZER_SERIAL ]]; then
    # Generate 4 random hex chars. Use openssl/python so we don't fight
    # SIGPIPE from `tr | head` and so the suffix is never empty.
    if command -v openssl >/dev/null 2>&1; then
        SERIAL_SUFFIX=$(openssl rand -hex 2)
    else
        SERIAL_SUFFIX=$(python3 -c 'import secrets;print(secrets.token_hex(2))')
    fi
    NETALIZER_SERIAL="nz-$(date -u +%Y%m%d-%H%M%S)-$SERIAL_SUFFIX"
fi
if [[ ! $NETALIZER_SERIAL =~ ^[A-Za-z0-9_-]+$ ]]; then
    printf 'error: NETALIZER_SERIAL %q must match [A-Za-z0-9_-]+\n' "$NETALIZER_SERIAL" >&2
    exit 1
fi

# -----------------------------------------------------------------------------
# Tunables (all overridable via env)
# -----------------------------------------------------------------------------
: "${PI_HOSTNAME:=$NETALIZER_SERIAL}"
: "${PI_USERNAME:=netalizer}"
: "${PI_PASSWORD:=}"                                  # prompted if empty
: "${PI_SSH_PUBKEY:=$HOME/.ssh/id_ed25519.pub}"
: "${PI_WIFI_SSID:=}"                                 # leave empty for ethernet-only
: "${PI_WIFI_PASSWORD:=}"
: "${PI_WIFI_COUNTRY:=US}"                            # ISO 3166-1 alpha-2
: "${PI_LOCALE:=en_US.UTF-8}"
: "${PI_TIMEZONE:=America/Chicago}"
: "${PI_KEYMAP:=us}"
: "${BOOTFS:=}"                                       # auto-detected if empty

# Optional: burn the OS image first via rpi-imager --cli.
# WARNING: $BURN_DEVICE will be overwritten in full.
: "${BURN_DEVICE:=}"
: "${BURN_IMAGE_URL:=https://downloads.raspberrypi.com/raspios_lite_arm64_latest}"

# Wi-Fi access point (Pi acts as a hotspot on virtual uap0). Empty AP_SSID skips.
: "${AP_SSID:=$NETALIZER_SERIAL}"
: "${AP_PASSWORD:=}"                                  # prompted if AP_SSID set
: "${AP_COUNTRY:=$PI_WIFI_COUNTRY}"
: "${AP_CHANNEL:=7}"
: "${AP_GATEWAY:=192.168.50.1}"
: "${AP_CIDR:=24}"
: "${AP_DHCP_START:=192.168.50.50}"
: "${AP_DHCP_END:=192.168.50.150}"
: "${AP_UPLINK:=auto}"

# USB gadget ("SSH over USB"). Enabled by default so the Pi is reachable
# the moment you plug a USB-C data cable into its power/data port. Set
# PI_USB_GADGET=0 to disable.
: "${PI_USB_GADGET:=1}"
: "${PI_USB_GADGET_IP:=10.55.0.1}"
: "${PI_USB_GADGET_PREFIX:=29}"
case "$(printf '%s' "$PI_USB_GADGET" | tr '[:upper:]' '[:lower:]')" in
    1|true|yes|on) PI_USB_GADGET_ENABLED=1 ;;
    *)             PI_USB_GADGET_ENABLED=0 ;;
esac

# Paths to the on-Pi scripts copied to /boot/firmware/.
: "${CAN_SETUP_SCRIPT:=$SCRIPT_DIR/setup-waveshare-2ch-canfd.sh}"
: "${AP_SETUP_SCRIPT:=$SCRIPT_DIR/setup-pi-ap.sh}"

# Host-local ledger of every device this host has flashed (JSON Lines).
: "${NETALIZER_LEDGER:=$SCRIPT_DIR/flashed-devices.jsonl}"

# Per-run log file. Everything stdout/stderr from this run gets tee'd here
# so you can grep the history later (e.g. `make device-agent-logs`).
: "${NETALIZER_LOG_DIR:=$SCRIPT_DIR/logs}"
mkdir -p "$NETALIZER_LOG_DIR"
NETALIZER_LOG_FILE="$NETALIZER_LOG_DIR/flash-$(date -u +%Y%m%dT%H%M%SZ)-$NETALIZER_SERIAL.log"
# Duplicate fd 1/2 to the log file. The `process substitution` keeps this in
# the same process so `set -e` still works.
exec > >(tee -a "$NETALIZER_LOG_FILE") 2>&1

# -----------------------------------------------------------------------------
# Helpers
# -----------------------------------------------------------------------------
err()  { printf '[%s] [ERR ] %s\n' "$(date -u +%H:%M:%SZ)" "$*" >&2; exit 1; }
info() { printf '[%s] [info] %s\n' "$(date -u +%H:%M:%SZ)" "$*"; }
warn() { printf '[%s] [WARN] %s\n' "$(date -u +%H:%M:%SZ)" "$*" >&2; }

info "flash-pi-headless.sh starting"
info "  serial      = $NETALIZER_SERIAL"
info "  hostname    = $PI_HOSTNAME"
info "  burn device = ${BURN_DEVICE:-(none, customise-only)}"
info "  ap ssid     = ${AP_SSID:-(disabled)}"
info "  usb gadget  = $((PI_USB_GADGET_ENABLED)) (PI_USB_GADGET=$PI_USB_GADGET)"
info "  log file    = $NETALIZER_LOG_FILE"
trap 'err "aborted (line $LINENO)"' ERR

# Echo the path of the currently-mounted bootfs partition, or empty string.
# Always returns 0 so callers can do `X=$(detect_bootfs)` under `set -e` /
# an ERR trap without aborting when the partition is not mounted yet.
detect_bootfs() {
    case "$(uname -s)" in
        Darwin)
            [[ -d /Volumes/bootfs ]] && echo /Volumes/bootfs
            ;;
        Linux)
            local cand
            for cand in "/media/$USER/bootfs" "/run/media/$USER/bootfs" /mnt/bootfs; do
                [[ -d $cand ]] && { echo "$cand"; break; }
            done
            ;;
    esac
    return 0
}

# Find any /dev/diskN that has a `bootfs` partition (macOS only). Echoes the
# whole-disk identifier (e.g. /dev/disk6) or empty string. Always returns 0.
find_bootfs_disk() {
    [[ $(uname -s) == Darwin ]] || { return 0; }
    diskutil list 2>/dev/null \
        | awk '/^\/dev\/disk[0-9]+/{d=$1} /bootfs/{print d; exit}'
    return 0
}

# Wait for the bootfs partition to be mounted, actively trying to mount it
# and re-scanning all disks for a re-inserted card. Sets BOOTFS on success.
wait_for_bootfs() {
    local timeout_secs="${1:-180}"
    local prompted=0 disk i
    for ((i = 0; i < timeout_secs; i++)); do
        BOOTFS=$(detect_bootfs)
        [[ -n $BOOTFS ]] && return 0
        if [[ $(uname -s) == Darwin ]]; then
            # Try to mount the original device, in case it's still there.
            if [[ -e $BURN_DEVICE ]]; then
                diskutil mountDisk "$BURN_DEVICE" >/dev/null 2>&1 || true
            fi
            # Card may have come back as a different /dev/diskN — scan.
            disk=$(find_bootfs_disk)
            if [[ -n $disk ]]; then
                diskutil mountDisk "$disk" >/dev/null 2>&1 || true
            fi
        fi
        BOOTFS=$(detect_bootfs)
        [[ -n $BOOTFS ]] && return 0
        if (( i == 5 )) && (( prompted == 0 )); then
            warn "bootfs has not appeared yet \u2014 if the SD reader ejected the card,"
            warn "  pull it out and re-insert it. Waiting up to $timeout_secs s total..."
            prompted=1
        fi
        sleep 1
    done
    return 1
}

# SHA-512 crypt the given plaintext password (matches userconf.txt format).
hash_password() {
    if command -v openssl >/dev/null; then
        openssl passwd -6 "$1"
    else
        python3 -c 'import crypt,sys;print(crypt.crypt(sys.argv[1], crypt.mksalt(crypt.METHOD_SHA512)))' "$1"
    fi
}

# Append one JSONL row to the host ledger. Best-effort.
ledger_append() {
    mkdir -p "$(dirname "$NETALIZER_LEDGER")"
    if ! command -v python3 >/dev/null; then
        info "(ledger append skipped: python3 not available)"
        return
    fi
    python3 - "$NETALIZER_LEDGER" "$NETALIZER_SERIAL" "$PI_HOSTNAME" \
        "$PI_USERNAME" "${PI_WIFI_SSID:-}" "${AP_SSID:-}" "${BURN_DEVICE:-}" "${NETALIZER_LOG_FILE:-}" <<'PY'
import json, os, sys, time
path, serial, hostname, user, wifi_ssid, ap_ssid, burn_device, log_file = sys.argv[1:9]
row = {
    "serial": serial,
    "hostname": hostname,
    "user": user,
    "wifi_ssid": wifi_ssid or None,
    "ap_ssid": ap_ssid or None,
    "burn_device": burn_device or None,
    "log_file": log_file or None,
    "flashed_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "flashed_by": os.environ.get("USER") or os.environ.get("LOGNAME") or "",
    "host": os.uname().nodename if hasattr(os, "uname") else "",
}
with open(path, "a", encoding="utf-8") as f:
    f.write(json.dumps(row) + "\n")
print(f"[*] ledger: appended {serial} to {path}")
PY
}

# -----------------------------------------------------------------------------
# 0. Optionally burn the SD card.
#
# We download the image with curl (cached & resumable) and stream it through
# `xz -dc | dd` straight to the raw block device. We deliberately avoid
# `rpi-imager --cli` because on macOS it ejects the disk after writing,
# forcing a physical reseat. With dd we control the unmount/remount cycle
# ourselves, so the card stays present in /dev/.
# -----------------------------------------------------------------------------
if [[ -n $BURN_DEVICE ]]; then
    [[ -e $BURN_DEVICE ]] || err "BURN_DEVICE=$BURN_DEVICE does not exist"

    : "${NETALIZER_IMAGE_CACHE:=$SCRIPT_DIR/.image-cache}"
    mkdir -p "$NETALIZER_IMAGE_CACHE"
    IMAGE_FILE="$NETALIZER_IMAGE_CACHE/raspios-lite-arm64.img.xz"

    cat <<WARN >&2
==============================================================================
ABOUT TO ERASE $BURN_DEVICE and write $BURN_IMAGE_URL
This is irreversible. Triple-check that $BURN_DEVICE is your SD card and
NOT an internal disk. (macOS: 'diskutil list'; Linux: 'lsblk')
==============================================================================
WARN
    case "${BURN_CONFIRM:-yes}" in
        no|false|0)
            if [[ -r /dev/tty ]]; then
                printf "Type 'yes' to continue: " > /dev/tty
                read -r confirm < /dev/tty
            else
                err "BURN_CONFIRM=no but no controlling tty for the prompt"
            fi
            [[ $confirm == yes ]] || err "aborted (got '$confirm', expected 'yes')"
            ;;
        *)
            for i in 3 2 1; do
                info "Starting burn in $i s... (Ctrl-C to cancel; set BURN_CONFIRM=no for an interactive prompt)"
                sleep 1
            done
            ;;
    esac

    info "Downloading image (cached at $IMAGE_FILE)..."
    # -L follow redirects, -C - resume, -f fail on HTTP errors.
    curl -fL -C - -o "$IMAGE_FILE" "$BURN_IMAGE_URL" \
        || err "failed to download $BURN_IMAGE_URL"

    command -v xz >/dev/null \
        || err "xz not found (install with 'brew install xz' / 'apt install xz-utils')"

    # On macOS use the raw device for ~10x speed, and require sudo for dd.
    DD_TARGET=$BURN_DEVICE
    SUDO=""
    if [[ $(uname -s) == Darwin ]]; then
        DD_TARGET=${BURN_DEVICE/disk/rdisk}
        info "Unmounting $BURN_DEVICE (without ejecting, so it stays in /dev/)"
        diskutil unmountDisk "$BURN_DEVICE" || err "could not unmount $BURN_DEVICE"
        SUDO="sudo"
    elif [[ $(uname -s) == Linux ]]; then
        # Best-effort unmount of any mounted partitions on the device.
        for part in "${BURN_DEVICE}"*; do
            mount | grep -q "^$part " && sudo umount "$part" || true
        done
        SUDO="sudo"
    fi

    info "Writing image to $DD_TARGET via dd (needs sudo)..."
    info "  Tip: press Ctrl-T while dd is running to see progress."
    # bs=4194304 == 4 MiB, works on both BSD and GNU dd.
    xz -dc "$IMAGE_FILE" | $SUDO dd of="$DD_TARGET" bs=4194304 \
        || err "dd failed writing to $DD_TARGET"
    sync

    if [[ $(uname -s) == Darwin ]]; then
        info "Re-mounting $BURN_DEVICE..."
        # Give the kernel a moment to re-read the partition table.
        for _ in $(seq 1 10); do
            diskutil mountDisk "$BURN_DEVICE" >/dev/null 2>&1 && break
            sleep 1
        done
    fi

    info "Waiting for 'bootfs' to appear..."
    wait_for_bootfs 60 \
        || err "burn finished but 'bootfs' did not mount (try: diskutil mountDisk $BURN_DEVICE)"
    info "bootfs mounted at $BOOTFS"
fi

# -----------------------------------------------------------------------------
# 1. Locate the bootfs partition and validate inputs
# -----------------------------------------------------------------------------
[[ -n $BOOTFS ]] || BOOTFS=$(detect_bootfs)
[[ -n $BOOTFS && -d $BOOTFS ]] || err "could not find the 'bootfs' partition. Mount the SD card first (or pass BURN_DEVICE=/dev/diskN)."
[[ -f $CAN_SETUP_SCRIPT ]] || err "CAN setup script not found at $CAN_SETUP_SCRIPT"
[[ -z $AP_SSID || -f $AP_SETUP_SCRIPT ]] || err "AP setup script not found at $AP_SETUP_SCRIPT"

info "Using boot partition: $BOOTFS"

# -----------------------------------------------------------------------------
# 2. Collect any missing secrets interactively
# -----------------------------------------------------------------------------
if [[ -z $PI_PASSWORD ]]; then
    if [[ -r /dev/tty ]]; then
        printf "Password for user '%s': " "$PI_USERNAME" > /dev/tty
        IFS= read -rs PI_PASSWORD < /dev/tty; echo > /dev/tty
    fi
    [[ -n $PI_PASSWORD ]] || err "empty PI_PASSWORD (set it via env to run non-interactively)"
fi
if [[ -n $AP_SSID && -z $AP_PASSWORD ]]; then
    if [[ -r /dev/tty ]]; then
        printf "Wi-Fi AP password for SSID '%s' (8-63 chars): " "$AP_SSID" > /dev/tty
        IFS= read -rs AP_PASSWORD < /dev/tty; echo > /dev/tty
    fi
    (( ${#AP_PASSWORD} >= 8 && ${#AP_PASSWORD} <= 63 )) || err "AP password must be 8-63 characters (set AP_PASSWORD via env to run non-interactively)"
fi
PI_PWHASH=$(hash_password "$PI_PASSWORD")

PUBKEY_LINE=""
if [[ -f $PI_SSH_PUBKEY ]]; then
    PUBKEY_LINE=$(cat "$PI_SSH_PUBKEY")
    info "Will authorize SSH key from $PI_SSH_PUBKEY"
fi

# -----------------------------------------------------------------------------
# 3. Drop boot-partition files
# -----------------------------------------------------------------------------
info "Enabling SSH (touch $BOOTFS/ssh)"
: > "$BOOTFS/ssh"

info "Writing userconf.txt for user '$PI_USERNAME'"
printf '%s:%s\n' "$PI_USERNAME" "$PI_PWHASH" > "$BOOTFS/userconf.txt"

if [[ -n $PI_WIFI_SSID ]]; then
    info "Writing wpa_supplicant.conf for SSID '$PI_WIFI_SSID'"
    cat > "$BOOTFS/wpa_supplicant.conf" <<EOF
country=$PI_WIFI_COUNTRY
ctrl_interface=DIR=/var/run/wpa_supplicant GROUP=netdev
update_config=1

network={
    ssid="$PI_WIFI_SSID"
    psk="$PI_WIFI_PASSWORD"
    key_mgmt=WPA-PSK
}
EOF
    chmod 600 "$BOOTFS/wpa_supplicant.conf"
fi

info "Copying CAN HAT setup script to /boot/firmware/can-setup.sh"
install -m 0755 "$CAN_SETUP_SCRIPT" "$BOOTFS/can-setup.sh"

if [[ -n $AP_SSID ]]; then
    info "Copying AP setup script to /boot/firmware/ap-setup.sh"
    install -m 0755 "$AP_SETUP_SCRIPT" "$BOOTFS/ap-setup.sh"
fi

# Optional: enable the USB OTG ethernet gadget so the Pi shows up as an
# `usb0` interface on whatever host its USB-C *data/power* port is plugged
# into. The kernel-level wiring (overlay + module) goes here; the per-boot
# NetworkManager connection is created from firstrun.sh (section 4).
if (( PI_USB_GADGET_ENABLED )); then
    info "Enabling USB OTG ethernet gadget (dwc2 + g_ether) for SSH over USB"
    CONFIG_TXT="$BOOTFS/config.txt"
    [[ -f $CONFIG_TXT ]] || err "missing config.txt at $CONFIG_TXT"
    if ! grep -q '^dtoverlay=dwc2' "$CONFIG_TXT"; then
        printf '\n# Added by flash-pi-headless.sh for SSH-over-USB\ndtoverlay=dwc2,dr_mode=peripheral\n' >> "$CONFIG_TXT"
    fi
fi

# -----------------------------------------------------------------------------
# 4. Generate firstrun.sh (executed once on first boot via cmdline.txt)
# -----------------------------------------------------------------------------
info "Writing firstrun.sh"
cat > "$BOOTFS/firstrun.sh" <<EOF
#!/bin/bash
# Auto-generated by flash-pi-headless.sh. Runs on first boot via cmdline.txt.
set +e
exec > /boot/firstrun.log 2>&1
echo "[firstrun] starting at \$(date -u)"
echo "[firstrun] netalizer serial = $NETALIZER_SERIAL"

# Persist device identity used by the agent ------------------------------------
install -d -m 0755 /etc/netalizer
cat > /etc/netalizer/device.conf <<CONF
# Netalizer device identity. Sourced by netalizer-device-agent.service as an
# EnvironmentFile (KEY=VALUE only, no quoting needed). Edit only if you know
# what you're doing -- changing DEVICE_ID will orphan this Pi from its
# server-side registration.
DEVICE_ID=$NETALIZER_SERIAL
CONF
chmod 0644 /etc/netalizer/device.conf

# Hostname / locale / TZ / keymap ----------------------------------------------
CURRENT_HOSTNAME=\$(tr -d ' \t\n\r' < /etc/hostname)
echo "$PI_HOSTNAME" >/etc/hostname
sed -i "s/127.0.1.1.*\$CURRENT_HOSTNAME/127.0.1.1\t$PI_HOSTNAME/g" /etc/hosts
raspi-config nonint do_change_locale "$PI_LOCALE" || true
raspi-config nonint do_change_timezone "$PI_TIMEZONE" || true
raspi-config nonint do_configure_keyboard "$PI_KEYMAP" || true

# Authorize SSH key for the new user -------------------------------------------
if [ -n "$PUBKEY_LINE" ]; then
    install -d -o "$PI_USERNAME" -g "$PI_USERNAME" -m 700 \
        /home/$PI_USERNAME/.ssh
    cat > /home/$PI_USERNAME/.ssh/authorized_keys <<KEY
$PUBKEY_LINE
KEY
    chown $PI_USERNAME:$PI_USERNAME /home/$PI_USERNAME/.ssh/authorized_keys
    chmod 600 /home/$PI_USERNAME/.ssh/authorized_keys
fi

# Configure Wi-Fi client via NetworkManager ------------------------------------
# Bookworm uses NetworkManager and does NOT auto-migrate /boot/wpa_supplicant.conf
# unless the image was prepared with Pi Imager's network plugin. So we write the
# connection profile directly here, before anything tries to use the network.
install -d -m 0700 /etc/NetworkManager/system-connections
if [ -n "$PI_WIFI_SSID" ]; then
    echo "[firstrun] writing NetworkManager profile for wlan0 -> '$PI_WIFI_SSID'"
    # Set regulatory domain so the radio is allowed to transmit.
    raspi-config nonint do_wifi_country "$PI_WIFI_COUNTRY" || true
    rfkill unblock wifi || true
    cat > /etc/NetworkManager/system-connections/wlan0.nmconnection <<NMC
[connection]
id=wlan0
type=wifi
interface-name=wlan0
autoconnect=true
autoconnect-priority=50

[wifi]
mode=infrastructure
ssid=$PI_WIFI_SSID

[wifi-security]
key-mgmt=wpa-psk
psk=$PI_WIFI_PASSWORD

[ipv4]
method=auto

[ipv6]
method=auto
NMC
    chmod 600 /etc/NetworkManager/system-connections/wlan0.nmconnection
fi

# Configure the USB ethernet gadget (no internet needed for this) --------------
if [ "$PI_USB_GADGET" = "1" ] || [ "$PI_USB_GADGET" = "true" ]; then
    echo "[firstrun] configuring usb0 (NetworkManager shared mode)"
    cat > /etc/NetworkManager/system-connections/usb0.nmconnection <<NMC
[connection]
id=usb0
type=ethernet
interface-name=usb0
autoconnect=true
autoconnect-priority=100

[ethernet]

[ipv4]
# 'shared' makes NM run dnsmasq on this iface and hand out DHCP to the
# host that plugs into the Pi's USB-C port.
method=shared
address1=$PI_USB_GADGET_IP/$PI_USB_GADGET_PREFIX

[ipv6]
method=ignore
NMC
    chmod 600 /etc/NetworkManager/system-connections/usb0.nmconnection
fi

nmcli connection reload || true
systemctl restart NetworkManager || true

# Wait for the network so apt can reach the mirrors ----------------------------
echo "[firstrun] waiting for network..."
for _ in \$(seq 1 60); do
    getent hosts deb.debian.org >/dev/null 2>&1 && break
    sleep 2
done

# Run the CAN HAT setup script -------------------------------------------------
if [ -x /boot/firmware/can-setup.sh ]; then
    echo "[firstrun] running CAN HAT setup"
    /boot/firmware/can-setup.sh || echo "[firstrun] CAN setup returned \$?"
fi

# Run the Wi-Fi AP setup script ------------------------------------------------
if [ -x /boot/firmware/ap-setup.sh ]; then
    echo "[firstrun] running Wi-Fi AP setup"
    AP_SSID="$AP_SSID" \\
    AP_PASSWORD="$AP_PASSWORD" \\
    AP_COUNTRY="$AP_COUNTRY" \\
    AP_CHANNEL="$AP_CHANNEL" \\
    AP_GATEWAY="$AP_GATEWAY" \\
    AP_CIDR="$AP_CIDR" \\
    AP_DHCP_START="$AP_DHCP_START" \\
    AP_DHCP_END="$AP_DHCP_END" \\
    AP_UPLINK="$AP_UPLINK" \\
    /boot/firmware/ap-setup.sh || echo "[firstrun] AP setup returned \$?"
fi

# Remove the cmdline hook so this only runs once -------------------------------
sed -i 's| systemd.run.*||g' /boot/firmware/cmdline.txt
rm -f /boot/firmware/firstrun.sh

echo "[firstrun] done at \$(date -u). Rebooting to load CAN-FD overlays."
sleep 2
reboot
EOF
chmod 0755 "$BOOTFS/firstrun.sh"

# -----------------------------------------------------------------------------
# 5. Patch cmdline.txt to invoke firstrun.sh once
# -----------------------------------------------------------------------------
CMDLINE="$BOOTFS/cmdline.txt"
[[ -f $CMDLINE ]] || err "missing cmdline.txt at $CMDLINE (is this really a Raspberry Pi boot partition?)"
if ! grep -q "systemd.run=/boot/firmware/firstrun.sh" "$CMDLINE"; then
    info "Patching cmdline.txt to launch firstrun.sh once"
    # cmdline.txt MUST be a single line.
    sed -i.bak -E 's|$| systemd.run=/boot/firmware/firstrun.sh systemd.run_success_action=reboot systemd.unit=kernel-command-line.target|' "$CMDLINE"
fi

if [[ -n $PI_USB_GADGET ]] && (( PI_USB_GADGET_ENABLED )) && ! grep -q 'modules-load=dwc2,g_ether' "$CMDLINE"; then
    info "Patching cmdline.txt to load dwc2 + g_ether at boot"
    # Insert right after `rootwait` so the gadget is up before userspace.
    sed -i.bak2 -E 's|rootwait|rootwait modules-load=dwc2,g_ether|' "$CMDLINE"
fi

# -----------------------------------------------------------------------------
# 6. Append to host-side ledger
# -----------------------------------------------------------------------------
ledger_append

# -----------------------------------------------------------------------------
# 7. Final report
# -----------------------------------------------------------------------------
cat <<EOF

==============================================================================
 Device serial number:  $NETALIZER_SERIAL
 Hostname:              $PI_HOSTNAME.local
$([[ -n $AP_SSID ]] && printf ' Wi-Fi AP SSID:         %s\n' "$AP_SSID")\
 Ledger:                $NETALIZER_LEDGER
==============================================================================
 *** WRITE THE SERIAL NUMBER ON A LABEL AND STICK IT TO THE PI ***
 Use the same string as 'agentId' when you register this device in the
 Netalizer web UI ( /devices -> Register ).
==============================================================================

Eject the SD card:
    diskutil eject $BOOTFS    # macOS
    umount $BOOTFS            # Linux

After ~3-5 minutes (it auto-reboots once), connect with:
    ssh $PI_USERNAME@$PI_HOSTNAME.local
EOF

if [[ -n $AP_SSID ]]; then
    cat <<EOF

Or join the Pi's own access point:
    SSID:    $AP_SSID
    Gateway: $AP_GATEWAY
    SSH:     ssh $PI_USERNAME@$AP_GATEWAY
EOF
fi

if (( PI_USB_GADGET_ENABLED )); then
    cat <<EOF

Or SSH over USB (plug a USB-C data cable into the Pi's power/data port):
    SSH:     ssh $PI_USERNAME@$PI_USB_GADGET_IP
    (the Pi will hand out a DHCP lease to your host on usb0)
EOF
fi

echo
echo "First-boot log on the Pi: /boot/firmware/firstrun.log"
