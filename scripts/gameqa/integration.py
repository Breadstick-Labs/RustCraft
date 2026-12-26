"""Opt-in player journeys on the local Rust simulation and a freshly built WebGPU client."""

import argparse
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import threading

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SITE = ROOT / "site"
GPU = ROOT / ".agents/skills/software-factory/scripts/gpu.mjs"
JOURNEYS = {
    "field_to_baked_potato",
    "cowherd_to_milk_cure",
    "food::wild_berries_regrow_after_reload",
    "food::smoker_hoppers_return_the_bucket_and_each_serving_once",
    "food::last_water_recaptures_a_patterned_fish_after_reload",
    "food::meals::last_slice_then_honey_with_a_full_pack",
    "food::meals::pocket_pies_through_release_and_restart",
    "food::meals::golden_apple_protects_against_a_crafted_stew",
    "food::sprint_changes_recovery_after_reload",
    "food::rod_wear_and_ranks_across_hotbar_transfers",
    "food::casting_to_smoked_salmon",
    "food::copper_hoe_to_attached_gourds",
    "harvest::trial_meal_survives_restart_without_duplicate_payout",
    "harvest::cleric_keeps_food_trade_after_redstone_sells_out",
    "harvest::fortune_distinguishes_mature_harvests_from_seed_drops",
    "harvest::bamboo_beds_and_berry_soils_survive_reload",
    "harvest::bowl_fuel_needs_a_pair_to_smoke_one_potato",
}
# Keep an explicit contract. A renamed, disabled or accidentally filtered test must fail.
BROWSER = {
    "craft": "right-drag crosses slots once and crafts with the carried stack",
    "hopper": "a five-slot hopper merges glow berries and keeps the remainder across reloads",
    "retry": "the browser prevents leaving a failed local checkpoint and retries on save",
    "meal": "hold to eat cooked chicken while starving, even on the first pointer capture",
    "cancel": "a short tap cancels eating and a held food shortcut finishes one serving",
    "recipes": "recipe search accepts a second food query at the previous caret",
    "touch": "a cancelled touch keeps the meal and a held Use feeds a hungry player",
    "dispenser": "Eat bypasses a dispenser in reach while Use loads it",
    "handoff": "a tap on Use followed by a direct hold before the next paint preserves both gestures",
    "compost": "touching Use before Sneak composts the carrot instead of eating it",
    "sneak": "touching Sneak before Use eats the carrot instead of composting it",
    "trigger": "analog trigger release interrupts a serving and a fresh digital hold stops at full food",
    "honey": "a short tap keeps honey and a full drink returns one glass bottle",
    "milk": "a full player can finish milk and keep the empty container",
    "berries": "lush caves keep each garden stack, litter layers and glow berry meals at hunger 12",
    "furnace": "Shift-click starts a batch in the furnace",
    "farm": "till and grow a crop to maturity, then reload with the remaining fertilizer",
    "flock": "feed both chickens with seeds and save a new chick",
    "ledge": "trying to place a bed over a ledge explains the refusal and keeps the item",
    "wall": "cut, carry and place a cobblestone wall across IndexedDB restarts",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def browser_specs(report):
    # Playwright nests describe blocks (for example the touch controls).
    for suite in report["suites"]:
        yield from suite["specs"]
        if "suites" in suite:
            yield from browser_specs(suite)


def run(folder, name, command, cwd=ROOT, env=None, *, queued=False):
    """Keep full diagnostics local. Leave queue status visible during long waits."""
    log = folder / (name + ".log")
    with log.open("x", encoding="utf8") as errors:
        result = subprocess.run(command, cwd=cwd, env=env, stdout=subprocess.PIPE,
                                stderr=None if queued else errors, encoding="utf8", errors="replace")
    (folder / (name + ".out")).write_text(result.stdout, encoding="utf8")
    if result.returncode:
        detail = ""
        if name == "browser" and result.stdout:
            bad = [spec["title"] for spec in browser_specs(json.loads(result.stdout)) if not spec["ok"]]
            detail = ", ".join(key for key, title in BROWSER.items() if title in bad)
        if name == "world":
            detail = ", ".join(re.findall(r"^test (.+?) \.\.\. FAILED$", result.stdout, re.M))
        if name == "client" and result.stdout:
            detail = json.loads(result.stdout).get("error", "")
        raise ValueError(f"{name} exited {result.returncode} {detail}. See {folder}/{name}.*")
    return result.stdout


def check_world(output):
    results = re.findall(r"^test (.+?) \.\.\. (.+)$", output, re.M)
    names = {name for name, _ in results}
    require(JOURNEYS <= names and len(names) == len(results),
            f"absent or duplicate journeys, missing {sorted(JOURNEYS - names)}")
    bad = [name for name, status in results if status != "ok"]
    require(not bad, f"failed or skipped journeys {bad}")
    return sorted(names)


def world(folder, temp):
    # Use Cargo's exact locked artifacts, including dev dependencies, without adding a
    # new workspace member or registering the expensive journeys with cargo test.
    output = run(folder, "build-world", [
        "cargo", "test", "--locked", "--profile", "desktop", "-p", "rustcraft-survival",
        "--test", "first_night", "--no-run", "--message-format=json",
    ])
    crates = {"rustcraft_survival", "rustcraft_voxel", "serde_json", "tempfile"}
    search, libs = set(), {}
    for record in map(json.loads, output.splitlines()):
        if record["reason"] != "compiler-artifact":
            continue
        name = record["target"]["name"]
        for path in map(Path, record["filenames"]):
            if path.suffix in (".rlib", ".dylib", ".so", ".dll"):
                search.add(path.parent)
            if path.suffix == ".rlib" and name in crates:
                require(name not in libs, f"ambiguous artifact for {name}")
                libs[name] = path
    require(crates == libs.keys(), f"missing artifacts {sorted(crates - libs.keys())}")
    binary = temp / ("journeys.exe" if os.name == "nt" else "journeys")
    run(folder, "link", [
        "rustc", "--edition=2024", "--test", HERE / "journeys.rs", "-o", binary,
        *(f"-Ldependency={path}" for path in sorted(search)),
        *(f"--extern={name}={path}" for name, path in libs.items()),
    ])
    return check_world(run(folder, "world", [binary, "--test-threads=1", "--color=never"]))


def build_browser(folder, temp):
    target = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
    run(folder, "build-game", [
        "cargo", "build", "--locked", "--release", "--target-dir", target,
        "-p", "rustcraft-native", "--bin", "rustcraft-native", "--target", "wasm32-unknown-unknown",
    ], env={**os.environ, "CARGO_PROFILE_RELEASE_STRIP": "debuginfo"})
    # Never serve a previously staged client, an external test URL, or anything from a save folder.
    public = temp / "public"
    play = public / "play"
    shutil.copytree(SITE / "public/play", play)
    for asset in ("copper-lake.mp3", "copper-lake.webp", "wordmark.svg"):
        shutil.copyfile(SITE / "public" / asset, public / asset)
    (public / "fonts").mkdir()
    shutil.copyfile(SITE / "node_modules/@fontsource-variable/space-grotesk/files/space-grotesk-latin-wght-normal.woff2",
                    public / "fonts/space-grotesk.woff2")
    index = play / "index.html"
    index.write_text(index.read_text(encoding="utf8").replace("{{metadata}}", '<link rel="icon" href="data:,">'),
                     encoding="utf8")
    tools = os.pathsep.join((str(target / "tools/bin"), os.environ.get("PATH", "")))
    run(folder, "bindgen", [
        "wasm-bindgen", target / "wasm32-unknown-unknown/release/rustcraft-native.wasm",
        "--target", "web", "--out-dir", play / "engine", "--out-name", "rustcraft", "--no-typescript",
    ], env={**os.environ, "PATH": tools})
    return public


class Assets(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}

    def log_message(self, *_):
        pass


@contextmanager
def serve(public):
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Assets, directory=public)) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            thread.join()


