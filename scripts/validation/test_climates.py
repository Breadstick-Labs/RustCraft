from itertools import product
from unittest import TestCase
from unittest.mock import patch

import climates


class LocalWeather(TestCase):
    def test_rain_shelter_and_global_rest_are_separate(self):
        sites, clocks, fires = {}, {}, {}
        for kind, names in [(None, "Desert SandstoneBluffs Savanna"), ("Snow", "FrozenRiver IcePlains Taiga HighPeaks"),
                            ("Rain", "Ocean WarmOcean Plains ExtremeHills Forest Swamp River MushroomIsland MushroomShore BirchGrove "
                             "CherryGrove Jungle DarkForest DappledForest MangroveSwamp PaleGarden")]:
            for name in names.split():
                for gen in ("Uplands", "UplandsWilderness", "Launch", "LaunchWilderness",
                            "EmeraldHighlands", "EmeraldHighlandsWilderness", "MasonVillages",
                            "Woodlands", "WoodlandsWilderness", "Quarry", "QuarryWilderness", "Bamboo", "BambooWilderness",
                            "LushCaves", "LushCavesWilderness", "Reefs", "ReefsWilderness", "Apiaries", "ApiariesWilderness"):
                    if name == "WarmOcean" and not gen.startswith(("Reefs", "Apiaries")):
                        continue
                    if not gen.startswith(("Woodlands", "Quarry", "Bamboo", "LushCaves", "Reefs", "Apiaries")) and name in (
                            "Savanna", "CherryGrove", "Jungle", "DarkForest", "DappledForest",
                            "MangroveSwamp", "PaleGarden"):
                        continue
                    if gen.startswith("Launch") and name in ("HighPeaks", "SandstoneBluffs", "BirchGrove"):
                        continue
                    sites[f"{gen}/{name}"] = dict(
                        x=152 if name == "WarmOcean" else 20, z=8 if name == "WarmOcean" else 40, seed=79, rest={"Thunder/6000": True, "Rain/6000": False,
                                                  "Clear/12002": False, "Rain/12002": True},
                        sky=dict(Clear=dict(open=None, covered=False), Rain=dict(open=kind, covered=False),
                                 Thunder=dict(open=kind, covered=False)))
        for name in ("End", "Nether", "NetherGroves", "NetherQuarry", "Uplands", "EmeraldHighlands",
                     "MasonVillages", "Woodlands", "WoodlandsWilderness", "Quarry", "QuarryWilderness", "Bamboo", "BambooWilderness",
                     "LushCaves", "LushCavesWilderness", "Reefs", "ReefsWilderness", "Apiaries", "ApiariesWilderness"):
            rains = name not in ("End", "Nether", "NetherGroves", "NetherQuarry")
            clocks[name] = dict(seed=79, tick=250000, sky="Rain" if rains else "Clear",
                                precipitation="Rain" if rains else None)
        for name, sky, lid in product(("desert", "bluffs", "plains", "peaks", "nether", "end"),
                                      ("Rain", "Thunder", "Clear"), ("true", "false")):
            key = f"{name}/{sky}/{lid}"
            row = dict(netherrack=True, planks=True, fire=160, lava=300, local=None, basin=2, after_walk=2, afterburn=19)
            if lid == "false" and sky in ("Rain", "Thunder"):
                if name == "plains":
                    row.update(local="Rain", planks=False, after_walk=3, afterburn=0)
                if name == "peaks":
                    row.update(local="Snow")
            fires[key] = row
        pens = {}
        for key, fire in fires.items():
            for animal, restored in product(("Chicken", "Cow", "Calf", "Pig"), ("true", "false")):
                quenched = fire["local"] == "Rain"
                pens[f"{key}/{animal}/{restored}"] = dict(burning=not quenched, health=4 if quenched else 3)
        cases = dict(climate=sites, climate_clock=clocks, climate_fire=fires, climate_pen=pens)
        climates.validate(cases)
        for rows, case, field, bad in [
            (pens, "plains/Rain/true/Chicken/true", "burning", False),
            (pens, "plains/Thunder/false/Calf/false", "health", 3),
            (sites, "Quarry/DarkForest", "sky", {}),
            (sites, "LushCaves/Jungle", "sky", {}),
            (sites, "LushCavesWilderness/PaleGarden", "x", 0),
            (clocks, "LushCavesWilderness", "sky", "Clear"),
            (sites, "Reefs/WarmOcean", "sky", {}),
            (sites, "ReefsWilderness/WarmOcean", "x", 0),
            (clocks, "Reefs", "sky", "Clear"),
            (sites, "Apiaries/Jungle", "sky", {}),
            (sites, "ApiariesWilderness/PaleGarden", "x", 0),
            (clocks, "Apiaries", "sky", "Clear"),
            (clocks, "ApiariesWilderness", "sky", "Clear"),
            (sites, "Bamboo/Jungle", "sky", {}),
            (sites, "BambooWilderness/PaleGarden", "x", 0),
            (sites, "QuarryWilderness/PaleGarden", "x", 0),
            (clocks, "NetherQuarry", "precipitation", "Rain"),
            (clocks, "QuarryWilderness", "sky", "Clear"),
            (clocks, "BambooWilderness", "sky", "Clear"),
            (sites, "Launch/Desert", "rest", {}), (sites, "Uplands/HighPeaks", "sky", {}),
            (sites, "LaunchWilderness/Taiga", "x", 0), (clocks, "Nether", "precipitation", "Rain"),
            (fires, "desert/Rain/false", "planks", False), (fires, "plains/Rain/false", "netherrack", False),
            (fires, "plains/Thunder/false", "basin", 3), (fires, "plains/Rain/false", "after_walk", 2), (fires, "peaks/Rain/false", "afterburn", 0),
            (fires, "plains/Rain/true", "local", "Rain"), (fires, "plains/Rain/false", "fire", 0),
        ]:
            with patch.dict(rows[case], {field: bad}), self.assertRaisesRegex(ValueError, field):
                climates.validate(cases)
        del sites["UplandsWilderness/SandstoneBluffs"]
        with self.assertRaisesRegex(ValueError, "SandstoneBluffs"):
            climates.validate(cases)

    def test_supported_ice_obeys_the_dimension_and_support(self):
        rows = {}
        for gen in ("Uplands", "EmeraldHighlands", "MasonVillages", "Woodlands", "WoodlandsWilderness",
                    "Quarry", "QuarryWilderness", "Bamboo", "BambooWilderness",
                    "LushCaves", "LushCavesWilderness", "Reefs", "ReefsWilderness", "Apiaries", "ApiariesWilderness", "Nether", "NetherGroves", "NetherQuarry"):
            for floor in ("Stone", "Water", "Air"):
                rows[f"{gen}/{floor}"] = dict(material=79, water=floor != "Air" and not gen.startswith("Nether"))
        cases = dict(ice=rows)
        climates.validate_ice(cases)
        for key, field, bad in [("Quarry/Stone", "water", False),
                                ("LushCaves/Stone", "water", False),
                                ("LushCavesWilderness/Air", "water", True),
                                ("ReefsWilderness/Air", "water", True),
                                ("Reefs/Stone", "water", False),
                                ("Apiaries/Stone", "water", False),
                                ("ApiariesWilderness/Air", "water", True),
                                ("Bamboo/Stone", "water", False),
                                ("BambooWilderness/Air", "water", True),
                                ("QuarryWilderness/Water", "material", 1),
                                ("QuarryWilderness/Air", "water", True),
                                ("NetherQuarry/Water", "water", True)]:
            with patch.dict(rows[key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                climates.validate_ice(cases)
        del rows["NetherQuarry/Stone"]
        with self.assertRaisesRegex(ValueError, "NetherQuarry/Stone"):
            climates.validate_ice(cases)

    def test_the_float_samples_rain_and_shade_on_each_draw(self):
        rows = {}
        for site, sky, roof, change in product(
                ("desert", "bluffs", "plains", "peaks"), ("Clear", "Rain", "Thunder"),
                ("Air", "Glass", "Stone", "Leaves", "Ice"), ("true", "false")):
            exposed = sky in ("Rain", "Thunder") and site == "plains"
            wait = {"Air": 140 if exposed else 174, "Glass": 174}.get(roof, 348)
            second = roof
            if change == "true":
                second = "Air" if roof != "Air" else "Stone"
            window, clear = {174: (34, 249), 140: (30, 424), 348: (22, 649)}[wait]
            retry = {"Air": (clear * 4 + 4) // 5 if exposed else clear, "Glass": clear}.get(second, 2 * clear)
            rows[f"{site}/{sky}/{roof}/{change}"] = dict(open=174, wait=wait, next=second,
                retry_open=clear, retry=retry, active=list(range(window)),
                wait_percent=round(100 * wait / 174), retry_percent=round(100 * retry / clear))
        cases = dict(fishing_wait=rows)
        climates.validate_fishing(cases)
        for case, field, bad in [("plains/Rain/Glass/false", "wait", 140),
                                 ("desert/Thunder/Air/false", "retry", 200),
                                 ("plains/Clear/Air/true", "retry", 249),
                                 ("peaks/Rain/Stone/true", "wait", 174),
                                 ("plains/Rain/Air/true", "active", list(range(29)))]:
            with patch.dict(rows[case], {field: bad}), self.assertRaisesRegex(ValueError, field):
                climates.validate_fishing(cases)
