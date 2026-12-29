"""Negative controls for movement and contact probes."""
from itertools import product
from unittest import TestCase
from unittest.mock import patch

import dynamics


class Shore(TestCase):
    def test_empty_missing_or_unexpected_lanes_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "shore_ray coverage"):
            dynamics.validate_shore({})
        rays = {"/".join(map(str, args)): {} for args in product(
            ["Creative", "Survival"], ["low", "bank", "high"],
            ["Air", "Lava", "Water", "FlowingWater", "WaterFlow7", "FallingWater", "Ice", "PackedIce", "BlueIce"],
            range(1, 7), [325, 333, 1, 111, 374])}
        lanes = {}
        for floor, hazard, restored in product(
                ["SoulSand", "Stone"], ["clear", "pad", "stone", "roof", "lava", "boat"], ["true", "false"]):
            count = int(hazard == "pad")
            x = 20.90646 if hazard in ("clear", "pad") else 3.5
            lanes[f"{floor}/{hazard}/{restored}"] = dict(
                mounted=True, health=20, pads=count, edits=count, rest=12, ticks=60, x=x)
        cases = dict(shore_ray=rays, boat_lane=lanes)
        with patch.object(dynamics, "validate_shore_ray") as visit:
            dynamics.validate_shore(cases)
            self.assertEqual(visit.call_count, 1620)
            for key, field, bad in [
                ("Stone/pad/true", "pads", 0), ("SoulSand/clear/true", "mounted", False),
                ("Stone/clear/false", "x", 16.9), ("Stone/roof/false", "x", 16.8), ("Stone/boat/true", "x", 3.2),
            ]:
                with patch.dict(lanes[key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                    dynamics.validate_shore(cases)
            del lanes["Stone/lava/true"]
            with self.assertRaisesRegex(ValueError, "Stone/lava/true"):
                dynamics.validate_shore(cases)

    def test_the_front_surface_decides_consumption_and_support(self):
        base = dict(hit=[4, 99, 4], boat=None, support=9, edit=None, water_bottles=0)
        for key, before, after in [
            ("Survival/high/Water/6/325", dict(held=326, support=0, edit=[4, 99, 4]), dict(held=325)),
            ("Survival/bank/FlowingWater/1/325", dict(held=325, support=8, hit=[4, 98, 3]),
             dict(hit=[4, 99, 4])),
            ("Creative/high/FallingWater/3/325", dict(held=325, support=8, hit=None),
             dict(hit=[4, 96, 4])),
            ("Creative/bank/Water/5/374", dict(held=374, water_bottles=1), dict(water_bottles=0)),
            ("Survival/low/Ice/1/111", dict(held=111, support=79), dict(edit=[4, 100, 4])),
            ("Survival/bank/PackedIce/2/333", dict(held=0, support=4171, boat=[4.5, 100, 4.5]),
             dict(boat=[4.5, 99.9, 4.5])),
            ("Creative/high/BlueIce/6/333", dict(held=333, support=4172, boat=[4.5, 100, 4.5]),
             dict(boat=None)),
            ("Survival/low/BlueIce/3/333", dict(held=333, support=4172), dict(boat=[4.5, 100, 4.5])),
            ("Survival/high/PackedIce/5/111", dict(held=111, support=4171), dict(edit=[4, 100, 4])),
            ("Survival/low/Water/2/333", dict(held=333), dict(boat=[4.5, 99.9, 4.5])),
            ("Survival/bank/WaterFlow7/1/333", dict(held=0, support=8, hit=[4, 99, 3],
                                                    boat=[4.5, 99.08, 3.5]), dict(boat=[4.5, 99.08, 4.5])),
            ("Survival/high/FlowingWater/3/374", dict(held=374, support=8), dict(water_bottles=1)),
        ]:
            dynamics.validate_shore_ray(key, base | before)
            with self.assertRaises(ValueError):
                dynamics.validate_shore_ray(key, base | before | after)


class Basins(TestCase):
    def test_capacity_rejections_spill_nothing_and_every_exchange_balances(self):
        cases = {"cauldron": {}}
        for mode in ("Survival", "Hardcore", "Creative"):
            for level, vessel in product(range(4), [325, 326, 327, 373, 374]):
                step, other = {325: (-3, 326), 326: (3, 325), 327: (0, 327),
                               373: (1, 374), 374: (-1, 373)}[vessel]
                water = level + step if 0 <= level + step <= 3 else level
                if vessel == 326:
                    water = 3
                elif vessel == 327:
                    water, other = None, 325
                item = vessel if level == water or mode == "Creative" else other
                cases["cauldron"][f"{mode}/{level}/{vessel}"] = dict(
                    used=int(level != water), water=water,
                    state=8529 if water is None else (311 + water if water else 118),
                    hand=dict(id=item, count=1, meta=0), adjacent=0)
        dynamics.validate_cauldrons(cases)
        for key, field, bad in [
            ("Survival/3/327", "water", 3),
            ("Survival/0/327", "water", 0), ("Creative/0/327", "state", 118),
            ("Survival/0/327", "adjacent", 11), ("Survival/2/326", "used", 0),
            ("Hardcore/1/326", "water", 1), ("Survival/3/326", "used", 1),
            ("Creative/2/373", "hand", dict(id=374, count=1, meta=0)),
            ("Hardcore/3/325", "state", 314), ("Survival/2/374", "water", 0),
        ]:
            with patch.dict(cases["cauldron"][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                dynamics.validate_cauldrons(cases)
        del cases["cauldron"]["Creative/0/373"]
        with self.assertRaisesRegex(ValueError, "Creative/0/373"):
            dynamics.validate_cauldrons(cases)


class Pressure(TestCase):
    def test_edges_handoffs_and_departure_use_the_original_clock(self):
        cases = dict(plate_overlap={}, plate_handoff={}, detector_park={}, detector_cross={})
        for plate, block, accepted in [
            ("StonePlate", 70, 5), ("WoodPlate", 72, 7), ("DetectorRail", 28, 0),
        ]:
            for i, kind in enumerate("calf player chicken sheep ghast egg pickup".split()):
                cases["plate_overlap"][f"{plate}/{kind}"] = dict(
                    active=14 if i < accepted else 0, trials=42, material=block)
        cases["plate_handoff"] = {"StonePlate/pickup": dict(notes=[1], release=21),
                                  "WoodPlate/pickup": dict(notes=[1], release=41)}
        for cart in ("FurnaceCart", "Cart", "ChestCart"):
            for path in ("north", "south", "east", "west"):
                cases["detector_cross"][f"{cart}/{path}"] = dict(center=4, rise=3, release=23)
            for path, state in product(("west", "east", "diagonal"), ("reload", "evict", "warm")):
                cases["detector_park"][f"{cart}/{path}/{state}"] = dict(notes=[1], drops=[4], release=61)
        dynamics.validate_pressure(cases)
        for group, case, field, bad in [
            ("plate_overlap", "WoodPlate/egg", "active", 0),
            ("plate_overlap", "StonePlate/pickup", "active", 14),
            ("detector_park", "Cart/west/warm", "drops", [4, 24]),
            ("detector_cross", "ChestCart/north", "rise", 4),
            ("plate_handoff", "WoodPlate/pickup", "notes", [1, 21]),
        ]:
            with patch.dict(cases[group][case], {field: bad}), self.assertRaisesRegex(ValueError, field):
                dynamics.validate_pressure(cases)
        del cases["detector_park"]["FurnaceCart/diagonal/reload"]
        with self.assertRaisesRegex(ValueError, "FurnaceCart/diagonal/reload"):
            dynamics.validate_pressure(cases)


class WaterUpdates(TestCase):
    def test_spill_cannot_remove_the_next_owner_or_duplicate_a_pickup(self):
        cases = dict(wash_inlet={}, wash_support={}, wash_replace={})
        for block, material, drop in [
            ("RedstoneWire", 55, 331), ("Lever", 69, 69), ("Repeater", 93, 356),
            ("StoneButton", 77, 77), ("RedstoneTorch", 76, 76), ("Torch", 50, 50),
        ]:
            drops = [dict(id=drop, count=1, meta=0)]
            for support in ("Piston", "Trapdoor"):
                if block != "RedstoneWire":
                    cases["wash_support"][f"{support}/{block}"] = dict(material=material, drops=drops)
            cases["wash_replace"][f"{block}/Dispenser"] = dict(
                material=material, drops=drops + [dict(id=264, count=1, meta=0)], delivery=7, high_ticks=0)
            cases["wash_replace"][f"{block}/StoneButton"] = dict(
                material=material, drops=drops, delivery=None, high_ticks=19)
        for face in ("above", "side"):
            for flow, at in (("continuous", 5), ("gap", 9), ("swap", 8)):
                cases["wash_inlet"][f"{face}/{flow}"] = dict(
                    material=77, drops=[dict(id=77, count=1, meta=0)], washed_at=at)
        dynamics.validate_water_updates(cases)
        for group, key, field, bad in [
            ("wash_inlet", "side/gap", "washed_at", 5),
            ("wash_support", "Piston/Torch", "drops", []),
            ("wash_replace", "Repeater/StoneButton", "high_ticks", 0),
            ("wash_replace", "RedstoneTorch/Dispenser", "delivery", None),
            ("wash_replace", "RedstoneWire/Dispenser", "drops", [dict(id=55, count=2, meta=0)]),
        ]:
            with patch.dict(cases[group][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                dynamics.validate_water_updates(cases)
        del cases["wash_inlet"]["above/swap"]
        with self.assertRaisesRegex(ValueError, "above/swap"):
            dynamics.validate_water_updates(cases)


class Gravity(TestCase):
    def test_land_or_drop_once_without_burying_visitors_or_replacing_storage(self):
        cases = dict(gravity_visit={}, gravity_edit={})
        for block, material in (("Gravel", 13), ("Sand", 12), ("DragonEgg", 122)):
            for y in (123, 1):
                for path in ("feet", "head", "corner", "edge", "above", "tangent", "departed"):
                    land = path in ("above", "tangent", "departed")
                    cases["gravity_visit"][f"{block}/{y}/{path}"] = dict(
                        material=material, terrain=material if land else 0, drops=[] if land else [material],
                        impact=14 if path == "head" else 16)
            for path, at, tile, drop in [
                ("ceiling", 3, 0, True), ("retract", 25, material, False),
                ("chest", 14, 54, False), ("shift", 17 if material == 122 else 25, 34, material == 122),
                ("filled", 15, 1, True), ("torch", 14, 50, True),
            ]:
                cases["gravity_edit"][f"{block}/{path}"] = dict(
                    material=material, terrain=tile, drops=[material] if drop else [], finish=at,
                    stored=dict(id=264, count=7, meta=0) if path == "chest" else None)
        dynamics.validate_gravity(cases)
        for group, key, field, bad in [
            ("gravity_visit", "Gravel/1/head", "terrain", 13),
            ("gravity_visit", "DragonEgg/123/tangent", "drops", [122]),
            ("gravity_visit", "Sand/123/corner", "impact", 14),
            ("gravity_edit", "DragonEgg/shift", "drops", []),
            ("gravity_edit", "Sand/chest", "stored", None),
            ("gravity_edit", "Sand/retract", "terrain", 0),
            ("gravity_edit", "Gravel/filled", "drops", [13, 13]),
        ]:
            with patch.dict(cases[group][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                dynamics.validate_gravity(cases)
        del cases["gravity_edit"]["DragonEgg/shift"]
        with self.assertRaisesRegex(ValueError, "DragonEgg/shift"):
            dynamics.validate_gravity(cases)


class Notes(TestCase):
    def test_cover_mutes_sound_without_blocking_tuning(self):
        state = dict(name="Sand", material=12, instrument="Snare")
        base = dict(state, pitches=[i % 25 for i in range(1, 27)], saved=12, uncovered=1,
                    events=[26, 0, 0, 0])
        triggers = {"Survival": dict(setting=1, ticks=[0, 2, 4, 6]),
                    "Hardcore": dict(setting=1, ticks=[0, 2, 4, 6]),
                    "Creative": dict(setting=0, ticks=[0]),
                    "power": dict(setting=1, ticks=[1, 9]),
                    "range": dict(events=257, local=[1, 1, 0])}
        cases = dict(state={"12": state}, note_base={"12": base}, note_trigger=triggers)
        dynamics.validate_notes(cases)
        for row, field, bad in [
            (base, "instrument", "Harp"), (base, "pitches", list(range(1, 27))),
            (base, "events", [26, 26, 0, 0]), (base, "saved", 0), (base, "uncovered", 0),
            (triggers["Survival"], "ticks", [0, 2, 3, 4, 5, 6]),
            (triggers["power"], "ticks", [1]), (triggers["range"], "local", [0, 0, 0]),
        ]:
            with patch.dict(row, {field: bad}), self.assertRaisesRegex(ValueError, field):
                dynamics.validate_notes(cases)
        cases["note_base"].clear()
        with self.assertRaisesRegex(ValueError, "note_base"):
            dynamics.validate_notes(cases)


class Catchment(TestCase):
    def test_coverage_and_observations(self):
        names = ("clear rain thunder roof lid water distant desert snow end nether powder "
                 "inside safe wall rim surface fall").split()
        rows = {}
        cases = {"catchment": rows}
        for name, level in product(names, range(4)):
            delta = 0
            if name in ("rain", "thunder") and level != 3:
                delta = 1
            if name in ("inside", "fall") and level:
                delta = -1
            row = dict(water=level+delta, edit=delta != 0)
            if name in names[:12]:
                row["powder"] = None
                if name == "powder" or (name, level) == ("snow", 0):
                    row.update(water=None, powder=[1, 2, 3, 3][level], edit=level < 3)
                row.update(weather={"thunder": "Thunder", "clear": "Clear"}.get(name, "Rain"))
            elif name == "fall":
                row.update(health=13, fire=0 if level else 69, air=300)
            elif name == "safe" or delta == -1:
                row.update(health=20, fire=0, air=300)
            else:
                row.update(health=19, fire=99, air=300)
            rows[f"{name}/{level}"] = row
        dynamics.validate_catchment(cases)
        for key, field, bad in [("roof/1", "water", 2), ("inside/3", "edit", False),
                                ("rim/3", "fire", 0), ("fall/2", "health", 20),
                                ("snow/0", "powder", 0), ("snow/1", "water", 2),
                                ("powder/3", "edit", True), ("powder/1", "water", 2),
                                ("thunder/0", "weather", "Clear"), ("inside/1", "air", 299)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                dynamics.validate_catchment(cases)
        del rows["snow/2"]
        with self.assertRaisesRegex(ValueError, "coverage"):
            dynamics.validate_catchment(cases)


class Devices(TestCase):
    def test_full_schedules_and_ranges_including_blocked_strokes(self):
        rows = {}

        def pair(key, timbre, end, percentage, radius=16):
            rows[key] = {"events": [
                dict(tick=1, radius=radius, volume_percent=percentage, sound=timbre + "(true)"),
                dict(tick=end, radius=radius, volume_percent=percentage, sound=timbre + "(false)"),
            ]}

        for name, kind, end, gain in [
            ("Lever", "Lever", 4, 30), ("StoneButton", "Button", 21, 30),
            ("StonePlate", "StonePlate", 21, 30), ("WoodPlate", "WoodPlate", 21, 30),
            ("WoodDoor", "WoodDoor", 4, 90), ("Trapdoor", "Hatch", 4, 90),
            ("FenceGate", "Gate", 4, 90),
        ]:
            pair("hand/" + name, kind, end, gain)
        for side in ("north", "south", "east", "west"):
            for label, kind in (("door", "WoodDoor"), ("iron", "IronDoor"),
                                ("gate", "Gate"), ("hatch", "Hatch")):
                pair(f"power/{label}/{side}", kind, 8, 90)
            for label in ("piston", "sticky"):
                pair(f"power/{label}/{side}", "Piston", 8, 50, 8)
            rows["power/blocked/" + side] = {"events": []}
            for label, kind in (("loaded", "Dispense"), ("empty", "Empty")):
                rows[f"power/{label}/{side}"] = dict(events=[
                    dict(tick=5, sound=kind, radius=16, volume_percent=100)])
        cases = {"device_sound": rows}
        dynamics.validate_device_sounds(cases)
        for key, field, wrong in [("hand/Lever", "tick", 2), ("power/sticky/south", "radius", 16),
                                  ("hand/StoneButton", "volume_percent", 90),
                                  ("power/loaded/west", "sound", "Empty")]:
            with patch.dict(rows[key]["events"][0], {field: wrong}), self.assertRaisesRegex(ValueError, "events"):
                dynamics.validate_device_sounds(cases)
        rows["power/blocked/east"] = rows["power/piston/east"]
        with self.assertRaisesRegex(ValueError, "blocked/east"):
            dynamics.validate_device_sounds(cases)


class Effort(TestCase):
    def test_cost_requires_actual_movement(self):
        fields = ["ticks", "distance_mm", "dy_mm", "exhaustion_milli", "jumps"]
        rows = {name: dict(zip(fields, values)) for name, values in dynamics.EFFORT.items()}
        cases = dict(effort=rows)
        self.assertEqual(len(rows), 26)
        self.assertEqual(sum(row["jumps"] for row in rows.values()), 4)
        dynamics.validate_effort(cases)
        for key, field, wrong in [("drift", "exhaustion_milli", 0), ("sprint_wall", "exhaustion_milli", 240),
                                  ("blocked_jump", "jumps", 1), ("sprint_jump", "exhaustion_milli", 50),
                                  ("meal", "distance_mm", 4400), ("fall", "dy_mm", 0)]:
            with patch.dict(rows[key], {field: wrong}), self.assertRaisesRegex(ValueError, key):
                dynamics.validate_effort(cases)
        del rows["upstream"]
        with self.assertRaisesRegex(ValueError, "upstream"):
            dynamics.validate_effort(cases)


class Energy(TestCase):
    def test_charges_and_carry(self):
        rows = dict(impact=dict(health=18, spent=100), blocked=dict(health=20, spent=0),
                    fall=dict(health=18, spent=0), dig=dict(completed=1, spent=5))
        for name, food, saturation, carry in [("below", 10, 0.5, 3875), ("at", 10, 0.5, 4000),
                                               ("over", 10, 0, 4125), ("carry", 9, 0, 4000)]:
            rows[name] = dict(food=food, saturation=saturation, balance=carry)
        cases = dict(energy=rows)
        dynamics.validate_energy(cases)
        for key, field, bad in [("impact", "spent", 300), ("blocked", "spent", 100),
                                ("fall", "spent", 300), ("dig", "spent", 25),
                                ("at", "saturation", 0), ("at", "balance", 0),
                                ("over", "food", 9), ("over", "saturation", 0.5),
                                ("over", "balance", 125), ("carry", "food", 8),
                                ("carry", "balance", 125), ("carry", "balance", 0)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                dynamics.validate_energy(cases)
