"""Small fixtures exercise the independent checks for shared workshops."""
import unittest
from unittest.mock import patch

import workshops


class Workshops(unittest.TestCase):
    def test_wharf_rejects_basket_sales_for_partial_stacks_and_foreground_animals(self):
        with self.assertRaisesRegex(ValueError, "wharf coverage"):
            workshops.validate_wharf({})
        # Capture the independent expectations
        # so the mutations below change one fact at a time.
        rows = {}
        def remember(_, label, **expected):
            rows[label.split("/")[1]] = expected
        from collections import defaultdict
        with patch.object(workshops, "expect", side_effect=remember), patch.object(workshops, "require"):
            workshops.validate_wharf({"wharf": defaultdict(dict)})
        self.assertEqual(len(rows), 11)
        workshops.validate_wharf({"wharf": rows})
        for key, change in [("partial", dict(buyer=7)), ("sheep", dict(stock=0)),
                            ("blocked", dict(fed=True)), ("split", dict(clue=True)),
                            ("last", dict(after=rows["last"]["before"]))]:
            invalid = rows | {key: rows[key] | change}
            with self.subTest(case=key), self.assertRaisesRegex(ValueError, f"wharf/{key}"):
                workshops.validate_wharf({"wharf": invalid})

    def test_furnace_counts_products_and_split_rewards_once(self):
        xp = {}
        for rate, ids in [(2, [4, 12, 16]), (3, [17, 151, 152, 153]), (4, [21]), (6, [337]),
                          (7, [319, 349, 363, 365]), (14, [15, 73]), (20, [14, 56, 81])]:
            for key in ids:
                first, _ = divmod(7 * rate, 20)
                xp[str(key)] = dict(output=key + 1, items=20, ticks=4000, first_items=7,
                                    second_items=13, first_xp=first, second_xp=rate - first,
                                    total_xp=rate)
        for source in ("142:0", "143:0"):
            xp[source] = xp["56"] | {"output": "388:0"}
        xp["82:0"] = xp["319"] | {"output": "172:0"}
        xp["516:0"] = xp["349"] | {"output": "517:0"}
        iron = [256, 257, 258, 267, 292, *range(302, 310)]
        gold = [283, 284, 285, 286, 294, *range(314, 318)]
        for source in iron:
            xp[str(source)] = xp["4"] | {"output": "452:0"}
        for source in gold:
            xp[str(source)] = xp["4"] | {"output": "371:0"}
        xp["417:0"] = xp["4"] | {"output": "452:0"}
        xp["418:0"] = xp["4"] | {"output": "371:0"}
        xp["513:0"] = xp["4"] | {"output": "606:0"}
        xp["21"]["output"] = "775:0"
        for source in ("722", "761", "762", "763", "764"):
            xp[source] = xp["4"] | {"output": "606:0"}
        for source, nugget in [(526, 606), (527, 452), (528, 371),
                               (535, 606), (536, 452), (537, 371),
                               (725, 606), (726, 606), (727, 606), (728, 606)]:
            xp[f"{source}:0"] = xp["4"] | {"output": f"{nugget}:0"}
        for source, product, rate in [
                (411, "412:0", "319"), (423, "424:0", "319"),
                (645, "266:0", "14"), (646, "265:0", "15"), (650, "651:0", "4"),
                (653, "654:0", "4"), (4232, "19:0", "17"),
                (659, "660:0", "319"), (4279, "656:0", "4"), (4281, "351:10", "4"),
                (4104, "263:0", "16"), (4105, "264:0", "56"), (4106, "266:0", "14"),
                (4107, "265:0", "15"), (4108, "775:0", "21"), (4109, "331:0", "73"),
                (4110, "266:0", "14")]:
            xp[f"{source}:0"] = xp[rate] | {"output": product}
        xp["4103:0"] = xp["14"] | dict(output="647:0", first_xp=14, second_xp=26, total_xp=40)
        for source in ("218:0", "218:1", "604:0"):
            xp[source] = xp["15"] | {"output": "605:0"}
        for source, product in [(1, "129:0"), (24, "131:0"), (87, "405:0"), (98, "98:2"), (112, "135:0")]:
            xp[f"{source}:0"] = xp["4"] | {"output": product}
        for color in range(16):
            xp[f"159:{color}"] = xp["4"] | {"output": f"235:{color}"}
        xp["162:5"] = xp["21"] | {"output": "560:0"}
        for source, product in [("162:0", "162:4"), ("163:0", "20:0"), ("163:1", "163:4"),
                                ("167:1", "167:0"), ("167:3", "167:5"), ("167:4", "167:6"),
                                ("174:0", "174:2"), ("174:6", "174:7")]:
            xp[source] = xp["4"] | {"output": product}
        for source in ("18", "193:0", "194:0"):
            xp[source] = xp["4"] | {"output": "198:0"}
        grabs = {}
        for action in ("quick", "take", "drag", "left", "right", "key"):
            for room, left in [(0, 9), (1, 8), (9, 0), (64, 0)]:
                grabs[f"{action}/{room}"] = dict(taken=9 - left, taken_xp=9 - left, spilled=left,
                                                 break_xp=left, orbs=int(left > 0))
        swaps = {}
        for op in ("left", "right", "drag", "key", "quick", "spread"):
            free = op in ("left", "drag", "key")
            swaps[op] = dict(pairs=26569, prior_ticks=199, rejected=0 if free else 26446,
                             kept=655 if free else 123, reset=25914 if free else 0)
        cases = dict(smelt_xp=xp, smelt={k: dict(output=v["output"]) for k, v in xp.items()},
                     smelt_take=grabs, smelt_swap=swaps)
        workshops.validate_furnace_credit(cases)
        for row, field in [(xp["18"], "total_xp"), (xp["365"], "second_xp"), (xp["82:0"], "first_xp"),
                           (xp["159:12"], "total_xp"), (xp["162:5"], "first_xp"), (grabs["quick/0"], "taken_xp"),
                           (grabs["drag/1"], "break_xp"), (swaps["key"], "reset"),
                           (swaps["right"], "rejected"), (xp["418:0"], "second_xp"),
                           (xp["411:0"], "total_xp"), (xp["423:0"], "second_xp"),
                           (xp["516:0"], "total_xp"), (xp["513:0"], "second_xp"), (xp["722"], "total_xp"),
                           (xp["218:1"], "total_xp"), (xp["604:0"], "first_xp"),
                           (xp["4103:0"], "second_xp"), (xp["4109:0"], "total_xp"),
                           (xp["650:0"], "total_xp"), (xp["653:0"], "second_xp"),
                           (xp["4232:0"], "first_xp")]:
            with patch.dict(row, {field: row[field] + 1}), self.assertRaisesRegex(ValueError, field):
                workshops.validate_furnace_credit(cases)
        for source in (*iron, *gold, 417, 526, 527, 528, 535, 536, 537, 725, 726, 727, 728,
                       761, 762, 763, 764):
            key = str(source) if source < 417 or source >= 761 else f"{source}:0"
            with self.subTest(key=key):
                with patch.dict(xp[key], total_xp=3), self.assertRaisesRegex(ValueError, "total_xp"):
                    workshops.validate_furnace_credit(cases)
                with patch.dict(xp), self.assertRaisesRegex(ValueError, key):
                    del xp[key]
                    workshops.validate_furnace_credit(cases)
        del grabs["right/64"]
        with self.assertRaisesRegex(ValueError, "right/64"):
            workshops.validate_furnace_credit(cases)

    def test_lingering_bottles_leave_on_press_and_retain_the_full_stack_in_creative(self):
        mist = {}
        cases = dict(bottle={}, elixir={"580/5": {"live": [dict(effect="NightVision")]}},
                     mist_use=mist)
        for mode in ("Creative", "Hardcore", "Survival"):
            mist[f"{mode}/5"] = dict(
                meta=5, mode=mode, thrown=1, held=[580, 5] if mode == "Creative" else None,
                health=14, ticks=0, cancelled=0, finished=0, cutoffs=[], replays=36, sounds=[])
        workshops.validate_bottle_use(cases)
        for mode, field, bad in [("Creative", "held", [373, 5]), ("Hardcore", "thrown", 0),
                                 ("Survival", "sounds", [[8, "Sip"]])]:
            with patch.dict(mist[f"{mode}/5"], {field: bad}), self.assertRaisesRegex(ValueError, field):
                workshops.validate_bottle_use(cases)
        del mist["Survival/5"]
        with self.assertRaisesRegex(ValueError, "mist_use"):
            workshops.validate_bottle_use(cases)

    def test_bottles_check_timing_and_container_conservation_per_mode(self):
        cases = dict(bottle={"8236": {"dose": dict(effect="Harming", amplifier=1)},
                             "16384": {"dose": None}}, bottle_use={})
        for mode in ("Survival", "Hardcore", "Creative"):
            creative = mode == "Creative"
            for meta in (8236, 16384):
                splash = meta == 16384
                hand = [373, meta] if creative else None if splash else [374, 0]
                cases["bottle_use"][f"{mode}/{meta}"] = dict(
                    meta=meta, mode=mode, thrown=int(splash), held=hand,
                    health=14 if creative or splash else 2,
                    ticks=0 if splash else 32, cancelled=0 if splash else 31,
                    finished=0 if splash else 2, cutoffs=[] if splash else [16] * 4,
                    replays=36 if splash else 1188,
                    sounds=[] if splash else [[8, "Sip"], [16, "Sip"], [24, "Sip"], [32, "Gulp"]])
        workshops.validate_bottle_use(cases)
        for key, field, bad in [
            ("Survival/8236", "ticks", 31), ("Creative/8236", "held", [374, 0]),
            ("Survival/8236", "held", None), ("Hardcore/8236", "health", 8),
            ("Survival/16384", "thrown", 0), ("Creative/16384", "held", None),
            ("Survival/8236", "replays", 36), ("Creative/8236", "cutoffs", [15] * 4),
            ("Survival/16384", "cutoffs", [16]),
            ("Hardcore/8236", "sounds", []), ("Hardcore/8236", "cancelled", 30),
        ]:
            with patch.dict(cases["bottle_use"][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                workshops.validate_bottle_use(cases)
        del cases["bottle_use"]["Creative/16384"]
        with self.assertRaisesRegex(ValueError, "Creative/16384"):
            workshops.validate_bottle_use(cases)

    def test_first_open_and_removal_keep_the_original_loot_once(self):
        cases = {name: {} for name in ("site_source", "site_pair", "site_overlap", "site_removal")}
        for source, count, crater in [("Dungeon", 4, 3), ("Mine", 5, 7), ("Stronghold", 4, 8)]:
            for gen in ["Launch", "Millwater", "Riverbanks", "Uplands", "EmeraldHighlands", "MasonVillages",
                        "Woodlands", "Quarry", "Bamboo"]:
                cases["site_source"][f"{gen}/{source}"] = dict(floors=4, preserved=True, stacks=4)
            for side, start in [("west", 27), ("east", 0), ("north", 27), ("south", 0)]:
                for half in ["site", "placed"]:
                    cases["site_pair"][f"{source}/{side}/{half}"] = dict(slots=54, remaining=27, offset=start)
            for reason, block in [("mine", 1), ("world", crater)]:
                for kind, n in [("sealed", count), ("partial", count - 1), ("empty", 0), ("replacement", 0)]:
                    cases["site_removal"][f"{source}/{reason}/{kind}"] = dict(
                        spilled=n, drops=n + block, replacement=0)
        for name, seed, size in [("floor", 15901, 27), ("overwrite", 17451, 27), ("corridor", 98, 0),
                                  ("north", 17884, 54), ("south", 17884, 54)]:
            cases["site_overlap"][name] = dict(seed=seed, slots=size)
        workshops.validate_generated_chests(cases)
        for group, key, field, bad in [
            ("site_source", "Uplands/Dungeon", "preserved", False),
            ("site_source", "Launch/Dungeon", "stacks", 3),
            ("site_source", "Quarry/Stronghold", "preserved", False),
            ("site_source", "Bamboo/Mine", "preserved", False),
            ("site_source", "Bamboo/Mine", "stacks", 5),
            ("site_pair", "Mine/south/site", "offset", 27),
            ("site_removal", "Dungeon/world/sealed", "spilled", 0),
            ("site_removal", "Dungeon/world/sealed", "drops", 4),
            ("site_removal", "Mine/world/empty", "drops", 0),
            ("site_removal", "Stronghold/world/replacement", "drops", 9),
            ("site_source", "Launch/Mine", "stacks", 5),
            ("site_removal", "Mine/world/sealed", "spilled", 4),
            ("site_removal", "Mine/mine/partial", "drops", 4),
            ("site_removal", "Stronghold/mine/replacement", "replacement", 1),
            ("site_overlap", "south", "slots", 27),
        ]:
            with patch.dict(cases[group][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                workshops.validate_generated_chests(cases)
        del cases["site_pair"]["Mine/north/placed"]
        with self.assertRaisesRegex(ValueError, "Mine/north/placed"):
            workshops.validate_generated_chests(cases)

    def test_each_result_requires_a_complete_batch_and_a_place_to_put_it(self):
        cases = {"craft_gesture": {}}
        for panel in ("table", "pack"):
            for method, sizes in [
                ("quick", [0, 0, 4, 8]), ("click", [0, 0, 4, 4]), ("secondary", [0, 0, 4, 4]),
                ("number", [0, 0, 0, 4]), ("drag", [0, 0, 0, 4]), ("cursor", [0, 0, 0, 4]),
            ]:
                for room, amount in zip(("full", "short", "split", "double"), sizes, strict=True):
                    cases["craft_gesture"][f"{panel}/{method}/{room}"] = dict(
                        made=amount, recovered=amount, logs=3 - amount // 4)
        workshops.validate_craft_gestures(cases)
        for key, field, bad in [
            ("pack/number/split", "made", 2), ("table/click/double", "made", 8),
            ("table/quick/double", "logs", 2), ("table/secondary/split", "recovered", 0),
            ("pack/drag/full", "logs", 2), ("pack/cursor/short", "made", 4),
        ]:
            with patch.dict(cases["craft_gesture"][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                workshops.validate_craft_gestures(cases)
        del cases["craft_gesture"]["table/drag/short"]
        with self.assertRaisesRegex(ValueError, "table/drag/short"):
            workshops.validate_craft_gestures(cases)

    def test_stand_rejects_missing_mixed_bases_extra_gestures_and_charging_per_bottle(self):
        from itertools import product
        bases = {4: 0, 167: 1, 174: 3}
        cases = {
            "stand_recipe": {"-".join(map(str, ids)): dict(
                materials=[[i, bases[i]] for i in ids], collected=dict(id=379, meta=0, count=1),
                remaining=0) for ids in product(bases, repeat=3)},
            "stand_wells": {str(mask): dict(id=117, light=1, mask=mask, pick=379, saved=True,
                signal=value, viewers=2, advanced=True) for mask, value in enumerate([0, 3, 3, 6, 3, 6, 6, 9])},
            "stand_glass": {g: dict(slots=[[373, 1], [374, 1], [374, 1]],
                left=13 if g == "creative" else 10, awarded=False)
                for g in "primary secondary move sweep quick creative".split()},
            "stand_charge": {f"{n}/{batch}": dict(charges=20 - batch, left=21 - batch,
                output=[16 if i < n else None for i in range(3)], remaining=0, powder=None)
                for n in (1, 2, 3) for batch in range(1, 21)},
            "stand_map": {f"{x}/{z}/{m}": dict(id=1, ink=117, rgb=[167] * 3, saved=True)
                          for (x, z), m in product([(-12, 4), (4, -12)], range(8))},
            "stand_signal": {},
        }
        for units in range(321):
            level = 0 if not units else int(1 + units / 320 * 14)
            potions = min(3, units // 64)
            reagent = min(64, units - 64 * potions)
            cases["stand_signal"][str(units)] = dict(clear=level, stored=level, saved=level,
                potions=potions, reagent=reagent, fuel=units - 64 * potions - reagent)
        workshops.validate_stand(cases)
        for group, key, field, wrong in [
            ("stand_recipe", "4-167-174", "materials", [[4, 0], [167, 1], [174, 0]]),
            ("stand_wells", "6", "advanced", False),
            ("stand_wells", "3", "pick", 117),
            ("stand_wells", "7", "signal", 15),
            ("stand_glass", "move", "awarded", True),
            ("stand_charge", "3/1", "charges", 17),
            ("stand_charge", "1/20", "left", 0),
            ("stand_map", "-12/4/1", "rgb", [115, 148, 78]),
            ("stand_map", "4/-12/7", "saved", False),
            ("stand_signal", "0", "stored", 1),
            ("stand_signal", "320", "saved", 14),
            ("stand_signal", "22", "clear", True),
        ]:
            with patch.dict(cases[group][key], {field: wrong}), self.assertRaisesRegex(ValueError, field):
                workshops.validate_stand(cases)
        with patch.dict(cases["stand_recipe"]), self.assertRaisesRegex(ValueError, "coverage"):
            del cases["stand_recipe"]["4-167-174"]
            workshops.validate_stand(cases)
        with patch.dict(cases["stand_glass"], {"bonus": {}}), self.assertRaisesRegex(ValueError, "coverage"):
            workshops.validate_stand(cases)

    def test_stand_same_tick_interruption_and_one_recipient(self):
        cases = {"brew_edit": {}, "brew_pickup": {},
                 "bottle": {"0": {"dose": None}, "8194": {"dose": {"ticks": 3600}}},
                 "brew": {"0/372": dict(input=0, ingredient=372, output=16)}}
        for op, first, last, left, remaining in [
            ("extra", 16, 16, None, 1), ("swap", 16, None, None, 1),
            ("remove", None, None, 372, 0), ("reagent", 0, None, 348, 0),
            ("restore_bottle", 0, None, 372, 0), ("restore_reagent", 0, None, 372, 0),
        ]:
            cases["brew_edit"][f"0/372/{op}"] = dict(
                bottles=[first, None, last], ingredient=left, viewers=2, immediate=remaining,
                remaining=0, replacement=0)
        for meta in ("0", "8194"):
            for op in ("click", "quick", "forward", "reverse", "number", "internal", "full"):
                owned = op not in ("internal", "full")
                cases["brew_pickup"][f"{meta}/{op}"] = dict(
                    owned=int(owned), awarded=owned and meta == "8194", observer=False,
                    local_brewery=owned, bystander=False)
        cases["elixir"] = {"580/0": {"live": []}, "580/14": {"live": [{"ticks": 900}]}}
        cases["mist_pickup"] = {k.replace("8194/", "14/"): v.copy() for k, v in cases["brew_pickup"].items()}
        workshops.validate_brewing_visits(cases)
        for group, key, field, wrong in [
            ("brew_pickup", "0/forward", "local_brewery", False),
            ("brew_pickup", "0/internal", "local_brewery", True),
            ("mist_pickup", "0/full", "local_brewery", True),
            ("mist_pickup", "14/reverse", "bystander", True),
            ("mist_pickup", "14/forward", "observer", True),
            ("mist_pickup", "0/number", "awarded", True),
            ("mist_pickup", "14/internal", "awarded", True),
            ("brew_edit", "0/372/restore_bottle", "immediate", 1),
            ("brew_edit", "0/372/extra", "replacement", 99),
            ("brew_pickup", "8194/forward", "observer", True),
            ("brew_pickup", "0/number", "awarded", True),
            ("brew_pickup", "8194/internal", "awarded", True)
        ]:
            with patch.dict(cases[group][key], {field: wrong}), self.assertRaisesRegex(ValueError, field):
                workshops.validate_brewing_visits(cases)
