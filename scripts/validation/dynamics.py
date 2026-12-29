"""Checks for events that depend on surface contact and world updates."""
from itertools import product
from math import isfinite

from checks import expect, require


def combinations(*dimensions):
    return ("/".join(map(str, parts)) for parts in product(*dimensions))


SHORE = {"Water": 9, "FlowingWater": 8, "WaterFlow7": 8, "FallingWater": 8,
         "Ice": 79, "PackedIce": 4171, "BlueIce": 4172, "Lava": 11, "Air": 0}


def validate_shore(cases):
    rays = cases.get("shore_ray", {})
    require("shore_ray", rays.keys(),
            combinations(("Survival", "Creative"), ("bank", "low", "high"),
                         SHORE, range(1, 7), (111, 333, 325, 374, 1)))
    for key, row in rays.items():
        validate_shore_ray(key, row)
    lanes = cases.get("boat_lane", {})
    require("boat_lane", lanes.keys(),
            combinations(("Stone", "SoulSand"), ("clear", "pad", "stone", "roof", "boat", "lava"),
                         ("false", "true")))
    for key, row in lanes.items():
        floor, hazard, saved = key.split("/")
        pad = int(hazard == "pad")
        expect(row, f"boat_lane/{key}", rest=12, ticks=60, pads=pad, edits=pad, health=20, mounted=True)
        x = row.get("x")
        open_water = hazard in ("clear", "pad")
        # Starting at x=0.5, apply water drag and a forward stroke 60 times.
        speed, destination = 0., 0.5
        for _ in range(60):
            speed = 0.9 * speed + 0.04
            destination += speed
        if (type(x) not in (float, int) or not isfinite(x)
                or not (abs(x - destination) < 0.001 if open_water else 3 < x < 4)):
            raise ValueError(f"boat_lane/{key}/x travel outside the lane")
        if saved == "true":
            other = lanes[f"{floor}/{hazard}/false"].get("x")
            if type(other) not in (float, int) or abs(other - x) > 0.001:
                raise ValueError(f"boat_lane/{key}/x changed across the checkpoint")


def validate_shore_ray(key, row):
    mode, pose, surface, depth, token = key.split("/")
    item = int(token)
    label = f"shore_ray/{key}"
    free = mode == "Creative"
    material = SHORE[surface]
    z = 3 if pose == "bank" and surface == "WaterFlow7" else 4
    if item == 325 and material == 8:
        # A source-only ray through a pure current reaches the stone floor
        # only within five blocks. The bank view crosses one extra column.
        limit = {"bank": 1, "low": 3, "high": 2}[pose]
        floor = [4, 99 - int(depth), 3 if pose == "bank" else 4]
        expect(row, label, hit=floor if int(depth) <= limit else None)
    elif item != 1 and material:
        expect(row, label, hit=[4, 99, z])
    pad = item == 111 and material in (9, 79) and pose != "low"
    ice_lane = surface in ("PackedIce", "BlueIce")
    boat = item == 333 and (material in (8, 9) or ice_lane) and (pose != "low" or surface == "WaterFlow7")
    scoop = item == 325 and material in (9, 11)
    filled = item == 374 and material == 9
    held = item
    if not free:
        if filled:
            held = 373
        elif scoop:
            held = 326 if material == 9 else 327
        elif pad or boat or (item == 1 and row["edit"] is not None):
            held = 0
    expect(row, label, held=held, water_bottles=int(filled))
    if item != 1:
        edit = [4, 99, 4] if scoop else [4, 100, 4] if pad else None
        expect(row, label, edit=edit, support=0 if scoop else material)
    if not boat:
        expect(row, label, boat=None)
    else:
        at = row.get("boat")
        if (not isinstance(at, list) or len(at) != 3 or at[0] != 4.5 or at[2] != z + 0.5
                or type(at[1]) not in (int, float)
                or (at[1] != 100 if ice_lane else not 99 <= at[1] < 100)):
            raise ValueError(f"{label}/boat was not on the targeted surface")


def validate_cauldrons(cases):
    states = (118, 312, 313, 314)
    # Entries give the destination level and replacement item for accepted
    # exchanges. A water bucket fills any remaining capacity in one pour.
    transfers = {
        325: {3: (0, 326)},
        326: dict.fromkeys(range(3), (3, 325)),
        327: dict.fromkeys(range(4), (None, 325)),
        373: {0: (1, 374), 1: (2, 374), 2: (3, 374)},
        374: {1: (0, 373), 2: (1, 373), 3: (2, 373)},
    }
    rows = cases.get("cauldron", {})
    require("cauldron", rows.keys(),
            combinations(("Survival", "Creative", "Hardcore"), range(4), transfers))
    for key, row in rows.items():
        mode, token, vessel = key.split("/")
        before, held = int(token), int(vessel)
        water, result = transfers[held].get(before, (before, held))
        hand = held if mode == "Creative" else result
        state = 8529 if water is None else states[water]
        expect(row, f"cauldron/{key}", water=water, state=state,
               hand={"id": hand, "count": 1, "meta": 0}, used=int(water != before), adjacent=0)


