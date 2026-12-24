"""Hopper coverage, stack identity and clock regressions."""
from copy import deepcopy
import unittest

import hoppers


def trials():
    block = dict(id=210, meta={"material": 0}, count=1)
    cases = {"hopper_table": {
        "workbench": dict(product=block, belt=block, left=[None] * 9),
    }, "hopper_state": {}, "hopper_route": {}, "hopper_signal": {}}
    faces = [
        ("down", [0, -1, 0]), ("north", [0, 0, -1]), ("south", [0, 0, 1]),
        ("west", [-1, 0, 0]), ("east", [1, 0, 0]),
    ]
    tool_ticks = zip((0, 270, 274, 257, 278, 285), (300, 45, 23, 15, 12, 8), strict=True)
    tools = list(tool_ticks)
    base = 1000
    for i, (name, offset) in enumerate(faces):
        for enabled, shift in [(1, 0), (0, 5)]:
            for tool, ticks in tools:
                cases["hopper_state"][f"{name}/{enabled}/{tool}"] = dict(
                    face=offset, id=210, state=base + shift + i, enabled=bool(enabled),
                    picked=block, drop=block if tool else None, ticks=ticks)
        origin = [-1, 111, 3]
        target = [x+y for x, y in zip(origin, offset, strict=True)]
        cases["hopper_route"][name] = dict(
            source=[-1, 112, 3], hopper=origin, target=target, stored=150, remaining=0,
            ticks=[i*8+1 for i in range(150)], cooldown=1,
            slots=[dict(id=265, meta=0, count=1), None, None, None, None])
    for n in range(321):
        cases["hopper_signal"][str(n)] = dict(level=0 if n == 0 else 1 + (n*7)//160)
    return cases


class HopperTests(unittest.TestCase):
    def test_addresses_mining_and_timing_are_all_required(self):
        sample = trials()
        hoppers.validate(sample)
        for group, key, field, value in [
            ("hopper_signal", "319", "level", 15),
            ("hopper_state", "north/1/0", "drop", dict(id=210, meta=0, count=1)),
            ("hopper_state", "east/1/285", "ticks", 7),
            ("hopper_state", "west/0/257", "state", 1003),
            ("hopper_table", "workbench", "product", dict(id=210, meta=0, count=1)),
            ("hopper_route", "down", "cooldown", 0),
            ("hopper_route", "east", "ticks", list(range(2, 1201, 8))),
            ("hopper_route", "south", "remaining", 1),
        ]:
            with self.subTest(group=group, key=key, field=field):
                invalid = deepcopy(sample)
                invalid[group][key][field] = value
                with self.assertRaisesRegex(ValueError, group):
                    hoppers.validate(invalid)
        for group in sample:
            with self.subTest(group=group):
                missing = deepcopy(sample)
                missing[group].popitem()
                with self.assertRaisesRegex(ValueError, group):
                    hoppers.validate(missing)


    def test_an_inventory_blocks_pistons_and_does_not_emit_power(self):
        sample = trials()
        placements = {str(i): dict(material=210) for i in range(1000, 1010)}
        sample.update(state=placements, piston={k: dict(response="stop") for k in placements},
                      transmission={k: dict(conducts=False) for k in placements})
        hoppers.validate_physics(sample)
        for name, change in [("piston", dict(response="move")),
                             ("transmission", dict(conducts=True)),
                             ("state", dict(material=118))]:
            invalid = deepcopy(sample)
            invalid[name]["1007"] = change
            with self.subTest(name=name), self.assertRaises(ValueError):
                hoppers.validate_physics(invalid)


def rails():
    rail = dict(id=211, meta={"material": 0}, count=1)
    data = {"hopper_state": {"down/1/0": {"state": 84}},
            "state": {str(i): {"material": 211} for i in range(94, 118)},
            "freight_state": {}, "freight_table": {}, "freight_flow": {}}
    names = ["ns", "ew", "east", "west", "south", "north"]
    heights = [None, None, [1, 0], [-1, 0], [0, 1], [0, -1]]
    for i in range(24):
        active = (i // 6) % 2
        wet = i // 12
        name = names[i % 6]
        for tool, ticks in [(0, 21), (270, 11), (274, 6), (257, 4), (278, 3), (285, 2)]:
            data["freight_state"][f"{name}/{active}/{wet}/{tool}"] = dict(
                id=211, state=94+i, axis=name in ("east", "west", "ew"), rise=heights[i % 6],
                powered=bool(active), wet=bool(wet), ticks=ticks, picked=rail, drop=rail)
    for name, item, count in [("rail", 211, 6), ("cart", 408, 1), ("reversed", 408, 1)]:
        product = dict(id=item, meta={"material": 0}, count=count)
        data["freight_table"][name] = dict(made=product, belt=product, left=[None]*9)
    cargo, chest = 0, 40
    for n in range(1, 41):
        active = n not in range(11, 21)
        if active:
            cargo += 1
            chest -= 1
        if n == 16:
            cargo -= 1
        data["freight_flow"][str(n)] = dict(
            cell=[-1, 111, 3], tick=n, cargo=cargo, chest=chest, enabled=active, powered=not active)
    return data


class Freight(unittest.TestCase):
    def test_charge_and_route_records_are_independent_of_item_and_pose_identity(self):
        data = rails()
        hoppers.validate_freight(data)
        for group, key, field, value in [
            ("freight_state", "south/0/1/278", "ticks", 4),
            ("freight_state", "west/1/0/0", "rise", [1, 0]),
            ("freight_state", "ew/0/1/270", "picked", dict(id=211, meta=0, count=1)),
            ("freight_state", "ns/1/1/257", "state", 94),
            ("freight_table", "rail", "made", dict(id=211, meta={"material": 0}, count=1)),
            ("freight_table", "reversed", "left", [None]*8),
            ("freight_flow", "11", "cargo", 11),
            ("freight_flow", "16", "enabled", True),
            ("freight_flow", "21", "powered", True),
            ("freight_flow", "25", "chest", 24),
        ]:
            with self.subTest(group=group, key=key, field=field):
                bad = deepcopy(data)
                bad[group][key][field] = value
                with self.assertRaisesRegex(ValueError, group):
                    hoppers.validate_freight(bad)
        for group in ["freight_state", "freight_flow", "freight_table", "state"]:
            with self.subTest(group=group):
                bad = deepcopy(data)
                bad[group].popitem()
                with self.assertRaises(ValueError):
                    hoppers.validate_freight(bad)
