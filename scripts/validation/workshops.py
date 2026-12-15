"""Independent checks for shared station inputs, contents and rewards."""
from checks import expect, require


def validate_furnace_credit(cases):
    # Compare a full batch of twenty against the recipe keys independently.
    batches = dict(zip("4 12 14 15 16 17 21 56 73 81 319 337 349 363 365".split(),
                       (2, 2, 20, 14, 2, 3, 4, 20, 14, 20, 7, 6, 7, 7, 7), strict=True))
    require("smelt_xp", cases.get("smelt_xp", {}).keys(), batches.keys())
    require("smelting XP products", batches.keys(), cases["smelt"].keys())
    for key, total in batches.items():
        first = 7 * total // 20
        expect(cases["smelt_xp"][key], f"smelt_xp/{key}", output=cases["smelt"][key]["output"],
               items=20, ticks=4000, first_items=7, second_items=13, first_xp=first,
               second_xp=total - first, total_xp=total)
    require("smelt_take", cases.get("smelt_take", {}).keys(),
            (f"{action}/{room}" for action in "left right quick take drag key".split()
             for room in (0, 1, 9, 64)))
    for key, row in cases["smelt_take"].items():
        taken = min(9, int(key.split("/")[1]))
        expect(row, f"smelt_take/{key}", taken=taken, taken_xp=taken, spilled=9 - taken,
               break_xp=9 - taken, orbs=int(taken != 9))
    require("smelt_swap", cases.get("smelt_swap", {}).keys(), "left right drag key quick spread".split())
    for key, row in cases["smelt_swap"].items():
        merge = key in ("quick", "spread")
        expect(row, f"smelt_swap/{key}", pairs=289, prior_ticks=199, rejected=272 if merge else 0,
               kept=17 if merge else 23, reset=0 if merge else 266)