def check_catalog(profile):
    groups = profile["groups"]
    required = {"craft", "fuel", "item", "registry", "smelt", "state"}
    require(profile["ok"] is True and profile["profile"] == "catalog" and required <= groups.keys()
            and all(type(value) is int and value > 0 for value in groups.values()),
            "missing catalog verdict")
    return sum(groups.values())


def check_client(client):
    expected = dict(seed=64, initial=1, selected=5, overlay="inventory", closed=5,
                    saved=5, restored=5, scrolled=6, resaved=6, timer="absorption", award="first drink", drink=3)
    observations = client["observations"]
    # JSON true compares equal to slot 1 in Python.
    require(client["case"] == "client" and client["ok"] is True and observations == expected
            and all(type(observations[k]) is type(v) for k, v in expected.items()),
            "incomplete client journey")
    return observations


def check_browser(report, wanted):
    require(not report.get("errors"), "Playwright reported a harness error")
    specs = list(browser_specs(report))
    names = [spec["title"] for spec in specs]
    missing = [key for key in wanted if names.count(BROWSER[key]) != 1]
    require(not missing and len(names) == len(wanted), f"missing or duplicate browser cases {missing}")
    passed = []
    for key in wanted:
        spec = next(s for s in specs if s["title"] == BROWSER[key])
        require(spec["file"] == "game.spec.js" and spec["ok"] is True and len(spec["tests"]) == 1,
                f"unexpected test result for {key}")
        test = spec["tests"][0]
        results = test["results"]
        require(test["expectedStatus"] == "passed" and test["status"] == "expected"
                and len(results) == 1 and results[0]["status"] == "passed"
                and results[0]["retry"] == 0 and not results[0]["errors"]
                and not results[0]["stderr"], f"{key} failed, skipped, retried or logged errors")
        passed.append(key)
    return passed


