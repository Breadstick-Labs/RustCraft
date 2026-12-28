from itertools import product
from unittest import TestCase

import fauna


class CureChecks(TestCase):
    def test_infection_and_cure_distinguish_jobs_and_children(self):
        rows = {}
        regions = "Desert Jungle Plains Savanna Snowy Swamp Taiga".split()
        forms = ("Armorer Butcher Cartographer Child Cleric Farmer Fisherman Fletcher Leatherworker "
                 "Librarian Mason Nitwit Shepherd Toolsmith Unemployed Weaponsmith").split()
        for region, name in product(regions, forms):
            child = name == "Child"
            job = "Unemployed" if child else name
            rows[f"{region}/{name}"] = dict(infected=[region, job], recovered=[region, job],
                                           young=[child, child], eggs=[27, 120], health=20, credited=True)
        fauna.validate_cures(dict(villager_cure=rows))
        for key, field, value in (("Desert/Mason", "infected", ["Plains", "Mason"]),
                                  ("Taiga/Farmer", "recovered", ["Taiga", "Unemployed"]),
                                  ("Jungle/Child", "young", [True, False]),
                                  ("Swamp/Cleric", "eggs", [120, 27]),
                                  ("Snowy/Nitwit", "credited", False)):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, f"{key}/{field}"):
                fauna.validate_cures(dict(villager_cure={**rows, key: {**rows[key], field: value}}))
        del rows["Savanna/Child"]
        with self.assertRaisesRegex(ValueError, "Savanna/Child"):
            fauna.validate_cures(dict(villager_cure=rows))


class PoultryChecks(TestCase):
    def test_water_saves_one_measure_and_prevents_cooked_drops(self):
        sites = ("bank pool above fall fall_lip above_fall stream trickle above_trickle edge wing clear "
                 "empty low level mid full rim")
        levels = dict(empty=0, low=0, level=1, mid=1, full=2, rim=3)
        rows = {}
        for site, chick, tick, reload in product(sites.split(), (False, True), (19, 20), ("true", "false")):
            dry = site in ("bank", "above", "above_fall", "above_trickle", "clear", "empty", "level", "rim")
            dry |= chick and site == "wing"
            name = "Chick" if chick else "Chicken"
            rows[f"{name}/{site}/{tick}/{reload}"] = dict(
                health=4 - int(dry and tick == 20), burning=dry, level=levels.get(site),
                cooked=0 if chick else int(dry), raw=0 if chick else int(not dry))
        cases = {"poultry_water": rows}
        fauna.validate_water(cases)
        for case, field, value in [("Chick/wing", "burning", False), ("Chicken/full", "level", 3),
                                   ("Chicken/stream", "cooked", 1), ("Chick/bank", "raw", 1),
                                   ("Chicken/above_fall", "burning", False), ("Chick/fall_lip", "health", 3),
                                   ("Chicken/level", "health", 4), ("Chicken/pool", "raw", True)]:
            row = rows[case + "/20/true"]
            original = row[field]
            row[field] = value
            with self.assertRaisesRegex(ValueError, field):
                fauna.validate_water(cases)
            row[field] = original
        del rows["Chick/edge/19/false"]
        with self.assertRaisesRegex(ValueError, "coverage"):
            fauna.validate_water(cases)

    def test_no_egg_or_reward_for_a_lost_chick_at_maturity(self):
        rows = {}
        for age, hp, wet in product(range(23999, 24002), (1, 2), ("true", "false")):
            phase = ("early", "birthday", "laying")[age - 23999]
            alive = wet == "true" or hp == 2
            wait = None if not alive else 0
            if alive and age == 24000:
                wait = 5999 if hp == 1 else 11999
            rows[f"{phase}/{hp}/{wet}"] = dict(
                age=age, health=hp if wet == "true" else hp - 1, adult=alive and age >= 24000,
                eggs=int(age == 24001 and alive), cooked=int(age == 24001 and not alive), wait=wait)
        cases = {"poultry_age": rows}
        fauna.validate_age(cases)
        for key, field, value in [("birthday/1/false", "cooked", 1), ("laying/1/false", "eggs", 1),
                                  ("birthday/2/true", "wait", 12000), ("birthday/1/true", "wait", 5998),
                                  ("birthday/1/true", "wait", 9000.5), ("early/1/true", "adult", True)]:
            row = rows[key]
            original = row[field]
            row[field] = value
            with self.assertRaisesRegex(ValueError, "poultry_age"):
                fauna.validate_age(cases)
            row[field] = original
        del rows["birthday/2/true"]
        with self.assertRaisesRegex(ValueError, "coverage"):
            fauna.validate_age(cases)