def validate_pressure(cases):
    materials = {"StonePlate": 70, "WoodPlate": 72, "DetectorRail": 28}
    living = ("player", "sheep", "calf", "ghast", "chicken")
    overlaps = cases.get("plate_overlap", {})
    require("plate_overlap", overlaps.keys(), combinations(materials, (*living, "pickup", "egg")))
    for key, row in overlaps.items():
        plate, visitor = key.split("/")
        closes = plate == "WoodPlate" or (plate == "StonePlate" and visitor in living)
        expect(row, f"plate_overlap/{key}", active=14 if closes else 0, trials=42,
               material=materials[plate])
    swaps = cases.get("plate_handoff", {})
    require("plate_handoff", swaps.keys(), ("StonePlate/pickup", "WoodPlate/pickup"))
    for key, row in swaps.items():
        expect(row, f"plate_handoff/{key}", notes=[1], release=41 if key.startswith("Wood") else 21)
    carts = ("Cart", "ChestCart", "FurnaceCart")
    parked = cases.get("detector_park", {})
    require("detector_park", parked.keys(),
            combinations(carts, ("east", "west", "diagonal"), ("warm", "evict", "reload")))
    for key, row in parked.items():
        expect(row, f"detector_park/{key}", notes=[1], drops=[4], release=61)
    moving = cases.get("detector_cross", {})
    require("detector_cross", moving.keys(), combinations(carts, ("east", "west", "north", "south")))
    for key, row in moving.items():
        expect(row, f"detector_cross/{key}", center=4, rise=3, release=23)


def validate_switches(cases):
    """Cover every pressed pose, mounting surface and portable variant."""
    controls = cases.get("switch_control", {})
    states = {key: row for key, row in cases["state"].items()
              if row["material"] in (72, 206, 207, 208)}
    released = {str(row["released"]) for row in controls.values()}
    require("switch states", [*controls, *released], states.keys())
    wall = ((0, 0, 1), (-1, 0, 0), (0, 0, -1), (1, 0, 0))
    floor, ceiling = (0, -1, 0), (0, 1, 0)
    expected = [(72, meta, floor, None, 15) for meta in range(13)]
    expected += [(206, meta, anchor, turn, 15)
                 for meta, turn in product(range(13), range(4))
                 for anchor in (floor, ceiling, wall[turn])]
    expected += [(item, 0, floor, None, power)
                 for item, power in product((207, 208), range(1, 16))]
    require("switch_control", ((row["material"], row["variant"], tuple(row["anchor"]),
                                row["turn"], row["power"]) for row in controls.values()), expected)
    for key, row in controls.items():
        ref = f"switch_control/{key}"
        item, meta = row["material"], row["variant"]
        base = states[str(row["released"])]["name"]
        power = row["power"]
        down = f"Down{base}" if item in (72, 206) else f"{base}{power}"
        expect(states[key], f"state/{key}", name=down)
        tag = 0 if (item, meta) == (72, 0) else {"material": meta}
        pick = dict(id=item, meta=tag, count=1)
        for state in (key, str(row["released"])):
            expect(states[state], f"state/{state}", material=item, variant=meta,
                   instrument="Bass" if item == 72 else "Harp", height=0, light=0, hardness=0.5, pick=pick)
            expect(cases["piston"][state], f"piston/{state}", response="displace")
            name = states[state]["name"]
            if name in cases["displaced"]:
                expect(cases["displaced"][name], f"displaced/{name}", material=item,
                       drops=[pick], outlet_power=15)
        bodies, period, pitches = {
            72: (1, 20, [80, 70]), 206: (0, 30, [60, 50]),
            207: (power, 10, [75, 65]), 208: (10 * power, 10, [75, 65]),
        }[item]
        volume = 40 if (item, meta) == (206, 7) else 30
        fuel = 0 if meta in (10, 11) else {72: 300, 206: 100}.get(item, 0)
        expect(row, ref, bodies=bodies, clicks=[0, period], pitch=pitches,
               volume=[volume, volume], fuel=fuel)


