#!/usr/bin/env python3
"""Convert a comma.ai `rlog.zst` log to CAN-bus-friendly file formats.

For each input log, writes a `rlog.pcap` (LINKTYPE_CAN_SOCKETCAN, one record
per CAN frame) next to the input. With `--jsonl`, also writes a verbose
`rlog.jsonl` (one CAN frame per line; ~4× the pcap size).

Usage:
    python rlog_to_pcap.py path/to/rlog.zst [more.zst ...]
    python rlog_to_pcap.py --jsonl path/to/rlog.zst

Requires (already pinned in this venv): zstandard, pycapnp.
"""

from __future__ import annotations

import argparse
import json
import os
import struct
import sys
from pathlib import Path

import capnp  # type: ignore
import zstandard as zstd  # type: ignore

# Disable capnp magic; load schemas explicitly so paths resolve.
capnp.remove_import_hook()

SCHEMA_DIR = Path(__file__).resolve().parent / "schemas"
log_capnp = capnp.load(str(SCHEMA_DIR / "log.capnp"), imports=[str(SCHEMA_DIR)])

# libpcap constants
LINKTYPE_CAN_SOCKETCAN = 227
PCAP_MAGIC_NANO = 0xA1B23C4D  # native-endian, nanosecond timestamps

# SocketCAN frame flags
CAN_EFF_FLAG = 0x80000000  # extended frame format (29-bit ID)


def write_pcap_header(out, link_type: int = LINKTYPE_CAN_SOCKETCAN) -> None:
    """Write a 24-byte pcap global header (nanosecond timestamps)."""
    out.write(struct.pack(
        "<IHHIIII",
        PCAP_MAGIC_NANO,
        2, 4,            # version major/minor
        0, 0,            # thiszone, sigfigs
        72,              # snaplen (enough for CAN-FD)
        link_type,
    ))


def encode_socketcan_frame(address: int, data: bytes, extended: bool) -> bytes:
    """Encode a classic SocketCAN frame (16 bytes). Truncates / pads data to 8."""
    can_id = address & 0x1FFFFFFF
    if extended or address > 0x7FF:
        can_id |= CAN_EFF_FLAG
    payload = data[:8]
    dlc = len(payload)
    payload = payload.ljust(8, b"\x00")
    # can_id is big-endian for LINKTYPE_CAN_SOCKETCAN (227).
    return struct.pack(">I", can_id) + bytes([dlc, 0, 0, 0]) + payload


def write_pcap_record(out, ts_nanos: int, frame: bytes) -> None:
    ts_sec, ts_sub = divmod(ts_nanos, 1_000_000_000)
    out.write(struct.pack("<IIII", ts_sec, ts_sub, len(frame), len(frame)))
    out.write(frame)


def iter_events(path: Path):
    """Yield decoded cereal Events from an rlog.zst file."""
    dctx = zstd.ZstdDecompressor()
    with open(path, "rb") as fh:
        decompressed = dctx.stream_reader(fh).read()
    # `read_multiple_bytes` walks a sequence of framed capnp messages in memory.
    for event in log_capnp.Event.read_multiple_bytes(decompressed):
        yield event


def convert(path: Path, *, emit_jsonl: bool = False) -> tuple[int, int]:
    """Convert one rlog.zst → pcap (+ optional jsonl). Returns (events_seen, can_frames)."""
    pcap_path = path.with_suffix(".pcap")
    jsonl_path = path.with_suffix(".jsonl")

    events_seen = 0
    can_frames = 0
    over_8 = 0

    json_out = open(jsonl_path, "w") if emit_jsonl else None
    try:
        with open(pcap_path, "wb") as pcap_out:
            write_pcap_header(pcap_out)
            for event in iter_events(path):
                events_seen += 1
                try:
                    which = event.which()
                except Exception:
                    continue
                if which != "can":
                    continue
                ts_nanos = int(event.logMonoTime)
                for can in event.can:
                    addr = int(can.address)
                    data = bytes(can.dat)
                    src = int(can.src)
                    if len(data) > 8:
                        over_8 += 1
                    frame = encode_socketcan_frame(addr, data, extended=False)
                    write_pcap_record(pcap_out, ts_nanos, frame)
                    if json_out is not None:
                        json_out.write(json.dumps({
                            "ts_nanos": ts_nanos,
                            "bus": src,
                            "address": addr,
                            "address_hex": f"0x{addr:X}",
                            "len": len(data),
                            "data_hex": data.hex(),
                        }) + "\n")
                    can_frames += 1
    finally:
        if json_out is not None:
            json_out.close()

    print(
        f"  {path.parent}: events={events_seen}  can_frames={can_frames}"
        + (f"  (truncated {over_8} frames > 8 bytes)" if over_8 else ""),
        flush=True,
    )
    return events_seen, can_frames




def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("inputs", nargs="+", help="rlog.zst file(s)")
    ap.add_argument("--jsonl", action="store_true",
                    help="Also emit a verbose <name>.jsonl alongside the pcap (large; ~4× the pcap).")
    args = ap.parse_args(argv)

    for arg in args.inputs:
        p = Path(arg)
        if not p.is_file():
            print(f"skip (not a file): {p}", file=sys.stderr)
            continue
        convert(p, emit_jsonl=args.jsonl)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
