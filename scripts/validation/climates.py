"""Check local exposure separately from global sleep and weather clocks."""
from itertools import product

from checks import expect, require


def validate_ice(cases):
    rows = cases.get("ice", {})
    nether = ("Nether", "NetherGroves", "NetherQuarry")
    worlds = ("Uplands", "EmeraldHighlands", "MasonVillages", "Woodlands", "WoodlandsWilderness",
              "Quarry", "QuarryWilderness", "Bamboo", "BambooWilderness",
              "LushCaves", "LushCavesWilderness", "Reefs", "ReefsWilderness", "Apiaries", "ApiariesWilderness", *nether)
    require("ice", rows.keys(), (f"{world}/{floor}" for world in worlds for floor in ("Stone", "Water", "Air")))
    for key, row in rows.items():
        world, floor = key.split("/")
        expect(row, f"ice/{key}", material=79, water=floor != "Air" and world not in nether)


def validate(cases):
    rows = cases.get("climate", {})
    launch = ("Ocean", "Plains", "Desert", "ExtremeHills", "Forest", "Taiga", "Swamp",
              "River", "FrozenRiver", "IcePlains", "MushroomIsland", "MushroomShore")
    uplands = launch + ("HighPeaks", "BirchGrove", "SandstoneBluffs")
    woods = uplands + ("Savanna", "CherryGrove", "Jungle", "DarkForest", "DappledForest",
                       "MangroveSwamp", "PaleGarden")
    maps = {"Launch": launch, "Uplands": uplands, "EmeraldHighlands": uplands,
            "Woodlands": woods, "Quarry": woods, "Bamboo": woods, "LushCaves": woods,
            "Reefs": woods + ("WarmOcean",), "Apiaries": woods + ("WarmOcean",)}
    maps.update({f"{gen}Wilderness": names for gen, names in maps.items()})
    # MasonVillages used EmeraldHighlandsWilderness for structure-free worlds.
    maps["MasonVillages"] = uplands
    require("climate", rows.keys(), (f"{gen}/{name}" for gen, names in maps.items() for name in names))
    for key, row in rows.items():
        generator, name = key.split("/")
        kind = "Rain"
        if name in ("HighPeaks", "IcePlains", "Taiga", "FrozenRiver"):
            kind = "Snow"
        if name in ("Desert", "SandstoneBluffs", "Savanna"):
            kind = None
        sky = {s: dict(open=kind if s != "Clear" else None, covered=False)
               for s in ("Clear", "Rain", "Thunder")}
        rest = {"Clear/12002": False, "Rain/12002": True, "Rain/6000": False, "Thunder/6000": True}
        expect(row, f"climate/{key}", seed=79, sky=sky, rest=rest)
        if name == "WarmOcean":
            expect(row, f"climate/{key}", x=152, z=8)
        if generator.endswith("Wilderness"):
            other = rows[f"{generator.removesuffix('Wilderness')}/{name}"]
            expect(row, f"climate/{key}", x=other["x"], z=other["z"])
    clocks = cases.get("climate_clock", {})
    rain_clocks = ("Uplands", "EmeraldHighlands", "MasonVillages", "Woodlands", "WoodlandsWilderness",
                   "Quarry", "QuarryWilderness", "Bamboo", "BambooWilderness",
                   "LushCaves", "LushCavesWilderness", "Reefs", "ReefsWilderness", "Apiaries", "ApiariesWilderness")
    require("climate_clock", clocks.keys(), ("Nether", "NetherGroves", "NetherQuarry", "End", *rain_clocks))
    for name, row in clocks.items():
        rains = name in rain_clocks
        expect(row, f"climate_clock/{name}", seed=79, tick=250000,
               sky="Rain" if rains else "Clear", precipitation="Rain" if rains else None)
    fires = cases.get("climate_fire", {})
    require("climate_fire", fires.keys(), ("/".join(keys) for keys in product(
        ("plains", "desert", "bluffs", "peaks", "nether", "end"),
        ("Clear", "Rain", "Thunder"), ("false", "true"))))
    for key, row in fires.items():
        site, weather, roof = key.split("/")
        local = None
        if weather != "Clear" and roof == "false":
            local = {"plains": "Rain", "peaks": "Snow"}.get(site)
        rain = local == "Rain"
        expect(row, f"climate_fire/{key}", local=local, planks=not rain, netherrack=True,
               afterburn=0 if rain else 19, fire=160, lava=300, basin=2, after_walk=3 if rain else 2)

    pens = cases.get("climate_pen", {})
    require("climate_pen", pens.keys(), ("/".join(keys) for keys in product(
        fires, ("Chicken", "Cow", "Calf", "Pig"), ("true", "false"))))
    for key, row in pens.items():
        rain = fires[key.rsplit("/", 2)[0]]["local"] == "Rain"
        expect(row, f"climate_pen/{key}", burning=not rain, health=4 if rain else 3)


def validate_fishing(cases):
    rows = cases.get("fishing_wait", {})
    require("fishing_wait", rows.keys(), ("/".join(keys) for keys in product(
        ("plains", "desert", "peaks", "bluffs"), ("Clear", "Rain", "Thunder"),
        ("Air", "Glass", "Leaves", "Ice", "Stone"), ("true", "false"))))

    def duration(clear, cover, wet):
        if cover in ("Stone", "Leaves", "Ice"):
            return 2 * clear
        if cover == "Air" and wet:
            return clear - clear // 5
        return clear

    for key, row in rows.items():
        site, sky, cover, changed = key.split("/")
        wet = site == "plains" and sky != "Clear"
        second = cover if changed == "false" else "Stone" if cover == "Air" else "Air"
        # Seed 79, local owner 0. The first deadline determines the bite
        # duration and the tick when a missed catch starts the next draw.
        wait = duration(174, cover, wet)
        window, clear = {174: (34, 249), 140: (30, 424), 348: (22, 649)}[wait]
        again = duration(clear, second, wet)
        expect(row, f"fishing_wait/{key}", open=174, wait=wait, active=list(range(window)),
               wait_percent=round(100 * wait / 174), retry_percent=round(100 * again / clear),
               next=second, retry_open=clear, retry=again)