def validate_water_updates(cases):
    parts = {"RedstoneWire": (55, 331), "Repeater": (93, 356), "RedstoneTorch": (76, 76),
             "Lever": (69, 69), "StoneButton": (77, 77), "Torch": (50, 50)}
    replacement = cases.get("wash_replace", {})
    require("wash_replace", replacement.keys(), combinations(parts, ("StoneButton", "Dispenser")))
    for key, row in replacement.items():
        old, new = key.split("/")
        block, item = parts[old]
        dispense = new == "Dispenser"
        drops = [item, 264] if dispense else [item]
        expect(row, f"wash_replace/{key}", material=block,
               drops=[dict(id=i, meta=0, count=1) for i in drops],
               delivery=7 if dispense else None, high_ticks=0 if dispense else 19)
    supported = cases.get("wash_support", {})
    require("wash_support", supported.keys(),
            combinations(("Trapdoor", "Piston"), sorted(parts.keys() - {"RedstoneWire"})))
    for key, row in supported.items():
        block, item = parts[key.split("/")[1]]
        expect(row, f"wash_support/{key}", drops=[dict(id=item, meta=0, count=1)], material=block)
    arrivals = {"continuous": 5, "swap": 8, "gap": 9}
    flows = cases.get("wash_inlet", {})
    require("wash_inlet", flows.keys(), combinations(("above", "side"), arrivals))
    for key, row in flows.items():
        expect(row, f"wash_inlet/{key}", washed_at=arrivals[key.split("/")[1]],
               material=77, drops=[dict(id=77, meta=0, count=1)])


LOOSE = {"Sand": 12, "Gravel": 13, "DragonEgg": 122}


def validate_gravity(cases):
    visits = cases.get("gravity_visit", {})
    occupied = ("head", "feet", "edge", "corner")
    require("gravity_visit", visits.keys(),
            combinations(LOOSE, (1, 123), occupied + ("above", "tangent", "departed")))
    for key, row in visits.items():
        block, _, path = key.split("/")
        material = LOOSE[block]
        expect(row, f"gravity_visit/{key}", material=material, impact=14 if path == "head" else 16,
               drops=[material] if path in occupied else [], terrain=0 if path in occupied else material)
    edits = cases.get("gravity_edit", {})
    obstacles = {"torch": (14, 50), "chest": (14, 54), "filled": (15, 1),
                 "ceiling": (3, 0), "shift": (25, 34), "retract": (25, None)}
    require("gravity_edit", edits.keys(), combinations(LOOSE, obstacles))
    for key, row in edits.items():
        block, path = key.split("/")
        material = LOOSE[block]
        finish, terrain = obstacles[path]
        dislodged = path == "shift" and block == "DragonEgg"
        if dislodged:
            finish = 17
        expect(row, f"gravity_edit/{key}", material=material, finish=finish,
               terrain=material if terrain is None else terrain,
               drops=[material] if dislodged or path in ("torch", "filled", "ceiling") else [],
               stored=dict(id=264, count=7, meta=0) if path == "chest" else None)


def validate_notes(cases):
    bases = cases.get("note_base", {})
    require("note_base", bases.keys(), cases["state"].keys())
    pitches = list(range(1, 25)) + [0, 1]
    for key, row in bases.items():
        state = cases["state"][key]
        expect(row, f"note_base/{key}", name=state["name"], material=state["material"],
               instrument=state["instrument"], pitches=pitches, saved=12, uncovered=1,
               events=[26, 0, 0, 0])
    triggers = cases.get("note_trigger", {})
    require("note_trigger", triggers.keys(), ("Survival", "Hardcore", "Creative", "power", "range"))
    for mode in ("Survival", "Hardcore"):
        expect(triggers[mode], f"note_trigger/{mode}", setting=1, ticks=[0, 2, 4, 6])
    expect(triggers["Creative"], "note_trigger/Creative", setting=0, ticks=[0])
    expect(triggers["power"], "note_trigger/power", setting=1, ticks=[1, 9])
    expect(triggers["range"], "note_trigger/range", events=257, local=[1, 1, 0])


def validate_catchment(cases):
    weather = {"rain": "Rain", "thunder": "Thunder", "clear": "Clear",
               "lid": "Rain", "roof": "Rain", "water": "Rain", "distant": "Rain",
               "desert": "Rain", "snow": "Rain", "powder": "Rain",
               "end": "Rain", "nether": "Rain"}
    contacts = ("inside", "safe", "wall", "rim", "surface", "fall")
    rows = cases.get("catchment", {})
    require("catchment", rows.keys(), combinations((*weather, *contacts), range(4)))
    for key, row in rows.items():
        name, token = key.split("/")
        level = int(token)
        if name in weather:
            frozen = name == "powder" or (name == "snow" and level == 0)
            filling = frozen or name in ("rain", "thunder")
            after = min(3, level + 1) if filling else level
            expect(row, f"catchment/{key}", water=None if frozen else after,
                   powder=after if frozen else None, weather=weather[name], edit=after != level)
        else:
            spent = name in ("inside", "fall") and level > 0
            extinguished = spent or name == "safe"
            fire = 0 if extinguished else (69 if name == "fall" else 99)
            health = 13 if name == "fall" else (20 if extinguished else 19)
            expect(row, f"catchment/{key}", water=level-int(spent), air=300,
                   health=health, fire=fire, edit=spent)


