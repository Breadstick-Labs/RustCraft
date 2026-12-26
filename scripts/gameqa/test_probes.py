"""Small offline fixtures for the simulation profile gates."""

import json
import subprocess
import unittest
from unittest.mock import patch

if __package__:
    from . import probes
else:
    import probes


def registry():
    return {"live": dict(version="fixture", items=1, recipes=1, smelting=1, states=2)}


class Profiles(unittest.TestCase):
    def test_focused_runs_reject_zero_partial_duplicate_and_invalid_observations(self):
        line = "RC_CASE " + json.dumps(dict(group="registry", case="live", facts=registry()["live"]))
        for profile in ("catalog", "food", "mobs"):
            for output, why in (
                ("running 0 tests", "registry coverage"),
                (line, "groups coverage"),
                (line + "\n" + line, "duplicate case registry/live"),
                ('RC_CASE {"facts":{},"facts":{}}', "duplicate JSON field"),
                (line.replace('"states": 2', '"states": 0'), "invalid count for states"),
                (line.replace('"states": 2', '"states": true'), "invalid count for states"),
            ):
                result = subprocess.CompletedProcess([], 0, output, "")
                with self.subTest(profile=profile, output=output), patch.object(
                    probes.subprocess, "run", return_value=result
                ) as cargo, self.assertRaisesRegex(ValueError, why):
                    probes.run(profile)
                args, options = cargo.call_args
                self.assertIn("--exact", args[0])
                self.assertIn("--locked", args[0])
                self.assertIn("validation::registry_size", args[0])
                self.assertEqual(options["env"]["RUSTCRAFT_REPORT"], "1")

    def test_failure_preserves_the_failing_test_and_discards_the_trace(self):
        result = subprocess.CompletedProcess([], 101, "", "thread 'bad_case' panicked at test.rs:1\n" + "x" * 999)
        with patch.object(probes.subprocess, "run", return_value=result), self.assertRaises(RuntimeError) as failure:
            probes.run("food")
        self.assertIn("bad_case", str(failure.exception))
        self.assertLess(len(str(failure.exception)), 300)

    def test_only_full_uses_the_exhaustive_suite(self):
        cases = {"registry": registry(), "state": {}}
        with patch.object(probes.validation, "simulate", return_value=cases) as simulate, \
             patch.object(probes.validation, "validate") as validate, \
             patch.object(probes, "_state_schema"), patch.object(probes, "_mob_outcomes"):
            with self.assertRaises(ValueError):
                probes.run("everything")
            simulate.assert_not_called()
            self.assertIs(probes.run("full"), cases)
            simulate.assert_called_once_with()
            validate.assert_called_once_with(cases)

    def test_food_and_mob_scenarios_require_specific_ids(self):
        food = {k: {} for k in ("food", "meal_effect", "meal_cue", "cancel_meal", "starvation")}
        food.update(registry=registry(), food={"999": {"ticks": 32}})
        with self.assertRaisesRegex(ValueError, "food coverage"):
            probes._food(food)
        mobs = {k: {} for k in ("mob", "loot", "sight", "health", "family", "encounter", "husbandry")}
        mobs.update(registry=registry(), cooked=dict.fromkeys("Chicken Pig Cow Mooshroom Cod Wolf".split()))
        with self.assertRaisesRegex(ValueError, "cooked coverage"):
            probes._mob_outcomes(mobs)

    def test_meal_outcomes_cover_chorus_pie_and_golden_apple_duration(self):
        names = {row["id"]: row.get("reference_name") or row["name"] for row in probes._items()}
        meals = {
            key: dict(name=names[key], ticks=16 if key == "656" else 32, food_gain=1,
                      saturation_tenths=0, ate_full=key in ("322", "650", "701"),
                      container=281 if key in ("282", "413", "686") else None)
            for key in probes.validation.FOOD_IDS.split()
        }
        meals["650"].update(food_gain=4, saturation_tenths=24)
        meals["720"].update(food_gain=8, saturation_tenths=48)
        effects = {
            key: dict(name=names[key], effect=effect, ticks=ticks, milk_cleared=True)
            for key, effect, ticks in (("322", "Regeneration", 100), ("365", "Hunger", 600),
                                       ("367", "Hunger", 600), ("375", "Poison", 100))
        }
        effects["365"].update(samples=2048, affected=614)
        effects["367"].update(samples=2048, affected=1638)
        cases = dict(food=meals, meal_effect=effects)
        probes._meal_outcomes(cases)
        for key in ("650", "720"):
            missing = meals.pop(key)
            with self.assertRaisesRegex(ValueError, "food coverage"):
                probes._meal_outcomes(cases)
            meals[key] = missing
            with patch.dict(missing, ate_full=not missing["ate_full"]):
                with self.assertRaisesRegex(ValueError, "ate_full"):
                    probes._meal_outcomes(cases)
        effects["322"]["ticks"] = 600
        with self.assertRaisesRegex(ValueError, "meal_effect/322/ticks"):
            probes._meal_outcomes(cases)

    def test_mob_outcomes_cannot_be_missing_or_consistently_invalid(self):
        meals = {"Cod": 350, "Salmon": 517, "Chicken": 366, "Pig": 320, "Cow": 364, "Mooshroom": 364}
        cases = {
            "cooked": {k: dict(cooked=v, drops=[v]) for k, v in meals.items()},
            "health": {"Pig": dict(health=10, after_regeneration=10, at_zero=0, tested_heal=16389)},
            "mob": {"Pig": dict(replay=True, targets_survival_at_night=False, kept_in_peaceful=True,
                                night_goal="Roam")},
            "sight": {"Pig": dict(target_after_removal=False, target_behind_stone=False,
                                  target_in_daylight=False, lost_health_in_sun_on_land=0)},
            "loot": {"Pig": dict(items=[319], bounds={"319": [1, 3]})},
            "family": {"Pig/659": dict(health=10, fleece=32)},
            "encounter": {"Dragon": dict(health=200, crystals=10, rewards=[[200, 12000]])},
            "husbandry": {"wolf": dict(tamed_health=40, guest_heal=16), "saddle": dict(recovered=1),
                          "sheep/Grass": dict(regrown=True), "sheep/Stone": dict(regrown=False)},
        }
        cases["cooked"]["Pig"]["drops"].append(329)
        cases["mob"]["Squid"] = dict(cases["mob"]["Pig"], night_goal="Swim")
        cases["sight"]["Squid"] = dict(cases["sight"]["Pig"])
        probes._mob_outcomes(cases)
        with patch.dict(cases["sight"]["Squid"], lost_health_in_sun_on_land=1), \
             self.assertRaisesRegex(ValueError, "sight/Squid"):
            probes._mob_outcomes(cases)
        with patch.dict(cases["encounter"]["Dragon"], rewards=[[200, 20000]]), \
             self.assertRaisesRegex(ValueError, "encounter/Dragon"):
            probes._mob_outcomes(cases)
        for hp in (-5, 0, True):
            with patch.dict(cases["health"]["Pig"], health=hp, after_regeneration=hp), \
                 self.assertRaisesRegex(ValueError, "health/Pig"):
                probes._mob_outcomes(cases)
        with patch.dict(cases["mob"]["Pig"], targets_survival_at_night=None), \
             patch.dict(cases["sight"]["Pig"], target_after_removal=None), \
             self.assertRaisesRegex(ValueError, "mob/Pig"):
            probes._mob_outcomes(cases)
        with patch.dict(cases["loot"]["Pig"], items=[]), self.assertRaisesRegex(ValueError, "loot/Pig"):
            probes._mob_outcomes(cases)
        for row in (dict(entity=90), dict(cooked=320), dict(cooked=320, drops=[319, 329])):
            with patch.dict(cases["cooked"], Pig=row), self.assertRaisesRegex(ValueError, "cooked/Pig"):
                probes._mob_outcomes(cases)

    def test_workshop_replaces_launch_rows_in_place_but_cannot_repeat_keys(self):
        launch = [dict(reference_row=k, type="shaped") for k in ("A", "B")]
        update = dict(reference_row="A", type="shapeless")
        with patch.object(probes.validation, "rows", side_effect=[launch, [update]]):
            self.assertEqual(probes._recipes(), [update, launch[1]])
        with patch.object(probes.validation, "rows", side_effect=[launch, [update, update]]), \
             self.assertRaisesRegex(ValueError, "duplicate recipe"):
            probes._recipes()


