"""Run the authoritative simulation probes and write an offline, searchable report."""

import argparse
import csv
import json
from math import factorial, perm, prod
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
from collections import Counter, defaultdict

import climates
import durability
import dynamics
import elixirs
import fauna
import hoppers
import interactions
import mining
import reference
from checks import expect, require
import workshops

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
        row = reference.decode(content)
        group, key = row["group"], row["case"]
        if not all(isinstance(value, str) and value.strip() for value in (group, key)):
            raise ValueError("expected nonempty strings as group and case identifiers")
        if not isinstance(row["facts"], dict) or not row["facts"]:
            raise ValueError(f"empty observation {group}/{key}")
        if key in cases[group]:
            raise ValueError(f"duplicate case {group}/{key}")
        cases[group][key] = row["facts"]
    return dict(cases)


class ProbeFailure(RuntimeError):
    def __init__(self, code, cases, failures):
        super().__init__(f"Simulation tests exited with status {code}. See the Cargo output for details.")
        self.cases = cases
        self.failures = failures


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
        failures = sorted({line.strip() for line in lines
                           if line.startswith("    ") and "validation::" in line and "RC_CASE " not in line})
        raise ProbeFailure(run.returncode, collect(lines), failures)
    return collect(lines)


def rows(path):
    with path.open(encoding="utf8", newline="") as source:
        yield from csv.DictReader(source)


def current_items(launch, additions, revisions):
    """Apply each modern definition once, against its named launch entry."""
    pending = {}
    for row in revisions:
        key = row["id"]
        if key in pending:
            raise ValueError(f"duplicate item revision {key}")
        if not row["name"] or row["name"].strip() != row["name"]:
            raise ValueError(f"invalid item name {key}")
        if not 1 <= int(row["max_stack"]) <= 64 or not 0 <= int(row["fuel_ticks"]) <= 65535:
            raise ValueError(f"invalid item revision {key}")
        pending[key] = row
    items = []
    for row in launch:
        key = row["id"]
        if update := pending.pop(key, None):
            if row["reference_name"] != update["launch_name"]:
                raise ValueError(f"wrong launch item {key}")
            row = dict(row, reference_name=update["name"],
                       max_stack=update["max_stack"], fuel_ticks=update["fuel_ticks"])
        items.append(row)
    if pending:
        raise ValueError(f"unknown launch items {sorted(pending)}")
    return items + list(additions)


def smelt_key(token):
    item, meta, _ = token.split(":")
    return item if meta == "-1" else f"{item}:{meta}"


def validate_content(cases, items, recipes):
    for row in items:
        key = row["id"]
        name = row.get("reference_name") or row["name"]
        expect(cases["item"][key], f"item/{key}", name=name, limit=int(row["max_stack"]),
               durability=int(row["max_damage_value"]), fuel=int(row["fuel_ticks"]))
        if int(row["fuel_ticks"]):
            expect(cases["fuel"][key], f"fuel/{key}", burn_ticks=int(row["fuel_ticks"]))

    index = 0
    for row in recipes:
        item, meta, count = map(int, row["output_id_meta_count"].split(":"))
        # Tag new stacks so older readers cannot silently discard them.
        if item in (417, 418, 419, 512, 513, 514) or 526 <= item <= 530 or (item, meta) == (383, 100):
            output_meta = {"horse_item": meta}
        elif (515 <= item <= 522 or (item == 383 and 121 <= meta <= 124)
              or (item == 373 and meta in (8205, 8269, 16397, 16461))):
            output_meta = {"aquatic_item": meta}
        elif item == 181 or 580 <= item <= 591 or (item == 373 and meta >> 12 in (1, 5)):
            output_meta = {"elixir_item": meta}
        elif (149 <= item <= 158 or 161 <= item <= 170 or 173 <= item <= 179 or item == 560
              or 182 <= item <= 201 or 203 <= item <= 208 or 214 <= item <= 217
              or item in (210, 211, 407, 408, 452, 600, 601, 602)
              or 218 <= item <= 229 or 603 <= item <= 606
              or 242 <= item <= 246 or item in (249, 250, 254, 385, 386, 403)
              or item in (411, 412, 413, 415, 421, 423, 424) or 523 <= item <= 525
              or 531 <= item <= 539 or 644 <= item <= 671 or 675 <= item <= 705
              or item in (707, 708) or 720 <= item <= 775 or 780 <= item <= 796
              or 800 <= item <= 846 or 2267 <= item <= 2278 or item >= 4096
              or item == 344 and meta != 0
              or item in (236, 237, 238, 620) or (item, meta) == (383, 127)
              or (item, meta) == (383, 125)
              or (item in (72, 85, 96, 107, 323, 324) and meta != 0)
              or (item in (323, 324) and count > 1)
              or (item in (5, 6, 17, 18, 138, 141) and meta >= 3)):
            output_meta = {"material": meta}
        else:
            output_meta = meta
        output = dict(id=item, meta=output_meta, count=count)
        recipe = row["input_id_meta_count"]
        if row["type"] == "furnace":
            key = smelt_key(recipe)
            expect(cases["smelt"][key], f"smelt/{key}", output=output)
            continue
        inputs = []
        for token in recipe.split():
            if token == "-":
                inputs.append([0, 0])
            elif token not in ("|", "/", "+"):
                ingredient, meta, amount = map(int, token.split(":"))
                # Some historical rows repeat the entire stack size on
                # each cell. The game consumes one per occupied slot.
                if amount < 1:
                    raise ValueError(f"craft/{index} has an empty ingredient")
                inputs.append([ingredient, meta])
        expect(cases["craft"][str(index)], f"craft/{index}", inputs=inputs, output=output,
               width=int(row["width"] or 0), height=int(row["height"] or 0))
        index += 1