class YieldChecks(TestCase):
    @staticmethod
    def fixture():
        def measured(parts, start):
            counts = [0] * start + [round(65536 * n / sum(parts)) for n in parts]
            counts += [0] * (7 - len(counts))
            counts[start] += 65536 - sum(counts)
            return counts
        single = [[1], [1, 1], [1, 2, 1], [1, 2, 2, 1]]
        triple = [[1, 1, 1], [1, 2, 2, 1], [1, 3, 4, 3, 1], [1, 3, 5, 5, 3, 1]]
        rows = {}
        for kind, entity, raw, byproduct in [("Chicken", 93, 365, 288), ("Pig", 90, 319, None),
                                              ("Cow", 92, 363, 334), ("Mooshroom", 96, 363, 334)]:
            for level, form in product(range(4), ("raw", "cooked")):
                food = single if kind == "Chicken" else triple
                extra = dict(item=byproduct, counts=measured(triple[level], 0)) if byproduct else None
                rows[f"{kind}/{level}/{form}"] = dict(
                    entity=entity, samples=65536, item=raw + (form == "cooked"),
                    counts=measured(food[level], 1), extra=extra)
        return rows

    def test_quantity_bias_is_visible_even_when_mean_and_range_are_right(self):
        rows = self.fixture()
        fauna.validate_yields({"farm_yield": rows})
        for form in ("raw", "cooked"):
            rows["Chicken/3/" + form]["counts"] = [0, 16384, 16384, 16384, 16384, 0, 0]
        with self.assertRaisesRegex(ValueError, "quantity"):
            fauna.validate_yields({"farm_yield": rows})

    def test_invalid_products_counts_and_unpaired_draws(self):
        for key, field, bad in [
            ("Cow/2/cooked", "extra", None), ("Chicken/0/raw", "counts", [1, 65535, 0, 0, 0, 0, 0]),
            ("Chicken/1/cooked", "counts", [0, 32767, 32769, 0, 0, 0, 0]),
            ("Chicken/0/raw", "counts", [False, 65536, 0, 0, 0, 0, 0]),
            ("Mooshroom/2/raw", "samples", 65535), ("Pig/1/cooked", "item", 319),
            ("Cow/1/raw", "extra", dict(item=334, counts=[0, 0, 0, 65536, 0, 0, 0])),
        ]:
            rows = self.fixture()
            rows[key][field] = bad
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "farm_yield"):
                fauna.validate_yields({"farm_yield": rows})
        rows = self.fixture()
        del rows["Mooshroom/3/raw"]
        with self.assertRaisesRegex(ValueError, "coverage"):
            fauna.validate_yields({"farm_yield": rows})


class SquidInk(TestCase):
    def test_both_combat_and_looting_return_unprocessed_ink(self):
        samples = YieldChecks.fixture()
        rows = {str(n): dict(entity=94, item=601, samples=65536,
                            counts=samples[f"Pig/{n}/raw"]["counts"]) for n in range(4)}
        drop = dict(entity=94, samples=256, items=[601],
                    bounds={"351": [0, 0], "601": [1, 3]}, offspring=[0, 0])
        cases = dict(loot=dict(Squid=drop), squid_ink=rows)
        fauna.validate_squid_ink(cases)
        for row, field, bad in [
            (drop, "items", [351]),
            (drop, "bounds", {"601": [1, 3]}),
            (drop, "bounds", {"351": [1, 3], "601": [1, 3]}),
            (drop, "bounds", {"351": [0, 0], "601": [0, 3]}),
            (rows["0"], "item", 351),
            (rows["3"], "counts", rows["2"]["counts"]),
            (rows["1"], "counts", [1, 65535, 0, 0, 0, 0, 0]),
        ]:
            old = row[field]
            row[field] = bad
            with self.subTest(field=field), self.assertRaises(ValueError):
                fauna.validate_squid_ink(cases)
            row[field] = old
        del rows["3"]
        with self.assertRaisesRegex(ValueError, "coverage"):
            fauna.validate_squid_ink(cases)
