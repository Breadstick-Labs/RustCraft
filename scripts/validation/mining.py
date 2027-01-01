"""Join the held mining clock to the independent material and harvest probes."""

from math import ceil
from struct import pack, unpack

from checks import expect, require

TOOLS = {"0": "hand", "359": "shears"}
for tier, ids in (
    ("wood", (270, 271, 269, 290)),
    ("stone", (274, 275, 273, 291)),
    ("iron", (257, 258, 256, 292)),
    ("diamond", (278, 279, 277, 293)),
    ("gold", (285, 286, 284, 294)),
):
    for kind, tool in zip(("pick", "axe", "shovel", "hoe"), ids):
        TOOLS[str(tool)] = f"{tier}_{kind}"

SPEED = {"wood": 2, "stone": 4, "iron": 6, "diamond": 8, "gold": 12}
CONDITIONS = ("ground", "air", "swim", "both")


# Tool probes use the first material of an item family. Slabs, stairs and walls
# share IDs across materials with different tools or hardness. Compare those
# states directly against the independent full-block timing rows.
_TIMING_BASE = {
    **{(item, meta): 251 if item <= 146 else 35
       for item in range(145, 149) for meta in range(16)},
    **{(150, meta): source
       for meta, source in enumerate((45, 4, 133, 48, 98, 112, 134, 24, 98))},
    (43, 2): 5, (44, 2): 5, (137, 1): 1, (137, 3): 121,
    (140, 1): 48, (140, 3): 24, (140, 4): 4, (140, 5): 121, (140, 6): 4,
}


def _single(value):
    return unpack("!f", pack("!f", value))[0]


def _ticks(hardness, speed, harvestable, penalty=1):
    """Reconstruct a constant hold from damage per tick, independent of work units."""
    if not hardness:
        return 1
    strength = _single(speed / penalty)
    damage = _single(_single(strength / _single(hardness)) / (30 if harvestable else 100))
    return max(1, ceil(1 / damage))


def _ground_ticks(state, name, tools):
    material, variant = state["material"], state.get("variant")
    # ID 157 starts with nylium. The two wart blocks and shroomlight are
    # hand-harvestable, hardness 1, with a bonus only for hoes. No other
    # single-material row shares that timing profile.
    if material == 157 and variant in (2, 3, 4):
        tier, _, kind = name.partition("_")
        return _ticks(1, SPEED[tier] if kind == "hoe" else 1, True)
    if material == 203 and state["name"] == "BambooShoot":
        return _ticks(1, 1, True)
    timing = _TIMING_BASE.get((material, variant), material)
    return tools[str(timing)]["ticks"][name]


# A quarry ID can group materials as different as windblown sand and
# smelted stone. Keep an independent clock per legal inventory variant.
_QUARRY = {
    161: (1.5,) * 6, 162: (0.8,) * 4 + (2, 3), 163: (0.5, 0.8, 0.8, 0.8, 2),
    164: (1.5,) * 6 + (2,) * 5, 165: (1.5,) * 6 + (0.8, 2, 0.8, 2),
    166: (1.5, 1.5, 1.5, 0.8), 167: (3,) + (3.5,) * 7,
    168: (1.5,) * 5 + (0.75,) * 4,
    **{item: (3.5,) * 4 + (1.5,) * 3 + (0.75,) * 3 for item in (169, 170, 173)},
    174: (1.25,) * 3 + (1.5, 1.5, 2, 1.5, 1.5, 1.5), 175: (2,) * 3,
    176: (1.5, 1.5, 2), 177: (1.5, 1.5, 2), 178: (0.5,), 179: (0.5,),
}


def quarry_timing(material, variant, tool):
    levels = _QUARRY[material]
    if type(variant) is not int or not 0 <= variant < len(levels):
        raise ValueError(f"unknown stone variant {material}/{variant}")
    sand = (material, variant) == (163, 0)
    effective = tool.endswith("_shovel" if sand else "_pick")
    collect = effective or sand or material in (178, 179)
    speed = SPEED[tool.split("_")[0]] if effective else 1
    return levels[variant], speed, collect


def copper_timing(material, variant, tool):
    # Gold is the quickest pick, but it cannot recover this grade of ore.
    levels = {218: (3, 4.5, 5), 219: (3,) * 8, 220: (3,) * 16, 221: (3,) * 8, 222: (0.6,), 223: (0,),
              224: (3,) * 8, 225: (3,) * 8, 226: (5,) * 8, 227: (3,) * 8,
              228: (3,) * 8, 229: (3,) * 8}
    if material not in levels or type(variant) is not int or not 0 <= variant < len(levels[material]):
        raise ValueError(f"unknown copper variant {material}/{variant}")
    if material in (222, 223):
        return levels[material][variant], 1, True
    effective = tool.endswith("_pick")
    tier = tool.partition("_")[0]
    harvestable = material == 228 or (effective and (material == 226 or tier in ("stone", "iron", "diamond")))
    return levels[material][variant], SPEED[tier] if effective else 1, harvestable


def fixture_timing(material, tool):
    if material == 214:
        hardness = 5
    elif material in (236, 237):
        hardness = 0.3 if material == 236 else 0.6
    elif material in (63, 68, 212, 213):
        hardness = 1
    else:
        hardness = 0.5
    kind = "_pick" if material in (207, 208, 214) else "_axe"
    effective = tool.endswith(kind)
    speed = SPEED[tool.split("_")[0]] if effective else 1
    return hardness, speed, effective or material != 214


