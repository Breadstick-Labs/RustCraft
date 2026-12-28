"""Check the boundaries between animal contact, age, egg laying and food drops."""
from itertools import product

from checks import expect, require


def validate_cures(cases):
    rows = cases.get("villager_cure", {})
    regions = "Plains Desert Jungle Savanna Snowy Swamp Taiga"
    forms = ("Child Unemployed Nitwit Armorer Butcher Cartographer Cleric Farmer Fisherman "
             "Fletcher Leatherworker Librarian Mason Shepherd Toolsmith Weaponsmith")
    require("villager_cure", rows.keys(),
            (f"{region}/{form}" for region, form in product(regions.split(), forms.split())))
    for key, row in rows.items():
        region, form = key.split("/")
        child = form == "Child"
        identity = [region, "Unemployed" if child else form]
        expect(row, f"villager_cure/{key}", infected=identity, recovered=identity,
               young=[child, child], eggs=[27, 120], health=20, credited=True)


def validate_water(cases):
    rows = cases.get("poultry_water", {})
    birds = ("Chicken", "Chick")
    sites = ("bank", "pool", "above", "fall", "fall_lip", "above_fall", "stream", "trickle", "above_trickle",
             "edge", "wing", "clear", "empty", "low", "level", "mid", "full", "rim")
    require("poultry_water", rows.keys(), ("/".join(p) for p in product(
        birds, sites, ("19", "20"), ("true", "false"))))
    levels = {"empty": 0, "low": 0, "level": 1, "mid": 1, "full": 2, "rim": 3}
    for key, row in rows.items():
        bird, site, tick, _ = key.split("/")
        adult = bird == "Chicken"
        wet = site in ("pool", "fall", "fall_lip", "stream", "trickle", "edge", "low", "mid", "full")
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


# The base quantity and extra units are separate rolls. The outer
# outcomes of a nonzero bonus have half the weight of inner outcomes.
SAMPLES = 65536
BONUS = ((1,), (1, 1), (1, 2, 1), (1, 2, 2, 1))


def _quantity(label, counts, base, bonus):
    if (not isinstance(counts, list) or len(counts) != 7
            or any(type(n) is not int or n < 0 for n in counts) or sum(counts) != SAMPLES):
        raise ValueError(f"{label} needs one count for each quantity and all {SAMPLES} trials")
    total = len(base) * sum(bonus)
    for amount, observed in enumerate(counts):
        weight = sum(bonus[amount - n] for n in base if 0 <= amount - n < len(bonus))
        # Six binomial standard deviations. Impossible or guaranteed
        # outcomes have zero variance and must match exactly.
        residual = observed * total - SAMPLES * weight
        if residual**2 > 36 * SAMPLES * weight * (total - weight):
            raise ValueError(f"{label} quantity {amount} observed {observed} of {SAMPLES}, expected {weight}/{total}")


def validate_yields(cases):
    rows = cases.get("farm_yield", {})
    products = {"Chicken": (93, 365, 288), "Cow": (92, 363, 334),
                "Mooshroom": (96, 363, 334), "Pig": (90, 319, None)}
    require("farm_yield", rows.keys(), (f"{kind}/{i}/{form}" for kind, i, form in product(
        products, range(4), ("raw", "cooked"))))
    for key, row in rows.items():
        kind, i, form = key.split("/")
        label = "farm_yield/" + key
        entity, raw, byproduct = products[kind]
        bonus = BONUS[int(i)]
        expect(row, label, entity=entity, samples=SAMPLES, item=raw + (form == "cooked"))
        _quantity(label, row.get("counts"), (1,) if kind == "Chicken" else (1, 2, 3), bonus)
        if byproduct is None:
            expect(row, label, extra=None)
        else:
            extra = row.get("extra")
            if not isinstance(extra, dict):
                raise ValueError(f"{label} missing byproduct")
            expect(extra, label + "/extra", item=byproduct)
            _quantity(label + "/extra", extra.get("counts"), (0, 1, 2), bonus)
        if form == "cooked":
            ordinary = rows[f"{kind}/{i}/raw"]
            expect(row, label, counts=ordinary.get("counts"), extra=ordinary.get("extra"))


def validate_squid_ink(cases):
    # Ordinary combat must award the same raw material as the seeded trials.
    expect(cases.get("loot", {}).get("Squid", {}), "loot/Squid", entity=94, samples=256,
           items=[601], bounds={"351": [0, 0], "601": [1, 3]}, offspring=[0, 0])
    rows = cases.get("squid_ink", {})
    require("squid_ink", rows.keys(), map(str, range(4)))
    for key, row in rows.items():
        label = f"squid_ink/{key}"
        expect(row, label, entity=94, samples=SAMPLES, item=601)
        _quantity(label, row.get("counts"), (1, 2, 3), BONUS[int(key)])