def browser(folder, temp, args):
    public = build_browser(folder, temp)
    # Acquire only around actual GPU work. A worker already inside a reservation keeps it.
    queue = [] if os.environ.get("RUSTCRAFT_GPU_TICKET", "").isdecimal() else ["node", GPU, "run", *args.queue, "--"]
    results = {}
    with serve(public) as url:
        if args.only in (None, "client"):
            raw = run(folder, "client", [*queue, "node", HERE / "client.mjs", url], queued=True)
            results["client"] = check_client(json.loads(raw))
        wanted = list(BROWSER) if not args.only else [args.only] if args.only in BROWSER else []
        if wanted:
            env = {k: v for k, v in os.environ.items()
                   if not k.startswith(("RUSTCRAFT_TEST_", "PLAYWRIGHT_JSON_")) and k != "RUSTCRAFT_SERVINGS_REPORT"}
            env["RUSTCRAFT_TEST_URL"] = url
            pattern = "(" + "|".join(re.escape(BROWSER[key]) for key in wanted) + ")$"
            raw = run(folder, "browser", [
                *queue, "node", "node_modules/@playwright/test/cli.js", "test", "game.spec.js",
                "--reporter=json", "--workers=1", "--retries=0", "--grep", pattern, "--output", temp / "results",
            ], cwd=SITE, env=env, queued=True)
            results["browser"] = check_browser(json.loads(raw), wanted)
    return results


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["catalog", "world", "client", *BROWSER],
                        help="rerun one group or named browser action")
    parser.add_argument("--queue", nargs=3, metavar=("RUN", "CARD", "OWNER"),
                        default=("standalone", "integration", "cli"))
    args = parser.parse_args(argv)
    root = ROOT / "target/gameqa"
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="integration-", dir=root))
    report = {"ok": False, "only": args.only, "report": str(folder / "report.json")}
    try:
        if __package__:
            from .qa import source
        else:
            from qa import source
        report["source"] = source()
        with tempfile.TemporaryDirectory(dir=folder) as scratch:
            if args.only in (None, "catalog"):
                raw = run(folder, "catalog", [sys.executable, HERE / "qa.py", "check", "catalog"])
                report["catalog"] = check_catalog(json.loads(raw))
            if args.only in (None, "world"):
                report["world"] = world(folder, Path(scratch))
            if args.only not in ("catalog", "world"):
                report.update(browser(folder, Path(scratch), args))
        require(source() == report["source"], "checkout changed during integration run")
        report["ok"] = True
    except (OSError, RuntimeError, ValueError, TypeError, AttributeError, KeyError, IndexError, subprocess.SubprocessError) as exc:
        report["error"] = str(exc)[:400]
    summary = json.dumps(report, sort_keys=True)
    Path(report["report"]).write_text(summary + "\n", encoding="utf8")
    print(summary)
    return int(not report["ok"])


if __name__ == "__main__":
    sys.exit(main())