class Catalog(unittest.TestCase):
    def setUp(self):
        item = dict(id="1", name="Stone", max_stack="64", fuel_ticks="10",
                    max_damage_value="0", block_key="stone", item_key="stone")
        recipe = dict(reference_row="A", type="shaped", width="1", height="1",
                      output_id_meta_count="1:0:1", input_id_meta_count="1:0:1")
        self.cases = {
            "registry": registry(),
            "item": {"1": dict(name="Stone", limit=64, durability=0, fuel=10,
                               block_key="stone", item_key="stone")},
            "fuel": {"1": dict(burn_ticks=10)},
            "craft": {"0": dict(inputs=[[1, 0]], output=dict(id=1, meta=0, count=1),
                                width=1, height=1, layouts=9, personal=4)},
            "smelt": {"1:0": dict(ticks=200, output=dict(id=1, meta=0, count=1))},
            "state": {"0": dict(name="Air", material=0, base=True, variant=0),
                      "1": dict(name="Stone", material=1, base=True, variant=0)},
        }
        sources = {
            "survival/content.csv": [item],
            "survival/recipes.csv": [recipe, dict(recipe, reference_row="B", type="furnace")],
        }

        def rows(path):
            return sources.get(path.relative_to(probes.validation.ROOT).as_posix(), [])

        for mock in (patch.object(probes, "_focused", return_value=self.cases),
                     patch.object(probes, "_INDIRECT", [0]),
                     patch.object(probes, "_RELEASED_STATES", (2, probes._state_digest(self.cases["state"], 2))),
                     patch.object(probes.validation, "rows", side_effect=rows),
                     patch.object(probes.validation.durability, "budgets", return_value={})):
            mock.start()
            self.addCleanup(mock.stop)

    def test_unchanged_counts_cannot_hide_relabelled_cases(self):
        self.assertIs(probes.run("catalog"), self.cases)
        for group, rows in self.cases.items():
            changed = dict(rows)
            changed["999"] = changed.pop(next(iter(rows)))
            with self.subTest(group=group), patch.dict(self.cases, {group: changed}), self.assertRaises(ValueError):
                probes.run("catalog")

    def test_saved_state_ids_allow_appending_but_never_reordering_or_truncation(self):
        states = self.cases["state"]
        states["2"] = dict(name="NewPose", material=1, base=False, variant=1)
        self.cases["registry"]["live"]["states"] = 3
        probes.run("catalog")
        states["1"], states["0"] = states["0"], states["1"]
        with self.assertRaisesRegex(ValueError, "saved state identities"):
            probes.run("catalog")
        with self.assertRaisesRegex(ValueError, "saved state identities"):
            probes._state_schema({"0": states["1"]})

    def test_unchanged_ids_cannot_hide_invalid_facts(self):
        for group, key, field, value in (
            ("state", "1", "name", "Soil"), ("state", "1", "variant", 2),
            ("state", "1", "name", "Air"), ("state", "1", "base", False),
            ("state", "1", "variant", -1), ("state", "1", "material", True),
            ("item", "1", "name", "Grass"), ("item", "1", "item_key", "grass"),
            ("fuel", "1", "burn_ticks", 9), ("craft", "0", "inputs", [[1, 1]]),
            ("craft", "0", "layouts", 8), ("smelt", "1:0", "output", dict(id=1, meta=1, count=1)),
        ):
            with self.subTest(group=group, field=field), \
                 patch.dict(self.cases[group][key], {field: value}), self.assertRaises(ValueError):
                probes.run("catalog")


if __name__ == "__main__":
    unittest.main()
