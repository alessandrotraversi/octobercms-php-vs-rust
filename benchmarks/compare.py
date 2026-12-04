"""Compares two full benchmark runs on the same machine (F11): every cell's median requests per
second, p50 and p99 must be within 10% of the other run's.

    python3 -I benchmarks/compare.py benchmarks/results/<date1>-k3d benchmarks/results/<date2>-k3d

Reads each folder's summary.json (written by report.py). Exit 1 when a cell differs by more than
10% or is missing or invalid in one of the runs.
"""
import json
import sys
from pathlib import Path

TOLERANCE = 0.10
METRICS = ("rps_median", "p50_ms_median", "p99_ms_median")


def cells(directory):
    summary = json.loads((Path(directory) / "summary.json").read_text())
    return {(c["edition"], c["pods"], c["page"], c["concurrency"]): c for c in summary}


def main(first, second):
    a, b = cells(first), cells(second)
    failures, compared = [], 0
    for key in sorted(set(a) | set(b)):
        ca, cb = a.get(key), b.get(key)
        for metric in METRICS:
            va, vb = (ca or {}).get(metric), (cb or {}).get(metric)
            if va is None or vb is None:
                failures.append(f"{key} {metric}: missing or invalid in one run ({va} / {vb})")
                continue
            compared += 1
            change = abs(vb - va) / va if va else float("inf")
            if change > TOLERANCE:
                failures.append(f"{key} {metric}: {va} -> {vb} ({change:.1%})")
    for line in failures:
        print(line)
    print(f"{compared} medians compared, {len(failures)} outside {TOLERANCE:.0%}")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1], sys.argv[2]))