def validate_apiary(cases):
    """Compare the 48 unoccupied homes across pick, hand, axe, Silk Touch and pistons."""
    homes = {key: row for key, row in cases["state"].items() if row["material"] in (236, 237)}
    measured = cases.get("apiary_harvest", {})
    require("apiary_harvest", measured.keys(), homes.keys())
    expected = {(item + face + (str(level) if level else "")): (material, level)
                for material, item in ((236, "BeeNest"), (237, "Beehive"))
                for face in ("", "East", "South", "West") for level in range(6)}
    require("bee poses", (home["name"] for home in homes.values()), expected.keys())
    for key, home in homes.items():
        material, level = expected[home["name"]]
        plain = dict(id=material, count=1, meta={"material": 0})
        regular = [plain] if material == 237 else []
        enchanted = [dict(plain, meta={"material": level})]
        expect(home, f"state/{key}", material=material, pick=plain)
        expect(cases["piston"][key], f"piston/{key}", response="stop")
        expect(cases["harvest"][key], f"harvest/{key}", tool=279,
               ticks=2 if material == 236 else 3, drops=regular)
        expect(measured[key], f"apiary_harvest/{key}", level=level, hand=regular,
               hand_ticks=9 if material == 236 else 18, silk=enchanted)


def validate_state_times(cases):
    states = cases["state"]
    samples = cases.get("mining_state", {})
    require("mining_state", samples.keys(), states.keys())
    totals = {(tool, env): dict(states=len(states), edits=0, instant=0, longest=0)
              for tool in TOOLS for env in CONDITIONS}
    for key, state in states.items():
        label = f"mining_state/{key}"
        sample = samples[key]
        material = state["material"]
        expect(sample, label, name=state["name"], material=material)
        # Hall fixtures share material IDs with breakable building blocks.
        # The state protects the puzzle despite its finite hardness.
        protected = state["name"] in ("HallCoffer", "TideSeal", "SunSeal")
        require(label, sample["tools"].keys(), TOOLS.keys())
        for tool, name in TOOLS.items():
            trial = sample["tools"][tool]
            ref = f"{label}/tools/{tool}"
            dry = _ground_ticks(state, name, cases["tools"]) if material and not protected else None
            if material in (63, 68, 72, 206, 207, 208, 212, 213, 214, 236, 237):
                hardness, speed, collect = fixture_timing(material, name)
                expect(state, label, hardness=hardness)
                expect(trial, ref, speed=speed, harvestable=collect)
                if _ticks(hardness, speed, collect) != dry:
                    raise ValueError(f"{ref} fixture timing changed")
            if material in (64, 85, 96, 107, 203, 204, 205):
                hardness = 3 if material in (64, 96) else 1 if material == 203 else 2
                tier, _, kind = name.partition("_")
                speed = SPEED[tier] if kind == "axe" and state["name"] != "BambooShoot" else 1
                expect(state, label, hardness=hardness)
                expect(trial, ref, speed=speed, harvestable=True)
                if _ticks(hardness, speed, True) != dry:
                    raise ValueError(f"{ref} fixture timing changed")
            if material in _QUARRY or 218 <= material <= 229:
                timing = quarry_timing if material in _QUARRY else copper_timing
                strength, speed, collect = timing(material, state["variant"], name)
                expect(state, label, hardness=strength)
                expect(trial, ref, speed=speed, harvestable=collect)
                observed = _ticks(strength, speed, collect)
                if state["variant"] == 0 and observed != dry:
                    raise ValueError(f"{ref} base material timing changed")
                dry = observed
            harvest = cases["harvest"][key]
            if str(harvest["tool"]) == tool:
                expect(harvest, f"harvest/{key}", ticks=dry)
            if dry is None:
                if trial is not None:
                    raise ValueError(f"{ref} changed a protected or empty cell")
                continue
            if not isinstance(trial, dict):
                raise ValueError(f"{ref} expected a completed break")
            fields = (*CONDITIONS, "repeat", "wear", "speed")
            require(ref, trial.keys(), (*fields, "harvestable"))
            if any(type(trial[c]) is not int for c in fields) or type(trial["harvestable"]) is not bool:
                raise ValueError(f"{ref} invalid duration or wear")
            if name == "shears":
                speeds = (2,) if material in (106, 4278) else (1, 5, 15)
            else:
                speeds = (1, SPEED.get(name.split("_")[0], 1))
            if trial["speed"] not in speeds:
                raise ValueError(f"{ref} invalid tool speed")
            # Apply both penalties before rounding. A 22.5 tick break
            # becomes 113 ticks when airborne and 563 with both penalties.
            factors = state["hardness"], trial["speed"], trial["harvestable"]
            if _ticks(*factors) != dry:
                raise ValueError(f"{ref} speed or harvest grade disagrees with ground timing")
            air = _ticks(*factors, penalty=5)
            both = _ticks(*factors, penalty=25)
            shearable = tool == "359" and material not in (51, 4233, 4328)
            wears = tool != "0" and (state["hardness"] > 0 or shearable)
            expect(trial, ref, ground=dry, air=air, swim=air, both=both,
                   repeat=dry + (5 if dry > 1 else 0), wear=int(wears))
            for env in CONDITIONS:
                acc = totals[tool, env]
                acc["edits"] += 1
                acc["instant"] += int(trial[env] == 1)
                acc["longest"] = max(acc["longest"], trial[env])
    for (tool, env), counts in totals.items():
        key = f"{tool}/{env}"
        expect(cases["mining_cycle"][key], f"mining_cycle/{key}", **counts)
