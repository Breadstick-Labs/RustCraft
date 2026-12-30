from csv import DictReader
from itertools import product
from pathlib import Path
from unittest import TestCase
from unittest.mock import patch

import interactions


class AnimalCare(TestCase):
    def test_each_exchange_conserves_the_product_and_records_the_right_action(self):
        cases = dict(ranch_dye={}, ranch_container={})
        for mode, cost in [("Creative", 0), ("Survival", 1)]:
            for dye, color in enumerate(reversed(range(16))):
                wool = dict(id=35, meta=color, count=[2, 1, 3][dye % 3])
                cases["ranch_dye"][f"{mode}/{dye}"] = dict(
                    item=721 if dye == 15 else 351, dye=dye, wool=wool, fleece=color+16, damage=236+cost,
                    tool=359, wear=cost, dye_uses=1, shear_uses=1)
            for animal, item, count, output in [
                ("Cow", 325, 1, 335), ("Goat", 325, 1, 335), ("Mooshroom", 325, 1, 335),
                ("Mooshroom", 281, 1, 282), ("Mooshroom", 281, 2, 282),
            ]:
                for space, slot in [("belt", 0), ("bag", 9), ("full", None)]:
                    hand = dict(id=item, meta=0, count=count-cost)
                    product = dict(id=output, meta=0, count=1)
                    if cost == count:
                        hand, slot = product, 5
                    cases["ranch_container"][f"{animal}/{item}/{count}/{mode}/{space}"] = dict(
                        item=item, product=output, hand=hand, slot=slot, uses=1,
                        sound="FillBowl" if output == 282 else "FillMilk",
                        drops=[product] if cost and slot is None else [])
        interactions.validate_ranch(cases)
        for group, key, field, bad in [
            ("ranch_dye", "Creative/15", "wear", 1),
            ("ranch_dye", "Survival/1", "dye_uses", 0),
            ("ranch_dye", "Survival/0", "wool", dict(id=35, count=2, meta=0)),
            ("ranch_container", "Cow/325/1/Survival/bag", "slot", 9),
            ("ranch_container", "Goat/325/1/Creative/full", "drops", [dict(id=335, count=1, meta=0)]),
            ("ranch_container", "Mooshroom/281/2/Survival/full", "drops", []),
            ("ranch_container", "Mooshroom/281/1/Creative/belt", "sound", "FillMilk"),
        ]:
            with patch.dict(cases[group][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_ranch(cases)
        del cases["ranch_dye"]["Survival/14"]
        with self.assertRaisesRegex(ValueError, "Survival/14"):
            interactions.validate_ranch(cases)


class FarmPairs(TestCase):
    def test_all_feeds_produce_one_birth_with_the_right_cost_in_both_pens(self):
        rows = {}
        for animal, feeds in (("Cow", [296]), ("Sheep", [296, 124]), ("Mooshroom", [296]),
                              ("Chicken", [295, 361, 362, 684, 687, 688]), ("Pig", [659, 685, 585])):
            for feed, mode, pen in product(feeds, ["Creative", "Survival", "Hardcore"], ["lane", "gate"]):
                hand = dict(id=feed, count=3 if mode == "Creative" else 1,
                            meta={"elixir_item": 0} if feed == 585 else ({"material": 0} if feed >= 659 else 0))
                rows[f"{animal}/{feed}/{mode}/{pen}"] = dict(separated=True, hand=hand, young=1, parents=2)
        cases = dict(farm_pair=rows)
        interactions.validate_farm_pairs(cases)
        for key, field, bad in [
            ("Pig/659/Survival/lane", "separated", False),
            ("Sheep/124/Hardcore/gate", "parents", 1),
            ("Chicken/361/Creative/lane", "hand", dict(id=361, count=1, meta=0)),
            ("Mooshroom/296/Survival/gate", "young", 2),
        ]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_farm_pairs(cases)
        del rows["Cow/296/Creative/lane"]
        with self.assertRaisesRegex(ValueError, "Cow/296/Creative/lane"):
            interactions.validate_farm_pairs(cases)


class BedPlacement(TestCase):
    def test_hit_and_cost_in_each_direction(self):
        rows = {}
        for direction, x, z in (("south", 0, 2), ("west", -2, 0), ("north", 0, -2), ("east", 2, 0)):
            for mode, item, obstacle in product(("Survival", "Hardcore", "Creative"), (26, 355), ("occupied", "ledge")):
                rows[f"{direction}/{mode}/{item}/{obstacle}"] = dict(
                    material=26, item=item, uses=1, refusal="BedSite", low="AimBed",
                    remaining=int(mode == "Creative"), floor=[x, 115, z],
                    placed=[x, 116, z], mattress=[x, 116, z], resting=True,
                    checkpoint=[x*3//2, 116, z*3//2])
        cases = {"bed_placement": rows}
        interactions.validate_bed_placement(cases)
        target = rows["west/Creative/355/ledge"]
        for name, value in (("low", None), ("remaining", 0), ("uses", 2),
                            ("mattress", target["floor"]), ("checkpoint", target["placed"])):
            with patch.dict(target, {name: value}), self.assertRaisesRegex(ValueError, name):
                interactions.validate_bed_placement(cases)
        del rows["east/Hardcore/26/occupied"]
        with self.assertRaisesRegex(ValueError, "east/Hardcore/26/occupied"):
            interactions.validate_bed_placement(cases)


class Displacement(TestCase):
    def test_full_sweeps_in_both_directions_include_every_recorded_form(self):
        young = ("Pig", "Chicken", "Cow", "Wolf", "Mooshroom", "Sheep", "MagmaCube", "Slime")
        rows = {}
        cases = dict(body_path=rows, health={"Enderman": {}, "Ghast": {}})
        for key in ["Enderman/adult", "Ghast/adult"] + [k + "/young" for k in young]:
            rows[key] = dict(open=[True]*2, water=[True]*2, wall=[False]*2,
                             fence=[False]*2, one_high=[key.endswith("/young")]*2,
                             two_high=[key != "Enderman/adult"]*2, side=[key != "Ghast/adult"]*2)
        broad = rows["Ghast/adult"].copy()
        rows["Ghast/adult"]["two_high"] = [False]*2
        cases["health"]["Bee"] = {}
        for age in ("young", "adult"):
            rows[f"Bee/{age}"] = dict(rows["Pig/young"])
        cases["health"]["GlowSquid"] = {}
        rows["GlowSquid/adult"] = dict(broad, one_high=[True]*2)
        rows["GlowSquid/young"] = dict(rows["Pig/young"])
        cases["health"]["Horse"] = {}
        for age in ("young", "adult"):
            rows[f"Horse/{age}"] = dict(broad)
        for kind in ("HappyGhast", "Sniffer", "Turtle", "Frog", "Shulker"):
            cases["health"][kind] = {}
        rows["HappyGhast/adult"] = dict(broad, two_high=[False]*2)
        rows["Sniffer/adult"] = dict(broad)
        rows["Shulker/adult"] = dict(broad, one_high=[True]*2)
        rows["Turtle/adult"] = dict(rows["GlowSquid/adult"])
        rows["Frog/adult"] = dict(rows["Pig/young"])
        for kind in ("HappyGhast", "Sniffer"):
            rows[kind + "/young"] = dict(rows["GlowSquid/adult"])
        for kind in ("Turtle", "Frog"):
            rows[kind + "/young"] = dict(rows["Pig/young"])
        interactions.validate_body_paths(cases)
        for key, field in [("HappyGhast/adult", "two_high"), ("HappyGhast/young", "two_high"),
                           ("Shulker/adult", "one_high"), ("Shulker/adult", "side"),
                           ("Turtle/adult", "side"), ("Turtle/young", "side"),
                           ("Sniffer/young", "side"), ("Frog/young", "one_high"),
                           ("Bee/adult", "one_high"), ("Bee/young", "one_high"),
                           ("Bee/adult", "side"), ("Bee/young", "side"),
                           ("GlowSquid/adult", "side"), ("GlowSquid/young", "side"),
                           ("GlowSquid/adult", "one_high"),
                           ("Horse/young", "one_high"), ("Horse/young", "side"),
                           ("Horse/adult", "side"), ("Pig/young", "fence"), ("Ghast/adult", "side"),
                           ("Enderman/adult", "two_high"), ("Slime/young", "wall")]:
            with patch.dict(rows[key], {field: [False, True]}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_body_paths(cases)
        del rows["Chicken/young"]
        with self.assertRaisesRegex(ValueError, "Chicken/young"):
            interactions.validate_body_paths(cases)


class TreeGrowth(TestCase):
    def test_tree_waits_for_all_bodies_then_uses_one_dose_and_keeps_species(self):
        rows = {f"6:{i}": dict(item=6, variant=i, rejected=3, used=1, trunk=17, wood=i)
                for i in range(3)}
        cases = dict(tree_space=rows)
        interactions.validate_tree_space(cases)
        for key, fact, bad in [("6:0", "used", 2), ("6:1", "wood", 0), ("6:2", "rejected", 2)]:
            with patch.dict(rows[key], {fact: bad}), self.assertRaisesRegex(ValueError, fact):
                interactions.validate_tree_space(cases)
        del rows["6:2"]
        with self.assertRaisesRegex(ValueError, "6:2"):
            interactions.validate_tree_space(cases)


class DirectMeals(TestCase):
    def test_replay_keeps_tagged_stacks_distinct_from_ordinary_servings(self):
        servings = {"199:0": [2, None, 1], "335:0": [0, 325, 1], "585:0": [3, None, 1], "373:8205": [0, 374, 1],
                    "373:4101": [0, 374, 1], "620:0": [6, 374, 1],
                    "677:0": [0, None, 1], "682:0": [6, 281, 1],
                    "685:0": [1, None, 1], "686:0": [6, 281, 1]}
        saved = {"199:0": dict(id=199, meta=dict(material=0), count=1),
                 "335:0": dict(id=335, meta=0, count=1),
                 "620:0": dict(id=620, meta=dict(material=0), count=1),
                 "677:0": dict(id=677, meta=dict(material=0), count=1),
                 "682:0": dict(id=682, meta=dict(material=0), count=1),
                 "685:0": dict(id=685, meta=dict(material=0), count=1),
                 "686:0": dict(id=686, meta=dict(material=0), count=1),
                 "585:0": dict(id=585, meta=dict(elixir_item=0), count=1),
                 "373:8205": dict(id=373, meta=dict(aquatic_item=8205), count=1),
                 "373:4101": dict(id=373, meta=dict(elixir_item=4101), count=1)}
        cases = dict(state={}, body_path={}, serving_stack=saved,
                     direct_meal={f"body/{k}/equipped": dict(completed=10, cancelled=10, servings=servings)
                                  for k in ("Sheep", "Pig", "Wolf")},
                     food={"199": dict(food_gain=2, container=None), "585": dict(food_gain=3, container=None),
                           "685": dict(food_gain=1, container=None), "686": dict(food_gain=6, container=281)},
                     bottle={"8205": {}},
                     elixir={"373/4101": dict(form="Drink")})
        interactions.validate_direct_meals(cases)
        for key, bad in [("199:0", 0), ("620:0", 0), ("620:0", dict(material=1)),
                         ("199:0", dict(elixir_item=0)), ("585:0", 0),
                         ("677:0", 0), ("682:0", dict(material=5)), ("685:0", 0), ("686:0", 0),
                         ("373:4101", dict(aquatic_item=4101)), ("373:8205", 8205)]:
            with patch.dict(saved[key], meta=bad), self.assertRaisesRegex(ValueError, "meta"):
                interactions.validate_direct_meals(cases)

    def test_every_target_keeps_the_meal_separate_from_normal_use(self):
        servings = {"366:0": [6, None, 1], "282:0": [6, 281, 1],
                    "335:0": [0, 325, 1], "373:0": [0, 374, 1], "620:0": [6, 374, 1],
                    "677:0": [0, None, 1], "682:0": [6, 281, 1]}
        rows = {key: dict(completed=7, cancelled=7, servings=servings.copy())
                for key in ["state/23", "body/Wolf/adult", "body/Wolf/equipped",
                            "body/Pig/equipped", "body/Sheep/equipped"]}
        cases = dict(state={"23": {}}, body_path={"Wolf/adult": {}}, direct_meal=rows,
                     food={"366": dict(food_gain=6, container=None), "282": dict(food_gain=6, container=281)},
                     bottle={"0": {}, "16384": {}})
        interactions.validate_direct_meals(cases)
        for key in rows:
            with patch.dict(rows[key], cancelled=3), self.assertRaisesRegex(ValueError, "cancelled"):
                interactions.validate_direct_meals(cases)
            for stack, result in [("366:0", [0, None, 1]), ("373:0", [0, None, 1]),
                                  ("677:0", [0, 374, 1]), ("682:0", [6, None, 1]),
                                  ("620:0", [6, None, 1]), ("620:0", [0, 374, 1]),
                                  ("335:0", [0, 325, 2]), ("373:16384", [0, None, 1])]:
                with patch.dict(rows[key]["servings"], {stack: result}), self.assertRaisesRegex(ValueError, stack):
                    interactions.validate_direct_meals(cases)
        del rows["body/Wolf/adult"]
        with self.assertRaisesRegex(ValueError, "Wolf/adult"):
            interactions.validate_direct_meals(cases)


class Returns(TestCase):
    def test_a_missing_bed_does_not_empty_the_origin_or_revive_an_old_throw(self):
        spawns = {k: dict(missing_bed=[6, 119, 0], origin=[0, 119, 0], spawn=[-0.5, 119, 0.5],
                          station_item=264, held=388)
                  for k in ("Uplands", "UplandsWilderness", "EmeraldHighlands",
                            "EmeraldHighlandsWilderness", "MasonVillages",
                            "Woodlands", "WoodlandsWilderness", "Quarry", "QuarryWilderness", "Bamboo", "BambooWilderness",
                            "LushCaves", "LushCavesWilderness", "Reefs", "ReefsWilderness", "Apiaries", "ApiariesWilderness")}
        common = dict(other_owner=8, other_arrival=[8.5, 116, 0.5], egg_owner=7)
        throws = {"same-layer": dict(common, teleport=[8.5, 116, 0.5], health=15, pending=True),
                  "new-visit": dict(common, teleport=None, health=20, pending=False)}
        cases = dict(return_spawn=spawns, return_throw=throws)
        interactions.validate_return(cases)
        for row, field, bad in [(spawns["Uplands"], "station_item", None),
                                (spawns["UplandsWilderness"], "spawn", [0.5, 119, 0.5]),
                                (spawns["Quarry"], "held", 0),
                                (spawns["LushCaves"], "station_item", None),
                                (spawns["LushCavesWilderness"], "held", 0),
                                (spawns["Reefs"], "station_item", None),
                                (spawns["ReefsWilderness"], "held", 0),
                                (spawns["Apiaries"], "station_item", None),
                                (spawns["ApiariesWilderness"], "held", 0),
                                (spawns["BambooWilderness"], "held", 0),
                                (spawns["QuarryWilderness"], "station_item", None),
                                (throws["same-layer"], "pending", False),
                                (throws["new-visit"], "teleport", [8.5, 116, 0.5]),
                                (throws["new-visit"], "other_owner", None)]:
            with patch.dict(row, {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_return(cases)
        del spawns["Quarry"]
        with self.assertRaisesRegex(ValueError, "Quarry"):
            interactions.validate_return(cases)


class SharedStorage(TestCase):
    def test_a_cart_keeps_priority_and_a_repeat_cannot_deposit_twice(self):
        rows = {}
        for mode, hand in [("Survival", 2), ("Creative", 2)]:
            for block in [23, 84, 116, 54, 58, 61]:
                rows[f"{mode}/{block}"] = dict(hand=hand, stored=[264, 0, 2], spills=[],
                                              receiver=dict(id=264, meta=0, count=2))
        cases = dict(cart_focus=rows)
        interactions.validate_cart_focus(cases)
        for key, field, bad in [("Creative/23", "hand", 1), ("Survival/61", "spills", [[264, 0, 1]]),
                                ("Survival/84", "stored", [264, 0, 1]), ("Creative/116", "receiver", None)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_cart_focus(cases)

    def test_storage_never_also_credits_a_meal(self):
        rows = {}
        for receiver in ("cart", "device"):
            for item in (366, 335, 373, 295, 361, 362, 296, 124):
                rows[f"{receiver}/use/{item}"] = dict(
                    uses=0, food=0, held=dict(id=item, count=1, meta=0) if receiver == "cart" else None,
                    cart=None,
                    dispenser=[[[8, 116, 10], item, 0, 1]] if receiver == "device" else [])
            for item, food, container in [(366, 6, None), (335, 0, 325), (373, 0, 374)]:
                rows[f"{receiver}/direct/{item}"] = dict(
                    uses=1, food=food, held=dict(id=container, count=1, meta=0) if container else None,
                    cart=None, dispenser=[])
        cases = dict(cart_meal=rows)
        interactions.validate_cart_meals(cases)
        for key, field, bad in [("cart/direct/366", "cart", [366, 0, 1]),
                                ("device/direct/335", "held", None), ("device/use/295", "uses", 1),
                                ("device/direct/366", "food", 0)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_cart_meals(cases)

    def test_goals_follow_the_committed_transfer(self):
        rows = {"cart/334:0": dict(belt=2, drops=[], earned=True),
                "unpack/57:0": dict(earned=True, made=9, cursor=9, before=False),
                "furnace/264:0": dict(second=True, xp=[1, 2], saved=[True, False])}
        for id_, goal, variants in [(17, "mineWood", 3), (264, "diamonds", 1),
                                    (334, "killCow", 1), (369, "blazeRod", 1)]:
            for meta in range(variants):
                rows[f"chest/{id_}:{meta}"] = dict(goal=goal, fresh=True, cursor=1,
                                                  remaining=1, saved=[True, True])
        cases = dict(journal_receipt=rows)
        interactions.validate_receipts(cases)
        for key, field, bad in [("chest/17:1", "saved", [False, True]), ("chest/369:0", "goal", "diamonds"),
                                ("cart/334:0", "belt", 1), ("unpack/57:0", "before", True),
                                ("unpack/57:0", "earned", False),
                                ("furnace/264:0", "xp", [2, 1])]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_receipts(cases)


class Survey(TestCase):
    def test_visitors_do_not_replace_the_local_survey(self):
        layers = ("Overworld", "Nether", "End")
        rows = {}
        for number, dim in enumerate(layers, 1):
            local = (number << 16) | 1
            rows[f"creative-{dim}"] = dict(first=local, second=local+1, first_pixel=1)
            rows[f"legacy-{dim}"] = dict(old=1, bound=local, extra_sheet=False)
            for origin, layer in enumerate(layers, 1):
                rows[f"{layer}-{dim}"] = dict(sheet=origin*65536+1, local=local, returned_pixel=1,
                                              saved_pixel=12 if layer == dim else 1)
        cases = dict(map=rows)
        interactions.validate_maps(cases)
        for key, field, bad in [("Nether-End", "saved_pixel", 12), ("End-End", "sheet", 1),
                                ("End-Overworld", "returned_pixel", 12), ("legacy-End", "extra_sheet", True),
                                ("creative-Overworld", "second", 65537)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_maps(cases)


class SharedSigns(TestCase):
    def test_stale_edits_reject_only_the_targeted_line(self):
        rows = {}
        for sign in ["WallSign", "StandingSign"]:
            for i in range(4):
                lines = ["β"*15, "海"*15, "", ""]
                rows[f"{sign}/{i}"] = dict(kept="水"*15, neighbor="海"*15, saved=lines[-i:]+lines[:-i],
                                            closed=True, clean=True)
        cases = dict(sign_edit=rows)
        interactions.validate_signs(cases)
        for key, field, bad in [("WallSign/1", "clean", False), ("StandingSign/3", "closed", False),
                                ("WallSign/2", "kept", "B"*15), ("StandingSign/0", "saved", [""]*4)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_signs(cases)


class JournalUse(TestCase):
    def test_only_committed_actions_count(self):
        rows = {}
        expected = [("post", 323), ("wall", 323), ("picture", 321), ("saddle", 329)]
        # Check the validator's expected range against the registered discs.
        profiles = Path(__file__).resolve().parents[2] / "survival/item-profiles.csv"
        with profiles.open(encoding="utf-8", newline="") as source:
            expected.extend(("record", int(row["id"])) for row in DictReader(source)
                            if row["key"].startswith("music_disc_"))
        for mode, (kind, item) in product(("Survival", "Hardcore", "Creative"), expected):
            rows[f"{mode}/{kind}/{item}"] = dict(hand=item if mode == "Creative" else None,
                                               uses=1, rejected=0, saved=1)
        cases = dict(use_receipt=rows)
        interactions.validate_uses(cases)
        for key, field, bad in [("Survival/post/323", "uses", 0), ("Creative/saddle/329", "hand", None),
                                ("Hardcore/record/2266", "saved", 2), ("Survival/picture/321", "rejected", 1),
                                ("Survival/record/2270", "uses", 0), ("Creative/record/2278", "hand", 2277),
                                ("Hardcore/record/2278", "saved", 2)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_uses(cases)
        with patch.dict(rows, {"Survival/record/2279": rows["Survival/record/2278"]}):
            with self.assertRaisesRegex(ValueError, "extra .*Survival/record/2279"):
                interactions.validate_uses(cases)
        del rows["Hardcore/record/2270"]
        with self.assertRaisesRegex(ValueError, "Missing .*Hardcore/record/2270"):
            interactions.validate_uses(cases)


class YoungAnimals(TestCase):
    def test_body_parts_and_wall_occlusion(self):
        faces = {kind: dict(item=item, hint=kind, age=2400, used=1, hand=1, spills=[])
                 for kind, item in [("Pig", 585), ("Cow", 296), ("Sheep", 124), ("Chicken", 295),
                                    ("Wolf", 366), ("Mooshroom", 296)]}
        rows = {}
        for mode, seed, sight in product(("Hardcore", "Creative", "Survival"),
                                         [295, 361, 362, 684, 687, 688], ("wall", "clear")):
            for pose, y, h in product(["standing", "crouched"], range(-1, 2), [12, 22, 30, 40, 48]):
                hand = 2 if mode == "Creative" or sight == "wall" else 1
                rows[f"{mode}/{seed}/{sight}/{pose}/{y}/{h}"] = dict(
                    item=seed, hand=hand, ready=False, age=2400*(sight == "clear"),
                    used=int(sight == "clear"), spills=[])
        cases = dict(young_feed=faces, chick_feed=rows)
        interactions.validate_young_aim(cases)
        for target, field, bad in [(faces["Wolf"], "hint", None), (faces["Sheep"], "age", 0),
                                   (rows["Hardcore/688/wall/crouched/1/40"], "used", 1),
                                   (rows["Survival/295/clear/standing/0/12"], "ready", True),
                                   (rows["Creative/362/clear/crouched/-1/48"], "hand", 1)]:
            with patch.dict(target, {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_young_aim(cases)


class CreativeInventory(TestCase):
    def test_return_and_replacement_require_the_original_stack(self):
        rows = {}
        def stack(id_, count=1, meta=0):
            return {"id": id_, "count": count, "meta": meta}
        for i in range(9):
            for kind, s in [("empty", None), ("count", stack(17, 2)), ("item", stack(264)),
                            ("variant", stack(17, 1, 2))]:
                for action, out in [("return", None), ("assign", stack(1, 64))]:
                    rows[f"{i}/{action}/{kind}"] = dict(kept=s, result=out, cursor=stack(4))
        cases = dict(catalog_edit=rows)
        interactions.validate_catalog_edit(cases)
        for key, field, bad in [("8/return/item", "kept", None), ("0/assign/count", "kept", stack(17)),
                                ("6/assign/variant", "result", None), ("7/return/empty", "cursor", None)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_catalog_edit(cases)


class DustConnections(TestCase):
    def test_power_release_events_and_support_in_every_orientation(self):
        ends, branches, floors, upper = {}, {}, {}, {}
        for side in ("east", "west", "north", "south"):
            for name in ("capped", "through", "side_back"):
                ends[f"{side}/{name}"] = dict(levels=[0]*3 + [15]*8 + [0]*2)
            for name in ("parallel", "corner", "glass", "recess", "weak",
                         "side_lock", "two_blocks", "raised", "reverse"):
                ends[f"{side}/{name}"] = dict(levels=[0]*13)
            ends[f"{side}/last_unit"] = dict(levels=[0] + [1]*8 + [0]*4)
            for load in ("Piston", "StickyPiston", "WoodDoor", "IronDoor"):
                for name in ("parallel", "bend", "junction"):
                    upper[f"{side}/{load}/{name}"] = dict(levels=[0]*21)
                upper[f"{side}/{load}/end"] = dict(levels=[0] + [15]*15 + [0]*5)
                upper[f"{side}/{load}/edit"] = dict(levels=[0] + [15]*5 + [0]*5 + [15]*5 + [0]*5)
            pulse = [15]*6 + [0]*5 + [15]*6
            branches[f"{side}/Repeater"] = dict(levels=[0]*3 + pulse + [0]*3, events=[])
            branches[f"{side}/NoteBlock"] = dict(levels=[0] + pulse + [0]*5, events=[1, 12])
            branches[f"{side}/Dispenser"] = dict(levels=[0] + pulse + [0]*5, events=[5, 16])
        for name in "Stone Glass DoubleSlab PistonHeadUp Glowstone SoulSand".split():
            floors[name] = dict(placed=[True, True])
        for name in ("Fence", "GlassPane", "Leaves", "PistonHeadEast", "PlacedBirchLeaves",
                     "LilyPad", "Slab", "WoodenSlab", "Cauldron", "CauldronFull"):
            floors[name] = dict(placed=[False, False])
        cases = dict(wire_branch_load=branches, wire_end=ends, wire_floor=floors, wire_upper=upper)
        interactions.validate_conduction(cases)
        for rows, key, field, bad in [
            (branches, "east/Dispenser", "events", [5, 5, 16]),
            (branches, "south/Repeater", "levels", branches["south/NoteBlock"]["levels"]),
            (ends, "north/side_lock", "levels", ends["north/side_back"]["levels"]),
            (ends, "west/last_unit", "levels", [0]*13),
            (floors, "GlassPane", "placed", [False, True]),
            (upper, "south/Piston/parallel", "levels", upper["south/Piston/end"]["levels"]),
            (upper, "west/WoodDoor/edit", "levels", [0]*21),
        ]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_conduction(cases)
        del branches["east/Repeater"]
        with self.assertRaisesRegex(ValueError, "east/Repeater"):
            interactions.validate_conduction(cases)


class Mounts(TestCase):
    def test_dispensed_stack_survives_saving_on_the_firing_tick(self):
        rows = {}
        for keys in product(("east", "west", "north", "south"), ("Air", "Glass", "Stone", "Slab"),
                            ("lever", "repeater", "dust")):
            rows["/".join(keys)] = dict(
                powered=8, delivered=12, recovered=[[4, 1], [5, 1], [35, 1]],
                saves=[[t, [] if t < 12 else [[4, 1]]] for t in (6, 11, 12, 22, 28)])
        cases = dict(dispenser_save=rows)
        interactions.validate_dispenser_saves(cases)
        lost = [[t, []] for t in (6, 11, 12, 22, 28)]
        for field, bad in [("powered", 7), ("delivered", 13), ("saves", lost),
                           ("recovered", [[4, 2], [5, 1], [35, 1]])]:
            with patch.dict(rows["north/Air/dust"], {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_dispenser_saves(cases)
        del rows["south/Slab/lever"]
        with self.assertRaisesRegex(ValueError, "south/Slab/lever"):
            interactions.validate_dispenser_saves(cases)

    def test_one_dispense_per_upper_edge_with_a_four_tick_delay(self):
        rows = {}
        cases = dict(dispenser_upper=rows)
        for side, cap, route in product(
                ("east", "west", "north", "south"), ("Stone", "Glass", "Air", "Slab"),
                ("wall", "overhead", "end", "repeater", "parallel", "outward")):
            frames, events = [0] * 12, []
            if route not in ("parallel", "outward"):
                if route == "repeater":
                    frames, events = [0]*3 + [15]*6 + [0]*3, [[7, 4], [19, 5]]
                else:
                    frames, events = [0] + [15]*6 + [0]*5, [[5, 4], [17, 5]]
            rows[f"{side}/{cap}/{route}"] = dict(levels=frames*2, events=events)
        interactions.validate_upper_dispenser(cases)
        for key, field, bad in [("east/Air/parallel", "events", [[5, 4]]),
                                ("west/Slab/end", "events", [[5, 4]]),
                                ("north/Glass/repeater", "levels", [0]*24),
                                ("south/Stone/overhead", "events", [[5, 4], [17, 4]])]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_upper_dispenser(cases)

    def test_floor_shape_facing_and_refunds_survive_reload(self):
        floors, faces, loss = {}, {}, {}
        cases = dict(floor_mount=floors, face_mount=faces, mount_loss=loss)
        for blocks, usable in [
            ("Stone DoubleSlab DoubleEndStoneBrickSlab UpperSlab WetUpperSpruceSlab "
             "Glass Glowstone Ice SoulSand PistonHead PistonHeadUp",
             {27, 28, 66, 356, 70, 72, 331, 324, 330}),
            ("Cauldron CauldronOne CauldronTwo CauldronFull", {27, 28, 66, 356, 70, 72}),
            ("IronBars GlassPane Fence NetherFence FenceGate", {70, 72}),
            ("Leaves PlacedBirchLeaves Slab WetBirchSlab WoodStairs Cactus LilyPad Farmland "
             "PistonHeadEast PistonHeadDown", set()),
        ]:
            for block, item in product(blocks.split(), [27, 28, 66, 356, 70, 72, 331, 324, 330]):
                floors[f"{block}/{item}"] = dict(placed=item in usable)

        for blocks, supports in [
            ("Stone Glass SoulSand DoubleSlab DoubleEndStoneBrickSlab", "ewnsud"),
            ("Leaves Cauldron Cactus", ""),
            ("IronBars Fence GlassPane", "p"), ("Slab WetBirchSlab PistonHeadDown", "d"),
            ("PistonHeadUp UpperSlab WetUpperSpruceSlab", "u"), ("WoodStairs", "sd"), ("WoodStairsNorth", "nd"),
            ("WoodStairsEast", "ed"), ("WoodStairsWest", "wd"), ("PistonHeadEast", "e"),
        ]:
            for block, direction in product(blocks.split(), ["east", "west", "north", "south", "up", "down"]):
                valid = set()
                if direction == "up" and supports == "p":
                    valid = {50, 76}
                elif direction[0] in supports:
                    if direction == "up":
                        valid = {50, 69, 76, 77}
                    elif direction == "down":
                        valid = {77} if block.startswith(("Slab", "WetBirchSlab", "WoodStairs")) else {69, 77}
                    else:
                        valid = {50, 65, 69, 76, 77}
                for item in [50, 65, 69, 76, 77]:
                    faces[f"{block}/{direction}/{item}"] = dict(placed=item in valid)

        for kind, items in [("wall", [50, 65, 69, 76, 77]), ("fallback", [50, 76]),
                            ("floor", [50, 69, 76, 77, 27, 28, 66, 356, 70, 72, 331, 324, 330])]:
            for item in items:
                drops = int(kind == "wall" or item not in (50, 76, 70, 72))
                loss[f"{kind}/{item}"] = dict(retained=not drops, first_drops=drops, total_drops=1)
        interactions.validate_surfaces(cases)
        for rows, key, field, bad in [
            (floors, "Cauldron/27", "placed", False), (floors, "Fence/356", "placed", True),
            (faces, "WetBirchSlab/down/69", "placed", True),
            (faces, "DoubleEndStoneBrickSlab/down/69", "placed", False),
            (faces, "UpperSlab/up/69", "placed", False),
            (faces, "WetUpperSpruceSlab/down/77", "placed", True),
            (faces, "WoodStairsNorth/south/65", "placed", True),
            (faces, "WoodStairsNorth/north/65", "placed", False),
            (faces, "Glass/down/76", "placed", True), (loss, "fallback/76", "first_drops", 1),
            (loss, "wall/69", "total_drops", 2), (loss, "floor/72", "retained", False),
        ]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, key):
                interactions.validate_surfaces(cases)
        del faces["GlassPane/up/50"]
        with self.assertRaisesRegex(ValueError, "GlassPane/up/50"):
            interactions.validate_surfaces(cases)


class Regrouping(TestCase):
    def test_wolves_arrive_separately_and_followers_can_exit_a_pool(self):
        packs = {str(n): dict(owners=1, trials=128, arrivals=n*128, overlaps=0) for n in [2, 3, 5]}
        swimmers = ("Pig", "Sheep", "Cow", "Chicken", "Wolf", "Mooshroom")
        lane = {name: dict(entity=i, bank_tick=50, lure_count=1, owner=name == "Wolf")
                for i, name in zip([90, 91, 92, 93, 95, 96], swimmers)}
        cases = dict(pet_arrival=packs, follow_water=lane)
        interactions.validate_followers(cases)
        for row, field, value in [
            (packs["3"], "arrivals", 383), (packs["5"], "overlaps", 1),
            (lane["Pig"], "bank_tick", 13), (lane["Sheep"], "bank_tick", 111),
            (lane["Cow"], "bank_tick", None), (lane["Wolf"], "owner", False),
            (lane["Chicken"], "lure_count", 0),
        ]:
            with patch.dict(row, {field: value}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_followers(cases)


class FindingShelter(TestCase):
    def test_a_stored_plan_is_not_proof_of_a_usable_roof(self):
        rows = {}
        for name, entity in [("Skeleton", 51), ("Villager", 120), ("Zombie", 54)]:
            for scene, first, final in [("clear", -1, -1), ("gap", 3, 3), ("flood", 3, 3),
                                         ("lost_roof", -1, 3), ("lost_floor", -1, 3)]:
                if name == "Zombie":
                    rows[f"{name}/{scene}"] = dict(entity=entity, day=True, sought_cover=False)
                    continue
                rows[f"{name}/{scene}"] = dict(entity=entity, day=entity != 120,
                                               first_x=first, final_x=final, covered=True, dry=True)
        interactions.validate_shelter({"shelter": rows})
        for key, field, value in [("Villager/lost_roof", "final_x", -1), ("Zombie/clear", "sought_cover", True),
                                  ("Skeleton/flood", "dry", False),
                                  ("Skeleton/gap", "first_x", -1), ("Villager/clear", "day", True)]:
            with patch.dict(rows[key], {field: value}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_shelter({"shelter": rows})


class SignDyes(TestCase):
    def test_dye_is_applied_once_and_to_one_side_of_the_board(self):
        rows = {}
        for mode in ("Survival", "Creative", "Hardcore"):
            for form in ("Post", "Wall", "Parallel", "Converging", "Bracket"):
                for dye in range(16):
                    rows[f"{mode}/{form}/false/{dye}"] = dict(
                        dyes=[dye, 0], hand=2 if mode == "Creative" else 1, uses=1, wet=True,
                        rows=["F1", "F2", "F3", "F4"])
                    rows[f"{mode}/{form}/true/{dye}"] = dict(
                        dyes=[1, dye], hand=2 if mode == "Creative" else 1, uses=1, wet=True,
                        rows=["B1", "B2", "B3", "B4"])
        cases = dict(sign_dye=rows)
        interactions.validate_sign_dyes(cases)
        for key, field, bad in [
            ("Survival/Wall/false/6", "dyes", [6, 6]),
            ("Hardcore/Wall/true/8", "dyes", [8, 0]),
            ("Survival/Wall/true/11", "rows", ["F1", "B2", "B3", "B4"]),
            ("Creative/Bracket/true/0", "dyes", [0, 0]),
            ("Creative/Post/false/1", "hand", 1),
            ("Hardcore/Parallel/true/15", "wet", False),
            ("Survival/Converging/true/9", "rows", ["F1", "B2", "B3", "B4"]),
            ("Survival/Wall/false/8", "uses", 2),
        ]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_sign_dyes(cases)
        for key in ["Hardcore/Bracket/true/15", "Survival/Wall/true/1"]:
            row = rows.pop(key)
            with self.assertRaisesRegex(ValueError, "coverage"):
                interactions.validate_sign_dyes(cases)
            rows[key] = row


class LeatherDyes(TestCase):
    def test_armor_stays_intact_through_crafting_and_washing(self):
        # Fixed independent item words for the four pieces with the same wear,
        # ranks and Wild resin trim. The peer word also encodes the slot.
        samples = (
            (0x8E88DF7FA4208111, [29, 29, 33]),
            (0xD818DF7DC4C08111, [176, 46, 38]),
            (0xAF38DF7F82C08111, [94, 124, 22]),
            (0xC1A8DF7E86408111, [131, 84, 50]),
            (0x9E28DF7C95408111, [60, 68, 170]),
            (0xC498DF7E57008111, [137, 50, 184]),
            (0x8B48DF7F93808111, [22, 156, 156]),
            (0xCEC8DF7FB2E08111, [157, 157, 151]),
            (0xA3A8DF7DEA408111, [71, 79, 82]),
            (0xF9C8DF7D75408111, [243, 139, 170]),
            (0xC068DF7CE3E08111, [128, 199, 31]),
            (0xFF68DF7F07A08111, [254, 216, 61]),
            (0x9D58DF7E7B408111, [58, 179, 218]),
            (0xE3A8DF7DD7A08111, [199, 78, 189]),
            (0xFCC8DF7C03A08111, [249, 128, 29]),
            (0xFCF8DF7FFFC08111, [249, 255, 254]),
        )
        rows = {}
        for mode, item in product(("Creative", "Survival", "Hardcore"), range(298, 302)):
            for dye, (encoded, rgb) in enumerate(samples):
                rows[f"{mode}/{item}/{dye}"] = dict(
                    item=encoded, rgb=rgb, word=0x7180 + 4*dye + item - 298,
                    washed=0x0808DF7C00006011, uses=1, water=dye % 3)
        cases = dict(leather=rows)
        interactions.validate_leather(cases)
        for bad in ["item", "rgb", "word", "washed", "uses", "water"]:
            with patch.dict(rows["Creative/301/8"], {bad: 0}), self.assertRaisesRegex(ValueError, bad):
                interactions.validate_leather(cases)
        del rows["Hardcore/301/15"]
        with self.assertRaisesRegex(ValueError, "coverage"):
            interactions.validate_leather(cases)


class Journal(TestCase):
    def test_saved_positions_and_rewards_are_independent_of_navigation(self):
        original = [dict(goal_key=key, prerequisite_key=parent, map_column=5, map_row=2)
                    for key, parent in [("consumeItem", ""), ("plantSeed", ""), ("balancedDiet", "consumeItem")]]
        keys = [row["goal_key"] for row in original] + interactions.JOURNAL_ADDITIONS
        rewards = {key: xp for xp, group in interactions.REWARDS.items() for key in group}
        rows = {
            name: dict(parent=None, map_parent=None, path=[name], saved=True, index=i, xp=rewards.get(name, 0),
                       required=interactions.CHECKLISTS.get(name, 1), cell=[5, 2])
            for i, name in enumerate(keys)
        }
        rows["plantSeed"].update(parent="consumeItem", path=["consumeItem", "plantSeed"])
        rows["balancedDiet"].update(parent="plantSeed", path=["consumeItem", "plantSeed", "balancedDiet"],
                                    map_parent="consumeItem")
        rows["raidHero"].update(parent="adventure", path=["adventure", "raidHero"])
        interactions.validate_journal(rows, original)
        for key, field, bad in [
            ("raidHero", "path", ["raidHero"]), ("stoneTools", "index", len(keys)),
            ("allEffects", "xp", 100), ("monsters", "required", 41),
            ("plantSeed", "cell", [0, 0]), ("balancedDiet", "map_parent", "plantSeed"),
            ("safeLightning", "saved", False),
        ]:
            with self.subTest(key=key, field=field), self.assertRaises(ValueError):
                interactions.validate_journal({**rows, key: {**rows[key], field: bad}}, original)
        del rows["safeLightning"]
        with self.assertRaises(ValueError):
            interactions.validate_journal(rows, original)
