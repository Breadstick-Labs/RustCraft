"""Check the boundaries between animal contact, age, egg laying and food drops."""
from itertools import product

from checks import expect, require


def validate_water(cases):
    rows = cases.get("poultry_water", {})
    birds = ("Chicken", "Chick")
    sites = ("bank", "pool", "above", "fall", "stream", "trickle", "above_trickle", "edge", "wing", "clear",
             "empty", "low", "level", "mid", "full", "rim")
    require("poultry_water", rows.keys(), ("/".join(p) for p in product(
        birds, sites, ("19", "20"), ("true", "false"))))
    levels = {"empty": 0, "low": 0, "level": 1, "mid": 1, "full": 2, "rim": 3}
    for key, row in rows.items():
        bird, site, tick, _ = key.split("/")
        adult = bird == "Chicken"
        wet = site in ("pool", "fall", "stream", "trickle", "edge", "low", "mid", "full")
        if site == "wing":
            # Center 0.19 blocks outside the cell. The adult extends 0.20, the chick 0.18.
            wet = adult
        expect(row, f"poultry_water/{key}", level=levels.get(site), burning=not wet,
               health=3 if tick == "20" and not wet else 4, raw=int(wet and adult), cooked=int(not wet and adult))


def validate_age(cases):
    rows = cases.get("poultry_age", {})
    ages = {"early": 23999, "birthday": 24000, "laying": 24001}
    require("poultry_age", rows.keys(), ("/".join(p) for p in product(ages, ("1", "2"), ("true", "false"))))
    for key, row in rows.items():
        phase, health, wet = key.split("/")
        hp = int(health) - int(wet == "false")
        adult = hp > 0 and phase != "early"
        label = f"poultry_age/{key}"
        expect(row, label, age=ages[phase], health=hp, adult=adult, eggs=int(adult and phase == "laying"),
               cooked=int(not hp and phase == "laying"))
        if adult and phase == "birthday":
            wait = row.get("wait")
            if type(wait) is not int or not 5999 <= wait <= 11999:
                raise ValueError(f"{label} first egg clock out of bounds")
        else:
            expect(row, label, wait=0 if hp else None)
