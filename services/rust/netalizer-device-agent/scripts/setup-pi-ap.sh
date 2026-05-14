#!/usr/bin/env bash
# =============================================================================
# setup-pi-ap.sh
#
# Configure a Raspberry Pi (Bookworm, 64-bit) as a Wi-Fi access point on a
# virtual `uap0` interface, so the built-in wlan0 stays free to be a Wi-Fi
# client (uplink) at the same time.
#
# Topology
#
#     [phone/laptop]                       [Pi]
#        wlan ──────► uap0 (AP, 192.168.50.1)
#                                          │
#                                          ├─► wlan0 (client / uplink, DHCP)
#                                          └─► eth0   (client / uplink, DHCP)
#
# The AP gives clients DHCP leases on 192.168.50.0/24 and NATs their traffic
# out via whichever of wlan0/eth0 has a default route.
#
# Usage (idempotent — safe to re-run):
#
#     sudo AP_SSID="netalizer-pi-1" AP_PASSWORD="<min 8 chars>" ./setup-pi-ap.sh
#
# Env vars (with defaults):
#     AP_SSID           netalizer-pi
#     AP_PASSWORD       (required, 8-63 chars)
#     AP_COUNTRY        US           regulatory domain (ISO 3166-1 alpha-2)
#     AP_CHANNEL        7            2.4 GHz channel (1-11)
#     AP_GATEWAY        192.168.50.1
#     AP_CIDR           24
#     AP_DHCP_START     192.168.50.50
#     AP_DHCP_END       192.168.50.150
#     AP_UPLINK         auto         "auto", "wlan0", "eth0", or leave empty
#                                    to disable NAT/internet for AP clients
# =============================================================================

set -euo pipefail

AP_SSID=${AP_SSID:-netalizer-pi}
AP_PASSWORD=${AP_PASSWORD:?AP_PASSWORD must be set (8-63 chars)}
AP_COUNTRY=${AP_COUNTRY:-US}
AP_CHANNEL=${AP_CHANNEL:-7}
AP_GATEWAY=${AP_GATEWAY:-192.168.50.1}
AP_CIDR=${AP_CIDR:-24}
AP_DHCP_START=${AP_DHCP_START:-192.168.50.50}
AP_DHCP_END=${AP_DHCP_END:-192.168.50.150}
AP_UPLINK=${AP_UPLINK:-auto}

