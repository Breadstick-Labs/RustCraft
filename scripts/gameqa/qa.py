"""Run targeted survival checks or compare two existing Studio exports."""

import argparse
from collections import Counter
from contextlib import redirect_stderr
import hashlib
import os
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

if __package__:
    from . import probes
else:
    import probes

# probes loads the repo's validation scripts from this checkout.
import item_report
import reference


def encode(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False)


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("x", encoding="utf8") as out:
        out.write(encode(data) + "\n")


def source():
    git = probes.validation.git
    return dict(commit=git("rev-parse", "HEAD"), dirty=bool(git("status", "--porcelain")))


def digest(data):
    return hashlib.sha256(encode(data).encode()).hexdigest()


def read_baseline(path, profile):
    data = reference.decode(path.read_text(encoding="utf8"))
    checksum = data.pop("sha256")
    if type(data["format"]) is not int or data["format"] != 1 or data["profile"] != profile:
        raise ValueError(f"expected format 1 {profile} baseline")
    if checksum != digest(data) or not data["cases"]["registry"]["live"]["version"]:
        raise ValueError("incomplete or modified baseline")
    return data


def fields(before, after, path=()):
    """JSON path components retain array indices and keys containing slashes."""
    if isinstance(before, list) and isinstance(after, list):
        before, after = dict(enumerate(before)), dict(enumerate(after))
    if not isinstance(before, dict) or not isinstance(after, dict):
        if type(before) is not type(after) or before != after:
            yield dict(status="changed", field=path, before=before, after=after)
        return
    for key in sorted(before.keys() | after.keys()):
        child = (*path, key)
        if key not in before:
            yield dict(status="added", field=child, after=after[key])
        elif key not in after:
            yield dict(status="removed", field=child, before=before[key])
        else:
            yield from fields(before[key], after[key], child)


def differences(before, after):
    for group in sorted(before.keys() | after.keys()):
        old, new = before.get(group, {}), after.get(group, {})
        for key in sorted(old.keys() | new.keys()):
            row = dict(group=group, key=key)
            if key not in old:
                yield dict(row, status="added", after=new[key])
            elif key not in new:
                yield dict(row, status="removed", before=old[key])
            else:
                for change in fields(old[key], new[key]):
                    # Show release bumps in the two source records.
                    if (group, key, change["field"]) != ("registry", "live", ("version",)):
                        yield dict(row, **change)


def simulate(profile):
    if profile != "full":
        return probes.run(profile)
    # The full validator prints logs and Cargo inherits stderr directly.
    # Isolate both in this single-threaded CLI and restore fd 2 on all exits.
    with tempfile.TemporaryFile(mode="w+", encoding="utf8") as log, redirect_stderr(log):
        saved = os.dup(2)
        try:
            os.dup2(log.fileno(), 2)
            return probes.run(profile)
        except probes.validation.ProbeFailure as error:
            names = ", ".join(error.failures[:3]) or "see scripts/validation/run.py"
            raise RuntimeError(f"full simulation failed in {names}") from error
        finally:
            os.dup2(saved, 2)
            os.close(saved)


def check(args):
    baseline = read_baseline(args.baseline, args.profile) if args.baseline else None
    origin = source()
    cases = simulate(args.profile)
    if source() != origin:
        raise ValueError("checkout changed during the probe, rerun on a stable checkout")
    origin["version"] = cases["registry"]["live"]["version"]
    if args.save:
        data = dict(format=1, profile=args.profile, source=origin, cases=cases)
        save(args.save, dict(data, sha256=digest(data)))
    summary = dict(profile=args.profile, source=origin, groups={k: len(v) for k, v in cases.items()})
    if baseline:
        summary["baseline"] = baseline["source"]
        return summary, list(differences(baseline["cases"], cases))
    return summary, []


def export(folder):
    # Reject ambiguous metadata before reusing Studio's sheet, count, tile and pane checks.
    reference.decode((folder / "catalog.json").read_text(encoding="utf8"))
    data = item_report.read_export(folder, folder)
    if type(data["format"]) is not int or any(type(n) is not int for n in data["counts"].values()):
        raise ValueError("invalid Studio format or count")
    for group in item_report.GROUPS:
        for key, row in data[group].items():
            if any(str(int(part)) != part for part in key.split(":")):
                raise ValueError(f"noncanonical Studio key {group}/{key}")
            if not isinstance(row["name"], str) or not row["name"].strip():
                raise ValueError(f"missing name for {group}/{key}")
            if group == "states":
                if type(row["item_id"]) is not int or row["item_id"] < 0:
                    raise ValueError(f"invalid item ID for {group}/{key}")
            elif type(row["creative"]) is not bool or type(row["hand_pixels"]) is not int:
                raise ValueError(f"invalid flag or hand coverage for {group}/{key}")
    for key in ("look", "adapter", "backend", "version"):
        if not isinstance(data.get(key), str) or not data[key].strip():
            raise ValueError(f"missing Studio {key}")
    if data["look"] not in ("classic", "storybook"):
        raise ValueError("unknown Studio look")
    for atlas in ("terrain", "sprites", "variants"):
        key = atlas + "_sha256"
        if (atlas != "variants" or key in data) and not re.fullmatch("[0-9a-f]{64}", data[key]):
            raise ValueError(f"invalid {key}")
    return data


