#!/usr/bin/env bash
# =============================================================================
# device-ledger.sh  —  query the local "flashed-devices.jsonl" ledger.
#
# Every successful run of flash-pi-headless.sh appends one JSON Lines row
# describing the device that was just flashed (serial, hostname, AP SSID,
# timestamp, operator, host). This script is the read side.
#
# Usage:
#   ./device-ledger.sh ls                       # tabular listing
#   ./device-ledger.sh json                     # raw JSONL (pipe to jq)
#   ./device-ledger.sh get <serial>             # show one row
#   ./device-ledger.sh grep <pattern>           # any field matches pattern
#   ./device-ledger.sh count                    # row count
#   ./device-ledger.sh path                     # print ledger path and exit
#
# Override the ledger path with NETALIZER_LEDGER=... (must match what
# flash-pi-headless.sh wrote to).
# =============================================================================

set -euo pipefail

: "${NETALIZER_LEDGER:=$(cd "$(dirname "$0")" && pwd)/flashed-devices.jsonl}"

cmd=${1:-ls}
shift || true

ensure_ledger() {
    if [[ ! -f $NETALIZER_LEDGER ]]; then
        printf 'ledger is empty (%s does not exist yet)\n' "$NETALIZER_LEDGER" >&2
        exit 1
    fi
}

case "$cmd" in
    path)
        echo "$NETALIZER_LEDGER"
        ;;
    count)
        ensure_ledger
        wc -l <"$NETALIZER_LEDGER" | tr -d ' '
        ;;
    json)
        ensure_ledger
        cat "$NETALIZER_LEDGER"
        ;;
    ls|list)
        ensure_ledger
        python3 - "$NETALIZER_LEDGER" <<'PY'
import json, sys
path = sys.argv[1]
rows = []
with open(path, encoding="utf-8") as f:
    for line in f:
        line = line.strip()
        if not line:
            continue
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError:
            pass
if not rows:
    print("(no entries)")
    sys.exit(0)
cols = ["serial", "hostname", "ap_ssid", "wifi_ssid", "flashed_at", "flashed_by"]
widths = {c: max(len(c), *(len(str(r.get(c) or "")) for r in rows)) for c in cols}
print("  ".join(c.ljust(widths[c]) for c in cols))
print("  ".join("-" * widths[c] for c in cols))
for r in rows:
    print("  ".join(str(r.get(c) or "").ljust(widths[c]) for c in cols))
PY
        ;;
    get)
        ensure_ledger
        [[ $# -ge 1 ]] || { echo "usage: $0 get <serial>" >&2; exit 1; }
        serial=$1
        python3 - "$NETALIZER_LEDGER" "$serial" <<'PY'
import json, sys
path, target = sys.argv[1], sys.argv[2]
found = False
with open(path, encoding="utf-8") as f:
    for line in f:
        line = line.strip()
        if not line:
            continue
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if row.get("serial") == target:
            print(json.dumps(row, indent=2))
            found = True
sys.exit(0 if found else 1)
PY
        ;;
    grep)
        ensure_ledger
        [[ $# -ge 1 ]] || { echo "usage: $0 grep <pattern>" >&2; exit 1; }
        grep -i -- "$1" "$NETALIZER_LEDGER" || exit 1
        ;;
    -h|--help|help)
        sed -n '2,18p' "$0"
        ;;
    *)
        printf 'unknown command: %s\n' "$cmd" >&2
        sed -n '2,18p' "$0" >&2
        exit 2
        ;;
esac