if (( ${#AP_PASSWORD} < 8 || ${#AP_PASSWORD} > 63 )); then
    echo "error: AP_PASSWORD must be between 8 and 63 characters" >&2
    exit 1
fi

if [[ $EUID -ne 0 ]]; then
    exec sudo -E -- "$0" "$@"
fi

echo "[1/6] Installing hostapd + dnsmasq + iptables-persistent ..."
DEBIAN_FRONTEND=noninteractive apt-get update -qq
# iptables-persistent prompts unless we pre-seed; harmless if already set.
echo "iptables-persistent iptables-persistent/autosave_v4 boolean true" \
    | debconf-set-selections
echo "iptables-persistent iptables-persistent/autosave_v6 boolean true" \
    | debconf-set-selections
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
    hostapd dnsmasq iptables iptables-persistent

# hostapd ships masked on Debian.
systemctl unmask hostapd >/dev/null 2>&1 || true

# ---------------------------------------------------------------------------
# 1. Create uap0 alongside wlan0 (so STA + AP coexist on the same radio).
# ---------------------------------------------------------------------------
echo "[2/6] Installing uap0 setup service ..."
cat >/usr/local/sbin/netalizer-uap0-up <<'EOF'
#!/bin/sh
# Add a virtual AP interface on top of the built-in Wi-Fi radio.
set -e
PHY=$(iw dev wlan0 info 2>/dev/null | awk '/wiphy/ {print "phy"$2}')
[ -n "$PHY" ] || exit 0
if ! iw dev | grep -q "Interface uap0"; then
    iw "$PHY" interface add uap0 type __ap
fi
ip link set dev uap0 address "$(cat /sys/class/net/wlan0/address | \
    sed 's/^./2/')"  # locally-administered MAC derived from wlan0
ip link set dev uap0 up
ip addr replace AP_GATEWAY/AP_CIDR dev uap0
EOF
sed -i "s|AP_GATEWAY|$AP_GATEWAY|g; s|AP_CIDR|$AP_CIDR|g" \
    /usr/local/sbin/netalizer-uap0-up
chmod 0755 /usr/local/sbin/netalizer-uap0-up

cat >/etc/systemd/system/netalizer-uap0.service <<EOF
[Unit]
Description=Bring up uap0 virtual access-point interface
After=sys-subsystem-net-devices-wlan0.device
Wants=sys-subsystem-net-devices-wlan0.device
Before=hostapd.service dnsmasq.service

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/netalizer-uap0-up
RemainAfterExit=yes

[Install]
WantedBy=multi-user.target
EOF

# ---------------------------------------------------------------------------
# 2. hostapd config
# ---------------------------------------------------------------------------
echo "[3/6] Writing /etc/hostapd/hostapd.conf ..."
cat >/etc/hostapd/hostapd.conf <<EOF
interface=uap0
driver=nl80211
ssid=$AP_SSID
hw_mode=g
channel=$AP_CHANNEL
country_code=$AP_COUNTRY
ieee80211d=1
ieee80211n=1
wmm_enabled=1
auth_algs=1
ignore_broadcast_ssid=0
wpa=2
wpa_key_mgmt=WPA-PSK
rsn_pairwise=CCMP
wpa_passphrase=$AP_PASSWORD
EOF
chmod 600 /etc/hostapd/hostapd.conf

# Point the default unit at our config.
if [[ -f /etc/default/hostapd ]]; then
    sed -i 's|^#*DAEMON_CONF=.*|DAEMON_CONF="/etc/hostapd/hostapd.conf"|' \
        /etc/default/hostapd
else
    echo 'DAEMON_CONF="/etc/hostapd/hostapd.conf"' >/etc/default/hostapd
fi

# ---------------------------------------------------------------------------
# 3. dnsmasq DHCP on uap0 only
# ---------------------------------------------------------------------------
echo "[4/6] Writing /etc/dnsmasq.d/netalizer-ap.conf ..."
cat >/etc/dnsmasq.d/netalizer-ap.conf <<EOF
# Bind only to uap0 — leave wlan0/eth0 unaffected.
interface=uap0
bind-interfaces
dhcp-range=$AP_DHCP_START,$AP_DHCP_END,255.255.255.0,24h
dhcp-option=3,$AP_GATEWAY            # default route
dhcp-option=6,$AP_GATEWAY            # DNS server
domain-needed
bogus-priv
EOF

# ---------------------------------------------------------------------------
# 4. IPv4 forwarding + NAT for AP clients
# ---------------------------------------------------------------------------
echo "[5/6] Enabling IPv4 forwarding + NAT ..."
cat >/etc/sysctl.d/99-netalizer-ap.conf <<EOF
net.ipv4.ip_forward=1
EOF
sysctl --system >/dev/null

# Resolve uplink interface.
UPLINK=$AP_UPLINK
if [[ $UPLINK == "auto" ]]; then
    UPLINK=$(ip route show default | awk '/default/ {print $5; exit}')
    UPLINK=${UPLINK:-}
fi

# Flush previous rules we installed (idempotent) then re-add.
iptables -t nat -D POSTROUTING -o "$UPLINK" -s "$AP_GATEWAY/$AP_CIDR" \
    -j MASQUERADE 2>/dev/null || true
iptables -D FORWARD -i uap0 -o "$UPLINK" -j ACCEPT 2>/dev/null || true
iptables -D FORWARD -i "$UPLINK" -o uap0 -m state \
    --state RELATED,ESTABLISHED -j ACCEPT 2>/dev/null || true

if [[ -n $UPLINK && $UPLINK != "uap0" ]]; then
    echo "    NAT: uap0 -> $UPLINK"
    iptables -t nat -A POSTROUTING -o "$UPLINK" -s "$AP_GATEWAY/$AP_CIDR" \
        -j MASQUERADE
    iptables -A FORWARD -i uap0 -o "$UPLINK" -j ACCEPT
    iptables -A FORWARD -i "$UPLINK" -o uap0 -m state \
        --state RELATED,ESTABLISHED -j ACCEPT
else
    echo "    No uplink — AP clients won't have internet (local server still reachable)."
fi
# Persist firewall rules across reboot.
netfilter-persistent save >/dev/null

# ---------------------------------------------------------------------------
# 5. Tell systemd-networkd / NetworkManager to ignore uap0 so they don't
#    fight with our static IP.
# ---------------------------------------------------------------------------
mkdir -p /etc/NetworkManager/conf.d
cat >/etc/NetworkManager/conf.d/99-netalizer-uap0.conf <<EOF
[keyfile]
unmanaged-devices=interface-name:uap0
EOF
mkdir -p /etc/systemd/network
cat >/etc/systemd/network/10-netalizer-uap0.network <<EOF
[Match]
Name=uap0

[Link]
Unmanaged=yes
EOF

# Also unblock the radio in case rfkill is holding it down.
rfkill unblock wifi || true

# Set the WiFi regulatory domain so the AP channel is legal.
raspi-config nonint do_wifi_country "$AP_COUNTRY" >/dev/null 2>&1 || true

# ---------------------------------------------------------------------------
# 6. Enable + start everything
# ---------------------------------------------------------------------------
echo "[6/6] Enabling services ..."
systemctl daemon-reload
systemctl enable --now netalizer-uap0.service
systemctl enable --now hostapd.service
systemctl enable --now dnsmasq.service
systemctl restart netalizer-uap0.service hostapd.service dnsmasq.service

echo
echo "Access point is up:"
echo "    SSID:     $AP_SSID"
echo "    Gateway:  $AP_GATEWAY/$AP_CIDR"
echo "    DHCP:     $AP_DHCP_START - $AP_DHCP_END"
echo "    Uplink:   ${UPLINK:-<none>}"
echo
echo "Connect a phone/laptop to '$AP_SSID' and reach the Pi at $AP_GATEWAY."
