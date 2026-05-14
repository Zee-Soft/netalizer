#!/usr/bin/env bash
# =============================================================================
# flash-pi-provisioned.sh  —  thin wrapper around flash-pi-headless.sh that
# pulls the device's identity (serial + Wi-Fi AP password) from the
# netalizer-provisioning service.
#
# Lifecycle:
#
#     POST /provisioning/reserve              -> get serial + password + token
#     ./flash-pi-headless.sh                   -> burn + customise SD card
#       success: POST /provisioning/reservations/<serial>/commit
#       failure / interrupt: POST /provisioning/reservations/<serial>/release
#
# This means an aborted burn (Ctrl-C, bad SD card, etc.) returns the slot to
# the pool instead of leaking a serial label that never reached a real device.
# (The numeric counter still moves forward — released serials are NOT reused —
# but the ledger gets an explicit `released` row so audits balance.)
#
# All the usual flash-pi-headless.sh env vars still work; this script only
# *fills in* NETALIZER_SERIAL, AP_SSID, and AP_PASSWORD if they're empty.
#
# Required env:
#   PROVISIONING_URL   Base URL of the provisioning service
#                      (e.g. http://provisioning.local:9100)
#
# Optional env:
#   PROVISIONING_OPERATOR   Tag the reservation with an operator id
#                           (default: $USER)
#   PROVISIONING_NOTE       Free-form note attached to the ledger rows
#   PROVISIONING_TTL_SECS   Override the reservation TTL
#   ...plus everything flash-pi-headless.sh accepts (BURN_DEVICE, PI_*, etc.)
#
# This script does not read any .env file itself — that is the Makefile's job
# (`make flash-provisioned`). Pass values via env vars, the Makefile, or your
# shell.
# =============================================================================

set -euo pipefail

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
FLASH_SCRIPT="$SCRIPT_DIR/flash-pi-headless.sh"

err()  { printf "error: %s\n" "$*" >&2; exit 1; }
info() { printf "[*] %s\n" "$*"; }

[[ -x $FLASH_SCRIPT ]] || err "missing or non-executable $FLASH_SCRIPT"
command -v curl    >/dev/null || err "curl is required"
command -v python3 >/dev/null || err "python3 is required (used to parse JSON)"

: "${PROVISIONING_URL:?set PROVISIONING_URL=http://host:9100}"
: "${PROVISIONING_OPERATOR:=${USER:-unknown}}"
: "${PROVISIONING_NOTE:=}"
: "${PROVISIONING_TTL_SECS:=}"

# Refuse to overwrite a manually-set serial; that defeats the point.
[[ -z ${NETALIZER_SERIAL:-} ]] \
    || err "NETALIZER_SERIAL is already set ($NETALIZER_SERIAL); use flash-pi-headless.sh directly"

# urlencode via python3, no extra deps.
urlencode() {
    python3 -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=""))' "$1"
}

# -----------------------------------------------------------------------------
# 1. Reserve a serial number from the provisioning service
# -----------------------------------------------------------------------------
RESERVE_URL="$PROVISIONING_URL/provisioning/reserve?operator=$(urlencode "$PROVISIONING_OPERATOR")"
[[ -n $PROVISIONING_NOTE     ]] && RESERVE_URL+="&note=$(urlencode "$PROVISIONING_NOTE")"
[[ -n $PROVISIONING_TTL_SECS ]] && RESERVE_URL+="&ttl_secs=$PROVISIONING_TTL_SECS"

info "Reserving a device serial from $PROVISIONING_URL"
RESERVE_JSON=$(curl -fsS -X POST -H 'Accept: application/json' "$RESERVE_URL") \
    || err "reservation request failed (is the provisioning service reachable at $PROVISIONING_URL ?)"

# Parse the response into shell variables.
read -r SERIAL WIFI_SSID WIFI_PASSWORD RES_TOKEN EXPIRES <<EOF
$(printf '%s' "$RESERVE_JSON" | python3 -c '
import json, sys
d = json.load(sys.stdin)
print(d["agentId"], d["wifiSsid"], d["wifiPassword"], d["reservationToken"], d["expiresAt"])
')
EOF

[[ -n $SERIAL && -n $RES_TOKEN ]] || err "malformed reservation response: $RESERVE_JSON"
info "Reserved serial=$SERIAL (token expires $EXPIRES)"

# -----------------------------------------------------------------------------
# 2. On any non-success exit, release the reservation back to the pool.
# -----------------------------------------------------------------------------
RESERVATION_RESOLVED=0
release_on_failure() {
    local rc=$?
    if (( RESERVATION_RESOLVED == 0 )); then
        info "Releasing reservation $SERIAL (exit code $rc)"
        local body
        body=$(python3 -c 'import json,sys; json.dump({"token":sys.argv[1],"operator":sys.argv[2],"note":sys.argv[3] or None},sys.stdout)' \
            "$RES_TOKEN" "$PROVISIONING_OPERATOR" "${PROVISIONING_NOTE:-flash failed}")
        curl -fsS -X POST -H 'Content-Type: application/json' \
            --data "$body" \
            "$PROVISIONING_URL/provisioning/reservations/$(urlencode "$SERIAL")/release" \
            >/dev/null 2>&1 \
            || info "(release call failed; sweeper will reclaim it after TTL)"
    fi
    exit "$rc"
}
trap release_on_failure EXIT INT TERM

# -----------------------------------------------------------------------------
# 3. Hand off to the existing flash script with identity pre-filled.
# -----------------------------------------------------------------------------
export NETALIZER_SERIAL="$SERIAL"
export AP_SSID="${AP_SSID:-$WIFI_SSID}"
export AP_PASSWORD="${AP_PASSWORD:-$WIFI_PASSWORD}"

info "Running $FLASH_SCRIPT for $SERIAL"
"$FLASH_SCRIPT" "$@"

# -----------------------------------------------------------------------------
# 4. Commit the reservation (clears the trap so it doesn't release).
# -----------------------------------------------------------------------------
RESERVATION_RESOLVED=1
trap - EXIT INT TERM

info "Committing reservation $SERIAL"
COMMIT_BODY=$(python3 -c 'import json,sys; json.dump({"token":sys.argv[1],"operator":sys.argv[2],"note":sys.argv[3] or None},sys.stdout)' \
    "$RES_TOKEN" "$PROVISIONING_OPERATOR" "${PROVISIONING_NOTE:-}")
curl -fsS -X POST -H 'Content-Type: application/json' \
    --data "$COMMIT_BODY" \
    "$PROVISIONING_URL/provisioning/reservations/$(urlencode "$SERIAL")/commit" \
    >/dev/null \
    || err "commit failed — the device is flashed but the ledger is not closed; run: curl -X POST -d '{\"token\":\"$RES_TOKEN\"}' $PROVISIONING_URL/provisioning/reservations/$SERIAL/commit"

info "Done. $SERIAL is now permanently allocated."
