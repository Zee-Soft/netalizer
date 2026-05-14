#!/usr/bin/env python3
"""Download one rlog.zst per car platform from commaCarSegments.

Reads `database.json`, picks the first segment of each car, downloads
`rlog.zst` from huggingface, and writes it to
    <out-root>/<device>/<route>/<seg>/rlog.zst

Use `rlog_to_pcap.py --db database.json --out-root <out-root>` afterwards
to convert + place canonical <CAR>/... mirrors.

Usage:
    python fetch_segments.py --db data/comma-segments/database.json \
        --out-root data/comma-segments [--per-car 1] [--workers 16]
"""

from __future__ import annotations

import argparse
import json
import sys
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
from urllib.request import Request, urlopen

BASE = "https://huggingface.co/datasets/commaai/commaCarSegments/resolve/main/segments"


def fetch_one(car: str, seg_key: str, out_root: Path) -> tuple[str, str, int | str]:
    # seg_key is like "<device>/<route>/<seg>/s"
    parts = seg_key.split("/")
    if len(parts) < 4:
        return seg_key, "skip", "bad-key"
    device, route, seg = parts[0], parts[1], parts[2]
    dest_dir = out_root / car / device / route / seg
    dest = dest_dir / "rlog.zst"
    if dest.exists() and dest.stat().st_size > 0:
        return seg_key, "cached", dest.stat().st_size
    dest_dir.mkdir(parents=True, exist_ok=True)
    url = f"{BASE}/{device}/{route}/{seg}/rlog.zst"
    tmp = dest.with_suffix(".zst.part")
    try:
        req = Request(url, headers={"User-Agent": "netalizer-fetch/1.0"})
        with urlopen(req, timeout=60) as r, open(tmp, "wb") as out:
            while True:
                chunk = r.read(1 << 20)
                if not chunk:
                    break
                out.write(chunk)
        tmp.rename(dest)
        return seg_key, "ok", dest.stat().st_size
    except Exception as e:
        if tmp.exists():
            tmp.unlink()
        return seg_key, "err", repr(e)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--db", type=Path, required=True)
    ap.add_argument("--out-root", type=Path, required=True)
    ap.add_argument("--per-car", type=int, default=1, help="segments to fetch per platform")
    ap.add_argument("--workers", type=int, default=16)
    ap.add_argument("--limit-cars", type=int, default=None, help="optional cap on # of car platforms (for testing)")
    args = ap.parse_args(argv)

    raw = json.loads(args.db.read_text())
    targets: list[tuple[str, str]] = []  # (car, seg_key)
    cars = list(raw.items())
    if args.limit_cars:
        cars = cars[: args.limit_cars]
    for car, segs in cars:
        for s in segs[: args.per_car]:
            targets.append((car, s))
    print(f"will fetch {len(targets)} segments across {len(cars)} cars "
          f"(per_car={args.per_car}, workers={args.workers})")

    ok = cached = err = 0
    total_bytes = 0
    with ThreadPoolExecutor(max_workers=args.workers) as ex:
        futs = {ex.submit(fetch_one, car, sk, args.out_root): (car, sk) for car, sk in targets}
        for i, fut in enumerate(as_completed(futs), 1):
            car, sk = futs[fut]
            seg_key, status, info = fut.result()
            if status == "ok":
                ok += 1; total_bytes += int(info)
            elif status == "cached":
                cached += 1; total_bytes += int(info)
            else:
                err += 1
            tag = {"ok": "+", "cached": ".", "err": "!", "skip": "?"}.get(status, " ")
            print(f"  [{i:4d}/{len(targets)}] {tag} {car:32s} {seg_key}  {info}")

    print(f"\ndone: ok={ok} cached={cached} err={err}  "
          f"total={total_bytes/1e6:.1f} MB")
    return 0 if err == 0 else 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
