"""Boundary tests for the four-condition hold probes."""

import copy
import unittest

import mining


class BreakTimes(unittest.TestCase):
    def test_homes_have_distinct_tools_and_retain_honey_only_with_silk(self):
        cases = dict(state={}, piston={}, harvest={}, apiary_harvest={})
        for item, name, ticks, hardness, axe in [(236, "BeeNest", 9, 0.3, 2), (237, "Beehive", 18, 0.6, 3)]:
            self.assertEqual(mining.fixture_timing(item, "hand"), (hardness, 1, True))
            self.assertEqual(mining.fixture_timing(item, "gold_axe"), (hardness, 12, True))
            self.assertEqual(mining.fixture_timing(item, "diamond_pick"), (hardness, 1, True))
            base = dict(id=item, meta={"material": 0}, count=1)
            drop = [] if item == 236 else [base]
            for face in ("", "West", "East", "South"):
                for level in range(6):
                    key = name + face + (str(level) if level else "")
                    cases["state"][key] = dict(name=key, material=item, pick=base)
                    cases["piston"][key] = dict(response="stop")
                    cases["harvest"][key] = dict(tool=279, ticks=axe, drops=drop)
                    cases["apiary_harvest"][key] = dict(level=level, hand_ticks=ticks, hand=drop,
                                                         silk=[dict(base, meta={"material": level})])
        mining.validate_apiary(cases)
        for group, pose, what, bad in [
            ("piston", "BeehiveWest", "response", "move"),
            ("harvest", "BeeNestEast", "drops", [base]),
            ("apiary_harvest", "BeeNestSouth5", "silk", []),
            ("apiary_harvest", "Beehive5", "silk", [base]),
            ("apiary_harvest", "BeehiveWest4", "hand", []),
        ]:
            wrong = copy.deepcopy(cases)
            wrong[group][pose][what] = bad
            with self.assertRaisesRegex(ValueError, what):
                mining.validate_apiary(wrong)

    def test_rod_grade_and_comb_and_torch_harvest(self):
        for meta in range(8):
            for tool in mining.TOOLS.values():
                hardness, speed, collect = mining.copper_timing(221, meta, tool)
                self.assertEqual(hardness, 3)
                self.assertEqual(collect, tool in ("stone_pick", "iron_pick", "diamond_pick"))
                wanted = {"wood_pick": 2, "stone_pick": 4, "iron_pick": 6,
                          "diamond_pick": 8, "gold_pick": 12}
                self.assertEqual(speed, wanted.get(tool, 1))
        for tool in mining.TOOLS.values():
            self.assertEqual(mining.copper_timing(222, 0, tool), (0.6, 1, True))
            self.assertEqual(mining.copper_timing(223, 0, tool), (0, 1, True))
        for material, meta in [(221, -1), (221, 8), (222, 1), (223, 1), (221, True)]:
            with self.assertRaises(ValueError):
                mining.copper_timing(material, meta, "hand")

    def test_picking_the_chain_requires_a_pickaxe_but_boards_are_hand_harvestable(self):
        for item in (63, 68, 212, 213):
            self.assertEqual(mining.fixture_timing(item, "hand"), (1, 1, True))
            self.assertEqual(mining.fixture_timing(item, "diamond_axe"), (1, 8, True))
            self.assertEqual(mining.fixture_timing(item, "diamond_pick"), (1, 1, True))
        self.assertEqual(mining.fixture_timing(214, "gold_axe"), (5, 1, False))
        self.assertEqual(mining.fixture_timing(214, "wood_pick"), (5, 2, True))
        for item in (72, 206):
            self.assertEqual(mining.fixture_timing(item, "gold_axe"), (0.5, 12, True))
        for item in (207, 208):
            self.assertEqual(mining.fixture_timing(item, "hand"), (0.5, 1, True))
            self.assertEqual(mining.fixture_timing(item, "gold_pick"), (0.5, 12, True))

    def test_shoot_does_not_receive_the_stalk_axe_bonus(self):
        tools = {"203": {"ticks": {"gold_axe": 3}}}
        state = dict(material=203, variant=0, name="Bamboo")
        self.assertEqual(mining._ground_ticks(state, "gold_axe", tools), 3)
        state.update(name="BambooShoot")
        self.assertEqual(mining._ground_ticks(state, "gold_axe", tools), mining._ticks(1, 1, True))

    def setUp(self):
        grade = {key: name == "wood_pick" for key, name in mining.TOOLS.items()}
        trials = {
            key: dict(speed=2, harvestable=True, ground=23, air=113, swim=113, both=563,
                      repeat=28, wear=1) if can_collect else
            dict(speed=1, harvestable=False, ground=150, air=750, swim=750, both=3751,
                 repeat=155, wear=int(key != "0"))
            for key, can_collect in grade.items()
        }
        state = dict(material=1, name="Stone", hardness=1.5)
        self.cases = dict(
            state={"1": state},
            tools={"1": dict(ticks={name: trials[key]["ground"] for key, name in mining.TOOLS.items()})},
            harvest={"1": dict(tool=270, ticks=23)},
            mining_state={"1": {**state, "tools": trials}},
            mining_cycle={
                f"{key}/{condition}": dict(states=1, edits=1, instant=0, longest=row[condition])
                for key, row in trials.items() for condition in mining.CONDITIONS
            })
        mining.validate_state_times(self.cases)

    def test_only_vines_and_glow_lichen_use_double_shear_speed(self):
        for material in (106, 4278, 1):
            with self.subTest(material=material):
                cases = copy.deepcopy(self.cases)
                cases["state"]["1"]["material"] = material
                cases["mining_state"]["1"]["material"] = material
                cases["tools"][str(material)] = cases["tools"]["1"]
                if material != 1:
                    with self.assertRaisesRegex(ValueError, "invalid tool speed"):
                        mining.validate_state_times(cases)
                trials = cases["mining_state"]["1"]["tools"]
                trials["359"] = trials["270"]
                cases["tools"]["1"]["ticks"]["shears"] = trials["359"]["ground"]
                for condition in mining.CONDITIONS:
                    cases["mining_cycle"][f"359/{condition}"]["longest"] = trials["359"][condition]
                if material == 1:
                    with self.assertRaisesRegex(ValueError, "invalid tool speed"):
                        mining.validate_state_times(cases)
                else:
                    mining.validate_state_times(cases)

    def test_slab_stair_and_wall_grades_use_their_own_material_clock(self):
        for item, meta, equivalent in [(43, 2, 5), (44, 2, 5), (137, 1, 1), (137, 3, 121),
                                       (140, 1, 48), (140, 3, 24), (140, 4, 4), (140, 5, 121), (140, 6, 4),
                                       (145, 0, 251), (146, 15, 251), (147, 7, 35), (148, 8, 35),
                                       (150, 0, 45), (150, 1, 4), (150, 2, 133), (150, 3, 48),
                                       (150, 4, 98), (150, 5, 112), (150, 6, 134), (150, 7, 24),
                                       (150, 8, 98)]:
            with self.subTest(item=item, meta=meta):
                cases = copy.deepcopy(self.cases)
                cases["state"]["1"].update(material=item, variant=meta)
                cases["mining_state"]["1"]["material"] = item
                cases["tools"][str(equivalent)] = cases["tools"]["1"]
                cases["tools"][str(item)] = dict(ticks=dict(hand=99))
                mining.validate_state_times(cases)
                cases["tools"][str(equivalent)]["ticks"]["hand"] += 1
                with self.assertRaises(ValueError):
                    mining.validate_state_times(cases)

    def test_nylium_and_its_canopy_use_different_tools_and_grades(self):
        tools = {"157": dict(ticks=dict(hand=40, diamond_pick=2, diamond_hoe=40))}
        for variant in (0, 1):
            state = dict(material=157, variant=variant)
            for tool, expected in tools["157"]["ticks"].items():
                self.assertEqual(mining._ground_ticks(state, tool, tools), expected)
        for variant in (2, 3, 4):
            state = dict(material=157, variant=variant)
            for tool in mining.TOOLS.values():
                ticks = dict(wood_hoe=15, stone_hoe=8, iron_hoe=5, diamond_hoe=4, gold_hoe=3)
                with self.subTest(variant=variant, tool=tool):
                    self.assertEqual(mining._ground_ticks(state, tool, tools), ticks.get(tool, 30))

    def test_copper_timing_requires_stone_but_keeps_gold_speed(self):
        for material, levels in [(218, (3, 4.5, 5)), (219, (3,) * 8), (220, (3,) * 16),
                                 (224, (3,) * 8), (225, (3,) * 8),
                                 (226, (5,) * 8), (227, (3,) * 8),
                                 (228, (3,) * 8), (229, (3,) * 8)]:
            for meta, hardness in enumerate(levels):
                for tool, speed, collects in [
                    ("hand", 1, False), ("shears", 1, False), ("diamond_axe", 1, False),
                    ("wood_pick", 2, False), ("stone_pick", 4, True), ("gold_pick", 12, False),
                    ("iron_pick", 6, True), ("diamond_pick", 8, True),
                ]:
                    picks_up = material == 228 or collects or (material == 226 and tool in ("wood_pick", "gold_pick"))
                    self.assertEqual(mining.copper_timing(material, meta, tool), (hardness, speed, picks_up))
            for bad in (-1, len(levels), 16, False, "0"):
                with self.assertRaisesRegex(ValueError, "unknown copper"):
                    mining.copper_timing(material, bad, "hand")

    def test_quarry_ids_retain_their_mixed_tool_and_timing_rules(self):
        for material, variant, tool, expected in [
            (163, 0, "wood_shovel", (0.5, 2, True)), (163, 0, "wood_pick", (0.5, 1, True)),
            (163, 1, "wood_shovel", (0.8, 1, False)), (163, 4, "wood_pick", (2, 2, True)),
            (162, 5, "gold_pick", (3, 12, True)), (164, 6, "hand", (2, 1, False)),
            (165, 6, "hand", (0.8, 1, False)), (169, 7, "hand", (0.75, 1, False)),
            (173, 2, "iron_pick", (3.5, 6, True)), (174, 0, "diamond_pick", (1.25, 8, True)),
            (178, 0, "hand", (0.5, 1, True)), (179, 0, "shears", (0.5, 1, True)),
        ]:
            self.assertEqual(mining.quarry_timing(material, variant, tool), expected)
        for variant in (-1, 5, None, True):
            with self.assertRaises(ValueError):
                mining.quarry_timing(163, variant, "hand")

    def test_single_precision_boundaries_keep_the_last_tick(self):
        for h, speed, harvestable, expected in [
            (0, 1, True, 1), (1.4, 6, True, 8), (1.5, 1, False, 150),
            (2, 1, False, 201), (2, 2, True, 30), (3, 12, False, 26),
            (50, 1, False, 5001),
        ]:
            with self.subTest(hardness=h, speed=speed):
                self.assertEqual(mining._ticks(h, speed, harvestable), expected)

    def test_even_an_internally_consistent_bad_time_fails_the_independent_clock(self):
        for field, value in [
            ("ground", 22), ("swim", 115), ("air", 112), ("both", 564), ("both", 575),
            ("wear", True), ("wear", 0), ("speed", 3), ("speed", 1), ("repeat", 23),
            ("harvestable", 1), ("harvestable", False),
        ]:
            cases = copy.deepcopy(self.cases)
            cases["mining_state"]["1"]["tools"]["270"][field] = value
            if field in mining.CONDITIONS:
                cases["mining_cycle"]["270/" + field]["longest"] = value
            with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                mining.validate_state_times(cases)

    def test_rejects_missing_state_tool_break_and_changed_totals(self):
        for key in ("state", "tool", "missing", "cycle", "harvest", "material"):
            cases = copy.deepcopy(self.cases)
            rows = cases["mining_state"]
            if key == "state":
                rows.clear()
            elif key == "tool":
                del rows["1"]["tools"]["0"]
            elif key == "missing":
                rows["1"]["tools"]["0"] = None
            elif key == "cycle":
                cases["mining_cycle"]["359/both"]["edits"] = 0
            elif key == "harvest":
                cases["harvest"]["1"]["ticks"] = 22
            else:
                rows["1"]["material"] = 7
            with self.subTest(key=key), self.assertRaises(ValueError):
                mining.validate_state_times(cases)

    def test_a_protected_fixture_can_share_a_material_with_an_ordinary_block(self):
        cases = self.cases
        cases["state"]["2"] = dict(name="TideSeal", material=126, hardness=0.8)
        cases["tools"]["126"] = dict(ticks={name: 24 for name in mining.TOOLS.values()})
        cases["harvest"]["2"] = dict(tool=278, ticks=None)
        cases["mining_state"]["2"] = dict(name="TideSeal", material=126,
                                          tools=dict.fromkeys(mining.TOOLS))
        for counts in cases["mining_cycle"].values():
            counts["states"] = 2
        mining.validate_state_times(cases)
        cases["mining_state"]["2"]["tools"]["0"] = cases["mining_state"]["1"]["tools"]["0"]
        with self.assertRaises(ValueError):
            mining.validate_state_times(cases)
