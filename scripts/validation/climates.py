"""Check local exposure separately from global sleep and weather clocks."""
from itertools import product

from checks import expect, require


def validate(cases):
    rows = cases.get("climate", {})
    launch = ("Ocean", "Plains", "Desert", "ExtremeHills", "Forest", "Taiga", "Swamp",
              "River", "FrozenRiver", "IcePlains", "MushroomIsland", "MushroomShore")
    maps = {"Launch": launch, "Uplands": launch + ("HighPeaks", "BirchGrove", "SandstoneBluffs")}
    require("climate", rows.keys(), (f"{gen}{suffix}/{name}" for gen, names in maps.items()
                                     for suffix in ("", "Wilderness") for name in names))
    for key, row in rows.items():
        generator, name = key.split("/")
        kind = "Rain"
        if name in ("HighPeaks", "IcePlains", "Taiga", "FrozenRiver"):
            kind = "Snow"
        if name in ("Desert", "SandstoneBluffs"):
            kind = None
        sky = {s: dict(open=kind if s != "Clear" else None, covered=False)
               for s in ("Clear", "Rain", "Thunder")}
        rest = {"Clear/12002": False, "Rain/12002": True, "Rain/6000": False, "Thunder/6000": True}
        expect(row, f"climate/{key}", seed=79, sky=sky, rest=rest)
        if generator.endswith("Wilderness"):
            other = rows[f"{generator.removesuffix('Wilderness')}/{name}"]
            expect(row, f"climate/{key}", x=other["x"], z=other["z"])
    clocks = cases.get("climate_clock", {})
    require("climate_clock", clocks.keys(), ("Nether", "End", "Uplands"))
    for name, row in clocks.items():
        rains = name == "Uplands"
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
               afterburn=0 if rain else 19, fire=160, lava=300, basin=3 if rain else 2)

    pens = cases.get("climate_pen", {})
    require("climate_pen", pens.keys(), ("/".join(keys) for keys in product(
        fires, ("Chicken", "Cow", "Calf", "Pig"), ("true", "false"))))
    for key, row in pens.items():
        rain = fires[key.rsplit("/", 2)[0]]["local"] == "Rain"
        expect(row, f"climate_pen/{key}", burning=not rain, health=4 if rain else 3)
