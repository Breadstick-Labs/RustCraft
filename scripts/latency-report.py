"""Summarize RustCraft latency example CSV files using only the Python standard library."""
import argparse
import csv
from collections import Counter
from math import ceil
from pathlib import Path


def percentile(values, percent):
    if not values:
        return "-"
    ordered = sorted(values)
    return f"{ordered[ceil(percent * len(ordered) / 100) - 1] / 1000:.1f}"


def load(path, expected):
    with path.open(encoding="utf-8-sig", newline="") as source:
        rows = list(csv.DictReader(source))
    if len(rows) < 50 or (len(rows) - 40) % 10 or (
        expected and len(rows) != 40 + expected
    ):
        raise ValueError(f"{path}: unexpected length ({len(rows)} rows with warmup)")
    if any(int(row["seq"]) != i or None in row.values() for i, row in enumerate(rows)):
        raise ValueError(f"{path}: incomplete or out-of-order samples")
    return rows


def report(path, rows, ticks):
    actions = []
    missed = 0
    by_depth = {}
    # Confirm a change in state, not just the next packet. Stop at the next
    # command to avoid assigning a later action to a missing transition.
    for i in range(40, len(rows), 5):
        row = rows[i]
        if ticks is not None and int(row["tick"]) not in ticks:
            continue
        action = row["action"]
        # A batch ends at the command. Earlier movement requests in that
        # same response also carry the new station, so compare distinct views.
        previous = i - 1
        while previous >= 0 and rows[previous]["reply_us"] == row["reply_us"]:
            previous -= 1
        if action not in ("open", "close") or previous < 0 or rows[previous]["station"] == action:
            missed += 1
            continue
        result = next((r for r in rows[i:i + 5] if r["station"] == action), None)
        if result is None:
            missed += 1
            continue
        elapsed = int(result["reply_us"]) - int(row["send_us"])
        by_depth.setdefault(int(row["depth_at_send"]), []).append(elapsed)
        actions.append(elapsed)
    rows = [r for r in rows[40:] if ticks is None or int(r["tick"]) in ticks]
    rtts = [int(r["quic_rtt_us"]) for r in rows if r["quic_rtt_us"]]
    gaps = [int(r["gap_us"]) for r in rows]
    peers = Counter(r["peers"] for r in rows)
    depth = " ".join(f"{n}:{percentile(v, 50)}({len(v)})" for n, v in sorted(by_depth.items()))
    print(path.stem, len(actions), missed, percentile(actions, 50), percentile(actions, 95),
          percentile(actions, 100), percentile(rtts, 50), percentile(gaps, 95),
          sum(int(r["tick_delta"]) > 1 for r in rows), ",".join(sorted(peers)), depth,
          sep="\t")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--expect", type=int, help="Expected frame count excluding 40 warmup frames")
    parser.add_argument("--paired-peers", type=int,
                        help="Compare simultaneous runs using only shared ticks with this many visible peers")
    args = parser.parse_args()
    runs = [load(path, args.expect) for path in args.files]
    ticks = None
    if args.paired_peers is not None:
        if len(runs) != 2:
            parser.error("Pass two concurrent captures from the same server")
        pairs = [{int(r["tick"]): int(r["elapsed_us"]) for r in rows[40:]
                  if int(r["peers"]) == args.paired_peers} for rows in runs]
        ticks = pairs[0].keys() & pairs[1].keys()
        if not ticks:
            parser.error("No matching server ticks")
        delta = [pairs[1][t] - pairs[0][t] for t in ticks]
        print(f"{len(ticks)} shared ticks, median reply delay difference (second minus first) "
              f"{percentile(delta, 50)} ms")
    print("run\tok\tmiss\tp50_ms\tp95_ms\tmax_ms\trtt50\tgap95\ttick_gaps\tpeers\tdepth:p50_ms(n)")
    for file, rows in zip(args.files, runs):
        report(file, rows, ticks)
