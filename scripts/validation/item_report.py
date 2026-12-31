"""Make a local, searchable review of one or two RustCraft Studio exports."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import os
import re
import struct
from urllib.parse import quote
import sys

import reference


GROUPS = ("items", "night", "states")
PANES = {"inventory", "model", "drop", "hand", "explorer"}
BLOCK_PANES = {"day", "reverse", "night"}
HAND_FRAMES = {"16:9": (448, 252), "4:3": (320, 240), "9:16": (144, 256), "21:9": (448, 192)}
GRIP_WIDTH = sum(w for w, h in HAND_FRAMES.values())
GRIP_HEIGHT = max(h for w, h in HAND_FRAMES.values())
OBSERVER_WIDTH = 160

# Studio hides the retired Millwater palette. Saves and the simulator
# retain its stable state IDs and item definitions.
MILLWATER_STATES = {str(i) for i in range(243, 266)}
MILLWATER_ITEMS = {str(i) for i in range(123, 128)}


def local_url(path, root):
    try:
        return quote(Path(os.path.relpath(path.resolve(), root.resolve())).as_posix())
    except ValueError:  # Different drive on Windows
        return path.resolve().as_uri()


def tile_keys(row):
    assigned = row["tiles"]
    if assigned["sprite"] is not None:
        yield f'sprite:{assigned["sprite"]}'
    if "worn" in assigned:
        yield f'sprite:{assigned["worn"]}'
    for tile in assigned["terrain"] or ():
        yield f"terrain:{tile}"
    for part in sorted(assigned.get("parts", {})):
        for tile in assigned["parts"][part]:
            yield f"terrain:{tile}"
    if "water" in assigned:
        yield f'terrain:{assigned["water"]}'
    for tile in assigned.get("variant", ()):
        yield f"variant:{tile}"


def validate_tiles(row, group, hashes):
    def face_set(values):
        return isinstance(values, list) and len(values) == 3 and all(type(v) is int for v in values)

    tiles = row["tiles"]
    faces, parts = tiles["terrain"], tiles.get("parts", {})
    error = f"Invalid source tiles for {group} {row['key']}"
    material = row["item_id"] if group == "states" else int(row["key"].partition(":")[0])
    indicator = material in (4389, 4390, 4391)
    air = group == "states" and (row["key"] == "0" or material in (4392, 4393))
    # Kelp and seagrass have waterlogged placement models even in the item views.
    allows_water = group == "states" or (
        row["key"] in ("4279:0", "4282:0") and tiles.get("procedural") == "textures::ocean"
    )
    if (indicator and (faces is not None or tiles.get("procedural") != "textures::indicators")
            or faces is None and ("variant" in tiles or parts
                                   or not indicator and ("water" in tiles or "procedural" in tiles))
            or faces is not None and not face_set(faces)
            or "water" in tiles and (not allows_water or type(tiles["water"]) is not int)
            or "variant" in tiles and not face_set(tiles["variant"])
            or "procedural" in tiles and not isinstance(tiles["procedural"], str)
            or not isinstance(parts, dict)
            or any(not name.strip() or not face_set(values) for name, values in parts.items())):
        raise ValueError(error)
    refs = set(tile_keys(row))
    if not refs <= hashes.keys() or (not refs and not (air or indicator)):
        raise ValueError(error)


def validate_grips(row, sheets, cells):
    key = row["key"]
    grip_fields = {"grip_sha256", "grip_gap", "grip_sheet", "grip_row"}
    if not grip_fields.intersection(row):
        return  # Earlier exports recorded counts only.
    if (not grip_fields.issubset(row) or "grip_pixels" not in row
            or row["grip_sha256"].keys() != HAND_FRAMES.keys()
            or row["grip_gap"].keys() != HAND_FRAMES.keys()):
        raise ValueError(f"Incomplete grip frames for {key}")
    name, index = row["grip_sheet"], row["grip_row"]
    w, h = sheets.get(name, (0, 0))
    if (sheets.get("grip-bg.png") != (GRIP_WIDTH, GRIP_HEIGHT)
            or not re.fullmatch(r"grip-[0-9]+\.png", name)
            or w != GRIP_WIDTH or h % GRIP_HEIGHT or type(index) is not int
            or not 0 <= index < h // GRIP_HEIGHT or (name, index) in cells):
        raise ValueError(f"Invalid grip sheet for {key}")
    cells.add((name, index))
    for ratio, dims in HAND_FRAMES.items():
        gap = row["grip_gap"][ratio]
        visible = row["grip_pixels"][ratio] > 0
        if ((visible and (type(gap) is not int or not 0 <= gap < min(dims)))
                or (not visible and gap is not None)
                or not re.fullmatch("[0-9a-f]{64}", row["grip_sha256"][ratio])):
            raise ValueError(f"Invalid grip measurements for {key} at {ratio}")


def validate_meal(row, sheets, cells):
    key, meal = row["key"], row["meal"]
    name, index = meal["sheet"], meal["row"]
    w, h = sheets.get(name, (0, 0))
    if (not re.fullmatch(r"meal-[0-9]+\.png", name)
            or w != GRIP_WIDTH + OBSERVER_WIDTH or h % GRIP_HEIGHT or type(index) is not int
            or not 0 <= index < h // GRIP_HEIGHT or (name, index) in cells):
        raise ValueError(f"Invalid meal sheet for {key}")
    cells.add((name, index))
    if (type(meal["tick"]) is not int or meal["tick"] <= 0
            or meal["pixels"].keys() != HAND_FRAMES.keys()
            or ("gap" in meal and meal["gap"].keys() != HAND_FRAMES.keys())
            or set(meal["sha256"]) != {*HAND_FRAMES, "explorer"}
            or not all(re.fullmatch("[0-9a-f]{64}", d) for d in meal["sha256"].values())):
        raise ValueError(f"Incomplete meal frames for {key}")
    for ratio, (width, height) in HAND_FRAMES.items():
        count = meal["pixels"][ratio]
        if "gap" in meal:
            gap = meal["gap"][ratio]
            if type(gap) is not int or not 0 <= gap < min(width, height):
                raise ValueError(f"Invalid meal gap for {key} at {ratio}")
        if (type(count) is not int or not 0 < count <= width * height
                or meal["sha256"][ratio] == row["grip_sha256"][ratio]):
            raise ValueError(f"Missing meal pose for {key} at {ratio}")


def validate_connections(data, sheets):
    count = data["counts"].get("connections", 0)
    rows = [row["connections"] for row in data["states"].values() if "connections" in row]
    if (type(count) is not int or count != len(rows)
            or (count and sheets.get("connections.png") != (4 * 256, count * 192))
            or (not count and "connections.png" in sheets)):
        raise ValueError("Incomplete connection catalog")
    seen = set()
    layouts = [{"row-x", "row-z"}, {"row-x", "row-z", "corner"},
               {"row-x", "row-z", "corner", "cross"}]
    for record in rows:
        i, panes = record["row"], record["sha256"]
        if (type(i) is not int or not 0 <= i < count or i in seen
                or set(panes) not in layouts
                or not all(re.fullmatch("[0-9a-f]{64}", digest) for digest in panes.values())):
            raise ValueError("Invalid connection frames")
        seen.add(i)


def validate_stairs(data, sheets):
    turns = {name: dims for name, dims in sheets.items() if name.startswith("stairs-")}
    rows = [r for r in data["states"].values() if "stair_turns" in r]
    if "stair_turns" not in data["counts"] and not turns and not rows:
        return  # Older exports predate the turn sheets.
    count = data["counts"].get("stair_turns")
    stairs = {53, 67, 108, 109, 114, 140, 141, 146, 148, 165, 170, 176, 225, 245,
              4118, 4119, 4120, 4129, 4130, 4131, 4142, 4143, 4144, 4151, 4157, 4161, 4220}
    if (type(count) is not int or len(rows) != count
            or any(("stair_turns" in r) != (r["item_id"] in stairs) for r in data["states"].values())):
        raise ValueError("Incomplete stair catalog")
    pages = {f"stairs-{i // 16 + 1:02}.png": (1024, 192 * min(16, count - i))
             for i in range(0, count, 16)}
    if turns != pages:
        raise ValueError("Invalid stair sheets")
    seen = set()
    for row in rows:
        record = row["stair_turns"]
        sheet, index, panes = record["sheet"], record["row"], record["sha256"]
        if (sheet not in pages or type(index) is not int or not 0 <= index < pages[sheet][1] // 192
                or (sheet, index) in seen or "connections" in row
                or set(panes) != {"inner-left", "inner-right", "outer-left", "outer-right"}
                or not all(re.fullmatch("[0-9a-f]{64}", digest) for digest in panes.values())):
            raise ValueError("Invalid stair frames")
        seen.add((sheet, index))


def read_export(folder, root):
    data = json.loads((folder / "catalog.json").read_text(encoding="utf-8"))
    if data["format"] != 1:
        raise ValueError("Unsupported RustCraft Studio format")
    sheets = {}
    for name in ("terrain.png", "sprites.png", "studio.png"):
        if name not in data["files"]:
            raise ValueError(f"Missing {name}")
    for name, expected in data["files"].items():
        if not re.fullmatch(r"(?:(?:sheet|states|night|grip|meal|stairs)-[0-9]+|grip-bg|terrain|sprites|variants|studio|connections)\.png", name):
            raise ValueError(f"Invalid sheet name {name}")
        raw = (folder / name).read_bytes()
        if (raw[:8] != b"\x89PNG\r\n\x1a\n" or raw[12:16] != b"IHDR"
                or hashlib.sha256(raw).hexdigest() != expected):
            raise ValueError(f"Damaged sheet {name}")
        sheets[name] = struct.unpack(">II", raw[16:24])
    # Older exports retain their original tile addresses. Validate the
    # sheet dimensions independently of the supplied hash table.
    width, height = sheets["sprites.png"]
    if width != 256 or height not in (256, 1024, 1168, 1216):
        raise ValueError("Invalid sprite dimensions")
    if "tile_sha256" in data:
        expected = {f"{atlas}:{i}" for atlas, size in (("terrain", 384), ("sprite", width * height // 256))
                    for i in range(size)}
        if "variants_sha256" in data:
            expected.update(f"variant:{i}" for i in range(16))
            if "variants.png" not in data["files"]:
                raise ValueError("Missing variants.png")
        if set(data["tile_sha256"]) != expected or not all(
                re.fullmatch("[0-9a-f]{64}", digest) for digest in data["tile_sha256"].values()):
            raise ValueError("Incomplete atlas fingerprints")
    for group in GROUPS:
        rows = {}
        cells = set()
        states = group == "states"
        panes, layout = PANES, (896, 2)
        if states:
            panes, layout = BLOCK_PANES, (448, 4)
            if "undersides" in data["counts"]:
                if data["counts"]["undersides"] != len(data[group]):
                    raise ValueError("Incomplete underside catalog")
                panes, layout = BLOCK_PANES | {"underside"}, (596, 3)
        card_width, columns = layout
        prefix = "sheet" if group == "items" else group
        for row in data[group]:
            key = row["key"]
            if key in rows or not re.fullmatch(r"[0-9]+" if states else r"[0-9]+:[0-9]+", key):
                raise ValueError(f"Invalid or duplicate {group} key {key}")
            name = row["sheet"]
            if name not in sheets or not name.startswith(prefix + "-"):
                raise ValueError(f"Missing or invalid sheet {name}")
            width, height = sheets[name]
            x, y, w, h = row["rect"]
            cell = name, x, y
            if (not all(type(n) is int for n in row["rect"]) or cell in cells
                    or (w, h) != (card_width, 168) or width != card_width * columns
                    or x % w or y % h or x < 0 or y < 0 or x+w > width or y+h > height):
                raise ValueError(f"Invalid rectangle for {group} {key}")
            cells.add(cell)
            row["columns"] = columns
            if set(row["sha256"]) != panes or not all(
                re.fullmatch("[0-9a-f]{64}", digest) for digest in row["sha256"].values()
            ):
                raise ValueError(f"Incomplete fingerprints for {group} {key}")
            if not states and not 0 <= row["hand_pixels"] <= 224 * 126:
                raise ValueError(f"Invalid hand coverage for {group} {key}")
            if "grip_pixels" in row:
                counts = row["grip_pixels"]
                if group != "items" or counts.keys() != HAND_FRAMES.keys() or any(
                    type(value) is not int or not 0 <= value <= HAND_FRAMES[ratio][0] * HAND_FRAMES[ratio][1]
                    for ratio, value in counts.items()
                ):
                    raise ValueError(f"Invalid full-frame coverage for {key}")
            validate_grips(row, sheets, cells)
            if not states and ("connections" in row or "stair_turns" in row):
                raise ValueError(f"Unexpected connections for {group} {key}")
            if "meal" in row:
                if group != "items" or "grip_sheet" not in row:
                    raise ValueError(f"Invalid meal entry for {key}")
                validate_meal(row, sheets, cells)
            if "tile_sha256" in data:
                validate_tiles(row, group, data["tile_sha256"])
            row["sheet"] = local_url(folder / name, root)
            rows[key] = row
        if not rows or len(rows) != data["counts"][group]:
            raise ValueError(f"Incomplete group {group}")
        data[group] = rows
    if data["items"].keys() != data["night"].keys():
        raise ValueError("Day and night item identities differ")
    if len({"grip_pixels" in row for row in data["items"].values()}) != 1:
        raise ValueError("Incomplete full-frame coverage")
    if len({"grip_sheet" in row for row in data["items"].values()}) != 1:
        raise ValueError("Incomplete grip frames")
    if data["counts"].get("meals", 0) != sum("meal" in row for row in data["items"].values()):
        raise ValueError("Incomplete meal catalog")
    state_ids = set(data["states"])
    # Old exports are contiguous. Current exports omit exactly the retired
    # range, without renumbering any subsequent state.
    if MILLWATER_STATES.isdisjoint(state_ids) and "266" in state_ids:
        state_ids.update(MILLWATER_STATES)
    if state_ids != {str(i) for i in range(len(state_ids))}:
        raise ValueError("Incomplete state IDs")
    validate_connections(data, sheets)
    validate_stairs(data, sheets)
    return data


def compare(current, baseline=None):
    for group in GROUPS:
        before = baseline[group] if baseline else {}
        after = current[group]
        for key in sorted(before.keys() | after.keys(), key=lambda k: tuple(map(int, k.split(":")))):
            old, new = before.get(key), after.get(key)
            names = []
            if not baseline:
                status = "Current"
            elif not old:
                status = "Added"
            elif not new:
                status = "Removed"
            else:
                # Older baselines have no underside. Compare the original
                # windows and flag a lost pane when going the other way.
                names = [p for p, digest in old["sha256"].items() if digest != new["sha256"].get(p)]
                if "connections" in baseline["counts"] and group == "states":
                    a = old.get("connections", {}).get("sha256", {})
                    b = new.get("connections", {}).get("sha256", {})
                    names.extend("connection " + p for p in sorted(a.keys() | b.keys())
                                 if a.get(p) != b.get(p))
                if "stair_turns" in baseline["counts"] and group == "states":
                    a = old.get("stair_turns", {}).get("sha256", {})
                    b = new.get("stair_turns", {}).get("sha256", {})
                    names.extend("connection " + p for p in sorted(a.keys() | b.keys())
                                 if a.get(p) != b.get(p))
                for key_name in ("name", "creative", "item_id"):
                    if old.get(key_name) != new.get(key_name):
                        names.append(key_name)
                # Additional views are optional for older baselines. Losing
                # previously recorded measurements is itself a regression.
                if "grip_pixels" in old:
                    names.extend("hand " + ratio for ratio in HAND_FRAMES
                                 if any(k in old and (k not in new or old[k][ratio] != new[k][ratio])
                                        for k in ("grip_pixels", "grip_gap", "grip_sha256")))
                if "meals" in baseline["counts"]:
                    a, b = old.get("meal", {}), new.get("meal", {})
                    if a.get("tick") != b.get("tick"):
                        names.append("meal")
                    elif a:
                        names.extend("meal " + pane for pane in (*HAND_FRAMES, "explorer")
                                     if a["sha256"][pane] != b["sha256"][pane]
                                     or any(k in a and a[k].get(pane) != b.get(k, {}).get(pane)
                                            for k in ("pixels", "gap")))
                if "tile_sha256" in baseline and (
                    "tile_sha256" not in current or list(tile_keys(old)) != list(tile_keys(new)) or any(
                        baseline["tile_sha256"][t] != current["tile_sha256"][t] for t in tile_keys(new)
                    )
                ):
                    names.append("source")
                status = "Changed" if names else "Unchanged"

            def card(row):
                if row:
                    return {k: v for k, v in row.items() if k not in ("sha256", "grip_sha256")}

            yield dict(group=group, key=key, status=status, panes=names,
                       old=card(old), new=card(new))


def read_notes(path, catalog, previous=None):
    # Group related cases in a single observation. Keyed notes survive
    # additions to the registry and changes in contact sheet pagination.
    def case_keys(data):
        return set(data["items"]) | {"#" + key for key in data["states"]}

    cases = case_keys(catalog)
    known = cases | (case_keys(previous) if previous else set())
    notes = {}
    with path.open(encoding="utf-8-sig", newline="") as source:
        for note in csv.DictReader(source):
            keys = note.pop("keys").split()
            if not keys or not all(note[field].strip() for field in ("subject", "verdict", "observation")):
                raise ValueError("Incomplete observation")
            for key in keys:
                if key not in known or key in notes:
                    raise ValueError(f"Unknown or duplicate review key {key}")
                notes[key] = note
    missing = sorted(cases - notes.keys())
    print(f"Notes cover {len(cases) - len(missing)} of {len(cases)} cases")
    if missing:
        print("No notes for", ", ".join(missing), file=sys.stderr)
    return notes, missing


# Studio's material_stack groups nonportable state families with their
# inventory artwork. Several of these blocks have no Creative pick.
MATERIAL_ITEMS = {
    180: 585, 247: 642, 248: 287, 4178: 652, 4229: 9, 4233: 51,
    4253: 657, 4254: 658, 4255: 659, 4273: 362, 4274: 361, 4280: 4279,
    4283: 4282, 4308: 653, 4367: 684, 4368: 687, 4371: 688, 4386: 79,
}


def material_key(state):
    material, variant = state["material"], state["variant"]
    if material in MATERIAL_ITEMS:
        return f"{MATERIAL_ITEMS[material]}:0"
    if material == 4390:
        # Light's default state is level 15. Metadata zero has no explicit level.
        return f"4390:{variant or 16}"
    if material == 64 and variant:
        return f"324:{variant}"
    if material == 75 and not state.get("base", True):
        return "76:0"
    if material in (212, 213):
        return f"600:{variant}"
    # Keep the original two launch materials on their existing pages.
    if material in (63, 68) and not state.get("base", True):
        return f"323:{variant}"
    return f"{material}:{variant}"


def match_simulation(path, catalog):
    """Join the simulation report by registry key, never by display label."""
    sim = reference.decode(path.read_text(encoding="utf-8"))
    if sim.get("schema") != 1 or "failure" in sim:
        raise ValueError("Expected a successful simulation report with schema 1")
    cases, registry = sim["cases"], sim["registry"]
    if registry["version"] != catalog["version"]:
        raise ValueError("Simulation and visual catalog versions differ")
    for group, field in (("state", "states"), ("item", "items"),
                         ("craft", "recipes"), ("smelt", "smelting")):
        if len(cases[group]) != registry[field]:
            raise ValueError(f"Incomplete simulation group {group}")

    def require(label, expected, actual):
        if expected != actual:
            raise ValueError(f"{label} differ from simulation. Missing {sorted(expected - actual)}, "
                             f"extra {sorted(actual - expected)}")

    def stack(record):
        return f'{record["id"]}:{reference.stack_meta(record["meta"])}'

    items, states = catalog["items"], catalog["states"]
    visible_items, visible_states = set(cases["item"]), set(cases["state"])
    if MILLWATER_STATES <= visible_states and MILLWATER_STATES.isdisjoint(states):
        if {str(cases["state"][key]["material"]) for key in MILLWATER_STATES} != MILLWATER_ITEMS:
            raise ValueError("Unexpected material in retired Millwater states")
        visible_items -= MILLWATER_ITEMS
        visible_states -= MILLWATER_STATES
    require("Item IDs", visible_items, {key.split(":")[0] for key in items})
    require("Block states", visible_states, set(states))
    bottles = {"373:" + meta for meta in cases["bottle"]}
    if "elixir" in cases:
        formulas = {key.replace("/", ":") for key in cases["elixir"]}
        if not bottles <= formulas:
            raise ValueError("Missing historical bottle variants")
        require("Elixirs", formulas, {key for key in items if key.split(":")[0] in {"373", "580", "581"}})
        bottles = formulas
    else:
        require("Bottles", bottles, {key for key in items if key.startswith("373:")})
    expected = {key + ":0" for key in visible_items if key != "383"} | bottles
    if "383" in cases["item"]:
        # The first 1.5.0 egg simulations predate egg_codes and covered
        # exactly these 21 entity codes. Zero has never been a valid egg.
        legacy = [50, 51, 52, 54, 55, 56, 57, 58, 59, 60, 61, 62,
                  90, 91, 92, 93, 94, 95, 96, 97, 120]
        codes = cases["item"]["383"].get("egg_codes", legacy)
        if (not isinstance(codes, list) or not codes
                or any(type(code) is not int or not 0 < code <= 65535 for code in codes)
                or len(set(codes)) != len(codes)):
            raise ValueError("Invalid simulated spawn egg codes")
        eggs = {f"383:{code}" for code in codes}
        require("Spawn eggs", eggs, {k for k in items if k.startswith("383:")})
        require("Creative eggs", eggs, {k for k in eggs if items[k]["creative"]})
        expected.update(eggs)
    for group in ("craft", "smelt"):
        expected.update(stack(case["output"]) for case in cases[group].values())
    # The simulation probes omit the Creative palette. Studio also carries
    # metadata that occurs only there, such as the brown dye stack.
    expected.update(key for key, row in items.items() if row["creative"])
    links = {}
    for key, row in states.items():
        state = cases["state"][key]
        if (row["item_id"], row["name"]) != (state["material"], state["name"]):
            raise ValueError(f"Visual state #{key} differs from simulation")
        if state["material"] in (0, 4382, 4392, 4393):  # Air and end gateways have no inventory page.
            continue
        material = material_key(state)
        pick = stack(state["pick"]) if state["pick"] else None
        expected.add(material)
        if pick:
            expected.add(pick)
        links[key] = {"material": material, "pick": pick}
    require("Stack keys", expected, set(items))
    if "meal_cue" in cases and "bottle_use" in cases:
        # Derive the midpoint from completed holds. Splash variants have
        # no active ticks, even though they use the same bottle item ID.
        durations = {str(row["item"]): row["active"] for row in cases["meal_cue"].values()
                     if row["completed"]}
        # A single simulated food ID covers every serving, including all
        # five strengths of the ominous bottle.
        holds = {item_id + ":0": ticks for item_id, ticks in durations.items()}
        for key in items:
            item_id = key.partition(":")[0]
            if item_id in durations:
                holds[key] = durations[item_id]
        holds.update({f'373:{row["meta"]}': row["ticks"] for row in cases["bottle_use"].values()
                      if row["ticks"]})
        holds.update({key.replace("/", ":"): row["ticks"]
                      for key, row in cases.get("elixir_use", {}).items()
                      if cases["elixir"][key]["form"] == "Drink"})
        require("Food and drink poses", set(holds), {k for k, row in items.items() if "meal" in row})
        for key, ticks in holds.items():
            if items[key]["meal"]["tick"] != ticks // 2:
                raise ValueError(f"Pose for {key} misses the midpoint of the simulated hold")
    revision = sim["commit"][:9] + (" + edits" if sim["modified"] else "")
    print(f"Simulation {revision} matched {len(items)} stacks and {len(states)} block states")
    return {"revision": revision, "links": links}


def build(folder, baseline=None, check=False, notes=None, simulation=None):
    current = read_export(folder, folder)
    matched = match_simulation(simulation, current) if simulation else None
    previous = read_export(baseline, folder) if baseline else None
    rows = list(compare(current, previous))
    observations, missing = read_notes(notes, current, previous) if notes else ({}, [])
    stats = Counter(r["status"] for r in rows)
    blank = [r for r in rows if r["new"] and r["new"].get("hand_pixels") == 0]
    invisible = [(row["key"], ratio) for row in current["items"].values()
                 for ratio, count in row.get("grip_pixels", {}).items() if count == 0]
    mixed = previous is not None and any(
        previous[k] != current[k] for k in ("adapter", "backend")
    )
    if mixed:
        print("Different GPU or backend. Pixel comparisons may include driver differences.", file=sys.stderr)
    sources = [s for s in ("terrain", "sprites", "variants") if previous is not None
               and current.get(s + "_sha256") != previous.get(s + "_sha256")]
    if sources:
        print("Atlas changes", ", ".join(sources))
    payload = dict(notes=observations, sources=sources, rows=rows, mixed=mixed, comparison=previous is not None,
                   device=f'{current["adapter"]} · {current["backend"]}', simulation=matched,
                   version=current["version"], frames=HAND_FRAMES, observer=OBSERVER_WIDTH)
    template = Path(__file__).with_suffix(".html").read_text(encoding="utf-8")
    page = template.replace("__ITEM_REPORT__", json.dumps(payload).replace("<", r"\u003c"))
    output = folder / "index.html"
    output.write_text(page, encoding="utf-8")
    print(output, dict(stats), f"{len(blank)} invisible hand crops")
    if invisible:
        print("Invisible full-frame grips", invisible)
    changed = any(stats[key] for key in ("Added", "Removed", "Changed"))
    return int(check and bool(mixed or blank or invisible or sources or missing or changed))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="Candidate export directory")
    parser.add_argument("--baseline", type=Path, help="Earlier export directory")
    parser.add_argument("--notes", type=Path, help="CSV review notes keyed by ID:meta or #state")
    parser.add_argument("--simulation", type=Path, help="Match candidate keys to the gameplay report.json")
    parser.add_argument("--check", action="store_true",
                        help="Exit 1 for empty hand crops, changes, missing notes or a GPU mismatch")
    args = parser.parse_args()
    try:
        return build(args.folder, args.baseline, args.check, args.notes, args.simulation)
    except (KeyError, ValueError, TypeError, OSError, struct.error, AttributeError, csv.Error) as err:
        parser.error(f"Incomplete export. {err}")


if __name__ == "__main__":
    sys.exit(main())
