"""Run the authoritative simulation probes and write an offline, searchable report."""

import argparse
import csv
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
from collections import Counter, defaultdict

import reference

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CATALOG = ROOT / "docs/v1/reference"
OUTPUT = ROOT / "target/validation/report"


def collect(lines):
    cases = defaultdict(dict)
    for line in lines:
        # libtest can put the test name before the first observation.
        _, sep, content = line.partition("RC_CASE ")
        if not sep:
            continue
        row = json.loads(content)
        group, key = row["group"], row["case"]
        if key in cases[group]:
            raise ValueError(f"duplicate case {group}/{key}")
        cases[group][key] = row["facts"]
    return dict(cases)


def simulate():
    cmd = [
        "cargo", "test", "--locked", "--profile", "desktop", "-p",
        "rustcraft-survival", "--lib", "validation::", "--",
        "--nocapture", "--test-threads=1",
    ]
    run = subprocess.run(
        cmd, cwd=ROOT, env={**os.environ, "RUSTCRAFT_REPORT": "1"},
        stdout=subprocess.PIPE, encoding="utf8", errors="replace",
    )
    lines = run.stdout.splitlines()
    if run.returncode:
        for line in lines:
            if "RC_CASE " not in line:
                print(line, file=sys.stderr)
        raise SystemExit(run.returncode)
    return collect(lines)


def rows(path):
    with path.open(encoding="utf8", newline="") as source:
        yield from csv.DictReader(source)


def require(label, actual, expected):
    actual, expected = Counter(actual), Counter(expected)
    if actual != expected:
        raise ValueError(
            f"{label} coverage changed. Missing {list((expected-actual).elements())[:12]}, "
            f"extra {list((actual-expected).elements())[:12]}"
        )


def validate(cases):
    registry = cases["registry"]["live"]
    require("serving", cases["serving"].keys(), map(str, range(1, 7)))
    for group in ("state", "harvest", "piston"):
        require(group, cases[group].keys(), map(str, range(registry["states"])))
    for key, state in cases["state"].items():
        for group in ("harvest", "piston"):
            if any(cases[group][key][k] != state[k] for k in ("name", "material")):
                raise ValueError(f"{group}/{key} is for a different material")

    items = [*rows(CATALOG / "content.csv"), *rows(ROOT / "survival/content.csv")]
    require("items", cases["item"].keys(), (row["id"] for row in items))
    require("fuel", cases["fuel"].keys(), (row["id"] for row in items if int(row["fuel_ticks"])))
    require("materials", (s["material"] for s in cases["state"].values() if s["base"]),
            [0] + [int(row["id"]) for row in items if row["block_key"]])
    require("craft", cases["craft"].keys(), map(str, range(registry["recipes"])))
    recipes = [*rows(CATALOG / "recipes.csv"), *rows(ROOT / "survival/recipes.csv")]
    require("smelt", cases["smelt"].keys(),
            (r["input_id_meta_count"].split(":")[0] for r in recipes if r["type"] == "furnace"))
    if len(recipes) != registry["recipes"] + registry["smelting"] or len(items) != registry["items"]:
        raise ValueError("registry and checked-in content sizes disagree")

    species = [int(r["id"]) for r in rows(CATALOG / "world-registry.csv")
               if r["registry"] == "entity" and r["launch_role"] == "reachable mob type"]
    encounter = [entry["entity"] for entry in cases["encounter"].values()]
    for group in ("mob", "loot", "health"):
        require(group, [s["entity"] for s in cases[group].values()] + encounter, species)
    for name, facts in cases["mob"].items():
        if any(cases[group][name]["entity"] != facts["entity"] for group in ("loot", "health")):
            raise ValueError(f"species mismatch for {name}")

    inputs = (28, 55, 69, 70, 72, 76, 77, 93)
    outputs = (23, 25, 27, 29, 33, 46, 55, 64, 71, 93, 96, 107, 123)
    require("circuit", ((row["source"], row["receiver"], row["direction"])
                        for row in cases["circuit"].values()),
            ((a, b, d) for a in inputs for b in outputs for d in ("east", "west", "north", "south")))
    horizontal = ([1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1])
    require("repeater", cases["repeater"].keys(),
            (f"{axis}/{setting}" for axis in horizontal for setting in (1, 2, 3, 4)))
    require("stroke", cases["stroke"].keys(),
            (f"{axis}/{size}" for axis in (*horizontal, [0, 1, 0], [0, -1, 0])
             for size in (1, 12, 13)))
    require("inverter", (row["source"] for row in cases["inverter"].values()), inputs)
    plates = ("StonePlate", "WoodPlate", "DetectorRail")
    require("contact", cases["contact"].keys(),
            (f"{plate}/{actor}" for plate in plates
             for actor in ("player", "sheep", "calf", "pickup", "egg")))
    require("release", cases["release"].keys(),
            (f"{plate}/{tick}" for plate in plates for tick in (0, 19, 20, 21, 39, 40)))
    require("line", cases["line"].keys(), ("PoweredRail", "RedstoneWire"))


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def write_report(data):
    payload = json.dumps(data, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    template = (HERE / "report.html").read_text(encoding="utf8")
    # The optional reference database is input data. Never interpret it as markup.
    html = template.replace("/*REPORT_DATA*/", payload.replace("<", r"\u003c"))
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for name, text in [("report.json", payload), ("index.html", html)]:
        path = OUTPUT / name
        temporary = path.with_suffix(".tmp")
        temporary.write_text(text, encoding="utf8")
        temporary.replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--graph", type=Path, help="optional read-only local SQLite knowledge graph")
    parser.add_argument("--reviews", type=Path, help="optional revision-pinned local assertions")
    parser.add_argument("--strict", action="store_true", help="fail on differences and stale reviews")
    args = parser.parse_args()
    if (args.reviews or args.strict) and not args.graph:
        parser.error("--reviews and --strict require --graph")

    cases = simulate()
    validate(cases)
    registry = cases.pop("registry")["live"]
    data = {
        "schema": 1, "registry": registry, "commit": git("rev-parse", "HEAD"),
        "modified": bool(git("status", "--porcelain", "--untracked-files=normal")),
        "cases": cases, "checks": [], "reference": None,
    }
    if args.graph:
        data["reference"], data["checks"] = reference.compare(cases, args.graph, args.reviews)

    write_report(data)
    print(f"RustCraft {registry['version']} · {sum(map(len, cases.values()))} cases")
    print("  ".join(f"{k} {len(v)}" for k, v in sorted(cases.items())))
    counts = Counter(c["status"] for c in data["checks"])
    if args.graph:
        print("Reference measurements · " + "  ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    else:
        print("Simulation only. Supply --graph to compare local references.")
    print(OUTPUT / "index.html")
    if args.strict and (counts["different"] or counts["stale"]):
        raise SystemExit(1)


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, ValueError, sqlite3.Error) as error:
        sys.exit(f"Validation stopped — {error}")