def validate_layouts(craft):
    # Count distinct grids independently from the simulation's slot walk.
    for key, sample in craft.items():
        w, h = sample["width"], sample["height"]
        inputs = list(map(tuple, sample["inputs"]))
        if w == h == 0:
            copies = prod(factorial(n) for n in Counter(inputs).values())
            sizes = [perm(n, len(inputs)) // copies for n in (9, 4)]
        else:
            if not (1 <= w <= 3 and 1 <= h <= 3 and len(inputs) == w * h):
                raise ValueError(f"invalid dimensions for craft/{key}")
            mirrored = [item for row in range(h) for item in reversed(inputs[row*w:(row+1)*w])]
            faces = 1 if mirrored == inputs else 2
            sizes = [(n + 1 - w) * (n + 1 - h) * faces for n in (3, 2)]
        expect(sample, f"craft/{key}", layouts=sizes[0], personal=sizes[1])


def validate_mining(cases, states):
    require("mining_cycle", cases.get("mining_cycle", {}).keys(),
            (f"{tool}/{condition}" for tool in mining.TOOLS for condition in mining.CONDITIONS))
    for key, facts in cases["mining_cycle"].items():
        expect(facts, f"mining_cycle/{key}", states=states)
    expect(cases["mining_cycle"]["0/both"], "mining_cycle/0/both", longest=125001)
    pickups = {"steady": (150, 1), "single": (150, 2), "stream": (150, 2),
               "other": (150, 1), "empty": (159, 1), "slot": (159, 1),
               "variant": (159, 1), "item": (159, 1), "last": (159, 0)}
    require("mining_pickup", cases.get("mining_pickup", {}).keys(), pickups.keys())
    for key, (finish, count) in pickups.items():
        expect(cases["mining_pickup"][key], f"mining_pickup/{key}", finish=finish, count_at_10=count)
    times = {"0": 24, "270": 12, "274": 6, "257": 4, "278": 3, "285": 2, "279": 24}
    require("mining_signal", cases.get("mining_signal", {}).keys(), times.keys())
    for key, ticks in times.items():
        expect(cases["mining_signal"][key], f"mining_signal/{key}", runs=52, ticks=ticks)
    materials = "CoalOre IronOre GoldOre LapisOre DiamondOre RedstoneOre GlowingOre Spawner EmeraldOre DeepslateEmeraldOre EmeraldBlock"
    materials += " CopperOre DeepslateCopperOre AncientDebris NetherGoldOre"
    materials += " DeepslateCoalOre DeepslateDiamondOre DeepslateGoldOre DeepslateIronOre"
    materials += " DeepslateLapisOre DeepslateRedstoneOre DeepslateGlowingOre"
    require("mining_xp", cases.get("mining_xp", {}).keys(),
            (f"{name}/{mode}" for name in materials.split()
             for mode in ("pick", "silk", "hand", "creative")))


def validate_families(families):
    keys = ("Sheep/296 Sheep/124 Cow/296 Chicken/295 Chicken/361 Chicken/362 "
            "Chicken/684 Chicken/687 Chicken/688 Mooshroom/296 Pig/659 Pig/685 Pig/585").split()
    require("family", families.keys(), keys)
    for key, sample in families.items():
        expect(sample, f"family/{key}", food=int(key.split("/")[1]), servings=2,
               birth_ticks=50, love_ticks=600, cooldown_ticks=6000, adult_at=24000,
               xp_min=1, xp_max=7)


def validate_signals(cases):
    sides = ("north", "east", "south", "west")
    options = ("true", "false")
    paths = ((1, 1), (2, 15), (15, 5), (15, 15))
    keys = {
        "wire_transfer": (f"{d}/{a}/{b}/{r}" for d in sides for a, b in paths for r in options),
        "wire_branch": (f"{d}/{w}" for d in sides for w in (3, 4, 5)),
        "repeater_lock": (f"{d}/{s}/{lock}" for d in sides for s in (-1, 1) for lock in options),
        "repeater_gap": (f"{d}/{delay}" for d in sides for delay in (2, 4, 6, 8)),
        "repeater_loop": (f"{d}/{s}/{delay}/{width}" for d in sides for s in (-1, 1)
                          for delay in (2, 8) for width in (1, delay*4-1, delay*4, delay*4+1)),
        "inverter_return": sides,
        "wire_resume": (*sides, "over_budget"),
    }
    for group, ids in keys.items():
        require(group, cases.get(group, {}).keys(), ids)
    for key, row in cases["wire_transfer"].items():
        expect(row, f"wire_transfer/{key}", note_ticks=[0, 13], dispense_ticks=[4, 17],
               final_strength=16-int(key.split("/")[2]))
    for key, row in cases["repeater_lock"].items():
        start = 12 if key.endswith("/true") else 4
        expect(row, f"repeater_lock/{key}", high_from=start, low_after=start+16, high_ticks=16)
    for key, row in cases["wire_resume"].items():
        expect(row, f"wire_resume/{key}", notes=1)
        if key != "over_budget":
            expect(row, f"wire_resume/{key}", remaining_item=35, remaining_count=1)


def validate_travel(cases):
    landing = "intact hole missing chest furnace column covered water fire low_ceiling"
    require("arrival", cases.get("arrival", {}).keys(), landing.split())
    for key, row in cases["arrival"].items():
        expect(row, f"arrival/{key}", floor=25, changes={"hole": 1, "missing": 25}.get(key, 0),
               health=20, grounded=True)
    layouts = "normal hollow low roof ring overhang alone workshop tower"
    require("exit", cases.get("exit", {}).keys(),
            (f"{seed}/{layout}" for seed in (0, 1, 8, 15) for layout in layouts.split()))
    for key, row in cases["exit"].items():
        expect(row, f"exit/{key}", portal=20, floor=37, xp=12000, cells=78, repeat=False)
    require("return", cases.get("return", {}).keys(),
            (f"{n}/{died}" for n in range(10) for died in ("true", "false")))
    for key, row in cases["return"].items():
        count, died = key.split("/")
        expect(row, f"return/{key}", first=count == "9", readings=1, completed=True,
               deaths=int(died == "true"))
    require("gate_break", cases.get("gate_break", {}).keys(),
            (f"{axis}/{hole}" for axis in "xz" for hole in range(7)))
    for key, row in cases["gate_break"].items():
        expect(row, f"gate_break/{key}", published=6, remaining=0, traveled=False, registered=0)
    require("gate_site", cases.get("gate_site", {}).keys(),
            (f"{dest}/{block}/{d}" for dest in ("Overworld","Nether")
             for block in "Chest Furnace Bedrock Planks Obsidian Air".split() for d in (0,128,129)))
    for key, row in cases["gate_site"].items():
        _, block, distance = key.split("/")
        expect(row, f"gate_site/{key}", reused=distance=="128", restored=True)
        if block != "Air":
            expect(row, f"gate_site/{key}", retained=True)


def validate_transactions(cases):
    require("table_offer", cases.get("table_offer", {}).keys(),
            (f"{seed}/{before}/{after}/{i}" for seed in range(1, 129)
             for before in (0, 30) for after in (0, 30) for i in range(3)))
    for key, row in cases["table_offer"].items():
        _, before, after, _ = key.split("/")
        expect(row, f"table_offer/{key}", initial_paid=row["price"] if before == after else 0,
               final_paid=row["price"], nonce=2, viewers=2)
        if row["price"] <= 0 or row["spells"] == 0:
            raise ValueError(f"table_offer/{key} missing price or result")
    parts = "Glass Slab Stone Torch Water".split()
    require("table_gap", cases.get("table_gap", {}).keys(),
            (f"{block}/{layer}/{dy}/{dx}/{dz}" for block in parts for layer in (0, 1)
             for dy in (0, 1) for dx in range(-1, 2) for dz in range(-1, 2) if dx or dz))
    for key, row in cases["table_gap"].items():
        dx, dz = map(int, key.split("/")[-2:])
        expect(row, f"table_gap/{key}", shelves=13 if dx and dz else 15,
               restored=row["clear"], nonce=1, paid=0)
        if row["clear"] == row["blocked"]:
            raise ValueError(f"table_gap/{key} did not refresh the offer")
    require("cart_pace", cases.get("cart_pace", {}).keys(),
            (f"{track}/{direction}" for track in ("Rail", "PoweredRail", "ActiveRail")
             for direction in ("east", "west", "north", "south")))
    for key, row in cases["cart_pace"].items():
        expect(row, f"cart_pace/{key}", blocks=720, ticks=3600, fuel=0, resumes=5)
    charges = (0, 28399, 28400, 28401, 28800, 29166, 29167, 29168, 32000,
               32400, 32767, 32768, 61200, 61934, 61935, 61936, 64800, 65535)
    require("cart_charge", cases.get("cart_charge", {}).keys(),
            (f"{mode}/{meta}/{fuel}" for mode in ("Survival", "Creative")
             for meta in (0, 1) for fuel in charges))
    for key, row in cases["cart_charge"].items():
        mode, _, initial = key.split("/")
        before = int(initial)
        accepted = min(2, max(0, 32000 - before) // 3600)
        after = before + 3600 * accepted
        expect(row, f"cart_charge/{key}", before=before, accepted=accepted, after=after,
               spent=accepted if mode == "Survival" else 0, next=after - 1,
               heading=-1 if accepted == 1 else 1, players=2)


def validate_landings(cases):
    beds = ["Bed"] + [f"Bed{part}{direction}" for part in ("Head", "Foot")
                      for direction in ("North", "East", "South", "West")]
    require("mattress", cases.get("mattress", {}).keys(),
            (f"{block}/{crouch}/{resume}" for block in beds
             for crouch in ("true", "false") for resume in ("true", "false")))
    for key, row in cases["mattress"].items():
        _, crouch, _ = key.split("/")
        expect(row, f"mattress/{key}", launch_percent=0 if crouch == "true" else 75,
               health=18, settled=True)
        if (row["hits"] != 1 if crouch == "true" else row["hits"] < 2):
            raise ValueError(f"mattress/{key} unexpected number of contacts")
    require("sleep_fall", cases.get("sleep_fall", {}).keys(),
            ("sleep", "leave", "reload", "broken"))
    for key, row in cases["sleep_fall"].items():
        expect(row, f"sleep_fall/{key}", asleep=101 if key == "sleep" else 10,
               health=18, deaths=0)
    # A player sinks through the top snow layer at every depth.
    heights = {"Stone": 16, "Fence": 24, "SnowLayer": 0, "SnowLayer2": 2, "SnowLayer8": 14,
               "LilyPad": 1, "Cake": 8,
               "Chest": 14, "EnchantingTable": 12, "Farmland": 15, "Slab": 8,
               "BedFootNorth": 9, "BedHeadNorth": 9, "SoulSand": 14, "Rail": 0,
               "StonePlate": 0}
    require("touchdown", cases.get("touchdown", {}).keys(),
            (f"{floor}/{height}/{steps}" for floor in heights
             for height in (48, 49, 63, 64, 127, 128, 160) for steps in (1, 3)))
    for key, row in cases["touchdown"].items():
        floor, height, _ = key.split("/")
        divisor = 32 if floor.startswith("Bed") else 16
        loss = max(0, int(height) // divisor - 3)
        expect(row, f"touchdown/{key}", health=20 - loss, saved=True, height16=heights[floor])
    require("fall_break", cases.get("fall_break", {}).keys(),
            (f"{block}/{band}/{steps}" for block in ("Ladder", "Vines", "Cobweb", "Water")
             for band in ("gap", "low", "all") for steps in (1, 3)))
    for key, row in cases["fall_break"].items():
        block, band, _ = key.split("/")
        health = 16 if block in ("Ladder", "Vines") else 17
        expect(row, f"fall_break/{key}", health=health if band == "gap" else 20, saved=True)
    require("body_contact", cases.get("body_contact", {}).keys(),
            (f"{floor}/{contact}" for floor in ("Stone", "SoulSand", "Farmland", "Slab")
             for contact in "dry shallow thin deep edge lava".split()))
    for key, row in cases["body_contact"].items():
        floor, contact = key.split("/")
        height = heights[floor]
        if contact == "deep":
            ticks, health, fire, air = 320, 18, 0, 0
        elif contact == "lava":
            ticks, health, fire, air = (1, 16, 300, 300) if height < 15 else (1, 20, 97, 300)
        elif contact in ("shallow", "thin") or (contact == "edge" and height < 15):
            ticks, health, fire, air = 60, 20, 0, 300
        else:
            ticks, health, fire, air = 60, 17, 38, 300
        expect(row, f"body_contact/{key}", ticks=ticks, height16=height, health=health,
               fire=fire, air=air)
    require("slide_exit", cases.get("slide_exit", {}).keys(),
            (f"{rung}/{exit}" for rung in ("Ladder", "Vines") for exit in ("release", "broken", "side")))
    for key, row in cases["slide_exit"].items():
        expect(row, f"slide_exit/{key}", held=20, health=16 if key.endswith("/release") else 13)
    require("touchdown_exit", cases.get("touchdown_exit", {}).keys(),
            (f"{kind}/{save}" for kind in ("snow", "jump") for save in ("true", "false")))
    for key, row in cases["touchdown_exit"].items():
        expect(row, f"touchdown_exit/{key}", health=13)


def validate_piston_heads(heads):
    directions = dict(east=[1, 0, 0], west=[-1, 0, 0], up=[0, 1, 0],
                      down=[0, -1, 0], south=[0, 0, 1], north=[0, 0, -1])
    require("piston_head", heads.keys(),
            (f"{base}/{side}" for base in ("Piston", "StickyPiston") for side in directions))
    for i, (side, axis) in enumerate(directions.items()):
        for base, material in (("Piston", 33), ("StickyPiston", 29)):
            key = f"{base}/{side}"
            expect(heads[key], f"piston_head/{key}", base=material, material=34, state=306 + i,
                   direction=axis, plate_depth=0.75, upgraded=True, pulled=material == 29)


def validate_meal_cues(cases):
    # A release at the exact end can finish the serving. An earlier
    # release suppresses the cue due on that tick.
    rows = cases.get("meal_cue", {})
    durations = {k: 16 if k == "656" else 32 for k in cases["food"]}
    durations.update({"335": 32, "620": 40, "677": 32, "682": 32})
    require("meal_cue", rows.keys(),
            (f"{item}/{release}" for item, hold in durations.items() for release in range(1, hold + 2)))
    for key, row in rows.items():
        item, released = key.split("/")
        tick = int(released)
        drink = item in {"335", "620", "677"}
        duration = durations[item]
        finished = tick >= duration
        interval = max(8, duration // 4)
        sounds = [[t, "Sip" if drink else "Bite"] for t in range(interval, duration, interval)
                  if t < tick]
        if finished:
            sounds.append([duration, "Gulp" if drink else "Finish"])
        if item == "335":
            container, gain = 325, 0
        elif item == "620":
            container, gain = 374, 6
        elif item == "677":
            container, gain = None, 0
        elif item == "682":
            container, gain = 281, 6
        else:
            serving = cases["food"][item]
            container, gain = serving["container"], serving["food_gain"]
        expect(row, f"meal_cue/{key}", item=int(item), sounds=sounds, active=min(tick, duration),
               cutoffs=[16] * len(sounds), replays=36, food_gain=gain if finished else 0,
               in_hand=container if finished else int(item), completed=finished)


# Both the focused food probe and full registry require every ordinary stack.
FOOD_IDS = ("199 260 282 297 319 320 322 349 350 357 360 363 364 365 366 367 375 411 "
            "412 413 423 424 515 516 517 518 584 585 650 656 657 659 660 661 685 686 701 720")


def validate_samples(cases):
    # The registry cannot express these fixtures. Keep the sampled cases
    # explicit so an accidentally skipped test cannot shrink a green report.
    groups = {
        "husbandry": "wolf saddle sheep/Grass sheep/Stone",
        "silk": ("Stone Grass CoalOre Glass GlassPane Ice Clay Snow Melon Glowstone Bookshelf "
                 "RedstoneOre GlowingOre LapisOre DiamondOre EmeraldOre DeepslateEmeraldOre EmeraldBlock Mycelium PlacedSpruceLeaves "
                 "SnowLayer BrownMushroomBlock RedMushroomBlock CopperOre DeepslateCopperOre "
                 "SeaLantern GoldOre IronOre AncientDebris DeepslateCoalOre DeepslateDiamondOre "
                 "DeepslateGoldOre DeepslateIronOre DeepslateLapisOre DeepslateRedstoneOre "
                 "DeepslateGlowingOre NetherGoldOre"),
        "control": "WoodDoor Trapdoor FenceGate Piston StickyPiston crossed",
        "timing": "button",
        "detector": "Cart ChestCart FurnaceCart",
        "food": FOOD_IDS,
        "meal_effect": "322 365 367 375",
        "starvation": "Peaceful Easy Normal Hard",
        "cancel_meal": "release slot inventory pause reload death stack",
        "wake": "use walk damage broken leave approach",
        "cooked": "Chicken Pig Cow Mooshroom Cod Salmon",
        "displaced": ("RedstoneWire RedstoneTorch Repeater Lever StoneButton StonePlate WoodPlate "
                      "Torch CopperTorch Ladder Pumpkin JackOLantern Melon Cobweb Cake CandleCake LitPinkCandleCake SnowLayer Fire DragonEgg"),
        "container": "furnace 282/Survival 282/Creative 335/Survival 335/Creative",
        "support": "Stone Planks Glass Slab Leaves Fence Air",
        "mount": ("RedstoneWire Repeater StonePlate WoodPlate PoweredRail DetectorRail Rail "
                  "Lever StoneButton RedstoneTorch WoodDoor IronDoor"),
        "encounter": "Dragon",
        "flood": "RedstoneWire RedstoneTorch Repeater Lever StoneButton",
    }
    colors = ("White Orange Magenta LightBlue Yellow Lime Pink Gray LightGray "
              "Cyan Purple Blue Brown Green Red Black").split()
    groups["silk"] += "".join(f" {color}{material}" for color in colors
                              for material in ("StainedGlass", "StainedGlassPane", "StainedGlassPaneWaterlogged"))
    groups["silk"] += " CrimsonNylium WarpedNylium"
    woods = "Oak Spruce Birch Jungle Acacia DarkOak Mangrove Cherry PaleOak Poplar Crimson Warped Bamboo".split()
    groups["displaced"] += "".join(f" {wood}Button" for wood in woods)
    groups["displaced"] += "".join(f" {wood}PressurePlate" for wood in woods[1:])
    groups["displaced"] += " LightWeightedPressurePlate HeavyWeightedPressurePlate"
    groups["silk"] += "".join(f" {vine}{suffix}" for vine in ("WeepingVines", "TwistingVines")
                              for suffix in ("", "Plant", *range(1, 26)))
    for group, keys in groups.items():
        require(group, cases.get(group, {}).keys(), keys.split())
    validate_families(cases.get("family", {}))
    validate_signals(cases)
    validate_travel(cases)
    validate_transactions(cases)
    validate_landings(cases)
    dynamics.validate_shore(cases)
    interactions.validate_shelter(cases)
    climates.validate(cases)
    climates.validate_fishing(cases)
    fauna.validate_cures(cases)
    fauna.validate_water(cases)
    fauna.validate_age(cases)
    fauna.validate_yields(cases)
    fauna.validate_squid_ink(cases)
    interactions.validate_followers(cases)
    interactions.validate_conduction(cases)
    interactions.validate_surfaces(cases)
    interactions.validate_upper_dispenser(cases)
    interactions.validate_dispenser_saves(cases)
    dynamics.validate_energy(cases)
    dynamics.validate_effort(cases)
    interactions.validate_catalog_edit(cases)
    interactions.validate_young_aim(cases)
    interactions.validate_uses(cases)
    interactions.validate_signs(cases)
    interactions.validate_boards(cases)
    interactions.validate_sign_dyes(cases)
    interactions.validate_leather(cases)
    interactions.validate_maps(cases)
    interactions.validate_cart_focus(cases)
    interactions.validate_cart_meals(cases)
    interactions.validate_return(cases)
    interactions.validate_direct_meals(cases)
    interactions.validate_tree_space(cases)
    interactions.validate_receipts(cases)
    interactions.validate_body_paths(cases)
    dynamics.validate_device_sounds(cases)
    interactions.validate_farm_pairs(cases)
    interactions.validate_bed_placement(cases)
    interactions.validate_ranch(cases)
    dynamics.validate_notes(cases)
    dynamics.validate_gravity(cases)
    dynamics.validate_water_updates(cases)
    dynamics.validate_pressure(cases)
    dynamics.validate_switches(cases)
    dynamics.validate_cauldrons(cases)
    dynamics.validate_catchment(cases)
    workshops.validate_craft_gestures(cases)
    workshops.validate_generated_chests(cases)
    workshops.validate_wharf(cases)
    workshops.validate_stand(cases)
    hoppers.validate(cases)
    hoppers.validate_freight(cases)
    hoppers.validate_physics(cases)
    workshops.validate_brewing_visits(cases)
    workshops.validate_bottle_use(cases)
    workshops.validate_furnace_credit(cases)
    validate_meal_cues(cases)
    hours = {"Clear": (12522,12523,23477,23478), "Rain": (12001,12002,23998,23999),
             "Thunder": (0,6000,18000)}
    require("sleep", cases["sleep"].keys(),
            (f"{weather}/{hour}/{advance}" for weather, hours_of_day in hours.items()
             for hour in hours_of_day for advance in ("true", "false")))
    require("sleep_threat", cases["sleep_threat"].keys(),
            (f"{kind}/{context}" for kind in cases["mob"]
             for context in ("near", "above", "dead", "builder")))
    require("sleep_space", cases["sleep_space"].keys(),
            ("orphan", "distant", "blocked", "closed_later"))
    materials = "Bookshelf Snow Clay DoubleSlab LapisOre RedstoneOre GlowingOre Melon Glowstone EmeraldOre DeepslateEmeraldOre EmeraldBlock"
    materials += " CopperOre DeepslateCopperOre GoldOre IronOre AncientDebris NetherGoldOre SeaLantern"
    materials += " DeepslateCoalOre DeepslateDiamondOre DeepslateGoldOre DeepslateIronOre"
    materials += " DeepslateLapisOre DeepslateRedstoneOre DeepslateGlowingOre"
    require("yield", cases["yield"].keys(),
            (f"{kind}/{level}" for kind in materials.split() for level in (0, 3)))
    climates.validate_ice(cases)

    parts = "RedstoneWire Repeater StonePlate WoodPlate PoweredRail DetectorRail Rail WoodDoor IronDoor Torch CopperTorch"
    require("moving_floor", cases["moving_floor"].keys(),
            (f"{part}/{n}" for part in parts.split() for n in (1, 2)))
    require("moving_mount", cases["moving_mount"].keys(),
            (f"{mover}/{part}" for mover in ("Piston", "StickyPiston", "Sand", "Gravel")
             for part in ("Lever", "StoneButton", "RedstoneTorch")))
    pistons = ("Piston", "StickyPiston")
    require("pair", cases["pair"].keys(),
            (f"{piston}/{part}/{half}" for piston in pistons
             for part in ("WoodDoor", "IronDoor", "Bed") for half in (0, 1)))
    require("crossing", cases["crossing"].keys(),
            (f"{owner}/{other}" for owner in pistons for other in pistons))
    sides = ("north", "east", "south", "west")
    require("flow", cases["flow"].keys(),
            (f"{world}/{fluid}/{side}" for world in ("Uplands", "Nether", "End")
             for fluid in ("Water", "Lava") if (world, fluid) != ("Nether", "Water") for side in sides))
    require("cooling", cases["cooling"].keys(),
            (f"{lava}/{side}" for lava in ("Lava", "FlowingLava") for side in (*sides, "above", "below")))
    require("spring", cases["spring"].keys(),
            (f"{fluid}/{floor}/{mask}" for fluid in ("Water", "Lava")
             for floor in ("Stone", "Air", "Water") if (fluid, floor) != ("Lava", "Water")
             for mask in range(1, 16)))


def validate_health(cases):
    modes = ("Survival", "Hardcore")
    causes = ("direct", "drink", "splash", "bed", "pearl", "blast", "starvation")
    require("fatal", cases.get("fatal", {}).keys(), (f"{mode}/{cause}" for mode in modes for cause in causes))
    for key, facts in cases["fatal"].items():
        mode, cause = key.split("/")
        expect(facts, f"fatal/{key}", deaths=1, poison=0, saved=True,
               after_respawn=0 if mode == "Hardcore" else 20,
               drops=[4, 17, 264, 298, 374 if cause == "drink" else 373])

    timed = {key: facts["dose"]["ticks"] for key, facts in cases["bottle"].items()
             if facts["dose"] and not facts["dose"]["splash"] and facts["dose"]["ticks"] > 1}
    require("timed_drink", cases.get("timed_drink", {}).keys(),
            (f"{mode}/{key}" for mode in (*modes, "Creative") for key in timed))
    for key, facts in cases["timed_drink"].items():
        meta = key.split("/")[1]
        measured = timed[meta]
        live = {"8257": 1800, "8260": 1800, "8228": 432}.get(meta, measured)
        expect(facts, f"timed_drink/{key}", measured_ticks=measured, ticks=live, remaining=0,
               saved=True, speed_after=1)
    require("brew_view", cases.get("brew_view", {}).keys(), cases["brew"].keys())
    for key, facts in cases["brew_view"].items():
        expect(facts, f"brew_view/{key}", finished=401, viewers=2, output=cases["brew"][key]["output"])
    for key, facts in cases["health"].items():
        expect(facts, f"health/{key}", at_zero=0, after_regeneration=facts["health"])


def validate_species(cases, world):
    # The launch catalog uses older labels for five species. A permutation
    # of valid IDs would otherwise attach the wrong article to each case.
    aliases = {"PigZombie": "Pigman", "LavaSlime": "MagmaCube", "EnderDragon": "Dragon",
               "MushroomCow": "Mooshroom", "SnowMan": "SnowGolem"}
    # Preserve the frozen launch records. New animals use their own spawn egg metadata.
    roster = {"Horse": 100, "TropicalFish": 121, "Cod": 122, "Salmon": 123, "Pufferfish": 124, "GlowSquid": 125, "Bee": 127,
              "Husk": 128, "Stray": 129, "Bogged": 130, "Breeze": 131}
    for row in world:
        if row["registry"] == "entity" and row["launch_role"] == "reachable mob type":
            name = row["reference_name"]
            key = aliases.get(name, name)
            if key in roster or int(row["id"]) in roster.values():
                raise ValueError(f"duplicate species {key}")
            roster[key] = int(row["id"])
    require("encounter", cases["encounter"].keys(), ["Dragon"])
    expect(cases["encounter"]["Dragon"], "encounter/Dragon", entity=roster.pop("Dragon"))
    # Incubated species and End City sentries have no launch registry ID.
    unregistered = {"HappyGhast": 20, "Frog": 10, "Sniffer": 14, "Turtle": 30, "Shulker": 30}
    for name in unregistered:
        if name in roster:
            raise ValueError(f"duplicate species {name}")
    for group in ("mob", "loot", "health", "sight"):
        keys = roster.keys() | unregistered.keys() if group == "health" else roster.keys()
        require(group, cases[group].keys(), keys)
        for name, entity in roster.items():
            expect(cases[group][name], f"{group}/{name}", entity=entity)
    for name, hp in unregistered.items():
        expect(cases["health"][name], f"health/{name}", entity=None, form="adult", health=hp)
    forms = {"Wolf": "wild", "Zombie": "ordinary", "Pigman": "ordinary",
             "Slime": "large", "MagmaCube": "large"}
    for name in roster:
        expect(cases["health"][name], f"health/{name}", form=forms.get(name, "adult"))
        expect(cases["loot"][name], f"loot/{name}", samples=256,
               offspring=[2, 4] if name in {"Slime", "MagmaCube"} else [0, 0])
    husbandry = {"wolf": "Wolf", "saddle": "Pig", "sheep": "Sheep"}
    for group in ("cooked", "family", "husbandry"):
        for key, row in cases[group].items():
            name = key.split("/")[0]
            if group == "husbandry":
                name = husbandry[name]
            expect(row, f"{group}/{key}", entity=roster[name])


def validate_signal_names(cases):
    # Check lookup keys separately from the matrix of numeric observations.
    names = {}
    seen = set()
    for state in cases["state"].values():
        name = state["name"]
        if name in seen:
            raise ValueError(f"duplicate state name {name}")
        seen.add(name)
        if state["base"]:
            names[name] = state["material"]
    for key, row in cases["circuit"].items():
        if key.count("/") != 2:
            raise ValueError(f"invalid circuit key {key}")
        source, receiver, direction = key.split("/")
        expect(row, f"circuit/{key}", source=names[source], receiver=names[receiver],
               direction=direction)
    for key, row in cases["inverter"].items():
        expect(row, f"inverter/{key}", source=names[key])


def validate_transmission(key, row):
    # The redstone block is a power source even though it cannot relay power.
    source = row["material"] == 4276
    if source:
        expect(row, f"transmission/{key}", name="RedstoneBlock", conducts=False)
    if set(row["signals"].values()) != {15 if source or row["conducts"] else 0}:
        raise ValueError(f"directional signal mismatch for {key}")


def validate(cases):
    require("registry", cases["registry"].keys(), ["live"])
    validate_samples(cases)
    validate_health(cases)
    elixirs.validate(cases)
    registry = cases["registry"]["live"]
    require("serving", cases["serving"].keys(), map(str, range(1, 8)))
    require("plant", cases.get("plant", {}).keys(),
            (f"{world}/{item}" for world in ("surface", "nether", "end")
             for item in (59, 104, 105, 115, 295, 361, 362, 372)))
    for key, facts in cases["plant"].items():
        expect(facts, f"plant/{key}", trials=16, edits=3, spent=3, age=0)

    for group in ("state", "harvest", "piston", "transmission"):
        require(group, cases[group].keys(), map(str, range(registry["states"])))
    for key, state in cases["state"].items():
        row = cases["transmission"][key]
        require(f"transmission/{key}", row["signals"].keys(), ("north", "south", "east", "west"))
        validate_transmission(key, row)
        for group in ("harvest", "piston", "transmission"):
            if any(cases[group][key][k] != state[k] for k in ("name", "material")):
                raise ValueError(f"{group}/{key} is for a different material")

    items = current_items(rows(CATALOG / "content.csv"), rows(ROOT / "survival/content.csv"),
                          rows(ROOT / "survival/current.csv"))
    require("items", cases["item"].keys(), (row["id"] for row in items))
    require("fuel", cases["fuel"].keys(), (row["id"] for row in items if int(row["fuel_ticks"])))
    durability.validate(cases)
    durability.validate_registry(cases["item"], items, list(rows(ROOT / "survival/equipment.csv")))
    # Crops use seeds, pods or produce. Hanging mounts, tripwire and
    # powder snow also have separate portable items.
    # The End gateway, frosted ice and air variants are world-only materials.
    indirect = [180, 212, 213, 247, 248, 4178, 4229, 4233, 4253, 4254, 4255,
                4273, 4274, 4280, 4283, 4308, 4367, 4368, 4371, 4382, 4386, 4392, 4393]
    materials = indirect + [int(row["id"]) for row in items if row["block_key"]]
    require("materials", (s["material"] for s in cases["state"].values() if s["base"]),
            [0] + materials)
    require("tools", cases["tools"].keys(), map(str, materials))
    tool_names = mining.TOOLS.values()
    for key, result in cases["tools"].items():
        for field in ("ticks", "drops"):
            require(f"tools/{key}/{field}", result[field].keys(), tool_names)
    validate_mining(cases, registry["states"])
    mining.validate_state_times(cases)
    mining.validate_apiary(cases)
    require("craft", cases["craft"].keys(), map(str, range(registry["recipes"])))
    # Workshop rows with an existing key refine the pinned recipe in place.
    recipes_by_key = {}
    for path in (CATALOG / "recipes.csv", ROOT / "survival/recipes.csv"):
        seen = set()
        for row in rows(path):
            key = row["reference_row"]
            if not key or key in seen:
                raise ValueError(f"missing or duplicate recipe key {key!r} in {path}")
            seen.add(key)
            recipes_by_key[key] = row
    recipes = list(recipes_by_key.values())
    require("smelt", cases["smelt"].keys(),
            (smelt_key(r["input_id_meta_count"]) for r in recipes if r["type"] == "furnace"))
    if len(recipes) != registry["recipes"] + registry["smelting"] or len(items) != registry["items"]:
        raise ValueError("registry and checked-in content sizes disagree")

    validate_content(cases, items, recipes)
    validate_layouts(cases["craft"])
    goals = list(rows(CATALOG / "achievements.csv"))
    # Keep the 27 recorded launch goals separate from current additions.
    goals.append(dict(goal_key="localBrewery", prerequisite_key="", map_column=4, map_row=8))
    goals.extend([
        dict(goal_key="consumeItem", prerequisite_key="", map_column=-3, map_row=-3),
        dict(goal_key="plantSeed", prerequisite_key="", map_column=-3, map_row=-5),
        dict(goal_key="balancedDiet", prerequisite_key="consumeItem", map_column=-5, map_row=-3),
    ])
    require("goal", cases["goal"].keys(), (row["goal_key"] for row in goals))
    for row in goals:
        key = row["goal_key"]
        expect(cases["goal"][key], f"goal/{key}", parent=row["prerequisite_key"] or None,
               cell=[int(row["map_column"]), int(row["map_row"])], saved=True)

    if len(cases["bottle"]) != 73 or sum(len(b["ingredients"]) for b in cases["bottle"].values()) != 161:
        raise ValueError("unexpected historical bottle or transition count")
    flasks = {k.removeprefix("373/"): row["result"][1] for k, row in cases["elixir_brew"].items()
              if k.startswith("373/") and row["result"][0] == 373}
    require("brew", cases["brew"].keys(), flasks.keys())
    for key, facts in cases["brew"].items():
        # A turtle shell occupies the entire slot by itself.
        expect(facts, f"brew/{key}", output=flasks[key], ticks=400,
               remaining=int(facts["ingredient"] != 588), interrupted=0)
        if key != f"{facts['input']}/{facts['ingredient']}":
            raise ValueError(f"brew/{key} does not describe its input pair")

    world = list(rows(CATALOG / "world-registry.csv"))
    spells = [r for r in world if r["registry"] == "enchantment"]
    require("enchantment", cases["enchantment"].keys(), (r["id"] for r in spells))
    for row in spells:
        key = row["id"]
        expect(cases["enchantment"][key], f"enchantment/{key}", name=row["reference_name"],
               ranks=list(range(int(row["min_level"]), int(row["max_level"]) + 1)))

    validate_species(cases, world)
    validate_signal_names(cases)
    inputs = (28, 55, 69, 70, 72, 76, 77, 93)
    outputs = (23, 25, 27, 29, 33, 46, 55, 64, 71, 93, 96, 107, 123)
    require("circuit", ((row["source"], row["receiver"], row["direction"])
                        for row in cases["circuit"].values()),
            ((a, b, d) for a in inputs for b in outputs for d in ("east", "west", "north", "south")))
    horizontal = ([1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1])
    require("repeater", cases["repeater"].keys(),
            (f"{axis}/{setting}" for axis in horizontal for setting in (1, 2, 3, 4)))
    validate_piston_heads(cases.get("piston_head", {}))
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

    data = {"schema": 1, "cases": {}, "checks": [], "reference": None}
    stage = "Checkout"
    try:
        data["commit"] = git("rev-parse", "HEAD")
        data["modified"] = bool(git("status", "--porcelain", "--untracked-files=normal"))
        stage = "Simulation"
        data["cases"] = cases = simulate()
        stage = "Coverage"
        validate(cases)
        data["registry"] = registry = cases.pop("registry")["live"]
        if args.graph:
            stage = "Reference comparison"
            data["reference"], data["checks"] = reference.compare(cases, args.graph, args.reviews)
            durability.check_sources(data["checks"])
        stage = "Checkout"
        if git("rev-parse", "HEAD") != data["commit"]:
            raise ValueError("Checkout revision changed during validation")
    except Exception as error:
        # A failed run must never leave the last green report in its place.
        # Keep partial observations for debugging without scoring them.
        probes = []
        if isinstance(error, ProbeFailure):
            data["cases"] = error.cases
            probes = error.failures
        data["cases"].pop("registry", None)
        data["checks"] = []
        data["reference"] = None
        data["failure"] = {"stage": stage, "message": str(error), "probes": probes}
        write_report(data)
        raise
    write_report(data)
    print(f"RustCraft {registry['version']} · {sum(map(len, cases.values()))} cases")
    print("  ".join(f"{k} {len(v)}" for k, v in sorted(cases.items())))
    counts = Counter(c["status"] for c in data["checks"])
    if args.graph:
        indexed = data["reference"].get("index_commit")
        if indexed and indexed != data["commit"]:
            print(f"Graph indexed at {indexed}, simulation at {data['commit']}", file=sys.stderr)
        print("Reference measurements · " + "  ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    else:
        print("Simulation only. Supply --graph to compare local references.")
    print(OUTPUT / "index.html")
    if args.strict and (counts["different"] or counts["stale"]):
        raise SystemExit(1)


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, ValueError, ProbeFailure, sqlite3.Error, subprocess.SubprocessError) as error:
        sys.exit(f"Validation stopped — {error}")
