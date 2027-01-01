"""Java durability checks independent of the game's catalog and build script."""
from math import perm
from urllib.parse import urlsplit

from checks import expect, require


def budgets():
    # Sword, shovel, pickaxe, axe and hoe each use their material's budget.
    result = {}
    for points, tools in (
        (59, (268, 269, 270, 271, 290)),
        (131, (272, 273, 274, 275, 291)),
        (190, (761, 763, 762, 764, 722)),
        (250, (267, 256, 257, 258, 292)),
        (1561, (276, 277, 278, 279, 293)),
        (32, (283, 284, 285, 286, 294)),
        (2031, (663, 664, 665, 666, 667)),
    ):
        result.update((str(i), points) for i in tools)
    for material, factor in enumerate((5, 15, 15, 33, 7)):
        for slot, base in enumerate((11, 16, 15, 13)):
            result[str(298 + 4 * material + slot)] = base * factor
    result.update({"259": 64, "261": 384, "346": 64, "359": 238, "588": 275, "643": 25, "707": 100})
    result.update({"531": 250, "532": 465})
    for item, points in enumerate((59, 131, 190, 250, 32, 1561, 2031), start=533):
        result[str(item)] = points
    for slot, base in enumerate((11, 16, 15, 13)):
        result[str(668 + slot)] = base * 37
        result[str(725 + slot)] = base * 11
    result.update({"678": 500, "679": 64, "700": 336, "703": 64, "842": 432})
    return result


def validate(cases):
    targets = budgets()
    durable = [key for key, facts in cases["item"].items() if facts["durability"]]
    require("durable items", durable, targets.keys())
    require("wear", cases["wear"].keys(), targets.keys())
    for key, points in targets.items():
        expect(cases["item"][key], f"item/{key}", durability=points, limit=1)
        # Combine the last one and two points in either order. Round down
        # the five percent bonus before subtracting it from maximum damage.
        expect(cases["wear"][key], f"wear/{key}", points_to_break=points,
               repaired_damage=points - 3 - (points * 5 // 100),
               layouts=perm(9, 2), personal=perm(4, 2))


def validate_registry(items, definitions, equipment):
    """Show what was actually compiled and detect a dropped or swapped field."""
    require("equipment", [p["id"] for p in equipment], budgets().keys())
    for record in definitions:
        key = record["id"]
        expect(items[key], f"item/{key}", block_key=record["block_key"] or None,
               item_key=record.get("item_key", record.get("item_key_at_metadata_zero")) or None)
    for row in equipment:
        key = row["id"]
        profile = {field: int(value) for field, value in row.items() if field not in ("id", "kind")}
        expect(items[key]["equipment"], f"item/{key}/equipment", kind=row["kind"], **profile)


def check_sources(checks):
    for row in checks:
        if row.get("group") != "wear" or (row["field"], row["basis"]) != ("points_to_break", "Page property"):
            continue
        # Preserve the raw difference in the report. Only this revision
        # conflicts with both the Sword and Durability material tables.
        source = urlsplit(row["url"])
        if (row["case"] == "272" and row["expected"] == 130 and row["observed"] == 131
                and source.scheme == "https" and source.hostname and not source.fragment
                and source.path == "/w/Stone_Sword" and source.query == "oldid=3773826"
                and row["status"] == "different"):
            row["reason"] = ("The infobox lists 130. The Java tables for Sword (3901809) "
                             "and Durability (3876857) both specify 131 uses for stone.")
        elif row["status"] != "match":
            raise ValueError(f"Review durability for item {row['case']} against {row['url']}")
