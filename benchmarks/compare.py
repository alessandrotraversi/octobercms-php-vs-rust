"""Compares two full benchmark runs on the same machine (F11). Every cell's median requests per
second must be within 10% of the other run's; p50 and p99 changes beyond 10% are listed for
information (latency of saturated pods varies between runs more than throughput).

    python3 -I benchmarks/compare.py benchmarks/results/<date1>-k3d benchmarks/results/<date2>-k3d

Reads each folder's summary.json (written by report.py). Exit 1 when a cell's requests per second
differ by more than 10% or a cell is missing or invalid in one of the runs.
"""
import json
import sys
from pathlib import Path

TOLERANCE = 0.10
JUDGED = ("rps_median",)
REPORTED = ("p50_ms_median", "p99_ms_median")


def cells(directory):
    summary = json.loads((Path(directory) / "summary.json").read_text())
    return {(c["edition"], c["pods"], c["page"], c["concurrency"]): c for c in summary}


def main(first, second):
    a, b = cells(first), cells(second)
    failures, notes, compared = [], [], 0
    for key in sorted(set(a) | set(b)):
        ca, cb = a.get(key), b.get(key)
        for metric in JUDGED + REPORTED:
            va, vb = (ca or {}).get(metric), (cb or {}).get(metric)
            if va is None or vb is None:
                failures.append(f"{key} {metric}: missing or invalid in one run ({va} / {vb})")
                continue
            change = abs(vb - va) / va if va else float("inf")
            if metric in JUDGED:
                compared += 1
                if change > TOLERANCE:
                    failures.append(f"{key} {metric}: {va} -> {vb} ({change:.1%})")
            elif change > TOLERANCE:
                notes.append(f"info {key} {metric}: {va} -> {vb} ({change:.1%})")
    for line in failures + notes:
        print(line)
    print(f"{compared} req/s medians compared, {len(failures)} outside {TOLERANCE:.0%}; "
          f"{len(notes)} latency medians changed more than {TOLERANCE:.0%} (reported, not judged)")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1], sys.argv[2]))
