from unittest import TestCase

import durability
import reference


class Durability(TestCase):
    def setUp(self):
        self.cases = {"item": {}, "wear": {}}
        for key, points in durability.budgets().items():
            self.cases["item"][key] = dict(durability=points, limit=1)
            self.cases["wear"][key] = dict(points_to_break=points, layouts=72,
                                           personal=12, repaired_damage=points - 3 - points // 20)

    def test_catches_an_extra_point_even_if_catalog_and_simulation_agree(self):
        durability.validate(self.cases)
        self.cases["item"]["278"]["durability"] = 1562
        self.cases["wear"]["278"]["points_to_break"] = 1562
        with self.assertRaisesRegex(ValueError, "item/278"):
            durability.validate(self.cases)

    def test_budget_cannot_disappear_from_both_tables(self):
        for table in self.cases.values():
            del table["257"]
        with self.assertRaisesRegex(ValueError, "257"):
            durability.validate(self.cases)

    def test_all_five_copper_tools_have_the_same_wear_and_repair_budget(self):
        for key in ("761", "763", "762", "764", "722"):
            with self.subTest(item=key):
                self.assertEqual(durability.budgets()[key], 190)
                row = self.cases["wear"][key]
                self.assertEqual(row["repaired_damage"], 178)
                row["points_to_break"] = 191
                with self.assertRaisesRegex(ValueError, f"wear/{key}"):
                    durability.validate(self.cases)
                row["points_to_break"] = 190
        durability.validate(self.cases)

    def test_copper_armor_uses_each_slots_wear_and_repair_budget(self):
        expected = {"725": 121, "726": 176, "727": 165, "728": 143}
        for key, points in expected.items():
            self.assertEqual(durability.budgets().get(key), points)
        durability.validate(self.cases)
        self.cases["wear"]["726"]["repaired_damage"] += 1
        with self.assertRaisesRegex(ValueError, "wear/726"):
            durability.validate(self.cases)

    def test_wings_keep_the_last_point_for_repairs(self):
        self.assertEqual(durability.budgets()["842"], 432)
        self.assertEqual(self.cases["wear"]["842"]["repaired_damage"], 408)
        durability.validate(self.cases)
        self.cases["wear"]["842"]["repaired_damage"] = 407
        with self.assertRaisesRegex(ValueError, "wear/842"):
            durability.validate(self.cases)

    def test_turtle_shell_uses_its_own_armor_budget_and_repair_bonus(self):
        self.assertEqual(durability.budgets()["588"], 275)
        self.assertEqual(self.cases["wear"]["588"]["repaired_damage"], 259)
        durability.validate(self.cases)
        self.cases["wear"]["588"]["points_to_break"] = 276
        with self.assertRaisesRegex(ValueError, "wear/588"):
            durability.validate(self.cases)

    def test_shield_wolf_armor_and_fungus_rod_repair_budgets(self):
        durability.validate(self.cases)
        for key, points, damage in (("700", 336, 317), ("703", 64, 58), ("707", 100, 92)):
            with self.subTest(item=key):
                self.assertEqual(durability.budgets()[key], points)
                row = self.cases["wear"][key]
                self.assertEqual(row["repaired_damage"], damage)
                row["repaired_damage"] += 1
                with self.assertRaisesRegex(ValueError, f"wear/{key}"):
                    durability.validate(self.cases)
                row["repaired_damage"] = damage

    def test_carrot_on_a_stick_has_its_own_budget_and_repair_bonus(self):
        self.assertEqual(durability.budgets()["643"], 25)
        self.assertEqual(self.cases["wear"]["643"]["repaired_damage"], 21)
        durability.validate(self.cases)
        self.cases["wear"]["643"]["points_to_break"] = 64
        with self.assertRaisesRegex(ValueError, "wear/643"):
            durability.validate(self.cases)

    def test_repair_has_an_independent_check(self):
        self.cases["wear"]["270"]["repaired_damage"] = 51
        with self.assertRaisesRegex(ValueError, "repaired_damage"):
            durability.validate(self.cases)

    def test_only_the_known_stone_sword_conflict_keeps_its_raw_measurement(self):
        url = "https://example.org/w/Stone_Sword?oldid=3773826"
        row = reference.measurement("wear", "272", "points_to_break", 131, 130, url)
        durability.check_sources([row])
        self.assertEqual((row["status"], row["expected"]), ("different", 130))
        self.assertIn("Sword", row["reason"])
        for change in (dict(case="274"), dict(url=url + "1"),
                       dict(url=url.replace("Stone", "Other")), dict(url=url.replace("https", "http")), dict(expected=132),
                       dict(observed=132), dict(status="unknown")):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "durability"):
                durability.check_sources([row | change])