def studio(args):
    if args.baseline.samefile(args.candidate):
        raise ValueError("choose two separate Studio exports")
    old, new = export(args.baseline), export(args.candidate)
    for key in ("look", "adapter", "backend"):
        if old[key] != new[key]:
            raise ValueError(f"incompatible Studio {key}")
    if (old["counts"].keys() != new["counts"].keys()
            or any((key in next(iter(old["items"].values()))) != (key in next(iter(new["items"].values())))
                   for key in ("grip_pixels", "grip_sha256"))
            or ("tile_sha256" in old) != ("tile_sha256" in new)):
        raise ValueError("incompatible Studio catalog coverage")
    changes = []
    for atlas in ("terrain", "sprites", "variants"):
        key = atlas + "_sha256"
        if old.get(key) != new.get(key):
            changes.append(dict(group="atlas", key=atlas, status="changed"))
    for entry in item_report.compare(new, old):
        status = entry["status"].lower()
        panes = set(entry["panes"])
        a, b = entry["old"], entry["new"]
        if a and b and a.get("hand_pixels") != b.get("hand_pixels"):
            panes.add("hand")
        for side, row in (("baseline", a), ("candidate", b)):
            if row and row.get("hand_pixels") == 0:
                panes.add(f"{side} blank hand")
            if row:
                panes.update(f"{side} blank {ratio}" for ratio, n in row.get("grip_pixels", {}).items() if not n)
        if status != "unchanged" or panes:
            changes.append(dict(group=entry["group"], key=entry["key"], panes=sorted(panes),
                                status="changed" if status == "unchanged" else status))
    return dict(profile="studio", groups=new["counts"], baseline=old["version"],
                source=new["version"], look=new["look"]), changes


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__,
                                     epilog="Exit 0 clean, 1 differences, 2 invalid or failed check.")
    commands = parser.add_subparsers(required=True)
    run = commands.add_parser("check", help="run one local profile (full is exhaustive)")
    run.set_defaults(action=check)
    run.add_argument("profile", choices=probes.PROFILES)
    mode = run.add_mutually_exclusive_group()
    mode.add_argument("--save", type=Path, metavar="NEW_JSON")
    mode.add_argument("--baseline", type=Path, metavar="JSON")
    diff = commands.add_parser("studio", help="compare two Studio catalog folders offline")
    diff.set_defaults(action=studio)
    diff.add_argument("baseline", type=Path)
    diff.add_argument("candidate", type=Path)
    for command in (run, diff):
        command.add_argument("--report", type=Path, metavar="NEW_JSON")
    args = parser.parse_args(argv)
    try:
        outputs = [p.resolve() for p in (getattr(args, "save", None), args.report) if p]
        if len(set(outputs)) != len(outputs) or any(p.exists() for p in outputs):
            raise ValueError("choose distinct new output files")
        summary, changes = args.action(args)
        summary.update(ok=not changes, counts=dict(Counter(c["status"] for c in changes)))
        report = args.report
        large = len(encode(summary)) > 1200
        if (changes or large) and not report:
            root = probes.validation.ROOT / "target/gameqa"
            root.mkdir(parents=True, exist_ok=True)
            report = Path(tempfile.mkdtemp(dir=root)) / "report.json"
        if report:
            save(report, dict(summary, format=1, changes=changes))
            summary["report"] = str(report)
        if changes:
            summary["examples"] = [{k: v for k, v in c.items() if k not in ("before", "after")}
                                   for c in changes[:3]]
        if len(encode(summary)) > 1800:
            summary = dict(ok=not changes, counts=summary["counts"], report=str(report),
                           profile=summary["profile"], groups=len(summary["groups"]))
        print(encode(summary))
        return int(bool(changes))
    except (ValueError, KeyError, TypeError, AttributeError, IndexError, OSError, RuntimeError,
            struct.error, subprocess.SubprocessError) as error:
        print(encode(dict(ok=False, error=str(error)[:320])))
        return 2


if __name__ == "__main__":
    sys.exit(main())
