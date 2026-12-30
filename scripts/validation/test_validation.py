"""Offline fixtures for the coverage gate and optional local evidence."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

import reference
import run


class Probes(unittest.TestCase):
    def test_collect_ignores_test_harness_but_rejects_duplicates(self):
        line = 'test ... RC_CASE {"group":"item","case":"1","facts":{"limit":12}}'
        self.assertEqual(run.collect(["running 2 tests", line, "ok"]),
                         {"item": {"1": {"limit": 12}}})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            run.collect([line, line])
        with self.assertRaises(ValueError):
            run.collect(["RC_CASE {"])

    def test_empty_and_duplicate_fields_cannot_hide_in_one_record(self):
        for facts in ('{}', '{"limit":64,"limit":1}', '{"pick":{"id":1,"id":2}}'):
            with self.subTest(facts=facts), self.assertRaises(ValueError):
                run.collect(['RC_CASE {"group":"item","case":"1","facts":' + facts + '}'])

    def test_invalid_numbers_and_ambiguous_inputs_cannot_hide_a_failed_run(self):
        for literal in ("Infinity", "-Infinity", "NaN", "1e400"):
            with self.subTest(literal=literal), self.assertRaisesRegex(ValueError, "non-finite"):
                run.collect(['RC_CASE {"group":"item","case":"1","facts":{"mass":' + literal + '}}'])
        for key in (1, None, "", "   "):
            record = {"group": "item", "case": key, "facts": {"limit": 1}}
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "identifiers"):
                run.collect(["RC_CASE " + json.dumps(record)])
        with self.assertRaisesRegex(ValueError, "duplicate JSON field expected"):
            reference.decode('[{"expected":0,"expected":1}]')
        self.assertEqual(reference.decode('{"height":1e-1,"x":-1}'), {"height": 0.1, "x": -1})

    def test_species_identity_is_independent_of_observed_ids(self):
        world = [dict(registry="entity", launch_role="reachable mob type", id=str(n),
                      reference_name=k) for n, k in [(63, "EnderDragon"), (90, "Pig"), (95, "Wolf")]]
        cases = {group: {"Pig": dict(entity=90), "Wolf": dict(entity=95), "Horse": dict(entity=100)}
                 for group in ("mob", "health", "sight", "loot")}
        for name, ident in [("TropicalFish",121), ("Cod",122), ("Salmon",123), ("Pufferfish",124),
                            ("GlowSquid",125), ("Bee",127), ("Husk",128), ("Stray",129),
                            ("Bogged",130), ("Breeze",131)]:
            for members in cases.values():
                members[name] = dict(entity=ident)
            cases["health"][name]["form"] = "adult"
        for row in cases["loot"].values():
            row.update(samples=256, offspring=[0, 0])
        cases["health"]["Pig"]["form"] = "adult"
        cases["health"]["Horse"]["form"] = "adult"
        cases["health"]["Wolf"]["form"] = "wild"
        for name, hp in [("HappyGhast", 20), ("Frog", 10), ("Sniffer", 14), ("Turtle", 30), ("Shulker", 30)]:
            cases["health"][name] = dict(entity=None, form="adult", health=hp)
        cases.update(encounter={"Dragon": dict(entity=63)}, family={"Pig/585": dict(entity=90)},
                     cooked={"Pig": dict(entity=90)}, husbandry={"wolf": dict(entity=95)})
        run.validate_species(cases, world)
        with patch.dict(cases["health"]["Shulker"], health=29), self.assertRaisesRegex(ValueError, "health"):
            run.validate_species(cases, world)
        with patch.dict(cases["health"]["Turtle"], entity=123), self.assertRaisesRegex(ValueError, "entity"):
            run.validate_species(cases, world)
        with patch.dict(cases["health"]["Frog"], health=20), self.assertRaisesRegex(ValueError, "health"):
            run.validate_species(cases, world)
        with patch.dict(cases["sight"]["Bee"], entity=126), self.assertRaisesRegex(ValueError, "entity"):
            run.validate_species(cases, world)
        with patch.dict(cases["sight"]["GlowSquid"], entity=124), self.assertRaisesRegex(ValueError, "entity"):
            run.validate_species(cases, world)
        with patch.dict(cases["sight"]["Salmon"], entity=122), self.assertRaisesRegex(ValueError, "entity"):
            run.validate_species(cases, world)
        with patch.dict(cases["loot"]["Horse"], entity=90), self.assertRaisesRegex(ValueError, "entity"):
            run.validate_species(cases, world)
        for group in ("family", "cooked", "husbandry"):
            row = next(iter(cases[group].values()))
            with patch.dict(row, entity=63), self.assertRaisesRegex(ValueError, group):
                run.validate_species(cases, world)
        with patch.dict(cases["health"]["Wolf"], form="adult"), self.assertRaisesRegex(ValueError, "form"):
            run.validate_species(cases, world)
        for group in ("mob", "health", "sight", "loot"):
            cases[group]["Wolf"]["entity"], cases[group]["Pig"]["entity"] = 90, 95
        with self.assertRaisesRegex(ValueError, "entity"):
            run.validate_species(cases, world)

    def test_redstone_power_is_independent_of_conduction(self):
        signals = dict.fromkeys(("north", "south", "east", "west"), 15)
        row = dict(material=4276, name="RedstoneBlock", conducts=False, signals=signals)
        run.validate_transmission("source", row)
        for bad in [dict(conducts=True), dict(signals=signals | {"north": 0}),
                    dict(name="Stone", material=1)]:
            with self.assertRaises(ValueError):
                run.validate_transmission("source", row | bad)

    def test_signal_key_and_state_name_match_observed_matrix(self):
        states = {"1": dict(name="A", material=1, base=True), "2": dict(name="B", material=2, base=True)}
        sample = dict(source=1, receiver=2, direction="west")
        cases = dict(state=states, circuit={"A/B/west": sample}, inverter={"A": dict(source=1)})
        run.validate_signal_names(cases)
        with patch.dict(states["2"], name="A"), self.assertRaisesRegex(ValueError, "duplicate state"):
            run.validate_signal_names(cases)
        with patch.dict(sample, direction="east"), self.assertRaisesRegex(ValueError, "direction"):
            run.validate_signal_names(cases)

    def test_graph_commit_warning_keeps_unknowns_unscored(self):
        with (
            patch("sys.argv", ["run.py", "--graph", "local", "--strict"]),
            patch.object(run, "git", return_value="current"),
            patch.object(run, "simulate", return_value={"registry": {"live": {"version": "v"}}}),
            patch.object(run, "validate"),
            patch.object(reference, "compare", return_value=({"index_commit": "older"}, [{"status": "unknown"}])),
            patch.object(run, "write_report") as save,
            redirect_stdout(StringIO()),
            redirect_stderr(StringIO()) as warnings,
        ):
            run.main()
        self.assertIn("Graph indexed at older, simulation at current", warnings.getvalue())
        self.assertEqual(save.call_args.args[0]["checks"], [{"status": "unknown"}])

    def test_changed_checkout_cannot_score_a_run(self):
        with (
            patch("sys.argv", ["run.py"]),
            patch.object(run, "git", side_effect=["old", "", "new"]),
            patch.object(run, "simulate", return_value={"registry": {"live": {"version": "v"}}}),
            patch.object(run, "validate"),
            patch.object(run, "write_report") as save,
            self.assertRaisesRegex(ValueError, "revision changed"),
        ):
            run.main()
        report, = save.call_args.args
        self.assertEqual(report["failure"]["stage"], "Checkout")
        self.assertFalse(report["checks"])

    def test_coverage_compares_identity_and_multiplicity(self):
        run.require("states", ["a", "b", "b"], ["b", "b", "a"])
        with self.assertRaisesRegex(ValueError, "Missing.*b.*extra.*a"):
            run.require("states", ["a", "a"], ["a", "b"])

    def test_meal_cues_follow_the_hand_and_the_actual_container(self):
        cases = {"food": {"366": {"food_gain": 6, "container": None},
                          "656": {"food_gain": 1, "container": None}}, "meal_cue": {}}
        for item, chewing, finish, container, food, duration, heard in (
            (366, "Bite", "Finish", None, 6, 32, (9, 17, 25)),
            (656, "Bite", "Finish", None, 1, 16, (9,)),
            (335, "Sip", "Gulp", 325, 0, 32, (9, 17, 25)),
            (620, "Sip", "Gulp", 374, 6, 40, (11, 21, 31)),
            (677, "Sip", "Gulp", None, 0, 32, (9, 17, 25)),
            (682, "Bite", "Finish", 281, 6, 32, (9, 17, 25)),
        ):
            sounds = []
            for tick in range(1, duration + 2):
                if tick in heard:
                    sounds.append([tick - 1, chewing])
                elif tick == duration:
                    sounds.append([tick, finish])
                done = tick >= duration
                cases["meal_cue"][f"{item}/{tick}"] = dict(
                    item=item, active=min(tick, duration), completed=done, sounds=sounds.copy(),
                    cutoffs=[16] * len(sounds), replays=36,
                    in_hand=container if done else item, food_gain=food if done else 0)
        run.validate_meal_cues(cases)
        for key, field, value in [("366/31", "sounds", [[31, "Finish"]]),
                                  ("366/32", "cutoffs", [16, 16, 16, 17]),
                                  ("656/8", "sounds", [[4, "Bite"]]), ("656/16", "active", 32),
                                  ("656/16", "completed", False), ("656/17", "food_gain", 0),
                                  ("366/9", "replays", 35), ("366/32", "food_gain", 0), ("335/32", "in_hand", 335),
                                  ("335/1", "active", 32), ("366/8", "completed", 0),
                                  ("620/10", "sounds", [[10, "Sip"]]), ("620/32", "completed", True),
                                  ("620/39", "in_hand", 374), ("620/40", "food_gain", 0),
                                  ("620/41", "active", 32), ("620/40", "in_hand", 325)]:
            with patch.dict(cases["meal_cue"][key], {field: value}), self.assertRaisesRegex(ValueError, field):
                run.validate_meal_cues(cases)
        with patch.dict(cases["meal_cue"]):
            del cases["meal_cue"]["620/41"]
            with self.assertRaisesRegex(ValueError, "620/41"):
                run.validate_meal_cues(cases)
        del cases["meal_cue"]["335/33"]
        with self.assertRaisesRegex(ValueError, "335/33"):
            run.validate_meal_cues(cases)

    def test_head_orientation_survives_upgrade_and_distinguishes_a_normal_retraction(self):
        heads = {}
        for base, material in (("Piston", 33), ("StickyPiston", 29)):
            for i, side in enumerate("east west up down south north".split()):
                direction = [0, 0, 0]
                direction[i // 2] = (-1) ** i
                heads[f"{base}/{side}"] = dict(base=material, material=34, state=306 + i,
                                                direction=direction, plate_depth=0.75,
                                                upgraded=True, pulled=material == 29)
        run.validate_piston_heads(heads)
        for key in heads:
            with patch.dict(heads[key], direction=[0, 0, 0]), self.assertRaisesRegex(ValueError, "direction"):
                run.validate_piston_heads(heads)
        del heads["Piston/south"]
        with self.assertRaisesRegex(ValueError, "Piston/south"):
            run.validate_piston_heads(heads)

    def test_birth_checks_both_parents_growth_and_shared_experience(self):
        animals = {"Sheep": (296, 124), "Cow": (296,), "Chicken": (295, 361, 362, 684, 687, 688),
                   "Mooshroom": (296,), "Pig": (659, 685, 585)}
        rows = {f"{kind}/{food}": dict(food=food, servings=2, birth_ticks=50, love_ticks=600,
                                       cooldown_ticks=6000, adult_at=24000, xp_min=1, xp_max=7)
                for kind, foods in animals.items() for food in foods}
        run.validate_families(rows)
        for field in rows["Chicken/295"]:
            with patch.dict(rows["Chicken/295"], {field: 0}), self.assertRaisesRegex(ValueError, field):
                run.validate_families(rows)
        del rows["Sheep/124"]
        with self.assertRaisesRegex(ValueError, "Sheep/124"):
            run.validate_families(rows)

    def test_missing_sample_group_fails_even_if_registries_still_match(self):
        with self.assertRaisesRegex(ValueError, "husbandry coverage changed"):
            run.validate_samples({})

    def test_health_validation_checks_deaths_effect_lifetimes_and_station_views(self):
        cases = {
            "fatal": {f"{mode}/{cause}": dict(
                deaths=1, poison=0, saved=True, after_respawn=20 if mode == "Survival" else 0,
                drops=[4, 17, 264, 298, 374 if cause == "drink" else 373])
                for mode in ("Survival", "Hardcore")
                for cause in ("direct", "drink", "splash", "bed", "pearl", "blast", "starvation")},
            "bottle": {"1": dict(dose=dict(ticks=20, splash=False)),
                       "2": dict(dose=dict(ticks=20, splash=True)), "0": dict(dose=None)},
            "timed_drink": {f"{mode}/1": dict(ticks=20, measured_ticks=20, remaining=0,
                                              saved=True, speed_after=1)
                            for mode in ("Creative", "Survival", "Hardcore")},
            "brew_view": {"0/372": dict(finished=401, viewers=2, output=16)},
            "brew": {"0/372": dict(output=16)},
            "health": {"Cow": dict(health=10, at_zero=0, after_regeneration=10)},
        }
        for key, measured, live in [("8257", 2400, 1800), ("8260", 2400, 1800), ("8228", 450, 432)]:
            cases["bottle"][key] = dict(dose=dict(ticks=measured, splash=False))
            for mode in ("Creative", "Survival", "Hardcore"):
                cases["timed_drink"][mode + "/" + key] = dict(
                    ticks=live, measured_ticks=measured, remaining=0, saved=True, speed_after=1)
        run.validate_health(cases)
        for group, key, field in [
            ("fatal", "Survival/drink", "deaths"),
            ("fatal", "Hardcore/bed", "after_respawn"),
            ("timed_drink", "Creative/1", "remaining"),
            ("timed_drink", "Survival/8228", "ticks"),
            ("timed_drink", "Hardcore/8257", "measured_ticks"),
            ("brew_view", "0/372", "output"),
            ("health", "Cow", "at_zero"),
        ]:
            with patch.dict(cases[group][key], {field: None}), self.assertRaisesRegex(ValueError, field):
                run.validate_health(cases)
        del cases["timed_drink"]["Creative/1"]
        with self.assertRaisesRegex(ValueError, "timed_drink coverage changed"):
            run.validate_health(cases)

    def test_mining_gate_requires_specific_conditions_tools_and_sources(self):
        cycles = {f"{tool}/{condition}": dict(states=306, longest=125001)
                  for tool in [0, 359, 256, 257, 258, 269, 270, 271, 273, 274, 275,
                               277, 278, 279, 284, 285, 286, 290, 291, 292, 293, 294]
                  for condition in ("ground", "air", "swim", "both")}
        signals = {str(tool): dict(runs=52, ticks=ticks) for tool, ticks in
                   zip([0, 270, 274, 257, 278, 285, 279], [24, 12, 6, 4, 3, 2, 24])}
        names = "CoalOre IronOre GoldOre LapisOre DiamondOre RedstoneOre GlowingOre Spawner EmeraldOre DeepslateEmeraldOre EmeraldBlock"
        names += " CopperOre DeepslateCopperOre AncientDebris NetherGoldOre"
        names += " DeepslateCoalOre DeepslateDiamondOre DeepslateGoldOre DeepslateIronOre"
        names += " DeepslateLapisOre DeepslateRedstoneOre DeepslateGlowingOre"
        rewards = {f"{name}/{mode}": {} for name in names.split()
                   for mode in ("pick", "silk", "hand", "creative")}
        pickups = {key: dict(finish=150 if i < 4 else 159, count_at_10=count)
                   for i, (key, count) in enumerate(zip(
                       "steady single stream other empty slot variant item last".split(),
                       (1, 2, 2, 1, 1, 1, 1, 1, 0)))}
        cases = dict(mining_cycle=cycles, mining_signal=signals, mining_xp=rewards,
                     mining_pickup=pickups)
        with patch.dict(pickups["stream"], finish=159), self.assertRaisesRegex(ValueError, "finish"):
            run.validate_mining(cases, 306)
        run.validate_mining(cases, 306)
        missing = rewards.copy()
        del missing["DeepslateGlowingOre/silk"]
        with self.assertRaisesRegex(ValueError, "DeepslateGlowingOre/silk"):
            run.validate_mining(cases | {"mining_xp": missing}, 306)
        for group in cases:
            wrong = cases[group].copy()
            wrong["unrelated"] = wrong.pop(next(iter(wrong)))
            with self.assertRaisesRegex(ValueError, f"{group} coverage changed"):
                run.validate_mining(cases | {group: wrong}, 306)
        with patch.dict(cycles["0/both"], longest=59464), self.assertRaisesRegex(ValueError, "longest"):
            run.validate_mining(cases, 306)

    def test_smelting_distinguishes_exact_inputs_and_launch_wildcards(self):
        self.assertEqual(run.smelt_key("17:-1:1"), "17")
        for color in range(16):
            self.assertEqual(run.smelt_key(f"159:{color}:1"), f"159:{color}")

    def test_current_items_validate_the_source_and_retain_unrelated_metadata(self):
        row = dict(id="7", reference_name="Block", max_stack="1", max_damage_value="0",
                   fuel_ticks="0", block_key="tile.block")
        added = dict(id="8", name="Added block")
        rev = dict(id="7", launch_name="Block", name="Updated block", max_stack="64", fuel_ticks="200")
        self.assertEqual(run.current_items([row], [added], [rev]),
                         [dict(row, reference_name="Updated block", max_stack="64", fuel_ticks="200"), added])
        self.assertEqual(row["reference_name"], "Block")
        self.assertEqual(row["max_stack"], "1")
        self.assertEqual(row["fuel_ticks"], "0")
        for changes in ([rev, rev], [dict(rev, id="8")], [dict(rev, id="99")],
                        [dict(rev, launch_name="Other")], [dict(rev, name="")],
                        [dict(rev, name=" Block")], [dict(rev, max_stack="0")],
                        [dict(rev, max_stack="65")], [dict(rev, fuel_ticks="-1")],
                        [dict(rev, fuel_ticks="65536")]):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                run.current_items([row], [added], changes)

    def test_current_items_preserve_the_known_launch_corrections(self):
        items = run.current_items(run.rows(run.CATALOG / "content.csv"), (),
                                  run.rows(run.ROOT / "survival/current.csv"))
        by_id = {item["id"]: item for item in items}
        for key, name in [("67", "Cobblestone Stairs"), ("112", "Nether Bricks"),
                          ("349", "Raw Cod"), ("350", "Cooked Cod")]:
            self.assertEqual(by_id[key]["reference_name"], name)
        self.assertEqual(by_id["35"]["fuel_ticks"], "100")
        self.assertEqual(by_id["324"]["max_stack"], "64")
        self.assertEqual(by_id["324"]["fuel_ticks"], "200")

    def test_crafting_preserves_block_material_tags_and_legacy_hook_metadata(self):
        for item in (242, 243, 244, 245, 246, 249, 250, 254, 385, 403, *range(526, 540), 642, 643,
                     *range(644, 672), *range(675, 700), 707, 4096, 4102, 4103, 4110, 4111, 4121):
            with self.subTest(item=item):
                row = dict(type="shapeless", width="0", height="0", input_id_meta_count="1:0:1",
                           output_id_meta_count=f"{item}:0:1")
                tag = 0 if item in (642, 643) else {"material": 0}
                if 526 <= item <= 530:
                    tag = {"horse_item": 0}
                output = dict(id=item, meta=tag, count=1)
                craft = dict(width=0, height=0, inputs=[[1, 0]], output=output)
                cases = {"craft": {"0": craft}}
                run.validate_content(cases, [], [row])
                output["meta"] = {"material": 0} if item in (642, 643) else 0
                with self.assertRaisesRegex(ValueError, "craft/0/output"):
                    run.validate_content(cases, [], [row])

    def test_content_compares_grid_metadata_quantities_and_fuel(self):
        items = [dict(id="7", reference_name="Tile", max_stack="2", max_damage_value="0", fuel_ticks="10")]
        rows = [dict(type="shaped", width="2", height="1", input_id_meta_count="- | 7:-1:1",
                     output_id_meta_count="8:1:2"),
                dict(type="furnace", input_id_meta_count="7:-1:1", output_id_meta_count="8:0:1")]
        cases = {"item": {"7": dict(name="Tile", limit=2, durability=0, fuel=10)},
                 "fuel": {"7": dict(burn_ticks=10)},
                 "craft": {"0": dict(inputs=[[0, 0], [7, -1]], width=2, height=1,
                                     output=dict(id=8, meta=1, count=2))},
                 "smelt": {"7": dict(output=dict(id=8, meta=0, count=1))}}
        run.validate_content(cases, items, rows)
        with patch.dict(cases["item"]["7"], name="Other"), self.assertRaisesRegex(ValueError, "name"):
            run.validate_content(cases, items, rows)
        for facts, field in [(cases["craft"]["0"], "inputs"), (cases["smelt"]["7"], "output"),
                             (cases["item"]["7"], "limit"), (cases["fuel"]["7"], "burn_ticks")]:
            with patch.dict(facts, {field: None}), self.assertRaisesRegex(ValueError, field):
                run.validate_content(cases, items, rows)

    def test_horse_recipe_output_requires_its_save_tag_and_exact_value(self):
        rows = [dict(type="shaped", width="1", height="1", input_id_meta_count="334:0:1",
                     output_id_meta_count="512:0:1")]
        armor = dict(id=512, meta={"horse_item": 0}, count=1)
        cases = {"craft": {"0": dict(inputs=[[334, 0]], width=1, height=1, output=armor)}}
        run.validate_content(cases, [], rows)
        for incorrect in (0, {"horse_item": 1}):
            with patch.dict(armor, meta=incorrect), self.assertRaisesRegex(ValueError, "output"):
                run.validate_content(cases, [], rows)

    def test_stonecutter_recipe_requires_a_material_tag_on_the_output(self):
        rows = [dict(type="shaped", width="3", height="2",
                     input_id_meta_count="- | 265:0:1 | - / 1:0:1 | 1:0:1 | 1:0:1",
                     output_id_meta_count="149:0:1")]
        cutter = dict(id=149, meta={"material": 0}, count=1)
        cases = {"craft": {"0": dict(inputs=[[0, 0], [265, 0], [0, 0], [1, 0], [1, 0], [1, 0]],
                                     width=3, height=2, output=cutter)}}
        run.validate_content(cases, [], rows)
        for incorrect in (0, {"horse_item": 0}, {"material": 1}):
            with patch.dict(cutter, meta=incorrect), self.assertRaisesRegex(ValueError, "output"):
                run.validate_content(cases, [], rows)

    def test_wood_and_weighted_switches_preserve_new_variants_and_legacy_oak(self):
        for item, meta, source, width in [
            (72, 0, 5, 2), (72, 12, 5, 2), (206, 0, 5, 1), (206, 7, 5, 1),
            (207, 0, 266, 2), (208, 0, 265, 2),
        ]:
            tagged = {"material": meta}
            old = item == 72 and meta == 0
            output = dict(id=item, count=1, meta=meta if old else tagged)
            grid = [[source, meta]] * width
            recipe = dict(type="shaped", width=str(width), height="1",
                          input_id_meta_count=" | ".join([f"{source}:{meta}:1"] * width),
                          output_id_meta_count=f"{item}:{meta}:1")
            sample = dict(inputs=grid, width=width, height=1, output=output)
            cases = {"craft": {"0": sample}}
            run.validate_content(cases, [], [recipe])
            with patch.dict(output, meta=tagged if old else meta), self.assertRaisesRegex(ValueError, "output"):
                run.validate_content(cases, [], [recipe])
            with patch.dict(sample, inputs=[[source, -1]] * width), self.assertRaisesRegex(ValueError, "inputs"):
                run.validate_content(cases, [], [recipe])

    def test_hive_keeps_the_comb_row_and_guarded_empty_home(self):
        out = dict(id=237, meta={"material": 0}, count=1)
        sample = dict(inputs=[[5, -1]] * 3 + [[603, 0]] * 3 + [[5, -1]] * 3, width=3, height=3, output=out)
        recipe = dict(type="shaped", width="3", height="3", output_id_meta_count="237:0:1",
                      input_id_meta_count="5:-1:1 | 5:-1:1 | 5:-1:1 / 603:0:1 | 603:0:1 | 603:0:1 / 5:-1:1 | 5:-1:1 | 5:-1:1")
        cases = {"craft": {"0": sample}}
        run.validate_content(cases, [], [recipe])
        for incorrect in (0, {"material": 1}):
            with patch.dict(out, meta=incorrect), self.assertRaisesRegex(ValueError, "output"):
                run.validate_content(cases, [], [recipe])

    def test_wall_recipe_keeps_its_material_variant_and_full_batch(self):
        rows = [dict(type="shaped", width="3", height="2",
                     input_id_meta_count="98:0:1 | 98:0:1 | 98:0:1 / 98:0:1 | 98:0:1 | 98:0:1",
                     output_id_meta_count="150:8:6")]
        wall = dict(id=150, meta={"material": 8}, count=6)
        cases = {"craft": {"0": dict(inputs=[[98, 0]] * 6, width=3, height=2, output=wall)}}
        run.validate_content(cases, [], rows)
        for bad in (dict(meta=8), dict(meta={"material": 0}), dict(count=1)):
            with patch.dict(wall, bad), self.assertRaisesRegex(ValueError, "output"):
                run.validate_content(cases, [], rows)

    def test_copper_utilities_reject_untagged_or_different_variants(self):
        for item, meta, count, inputs, width in [
                (220, 7, 4, [(219, 7)] * 4, 2),
                (220, 15, 1, [(220, 11), (603, 0)], 0),
                (221, 0, 1, [(605, 0)] * 3, 1),
                (221, 7, 1, [(603, 0), (221, 3)], 0),
                (222, 0, 1, [(603, 0)] * 4, 2),
                (223, 0, 4, [(606, 0), (263, 1), (280, 0)], 1),
                (224, 7, 6, [(220, 7)] * 3, 3),
                (225, 4, 1, [(225, 0), (603, 0)], 0),
                (226, 0, 16, [(605, 0)] * 6, 3),
                (227, 7, 1, [(227, 3), (603, 0)], 0),
                (228, 0, 3, [(605, 0)] * 6, 2),
                (228, 4, 1, [(228, 0), (603, 0)], 0),
                (229, 0, 1, [(605, 0)] * 4, 2),
                (229, 7, 1, [(229, 3), (603, 0)], 0)]:
            cells = [f"{i}:{m}:1" for i, m in inputs]
            if width:
                rows = [" | ".join(cells[i:i + width]) for i in range(0, len(cells), width)]
                layout, dimensions = " / ".join(rows), (width, len(rows))
            else:
                layout, dimensions = " + ".join(cells), (0, 0)
            recipe = dict(type="shaped" if width else "shapeless", width=dimensions[0],
                          height=dimensions[1], input_id_meta_count=layout,
                          output_id_meta_count=f"{item}:{meta}:{count}")
            stack = dict(id=item, meta={"material": meta}, count=count)
            sample = dict(inputs=list(map(list, inputs)), width=dimensions[0],
                          height=dimensions[1], output=stack)
            cases = {"craft": {"0": sample}}
            run.validate_content(cases, [], [recipe])
            for bad in (dict(meta=meta), dict(meta={"material": meta ^ 1}), dict(count=count + 1)):
                with patch.dict(stack, bad), self.assertRaisesRegex(ValueError, "output"):
                    run.validate_content(cases, [], [recipe])

    def test_new_mob_recipe_outputs_require_the_exact_material_tag(self):
        variants = [(708, color, 1) for color in range(16)]
        variants += [(723, 0, 4), (724, 0, 1), (729, 0, 2)]
        variants += [(armor, 0, 1) for armor in range(725, 729)]
        variants += [(template, 0, 2) for template in range(744, 761)]
        variants += [(item, 0, 1) for item in (761, 762, 763, 764, 765, 766, 767, 769, 772, 774)]
        variants += [(775, 0, 9)]
        variants += [(item, 0, 1) for item in (780, 816, 819, 838, 839, 840, 2270)]
        variants += [(item, 0, 1) for item in range(800, 816)]
        variants += [(844, flight, 3) for flight in range(3)]
        # Isolate output encoding from the live recipe layouts.
        for item, meta, count in variants:
            with self.subTest(item=item, meta=meta):
                recipe = dict(type="shapeless", width="", height="", input_id_meta_count="1:0:1",
                              output_id_meta_count=f"{item}:{meta}:{count}")
                stack = dict(id=item, meta={"material": meta}, count=count)
                cases = {"craft": {"0": dict(inputs=[[1, 0]], width=0, height=0, output=stack)}}
                run.validate_content(cases, [], [recipe])
                for bad in (meta, {"material": meta ^ 1}, {"horse_item": meta}):
                    with patch.dict(stack, meta=bad), self.assertRaisesRegex(ValueError, "output"):
                        run.validate_content(cases, [], [recipe])

    def test_garden_recipes_keep_their_material_tag_and_output_count(self):
        for item, count, ingredients in ((183, 4, [3, 13, 13, 3]), (188, 3, [186, 186]), (189, 3, [187, 187])):
            height = len(ingredients) // 2
            inputs = " / ".join(f"{a}:0:1 | {b}:0:1" for a, b in zip(ingredients[::2], ingredients[1::2]))
            recipe = dict(type="shaped", width="2", height=str(height), input_id_meta_count=inputs,
                          output_id_meta_count=f"{item}:0:{count}")
            stack = dict(id=item, meta={"material": 0}, count=count)
            sample = dict(inputs=[[source, 0] for source in ingredients], width=2, height=height, output=stack)
            cases = {"craft": {"0": sample}}
            run.validate_content(cases, [], [recipe])
            for bad in (dict(meta=0), dict(meta={"material": 1}), dict(count=1)):
                with patch.dict(stack, bad), self.assertRaisesRegex(ValueError, "output"):
                    run.validate_content(cases, [], [recipe])

    def test_quarry_litter_and_copper_furnace_outputs_keep_the_material_tag(self):
        for source, target in [("162:5:1", "560:0:1"), ("174:6:1", "174:7:1"),
                               ("218:0:1", "605:0:1"), ("218:1:1", "605:0:1"),
                               ("604:0:1", "605:0:1"), ("513:0:1", "606:0:1"),
                               ("21:-1:1", "775:0:1"), ("4108:0:1", "775:0:1"),
                               ("761:-1:1", "606:0:1"), ("762:-1:1", "606:0:1"),
                               ("763:-1:1", "606:0:1"), ("764:-1:1", "606:0:1"),
                               ("18:-1:1", "198:0:1"), ("193:0:1", "198:0:1"), ("194:0:1", "198:0:1")]:
            rows = [dict(type="furnace", input_id_meta_count=source, output_id_meta_count=target)]
            item, meta, count = map(int, target.split(":"))
            stack = dict(id=item, meta={"material": meta}, count=count)
            key = source.split(":")[0] if source.endswith(":-1:1") else source.rsplit(":", 1)[0]
            cases = {"smelt": {key: dict(output=stack)}}
            run.validate_content(cases, [], rows)
            for bad in (meta, {"material": meta + 1}, {"horse_item": meta}):
                with patch.dict(stack, meta=bad), self.assertRaisesRegex(ValueError, "output"):
                    run.validate_content(cases, [], rows)

    def test_layout_count_distinguishes_mirrors_and_repeated_ingredients(self):
        a, b = [8, 0], [1, -1]
        for w, h, cells, layouts, personal in (
            (2, 1, [a, a], 6, 2),
            (2, 1, [a, b], 12, 4),
            (3, 2, [b, a, b, a, b, a], 2, 0),
            (0, 0, [a, b, a], 252, 12),
            (0, 0, [a, b, a, b], 756, 6),
        ):
            row = dict(inputs=cells, width=w, height=h, layouts=layouts, personal=personal)
            run.validate_layouts({"0": row})
            with self.assertRaisesRegex(ValueError, "layouts"):
                run.validate_layouts({"0": row | {"layouts": layouts + 1}})

    def test_untrusted_text_is_data_in_the_offline_view(self):
        sample = {"raw": "</script><script>void(0)</script>"}
        with tempfile.TemporaryDirectory() as folder, patch.object(run, "OUTPUT", Path(folder)):
            run.write_report(sample)
            html = (run.OUTPUT / "index.html").read_text(encoding="utf8")
            self.assertNotIn(sample["raw"], html)
            payload = html.split('id="data">', 1)[1].split("</script>", 1)[0]
            self.assertEqual(json.loads(payload), sample)
            self.assertEqual(json.loads((run.OUTPUT / "report.json").read_text()), sample)

    def test_failed_simulation_replaces_previous_success_and_preserves_observations(self):
        stdout = ('running 2 tests\nRC_CASE {"group":"item","case":"3","facts":{"name":"Tile"}}\n'
                  'FAILED\nfailures:\n    validation::broken\n')
        with (
            tempfile.TemporaryDirectory() as folder,
            patch.object(run, "OUTPUT", Path(folder)),
            patch.object(run, "git", return_value=""),
            patch("sys.argv", ["run.py"]),
            patch("subprocess.run", return_value=run.subprocess.CompletedProcess([], 101, stdout)),
            redirect_stderr(StringIO()),
        ):
            run.write_report({"checks": [{"status": "match"}], "old": True})
            with self.assertRaises(run.ProbeFailure):
                run.main()
            result = json.loads((run.OUTPUT / "report.json").read_text())
            self.assertEqual(result["failure"]["stage"], "Simulation")
            self.assertEqual(result["failure"]["probes"], ["validation::broken"])
            self.assertEqual(result["cases"]["item"]["3"]["name"], "Tile")
            self.assertFalse(result["checks"])
            self.assertIn('"stage":"Simulation"', (run.OUTPUT / "index.html").read_text(encoding="utf8"))

    def test_missing_coverage_and_inaccessible_graph_do_not_score_partial_runs(self):
        for stage in ("Coverage", "Reference comparison"):
            sample = {"registry": {"live": {"version": "v"}}, "item": {"5": {}}}
            with (
                self.subTest(stage=stage),
                patch("sys.argv", ["run.py", "--graph", "missing"]),
                patch.object(run, "git", return_value=""),
                patch.object(run, "simulate", return_value=sample),
                patch.object(run, "validate", side_effect=ValueError("missing") if stage == "Coverage" else None),
                patch.object(reference, "compare", side_effect=sqlite3.OperationalError("unavailable")),
                patch.object(run, "write_report") as save,
            ):
                with self.assertRaises((ValueError, sqlite3.OperationalError)):
                    run.main()
                result, = save.call_args.args
                self.assertEqual(result["failure"]["stage"], stage)
                self.assertEqual(result["cases"], {"item": {"5": {}}})
                self.assertEqual(result["checks"], [])
                self.assertIsNone(result["reference"])

    def test_strict_writes_report_before_failing_on_a_difference_or_stale_review(self):
        for status, fails in [("unknown", False), ("match", False),
                              ("different", True), ("stale", True)]:
            with (
                self.subTest(status=status),
                patch("sys.argv", ["run.py", "--graph", "local", "--strict"]),
                patch.object(run, "simulate", return_value={"registry": {"live": {"version": "v"}}}),
                patch.object(run, "validate"),
                patch.object(run, "git", return_value=""),
                patch.object(reference, "compare", return_value=({}, [{"status": status}])),
                patch.object(run, "write_report") as save,
                redirect_stdout(StringIO()),
            ):
                if fails:
                    with self.assertRaises(SystemExit) as stop:
                        run.main()
                    self.assertEqual(stop.exception.code, 1)
                else:
                    run.main()
                save.assert_called_once()


class Evidence(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.executescript("""
            CREATE TABLE node(id INTEGER PRIMARY KEY, key TEXT, kind TEXT, title TEXT,
                              url TEXT, details TEXT);
            CREATE TABLE section(node INTEGER, anchor TEXT, body TEXT);
            CREATE TABLE property(node INTEGER, name TEXT, value TEXT);
            CREATE TABLE edge(src INTEGER, rel TEXT, dst INTEGER);
            CREATE TABLE alias(name TEXT, node INTEGER);
            INSERT INTO node VALUES (1,'item:9','item','Tile',NULL,'{}'),
                (2,'wiki:Tile','wiki','Tile','https://example.org/wiki/Tile?oldid=7','{"revision":7}');
            INSERT INTO section VALUES (2,'Making','Fixture');
            INSERT INTO edge VALUES (1,'related_page',2);
            INSERT INTO property VALUES (2,'Hardness','1.25');
        """)
        self.case = {"craft": {"8": {"inputs": [[9, 0]], "width": 1, "output": {"id": 9, "count": 3}}},
                     "smelt": {}}
        self.rule = {"group": "craft", "case": "8", "field": "output.count", "expected": 3,
                     "page": "wiki:Tile", "anchor": "Making", "revision": 7}

    def test_reviews_fill_only_the_matching_gap_and_keep_real_disagreements(self):
        missing = reference.measurement("craft", "8", "output count", 3, None, None, basis="Recipe diagram")
        known = dict(missing, expected=2, status="different")
        other = dict(missing, case="9")
        for edits, answers in [({}, 1), ({"expected": 2}, 1), ({"revision": 8}, 2)]:
            review, = reference.reviewed(self.db, self.case, [self.rule | edits])
            result = reference.with_reviews([missing, known, other], iter([review]))
            self.assertEqual(result[-3:], [known, other, review])
            self.assertEqual(len(result), 2 + answers)
        for change in [dict(observed=True), dict(group="smelt"), dict(field="shapeless")]:
            item = missing | change
            review, = reference.reviewed(self.db, self.case, [self.rule])
            self.assertEqual(reference.with_reviews([item], [review]), [item, review])

    def test_only_the_moving_carrier_can_use_its_own_unbreakable_header(self):
        slug = "wiki:Piston/Technical_components"
        self.db.execute("UPDATE node SET key=? WHERE id=2", (slug,))
        line = "Moving Piston Hardness -1 Transparent Yes"
        self.db.execute("UPDATE section SET anchor='Moving_piston',body=?", (line,))
        page = dict(key=slug, title="Technical components", url="fixture", attrs={})
        sample = dict(base=True, name="MovingPiston", material=36, hardness=None,
                      light=0, instrument="Harp", pick=None)
        cases = dict(state={"36": sample}, item={}, harvest={"36": {"ticks": None}})

        def first():
            return next(reference.properties(cases, {"state:" + sample["name"]: page}, self.db))

        self.assertEqual(first()["status"], "match")
        self.assertEqual(first()["url"], "fixture#Moving_piston")
        self.assertEqual(first()["observed"], "unbreakable")
        for changes in (dict(name="PistonHead"), dict(material=34), dict(base=False)):
            with patch.dict(sample, changes):
                self.assertEqual(first()["status"], "unknown")
        with patch.dict(cases["harvest"]["36"], ticks=7):
            self.assertEqual(first()["status"], "unknown")
        with patch.dict(page, key="wiki:Tile"):
            self.assertEqual(first()["status"], "unknown")
        for changed in ("", "Piston Head Hardness -1", line + " Hardness 1.5", "Moving Piston Hardness -1.5"):
            self.db.execute("UPDATE section SET body=?", (changed,))
            self.assertEqual(first()["status"], "unknown")
        self.db.execute("UPDATE section SET body=?", (line,))
        self.db.execute("INSERT INTO section SELECT * FROM section")
        self.assertEqual(first()["status"], "unknown")

    def test_review_is_scoped_to_a_pinned_section(self):
        for edits, status in [({}, "match"), ({"expected": 4}, "different"),
                              ({"anchor": "absent"}, "stale"), ({"revision": 8}, "stale")]:
            check, = reference.reviewed(self.db, self.case, [self.rule | edits])
            self.assertEqual(check["status"], status)
            self.assertEqual(check["observed"], 3)
            self.assertEqual(check["basis"], "Reviewed section")
            if status == "stale":
                self.assertIsNone(check["url"])
            else:
                self.assertTrue(check["url"].endswith("?oldid=7#Making"))
        self.assertEqual(reference.resolve(self.case["craft"]["8"], "inputs.0.0"), 9)
        self.assertFalse(reference.equal([True], [1]))

    def test_explicit_empty_anchor_requires_an_article_lead_at_this_revision(self):
        rule = self.rule | {"anchor": ""}
        for body, status in [(None, "stale"), (" ", "stale"), ("Opening summary", "match")]:
            self.db.execute("DELETE FROM section WHERE anchor=''")
            if body is not None:
                self.db.execute("INSERT INTO section VALUES (2, '', ?)", (body,))
            check, = reference.reviewed(self.db, self.case, [rule])
            self.assertEqual(check["status"], status)
            url = "https://example.org/wiki/Tile?oldid=7" if status == "match" else None
            self.assertEqual(check["url"], url)
        stale, = reference.reviewed(self.db, self.case, [rule | {"revision": 8}])
        self.assertEqual(stale["status"], "stale")
        for bad in [rule | {"anchor": None}, {k: v for k, v in rule.items() if k != "anchor"}]:
            with self.assertRaisesRegex(ValueError, "anchor"):
                list(reference.reviewed(self.db, self.case, [bad]))

    def test_reviewed_intervals_are_inclusive_and_distinct_from_exact_lists(self):
        rule = dict(self.rule)
        del rule["expected"]
        for limits, status in [([3, 5], "match"), ([2, 3], "match"), ([-1, 2.99], "different"),
                               ([3, 3], "match"), ([3.1, 8], "different")]:
            check, = reference.reviewed(self.db, self.case, [rule | {"interval": limits}])
            self.assertEqual(check["status"], status)
            self.assertEqual(check["expected"], limits)
            self.assertTrue(check["interval"])
        stale, = reference.reviewed(self.db, self.case, [rule | {"interval": [1, 5], "revision": 8}])
        self.assertEqual(stale["status"], "stale")
        check, = reference.reviewed(self.db, self.case, [rule | {"expected": [1, 5]}])
        self.assertEqual(check["status"], "different")
        self.assertNotIn("interval", check)
        for value in (False, True, None, "1", [1, 2], {"a": 2}):
            self.case["craft"]["8"]["output"]["count"] = value
            bad, = reference.reviewed(self.db, self.case, [rule | {"interval": [0, 5]}])
            self.assertEqual(bad["status"], "different")

    def test_bad_intervals_are_rejected_even_if_the_page_is_stale(self):
        rule = dict(self.rule)
        del rule["expected"]
        for limits in (3, [True, 2], [1, "2"], [None, 2], [3, 2], [0, float("inf")],
                       [float("nan"), 1], [], [3], [0, 1, 2], {"min": 0, "max": 2}):
            with self.assertRaises(ValueError):
                list(reference.reviewed(self.db, self.case, [rule | {"interval": limits, "revision": 8}]))
        with self.assertRaises(ValueError):
            list(reference.reviewed(self.db, self.case, [self.rule | {"interval": [1, 4]}]))
        with self.assertRaises(ValueError):
            list(reference.reviewed(self.db, self.case, [self.rule, rule | {"interval": [1, 4]}]))

    def test_review_rejects_duplicates_and_invalid_fields(self):
        for reviews in ([], [self.rule] * 2, [self.rule | {"field": "inputs.-1"}],
                        [self.rule | {"revision": True}], [self.rule | {"expected": None}]):
            with self.assertRaises(ValueError):
                list(reference.reviewed(self.db, self.case, reviews))

    def test_ambiguous_links_fail_and_conflicting_properties_are_unresolved(self):
        self.assertEqual(reference.linked_pages(self.db)["item:9"]["attrs"]["Hardness"], "1.25")
        self.db.execute("INSERT INTO property VALUES (2, 'Hardness', '2')")
        self.assertEqual(reference.linked_pages(self.db)["item:9"]["attrs"]["Hardness"], "")
        self.db.execute("INSERT INTO node VALUES (3,'wiki:Other','wiki','Other','','{}')")
        self.db.execute("INSERT INTO edge VALUES (1,'related_page',3)")
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            reference.linked_pages(self.db)

    def test_only_unambiguous_scalars(self):
        self.assertEqual(reference.amount("Yes (16)"), 16)
        self.assertEqual(reference.health("4 HP × 2"), 4)
        self.assertEqual(reference.number("0.5"), 0.5)
        self.assertIsNone(reference.amount("Yes (16) or No"))
        self.assertIsNone(reference.health("Small 5 HP"))
        self.assertIsNone(reference.number("4–5"))

    def test_wear_counts_the_breaking_point_and_ranks_need_a_specific_level(self):
        self.db.executescript("""
            INSERT INTO node VALUES (3,'enchantment:2','enchantment','Shine',NULL,'{}'),
                (4,'wiki:Shine','wiki','Shine','https://example.org/wiki/Shine?oldid=1','{}');
            INSERT INTO edge VALUES (3,'related_page',4);
            INSERT INTO property VALUES (4,'Maximum level','III'),(2,'Durability','JE : 30 BE : 31');
        """)
        links = reference.linked_pages(self.db)
        cases = {"state": {}, "item": {}, "health": {}, "encounter": {},
                 "wear": {"9": {"points_to_break": 31}}, "enchantment": {"2": {"ranks": [1, 2, 3]}}}
        checks = list(reference.properties(cases, links))
        self.assertEqual([(c["field"], c["status"], c["expected"]) for c in checks],
                         [("points_to_break", "different", 30), ("maximum rank", "match", 3)])
        links["enchantment:2"]["attrs"]["Maximum level"] = "1"
        self.assertEqual(list(reference.properties(cases, links))[-1]["expected"], 1)
        links["item:9"]["attrs"]["Durability"] = "25–35"
        links["enchantment:2"]["attrs"]["Maximum level"] = "III or IV"
        self.assertEqual([c["status"] for c in reference.properties(cases, links)], ["unknown", "unknown"])

    def test_labeled_forms_and_conditional_light_need_the_correct_case(self):
        self.assertEqual(reference.health("Wild: 6 HP Tamed: 18 HP", "wild"), 6)
        self.assertIsNone(reference.health("Wild: 6 HP Tamed: 18 HP"))
        self.assertEqual(reference.health("Large: 8 HP Medium: 3 HP Small: 1 HP", "large"), 8)
        self.assertIsNone(reference.health("Large: 8 HP Small: 1 HP", "large"))
        self.assertEqual(reference.capacity("Yes (8), same type only"), 8)
        self.assertIsNone(reference.capacity("Yes (8), except at night"))
        props = {"Luminous": "Yes (12) (when active)"}
        self.assertEqual(reference.emission(props, "LitFurnace"), 12)
        self.assertEqual(reference.emission(props, "LitFurnaceNorth"), 12)
        self.assertIsNone(reference.emission(props, "LitFurnaceStorm"))
        self.assertEqual(reference.emission(props, "Furnace"), 0)
        self.assertIsNone(reference.emission(props, "Unknown"))
        self.assertIsNone(reference.emission(props | {"Luminance": "No"}, "LitFurnace"))
        self.assertEqual(reference.emission({"Luminance": "Yes (8)"}, "Water"), 8)

    def test_timings_are_java_ticks_for_the_named_unmodified_material(self):
        text = ("Intro\nBlock Ore Deepslate Ore Hardness 3 4.5 Tool Breaking time (sec) [ A ] "
                "Default 1 10.05 (JE) 10 (BE) 1 12 (JE) 12 (BE) "
                "Wooden 1 1.2 (JE) 1.25 (BE) Golden 1 0.35 (JE) 0.4 (BE) Options")
        self.assertEqual(reference.break_ticks(text, "Ore"), {"hand": 201, "wood": 24, "gold": 7})
        self.assertEqual(reference.break_ticks(text, "Deepslate Ore"), {})
        self.assertEqual(reference.break_ticks(text + '\n' + text, "Ore"), {})
        self.assertEqual(reference.break_ticks(text.replace("1.2 (JE)", "1.23 (JE)"), "Ore"), {})
        self.assertEqual(reference.break_ticks(text.replace("(JE)", "(BE)"), "Ore"), {})
        self.assertEqual(reference.hardness("Ore : 3 Deepslate Ore : 4.5", "Ore"), 3)
        self.assertIsNone(reference.hardness("Ore : 3 Deepslate Ore : 4.5", "Stone"))
        self.assertEqual(reference.java_value("JE : 9 BE : 5"), "9")
        self.assertEqual(reference.java_value("5 or 9"), "5 or 9")

    def test_breaking_time_needs_unique_tool_link_in_the_same_section(self):
        self.db.executescript("""
            ALTER TABLE section ADD COLUMN id INTEGER;
            ALTER TABLE edge ADD COLUMN section INTEGER;
            INSERT INTO section VALUES (2, 'Breaking',
              'Block Tile Hardness 1 Tool Breaking time (sec) Default 1 1.5 (JE) Iron 1 0.25 (JE) Options', 11);
            INSERT INTO node VALUES (3,'wiki:Axe','wiki','Axe','', '{}'),
                (4,'wiki:Hoe','wiki','Hoe','', '{}');
            INSERT INTO edge VALUES (2,'links',3,11), (2,'links',4,12);
        """)
        cases = {"tools": {"9": {"ticks": {"hand": 30, "iron_axe": 5, "iron_hoe": 25}}}}
        links = reference.linked_pages(self.db)
        times = list(reference.breaking(self.db, cases, links))
        self.assertEqual([(v["field"], v["status"]) for v in times],
                         [("ticks.hand", "match"), ("ticks.iron_axe", "match")])
        self.db.execute("UPDATE edge SET section=11 WHERE dst=4")
        unambiguous, = reference.breaking(self.db, cases, links)
        self.assertEqual(unambiguous["field"], "ticks.hand")
        self.assertEqual(unambiguous["basis"], "Breaking time")

    def test_shaped_layout_retains_gaps_and_accepts_mirror(self):
        slots = [set(), set(), set(), set(), {"A"}, {"B"}, set(), {"C"}, set()]
        self.assertTrue(reference.shaped_match(["B", "A", None, "C"], 2, slots))
        self.assertFalse(reference.shaped_match(["A", "B", "C"], 2, slots))
        self.assertFalse(reference.shaped_match(["B", "A", "C", None], 2, slots))

    def test_shapeless_assigns_each_position_once(self):
        self.assertTrue(reference.shapeless_match(["A", "B"], [{"A", "B"}, {"A"}]))
        self.assertFalse(reference.shapeless_match(["A", "A"], [{"A"}, {"B"}]))
        self.assertFalse(reference.shapeless_match(["A"], [{"A"}, {"A"}]))

    def test_guarded_stack_tags_preserve_exact_variants(self):
        # Smelting raw salmon emits a guarded cooked salmon stack.
        cooked = {"id": 517, "meta": {"aquatic_item": 0}, "count": 1}
        self.assertEqual(reference.material_page({"item:517": "salmon"}, cooked["id"],
                                                 cooked["meta"]), "salmon")
        for tag in ("material", "horse_item", "aquatic_item", "elixir_item"):
            links = {"item:9": "family", "variant:9:0": "base", "variant:9:5": "special"}
            for meta, expected in ((0, "base"), (5, "special"), (7, "family")):
                self.assertEqual(reference.material_page(links, 9, {tag: meta}), expected)
        for bad in ({}, {"aquatic_item": False}, {"unknown": 5}, {"horse_item": 5, "material": 5}, {"material": True},
                    {"material": -1}, {"horse_item": 1 << 64}, {"material": {"material": 0}}):
            with self.subTest(meta=bad), self.assertRaisesRegex(ValueError, "metadata"):
                reference.material_page({}, 9, bad)

    def test_linked_subtype_does_not_replace_the_wildcard(self):
        self.db.executescript("""
            INSERT INTO node VALUES (3,'variant:9:1','variant','Red Tile',NULL,'{}'),
                (4,'wiki:Red_Tile','wiki','Red Tile','https://example.org/wiki/Red_Tile?oldid=8','{}');
            INSERT INTO edge VALUES (3,'related_page',4);
        """)
        links = reference.linked_pages(self.db)
        self.assertEqual(reference.material_page(links, 9, 1)["title"], "Red Tile")
        self.assertEqual(reference.material_page(links, 9, 0)["title"], "Tile")
        self.assertEqual(reference.material_page(links, 9, -1)["title"], "Tile")
        self.assertIsNone(reference.material_page(links, 7))

    def test_variant_requires_a_direct_link_for_state_properties(self):
        links = reference.linked_pages(self.db)
        sample = {"base": False, "name": "TileEast", "material": 9, "hardness": 1.25,
                  "light": 0, "instrument": "Harp"}
        cases = {"state": {"1": sample}, "item": {}, "health": {}, "encounter": {}}
        self.assertFalse(list(reference.properties(cases, links)))
        links["state:TileEast"] = links["item:9"]
        result = list(reference.properties(cases, links))
        self.assertEqual([r["status"] for r in result], ["match", "unknown", "unknown"])
        self.assertTrue(all(r["basis"] == "Page property" for r in result))

    def test_single_slot_and_changed_layout_are_distinct_cases(self):
        links = reference.linked_pages(self.db)
        sample = self.case["craft"]["8"]
        diagram = {"station": "Crafting Table", "outputs": [[["Tile", 3, None]]], "shapeless": True,
                   "scope": "unmarked", "section": "Obtaining / Crafting"}
        for n in (1, 2):
            sample["inputs"] = [[9, 0]] * n
            diagram["inputs"] = [[["Tile", 1, None]]] * n + [[]] * (9 - n)
            self.db.execute("INSERT INTO node(key,kind,url,details) VALUES (?,'diagram','',?)",
                            (f"diagram:Tile:{n}", json.dumps(diagram)))
            result = list(reference.recipes(self.db, self.case, links))
            self.assertEqual(result[-1]["status"], "match")
            self.assertEqual(len(result), n)
            if n > 1:
                self.assertEqual(result[0]["status"], "different")
                self.assertTrue(result[0]["expected"])
                self.assertFalse(result[0]["observed"])

    def test_diagrams_exclude_other_editions_examples_and_legacy_unscoped_rows(self):
        diagram = {"station": "Crafting Table", "section": "Obtaining / Crafting"}
        self.assertFalse(reference.current_diagram(diagram, "craft"))
        for scope in ("other", "unknown", "java", "unmarked"):
            row = diagram | {"scope": scope}
            self.assertEqual(reference.current_diagram(row, "craft"), scope in ("java", "unmarked"))
            for section in ("History / Earlier builds", "Usage / Crafting ingredient", "Overview"):
                self.assertFalse(reference.current_diagram(row | {"section": section}, "craft"))
        furnace = {"scope": "java", "station": "Furnace", "section": "Obtaining / Smelting"}
        self.assertTrue(reference.current_diagram(furnace, "smelt"))
        self.assertFalse(reference.current_diagram(furnace, "craft"))

    def test_recipe_uses_layout_and_unique_output_on_the_linked_page(self):
        links = reference.linked_pages(self.db)
        for count, status in ((3, "match"), (4, "unknown")):
            diagram = {"inputs": [[["Tile", 1, None]]] + [[]] * 8,
                       "outputs": [[["Tile", count, None]]],
                       "shapeless": False, "station": "Crafting Table",
                       "scope": "java", "section": "Obtaining / Crafting"}
            self.db.execute("INSERT INTO node(key,kind,url,details) VALUES (?,'diagram','',?)",
                            (f"diagram:Tile:{count}", json.dumps(diagram)))
            check, = reference.recipes(self.db, self.case, links)
            self.assertEqual(check["status"], status)
            self.assertEqual(check["basis"], "Recipe diagram")


if __name__ == "__main__":
    unittest.main()
