"""Focused headless RustCraft scenarios using the simulation report's case format."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

# The existing offline validators import each other as sibling scripts.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "validation"))
import run as validation
from checks import expect, require


_TESTS = {
    "catalog": (
        "validation::blocks::registry_shapes_and_light_hold_for_every_neighbor_mask",
        "validation::workshop::each_item_stacks_to_its_limit_and_returns_excess_without_loss",
        "validation::workshop::all_recipes_handle_offset_mirror_and_a_blocked_destination",
        "validation::workshop::every_smelting_recipe_handles_a_full_slot_and_restart_midway",
        "validation::workshop::the_furnace_accepts_only_fuel_and_returns_a_reusable_container",
    ),
    "food": (
        "validation::food::food_only_costs_an_item_when_eaten_and_stays_within_both_meters",
        "validation::food::scarce_food_and_risky_ingredients_work_from_the_hotbar",
        "validation::food::risky_meals_are_repeatable_and_exhaustion_stops_after_milk",
        "validation::food::nearby_meal_cues_follow_the_actual_serving_at_every_release_boundary",
        "validation::duration::hungry_player_can_stop_starvation_before_the_next_damage_tick",
        "validation::duration::a_press_is_not_a_meal_and_cannot_move_between_slots_or_saves",
    ),
    "mobs": tuple("life::wildlife::tests::validation::" + name for name in (
        "starting_health_is_consistent_for_every_species",
        "fresh_sight_and_daylight_are_distinct_from_remembering_a_player",
        "attention_changes_with_the_player_and_survives_a_checkpoint",
        "each_species_has_a_distinct_outcome_and_only_valid_pickups",
        "cooked_loot_and_a_saddle_survive_a_reload_before_the_last_burn_tick",
        "dragon_crystals_and_the_single_exit_reward_survive_reloading",
        "farm_families_keep_health_color_and_cooldowns_through_a_save",
        "shorn_sheep_need_a_complete_graze_and_keep_their_dye",
        "a_wounded_tame_wolf_accepts_visitors_food_but_obeys_only_its_owner",
        "saddles_are_recovered_once_when_a_pig_is_lost",
    )) + (
        "life::wildlife::tests::recovery::validation::"
        "recovery_discriminates_age_and_job_for_every_origin_and_body_before_and_after_cure",
    ),
}
PROFILES = (*_TESTS, "full")


def _focused(profile):
    cmd = ["cargo", "test", "--locked", "--profile", "desktop", "-p", "rustcraft-survival",
           "--lib", "--", "--exact", "--nocapture", "--test-threads=1",
           "validation::registry_size", *_TESTS[profile]]
    result = subprocess.run(cmd, cwd=validation.ROOT, env={**os.environ, "RUSTCRAFT_REPORT": "1"},
                            capture_output=True, encoding="utf8", errors="replace")
    if result.returncode:
        failure = next((line for line in result.stderr.splitlines()
                        if "panicked at" in line or line.startswith("error")), "")
        raise RuntimeError(f"{profile} simulation exited {result.returncode} {failure[:240]}".strip())
    return validation.collect(result.stdout.splitlines())


def _items():
    return validation.current_items(
        validation.rows(validation.CATALOG / "content.csv"),
        validation.rows(validation.ROOT / "survival/content.csv"),
        validation.rows(validation.ROOT / "survival/current.csv"),
    )


def _recipes():
    # The workshop can replace a launch recipe in place, preserving its slot.
    recipes = {}
    for path in (validation.CATALOG / "recipes.csv", validation.ROOT / "survival/recipes.csv"):
        seen = set()
        for row in validation.rows(path):
            key = row["reference_row"]
            if not key.strip() or key in seen:
                raise ValueError(f"missing or duplicate recipe key {key!r} in {path.parent.name}")
            if row["type"] not in ("shaped", "shapeless", "furnace"):
                raise ValueError(f"invalid recipe type for {key}")
            seen.add(key)
            recipes[key] = row
    return list(recipes.values())


# World-only materials and blocks placed using another item, as in validation.validate.
_INDIRECT = [0, 180, 212, 213, 247, 248, 4178, 4229, 4233, 4253, 4254, 4255,
             4273, 4274, 4280, 4283, 4308, 4367, 4368, 4371, 4382, 4386, 4392, 4393]


# Saved IDs are append-only. Frozen from the 1.5.2 Rust shape probe at fce2becd.
# Hash only the released prefix so new poses can follow it without moving old IDs.
_RELEASED_STATES = (11765, "7176a488698d86259fec8a0643bcbf5897f2c8ca467e9115f390eae40f75a44f")


def _state_digest(states, count):
    """SHA-256 of compact ASCII JSON arrays in numeric state ID order."""
    rows = []
    for index in range(count):
        row = states[str(index)]
        rows.append([index, row["name"], row["material"], row["variant"], row["base"]])
    return hashlib.sha256(json.dumps(rows, separators=(",", ":")).encode("ascii")).hexdigest()


def _state_schema(states):
    count, expected = _RELEASED_STATES
    if len(states) < count or _state_digest(states, count) != expected:
        raise ValueError("saved state identities changed in the RustCraft 1.5.2 registry")


def _states(states, items):
    materials = _INDIRECT + [int(row["id"]) for row in items if row["block_key"]]
    require("base materials", (s["material"] for s in states.values() if s["base"]), materials)
    known = set(materials)
    names = set()
    for key, row in states.items():
        name = row["name"]
        if not isinstance(name, str) or not name.strip() or name in names:
            raise ValueError(f"state/{key} invalid or duplicate name {name!r}")
        names.add(name)
        if (type(row["base"]) is not bool or type(row["material"]) is not int
                or row["material"] not in known or type(row["variant"]) is not int
                or not 0 <= row["variant"] <= 255):
            raise ValueError(f"state/{key} invalid material or variant")
    _state_schema(states)


def _catalog(cases, live):
    require("catalog groups", cases.keys(), ["registry", "item", "state", "craft", "smelt", "fuel"])
    items, recipes = _items(), _recipes()
    require("item", cases["item"].keys(), (row["id"] for row in items))
    require("fuel", cases["fuel"].keys(), (r["id"] for r in items if int(r["fuel_ticks"])))
    smelting = [validation.smelt_key(r["input_id_meta_count"]) for r in recipes if r["type"] == "furnace"]
    require("smelt", cases["smelt"].keys(), smelting)
    expect(live, "registry/live", items=len(items), recipes=len(recipes) - len(smelting),
           smelting=len(smelting), states=len(cases["state"]))
    require("state", cases["state"].keys(), map(str, range(live["states"])))
    require("craft", cases["craft"].keys(), map(str, range(live["recipes"])))
    _states(cases["state"], items)
    gear = list(validation.rows(validation.ROOT / "survival/equipment.csv"))
    validation.durability.validate_registry(cases["item"], items, gear)
    validation.validate_content(cases, items, recipes)
    validation.validate_layouts(cases["craft"])
    for key, row in cases["smelt"].items():
        expect(row, f"smelt/{key}", ticks=200)


def _food(cases):
    require("food groups", cases.keys(),
            ["registry", "food", "meal_effect", "meal_cue", "cancel_meal", "starvation"])
    _meal_outcomes(cases)
    validation.validate_meal_cues(cases)
    require("cancel_meal", cases["cancel_meal"].keys(), "release slot inventory pause reload death stack".split())
    for key, facts in cases["cancel_meal"].items():
        expect(facts, f"cancel_meal/{key}", item=366, released_at=31, food_gain=0, used=0)
    floors = {"Peaceful": 20, "Easy": 10, "Normal": 1, "Hard": 0}
    require("starvation", cases["starvation"].keys(), floors.keys())
    for key, floor in floors.items():
        expect(cases["starvation"][key], f"starvation/{key}", item=366, floor=floor,
               first_damage=None if key == "Peaceful" else 80, after_meal=20, remaining=2)


def _meal_outcomes(cases):
    require("food", cases["food"].keys(), validation.FOOD_IDS.split())
    items = {row["id"]: row.get("reference_name") or row["name"] for row in _items()}
    for key, facts in cases["food"].items():
        if (type(facts.get("food_gain")) is not int or not 1 <= facts["food_gain"] <= 10
                or type(facts.get("saturation_tenths")) is not int
                or not 0 <= facts["saturation_tenths"] <= (10 + facts["food_gain"]) * 10):
            raise ValueError(f"food/{key} invalid hunger or saturation gain")
        expect(facts, f"food/{key}", name=items[key], ticks=16 if key == "656" else 32,
               ate_full=key in ("322", "650", "701"), container=281 if key in ("282", "413", "686") else None)
    effects = {"322": ("Regeneration", 100), "365": ("Hunger", 600),
               "367": ("Hunger", 600), "375": ("Poison", 100)}
    require("meal_effect", cases["meal_effect"].keys(), effects.keys())
    for key, (effect, ticks) in effects.items():
        expect(cases["meal_effect"][key], f"meal_effect/{key}", name=items[key],
               effect=effect, ticks=ticks, milk_cleared=True)
    for key, percent in (("365", 30), ("367", 80)):
        risk = cases["meal_effect"][key]
        expect(risk, f"meal_effect/{key}", samples=2048)
        if type(risk.get("affected")) is not int or abs(risk["affected"] * 100 // 2048 - percent) > 4:
            raise ValueError(f"meal_effect/{key} unexpected number of affected actors")


def _mobs(cases):
    require("mob groups", cases.keys(), ["registry", "mob", "loot", "sight", "health",
                                        "family", "cooked", "encounter", "husbandry", "villager_cure"])
    require("husbandry", cases["husbandry"].keys(), "wolf saddle sheep/Grass sheep/Stone".split())
    validation.fauna.validate_cures(cases)
    validation.validate_families(cases["family"])
    validation.validate_species(cases, validation.rows(validation.CATALOG / "world-registry.csv"))
    _mob_outcomes(cases)


def _mob_outcomes(cases):
    cooked = {"Chicken": (365, 366), "Pig": (319, 320), "Cow": (363, 364),
              "Mooshroom": (363, 364), "Cod": (349, 350), "Salmon": (516, 517)}
    require("cooked", cases["cooked"].keys(), cooked.keys())
    for key, (raw, meal) in cooked.items():
        row = cases["cooked"][key]
        expect(row, f"cooked/{key}", cooked=meal)
        drops = row.get("drops")
        if (not isinstance(drops, list) or any(type(i) is not int or i <= 0 for i in drops)
                or drops.count(meal) != 1 or raw in drops or drops.count(329) != int(key == "Pig")):
            raise ValueError(f"cooked/{key} invalid drops after burning")
    for key, row in cases["health"].items():
        if type(row.get("health")) is not int or row["health"] <= 0:
            raise ValueError(f"health/{key} invalid starting health")
        undead = key in ("Zombie", "Skeleton", "Pigman", "Husk", "Stray", "Bogged")
        expect(row, f"health/{key}", at_zero=0, after_regeneration=row["health"],
               tested_heal=16396 if undead else 16389)
    hunters = ("Zombie Spider Creeper Skeleton Stray Husk Bogged Breeze CaveSpider Silverfish "
               "Slime Blaze Ghast MagmaCube").split()
    peaceful = ("Sheep Cow Pig Chicken Mooshroom Wolf Squid TropicalFish Cod Salmon Pufferfish "
                "GlowSquid Bee Villager SnowGolem Horse").split()
    for key, row in cases["mob"].items():
        if not isinstance(row.get("night_goal"), str) or not row["night_goal"].strip():
            raise ValueError(f"mob/{key} missing night goal")
        expect(row, f"mob/{key}", replay=True, targets_survival_at_night=key in hunters,
               kept_in_peaceful=key in peaceful)
        expect(cases["sight"][key], f"sight/{key}", target_behind_stone=False,
               target_after_removal=key in hunters,
               target_in_daylight=key in hunters and key not in ("Spider", "CaveSpider"),
               lost_health_in_sun_on_land=int(key in ("Zombie", "Skeleton", "Bogged", "Stray")))
    for key, row in cases["loot"].items():
        if not isinstance(row.get("bounds"), dict) or not isinstance(row.get("items"), list):
            raise ValueError(f"loot/{key} missing drop outcomes")
        found = []
        for item, limits in row["bounds"].items():
            if (not isinstance(limits, list) or len(limits) != 2 or any(type(n) is not int for n in limits)
                    or not 0 <= limits[0] <= limits[1] or int(item) <= 0):
                raise ValueError(f"loot/{key} invalid drop bounds for {item}")
            if limits[1]:
                found.append(int(item))
        expect(row, f"loot/{key}", items=sorted(found))
    for key, row in cases["family"].items():
        kind = key.split("/")[0]
        expect(row, f"family/{key}", health=cases["health"][kind]["health"])
        colors = (0, 32, 64) if kind == "Pig" else (14,) if kind == "Sheep" else (0,)
        if type(row.get("fleece")) is not int or row["fleece"] not in colors:
            raise ValueError(f"family/{key} invalid offspring color")
    expect(cases["encounter"]["Dragon"], "encounter/Dragon", health=200, crystals=10, rewards=[[200, 12000]])
    expect(cases["husbandry"]["wolf"], "husbandry/wolf", tamed_health=40, guest_heal=16)
    expect(cases["husbandry"]["saddle"], "husbandry/saddle", recovered=1)
    for floor in ("Grass", "Stone"):
        expect(cases["husbandry"][f"sheep/{floor}"], f"husbandry/sheep/{floor}", regrown=floor == "Grass")


def run(profile):
    """Return only complete, validated groups of case IDs and observed facts."""
    if profile not in PROFILES:
        raise ValueError(f"unknown simulation profile {profile!r}")
    try:
        cases = validation.simulate() if profile == "full" else _focused(profile)
        require("registry", cases.get("registry", {}).keys(), ["live"])
        live = cases["registry"]["live"]
        if not isinstance(live.get("version"), str) or not live["version"].strip():
            raise ValueError("registry/live invalid version")
        for key in ("items", "states", "recipes", "smelting"):
            if type(live.get(key)) is not int or live[key] <= 0:
                raise ValueError(f"registry/live invalid count for {key}")
        if profile == "full":
            validation.validate(cases)
            _state_schema(cases["state"])
            _mob_outcomes(cases)
        elif profile == "catalog":
            _catalog(cases, live)
        elif profile == "food":
            _food(cases)
        else:
            _mobs(cases)
        return cases
    except (KeyError, TypeError, IndexError, AttributeError) as error:
        raise ValueError(f"invalid {profile} observation or catalog field {error}") from error