def validate_device_sounds(cases):
    rows = cases.get("device_sound", {})
    held = {"Lever": "Lever", "StoneButton": "Button", "StonePlate": "StonePlate",
            "WoodPlate": "WoodPlate", "WoodDoor": "WoodDoor", "Trapdoor": "Hatch",
            "FenceGate": "Gate"}
    powered = {"door": "WoodDoor", "iron": "IronDoor", "hatch": "Hatch",
               "gate": "Gate", "piston": "Piston", "sticky": "Piston"}
    sides = ("east", "west", "north", "south")
    require("device_sound", rows.keys(), [
        *(f"hand/{name}" for name in held),
        *combinations(["power"], (*powered, "blocked", "loaded", "empty"), sides),
    ])
    for key, row in rows.items():
        path, name, *_ = key.split("/")
        if name in ("loaded", "empty"):
            expected = [dict(tick=5, sound="Dispense" if name == "loaded" else "Empty",
                             radius=16, volume_percent=100)]
        elif name == "blocked":
            expected = []
        else:
            kind = held[name] if path == "hand" else powered[name]
            release = 8 if path == "power" else 21 if name in ("StoneButton", "WoodPlate", "StonePlate") else 4
            volume = 30 if kind in ("Lever", "Button", "WoodPlate", "StonePlate") else 50 if kind == "Piston" else 90
            expected = [dict(tick=t, sound=f"{kind}({active})",
                             radius=8 if kind == "Piston" else 16, volume_percent=volume)
                        for t, active in ((1, "true"), (release, "false"))]
        expect(row, f"device_sound/{key}", events=expected)


# Fixed-length solo routes, after collision. Columns are duration in ticks,
# horizontal and vertical movement in mm, exhaustion in thousandths and jumps.
EFFORT = {
    "walk": (20, 4317, 0, 0, 0), "hungry": (20, 4317, 0, 0, 0),
    "meal": (20, 863, 0, 0, 0), "sneak": (20, 1295, 0, 0, 0),
    "wall": (20, 0, 0, 0, 0), "sprint_wall": (20, 0, 0, 0, 0),
    "sprint": (20, 5612, 0, 561, 0), "diagonal": (20, 5612, 0, 561, 0),
    "slide": (20, 3968, 0, 397, 0), "slow_floor": (20, 2806, 0, 281, 0),
    "creative": (20, 5612, 0, 0, 0), "hardcore": (20, 5612, 0, 561, 0),
    "blocked_jump": (20, 0, 0, 0, 0), "jump": (1, 0, 375, 50, 1),
    "sprint_jump": (1, 409, 375, 200, 1), "held_jump": (20, 0, 1362, 100, 2),
    "fall": (20, 5612, -12200, 0, 0), "piston": (3, 1000, 0, 0, 0),
    "swim": (20, 2800, 0, 28, 0), "fast_swim": (20, 3640, 0, 36, 0),
    "rise": (20, 0, 3000, 30, 0), "sink": (20, 0, -1517, 0, 0),
    "drift": (20, 1390, 0, 14, 0), "swim_wall": (20, 0, 0, 0, 0),
    "downstream": (20, 4190, 0, 42, 0), "upstream": (20, 1410, 0, 14, 0),
}


def validate_effort(cases):
    routes = cases.get("effort", {})
    require("effort", routes.keys(), EFFORT.keys())
    for key, (ticks, distance, dy, spent, jumps) in EFFORT.items():
        expect(routes[key], f"effort/{key}", ticks=ticks, distance_mm=distance, dy_mm=dy,
               exhaustion_milli=spent, jumps=jumps)


def validate_energy(cases):
    rows = cases.get("energy", {})
    expected = {
        "impact": dict(health=18, spent=100), "blocked": dict(health=20, spent=0),
        "fall": dict(health=18, spent=0), "dig": dict(completed=1, spent=5),
        "below": dict(food=10, saturation=0.5, balance=3875),
        # The saved 4.0 balance is still pending. Only a strict excess
        # spends the half point of saturation, then food on the next charge.
        "at": dict(food=10, saturation=0.5, balance=4000),
        "over": dict(food=10, saturation=0, balance=4125),
        "carry": dict(food=9, saturation=0, balance=4000),
    }
    require("energy", rows.keys(), expected.keys())
    for key, facts in expected.items():
        expect(rows[key], key, **facts)
