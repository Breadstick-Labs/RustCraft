from itertools import product
from unittest import TestCase

import fauna


class PoultryChecks(TestCase):
    def test_water_saves_one_measure_and_prevents_cooked_drops(self):
        sites = ("bank pool above fall stream trickle above_trickle edge wing clear empty low level mid full rim")
        levels = dict(empty=0, low=0, level=1, mid=1, full=2, rim=3)
        rows = {}
        for site, chick, tick, reload in product(sites.split(), (False, True), (19, 20), ("true", "false")):
            dry = site in ("bank", "above", "above_trickle", "clear", "empty", "level", "rim") or (chick and site == "wing")
            name = "Chick" if chick else "Chicken"
            rows[f"{name}/{site}/{tick}/{reload}"] = dict(
                health=4 - int(dry and tick == 20), burning=dry, level=levels.get(site),
                cooked=0 if chick else int(dry), raw=0 if chick else int(not dry))
        cases = {"poultry_water": rows}
        fauna.validate_water(cases)
        for case, field, value in [("Chick/wing", "burning", False), ("Chicken/full", "level", 3),
                                   ("Chicken/stream", "cooked", 1), ("Chick/bank", "raw", 1),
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
