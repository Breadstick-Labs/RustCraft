"""Mutate individual delivery facts without requiring an exported simulation."""
import unittest
from unittest.mock import patch

import elixirs


class Elixirs(unittest.TestCase):
    def test_mud_and_51_dispenser_arrows_use_their_real_stacks_and_launch_speed(self):
        velocity = [0.01, 0, -1.08]
        trial = dict(velocity=velocity, next=[0.0099, -0.05, -1.0692], position=[0.51, 112.6, -1.28])
        rows = {f"{item}/{meta}": dict(trial, recovered=elixirs.stack(item, meta))
                for item in (262, 581, 582) for meta in range(49 if item == 581 else 1)}
        hits = {k: dict(velocity=velocity, damage=3, effects=[]) for k in ("262", "581", "582")}
        hits["582"]["effects"] = [dict(effect="Glowing", ticks=200, amplifier=0, splash=False)]
        mud = {"hand": dict(cases=36), "373/0": dict(thrown=False, held=[[374, 0, 1]]),
               "373/16384": dict(thrown=True, held=[]), "580/0": dict(thrown=True, held=[])}
        cases = dict(elixir_mud=mud, elixir_dispenser_arrow=rows, elixir_dispenser_hit=hits)
        elixirs.validate_dispensers(cases)
        for group, case, change in [
            ("elixir_mud", "580/0", dict(thrown=False)),
            ("elixir_dispenser_arrow", "262/0", dict(velocity=[0, 0, -0.66])),
            ("elixir_dispenser_arrow", "581/0", dict(position=[0.51, 112.4, -1.28])),
            ("elixir_dispenser_arrow", "581/48", dict(recovered=elixirs.stack(262))),
            ("elixir_dispenser_hit", "582", dict(damage=4)),
            ("elixir_dispenser_hit", "582", dict(effects=[])),
        ]:
            source = cases[group]
            corrupt = source | {case: source[case] | change}
            with self.subTest(group=group, case=case), self.assertRaisesRegex(ValueError, group + "/" + case):
                elixirs.validate_dispensers(cases | {group: corrupt})

    def test_ice_ball_damage_requires_the_first_hit_speed_and_valid_owner(self):
        rows = {
            "sweep": dict(wall=False, far=10, near=5, at=[0.5, 112.7, -0.9]),
            "wall": dict(wall=True, far=10, near=10, at=[0.5, 112.7, 0.001]),
            "return": dict(tick=30, health=19, pvp=False),
            "dispenser": dict(source=590, damage=2, owner=None, reload=True, velocity=[0, 0, -1.1]),
        }
        for name, speed, damage in [
            ("standing", 0, 2), ("walking", 0.22, 3),
            ("running", 0.28, 3), ("retreating", -0.22, 2),
        ]:
            rows[name] = dict(source=590, carrier=332, damage=damage, target="Blaze",
                              spent=1, reload=True, velocity=[0, 0, -1.5 - speed],
                              motion=[0, 0, -speed], knockback=0.4)
        for name, pvp, creative, hp, left in [
            ("pvp", True, False, 20, 18), ("safe", False, False, 20, 20),
            ("creative", True, True, 20, 20), ("lethal", True, False, 2, 0),
        ]:
            rows[name] = dict(pvp=pvp, creative=creative, health=[hp, left],
                              owner=20, deaths=int(left == 0))
        elixirs.validate_ice(dict(elixir_ice=rows))
        for name, bad in [
            ("standing", dict(damage=3)), ("walking", dict(motion=[0, 0, 0])),
            ("sweep", dict(far=5)), ("wall", dict(near=5)),
            ("lethal", dict(deaths=2)), ("creative", dict(health=[20, 18])),
            ("dispenser", dict(owner=13)), ("return", dict(tick=1)),
        ]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                elixirs.validate_ice(dict(elixir_ice=rows | {name: rows[name] | bad}))

    def test_player_and_dispenser_bottle_launch(self):
        rows = {}
        for stack in ([373, 20486], [580, 6]):
            for mode, motion in [("standing", 0), ("walking", -.2), ("running", -.3),
                                 ("retreating", .2), ("relocated", 0)]:
                rows[f"{stack[0]}-{mode}"] = dict(
                    stack=stack, reload=True, at=[0.5, 113.52, .5 + motion],
                    velocity=[0, .162, -.473 + motion], motion=[0, 0, motion],
                )
            rows[f"{stack[0]}-dispenser"] = dict(
                stack=stack, reload=True, initial=[0, 0, -1.375],
                velocity=[0, -.0495, -1.36125], at=[.5, 112.5505, -1.56125],
            )
        elixirs.validate_launches(dict(elixir_launch=rows))
        for name, bad in [
            ("373-running", dict(motion=[0, 0, 0])), ("373-dispenser", dict(initial=[0, 0, -1.1])),
            ("580-dispenser", dict(at=[.5, 112.55, -1.2])), ("580-standing", dict(reload=False)),
            ("580-retreating", dict(velocity=[0, .162, -.473])),
        ]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                elixirs.validate_launches(dict(elixir_launch=rows | {name: rows[name] | bad}))

    def test_contact_and_trajectory_are_independent(self):
        flight = dict(at=[3.2088875, 113.351995, 0.5], velocity=[1.3476375, -0.098505, 0],
                      reloaded=True)
        rows = dict(flight=flight, peer=dict(at=[1.2, 113.59, 0.5], direct=3600, nearby=3240))
        rows["feet"] = dict(target=[1.5, 112, 0.5], cloud=[1.5, 112, 0.5], duration=900)
        rows["creeper"] = dict(initial=2.5, after=2., wait=10, reload=True, effects=[
            dict(effect="Glowing", amplifier=0, ticks=143, splash=False),
            dict(effect="Speed", amplifier=0, ticks=330, splash=False),
        ])
        elixirs.validate_impacts(dict(elixir_impact=rows))
        for name, values in [("flight", dict(at=[3.25, 113.5, 0.5])), ("peer", dict(direct=3240)),
                             ("feet", dict(cloud=[1.2, 113, 0.5])), ("creeper", dict(effects=[])),
                             ("creeper", dict(after=1.5)), ("creeper", dict(wait=20))]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                elixirs.validate_impacts(dict(elixir_impact=rows | {name: rows[name] | values}))

    def test_direct_throw_lingering_tipped_and_legacy_identities(self):
        ids = {elixirs.identity(i, form) for i in range(49) for form in elixirs.DIVISOR}
        self.assertEqual(len(ids), 196)
        self.assertEqual(len(elixirs.ALIASES), 20)
        for alias, origin in elixirs.ALIASES.items():
            self.assertIn((373, origin), ids)
            self.assertNotIn((373, alias), ids)
        self.assertEqual(elixirs.identity(0, "Splash"), (373, 16384))
        self.assertEqual(elixirs.identity(35, "Drink"), (373, 8200))
        self.assertEqual(elixirs.identity(40, "Lingering"), (580, 40))
        self.assertEqual(elixirs.identity(44, "Tipped"), (581, 44))
        for form in elixirs.DIVISOR:
            self.assertEqual(list(elixirs.conversions(4, form)), [])
            self.assertEqual(list(elixirs.conversions(37, form)), [])

    def test_mundane_and_potent_ingredients_respect_the_input_and_delivery(self):
        for form in ("Drink", "Splash", "Lingering"):
            water = dict(elixirs.conversions(0, form))
            awkward = dict(elixirs.conversions(1, form))
            self.assertEqual(water[590], elixirs.identity(2, form))
            self.assertEqual(awkward[590], elixirs.identity(47, form))
            self.assertEqual(water[376], elixirs.identity(35, form))
            for code in (1, 2, 3, 11, 16):
                self.assertNotIn(376, dict(elixirs.conversions(code, form)))
            self.assertNotIn(331, dict(elixirs.conversions(16, form)))
            self.assertNotIn(348, dict(elixirs.conversions(15, form)))

    def test_live_profiles_keep_both_effects_and_truncate_partial_ticks(self):
        for form, ticks in [("Drink", 400), ("Splash", 400), ("Lingering", 100), ("Tipped", 50)]:
            self.assertEqual(elixirs.profile(19, form), [
                dict(effect="Slowness", ticks=ticks, amplifier=3, splash=form == "Splash"),
            ])
            self.assertEqual(elixirs.profile(40, form), [
                dict(effect="Slowness", ticks=ticks, amplifier=5, splash=form == "Splash"),
                dict(effect="Resistance", ticks=ticks, amplifier=3, splash=form == "Splash"),
            ])
        self.assertEqual(elixirs.profile(47, "Tipped")[0]["ticks"], 112)
        self.assertEqual(elixirs.profile(36, "Splash")[0]["ticks"], 4800)
        self.assertEqual(elixirs.profile(27, "Drink")[0]["ticks"], 1800)
        self.assertEqual(elixirs.profile(28, "Drink")[0]["ticks"], 432)

    def test_hit_reload_owner_and_pickup_deadline_are_checked_separately(self):
        cases = {}

        def capture(_, group, names):
            cases[group] = {name: {} for name in names}
            return cases[group]

        def save(facts, _, **expected):
            facts.update(expected)

        with patch.object(elixirs, "coverage", capture), patch.object(elixirs, "expect", save):
            elixirs.validate_delivery(cases)
        self.assertEqual(len(cases["elixir_use"]), 147)
        self.assertEqual(len(cases["elixir_creature_shot"]), 153)
        mobs = cases["elixir_creature_shot"]
        self.assertEqual(mobs["262/0/Pigman"], dict(health=13, damage=8, effects=[]))
        self.assertEqual(mobs["262/0/Creeper"], dict(health=12, damage=8, effects=[]))
        self.assertEqual(mobs["581/23/Pigman"], dict(health=9, damage=12, effects=[]))
        self.assertEqual(mobs["581/24/Pigman"], dict(health=17, damage=8, effects=[]))
        self.assertEqual(mobs["581/25/Pigman"], dict(health=20, damage=8, effects=[]))
        elixirs.validate_delivery(cases)
        for group, case, diff in [
            ("elixir_use", "580/42", dict(delay=0)),
            ("elixir_use", "373/8200", dict(held=None)),
            ("elixir_arrow", "38", dict(made=elixirs.stack(581, 38, 1))),
            ("elixir_shot", "582/0", dict(effects=[])),
            ("elixir_shot", "262/0", dict(owner=0)),
            ("elixir_shot", "581/9", dict(reloaded=False)),
            ("elixir_pickup", "581/20", dict(tick599=elixirs.stack(262))),
            ("elixir_pickup", "581/20", dict(tick600=elixirs.stack(581, 20))),
            ("elixir_pickup", "582/0", dict(tick600=elixirs.stack(262))),
            ("elixir_creature_shot", "581/47/Pigman", dict(health=12)),
            ("elixir_creature_shot", "262/0/Pigman", dict(damage=7)),
            ("elixir_creature_shot", "581/23/Pigman", dict(health=8)),
            ("elixir_creature_shot", "581/25/Pigman", dict(health=21)),
            ("elixir_creature_shot", "581/47/Creeper", dict(effects=[])),
            ("elixir_creature_shot", "581/47/Enderman", dict(damage=8)),
            ("elixir_creature_shot", "582/0/Enderman", dict(effects=[dict(effect="Glowing")])),
        ]:
            rows = cases[group]
            bad = cases | {group: rows | {case: rows[case] | diff}}
            with self.subTest(group=group, case=case, fields=diff), self.assertRaisesRegex(
                    ValueError, group + "/" + case):
                elixirs.validate_delivery(bad)
