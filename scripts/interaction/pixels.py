"""Check the fixture's central canvas pixels independently of the Rust trace."""

import argparse
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median


def visible(effect, frame):
    # 128x128 ROI on the face, centered 24px above the crosshair at 1280x720.
    # Use the first fracture stage, not the hand animation or debris below.
    if effect == "place":
        return frame["brown"] > 12000
    if effect == "crack":
        return frame["brown"] > 12000 and frame["dark"] >= 180
    if effect == "gone":
        return frame["stone"] >= 4096
    if effect == "open":
        return frame["blue"] > 7000
    if effect == "close":
        # At 720p the upper 32 rows can be sky after removing the cube.
        # Require the stone face too before accepting that much blue.
        return frame["blue"] < 2000 or (
            frame["blue"] <= 128 * 32 and frame["stone"] >= 4096
        )
    raise ValueError(effect)


def compare(client, inventory_only=False):
    frames = defaultdict(list)
    with Path(str(client) + ".pixels.csv").open() as f:
        for row in csv.DictReader(f):
            frames[int(row["index"])].append({k: float(v) for k, v in row.items()})
    with client.with_suffix(".actions.csv").open() as f:
        for action in csv.DictReader(f):
            if action.get("failure"):
                continue
            index = int(action["index"])
            effect = action["effect"]
            if inventory_only and effect not in ("open", "close"):
                continue
            group = frames[index]
            # Require the transition to persist into the next sample. Never
            # constrain the detection time using the instrumented present time.
            match = next(
                (
                    i
                    for i in range(len(group) - 1)
                    if group[i]["begin_ms"] >= 0
                    and visible(effect, group[i])
                    and visible(effect, group[i + 1])
                ),
                None,
            )
            if not match or visible(effect, group[match - 1]):
                raise ValueError(
                    f"Missing baseline or change for {effect} at press {index}"
                )
            present = float(action["total"])
            start = group[match]["begin_ms"]
            end = group[match]["end_ms"]
            yield {
                "index": index,
                "effect": effect,
                "present_ms": present,
                "previous_sample_ms": group[match - 1]["begin_ms"],
                "sample_start_ms": start,
                "observed_ms": end,
                "delta_ms": end - present,
            }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("client", type=Path)
    parser.add_argument(
        "--inventory-only",
        action="store_true",
        help="Use only the pack overlay when light changes invalidate terrain colors",
    )
    args = parser.parse_args()
    client = args.client
    rows = list(compare(client, args.inventory_only))
    if not rows:
        parser.error("No verified transitions")
    with client.with_suffix(".observed.csv").open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)
    for name in ("place", "crack", "gone", "open", "close"):
        subset = [r for r in rows if r["effect"] == name]
        if subset:
            print(
                name,
                len(subset),
                {
                    k: median(r[k] for r in subset)
                    for k in ("present_ms", "observed_ms", "delta_ms")
                },
            )
