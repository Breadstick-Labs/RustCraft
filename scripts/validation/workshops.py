"""Independent checks for shared station inputs, contents and rewards."""
from itertools import product

from checks import expect, require


def validate_furnace_credit(cases):
    # Compare a full batch of twenty against the recipe keys independently.
    batches = dict(zip("4 12 14 15 16 17 21 56 73 81 319 337 349 363 365".split(),
                       (2, 2, 20, 14, 2, 3, 4, 20, 14, 20, 7, 6, 7, 7, 7), strict=True))
    batches.update(dict.fromkeys(("151", "152", "153"), 3))
    batches["82:0"] = 7
    batches.update({"411:0": 7, "423:0": 7})
    # Nonstackable gear recycles to one nugget and earns 0.1 XP per item.
    equipment = ["417:0", "418:0", "513:0", "722", "761", "762", "763", "764"]
    equipment.extend(map(str, [256, 257, 258, 267, 283, 284, 285, 286, 292, 294,
                               *range(302, 310), *range(314, 318)]))
    for group in (range(526, 529), range(535, 538), range(725, 729)):
        equipment.extend(f"{item}:0" for item in group)
    batches.update(dict.fromkeys(equipment, 2))
    batches.update(dict.fromkeys(("218:0", "218:1", "604:0"), 14))
    batches["516:0"] = 7
    batches.update({"659:0": 7, "4279:0": 2, "4281:0": 2})
    batches.update({"645:0": 20, "646:0": 14, "650:0": 2, "653:0": 2, "4232:0": 3})
    # Debris, six deep ores and Nether gold, in material order.
    batches.update({f"{i}:0": total for i, total in
                    enumerate((40, 2, 20, 20, 14, 4, 14, 20), 4103)})
    batches.update({"142:0": 20, "143:0": 20})
    batches.update({f"{i}:0": 2 for i in (1, 24, 87, 98, 112)})
    batches.update({f"159:{meta}": 2 for meta in range(16)})
    batches["162:5"] = 4
    batches.update({key: 2 for key in "162:0 163:0 163:1 167:1 167:3 167:4 174:0 174:6".split()})
    batches.update(dict.fromkeys(("18", "193:0", "194:0"), 2))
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
        merge = key in ("quick", "spread", "right")
        # Charcoal accepts ten species in four groups. Twelve ordinary
        # leaves share one litter recipe. Equipment cannot stack.
        inputs = len(batches) + 4 * 9 + 11
        pairs = inputs * inputs
        kept = inputs - len(equipment) if merge else inputs + 4 * 10 * 9 + 12 * 11
        expect(row, f"smelt_swap/{key}", pairs=pairs, prior_ticks=199,
               rejected=pairs - kept if merge else 0, kept=kept,
               reset=0 if merge else pairs - kept)


def flask_doses(cases, item):
    # Records from before lingering bottles were introduced contain only
    # measured doses. New pulls and drinks use the live formulation.
    flasks = {k: v["dose"] for k, v in cases["bottle"].items()} if item == 373 else {}
    for key, row in cases.get("elixir", {}).items():
        source, token = key.split("/")
        if int(source) == item:
            flasks[token] = next(iter(row["live"]), None)
    return flasks


def validate_stand(cases):
    """Check five physical slots, mixed-stone crafts and the paid batch boundary."""
    def trials(group, keys):
        rows = cases.get(group, {})
        require(group, rows.keys(), keys)
        return rows.items()

    bases = {4: 0, 167: 1, 174: 3}
    combinations = ("-".join(map(str, ids)) for ids in product(bases, repeat=3))
    for key, row in trials("stand_recipe", combinations):
        ids = map(int, key.split("-"))
        expect(row, f"stand_recipe/{key}", materials=[[i, bases[i]] for i in ids],
               collected=dict(id=379, meta=0, count=1), remaining=0)

    for key, row in trials("stand_wells", map(str, range(8))):
        mask = int(key)
        signal = (0, 3, 6, 9)[mask.bit_count()]
        expect(row, f"stand_wells/{key}", id=117, light=1, mask=mask, signal=signal,
               pick=379, saved=True, viewers=2, advanced=True)

    positions = (f"{x}/{z}/{mask}" for x, z in [(-12, 4), (4, -12)] for mask in range(8))
    for key, row in trials("stand_map", positions):
        expect(row, f"stand_map/{key}", id=1, ink=117, rgb=[167, 167, 167], saved=True)

    gestures = "primary secondary move sweep quick creative".split()
    for key, row in trials("stand_glass", gestures):
        expect(row, f"stand_glass/{key}", slots=[[373, 1], [374, 1], [374, 1]],
               left=13 if key == "creative" else 10, awarded=False)

    batches = (f"{n}/{i}" for n in range(1, 4) for i in range(1, 21))
    for key, row in trials("stand_charge", batches):
        wells, batch = map(int, key.split("/"))
        expect(row, f"stand_charge/{key}", charges=20 - batch, left=21 - batch,
               output=[16] * wells + [None] * (3 - wells), remaining=0, powder=None)

    # Comparator fullness is the sum of each item's fraction of its own
    # maximum stack, averaged over five physical slots. Paid charges do
    # not occupy a slot. Exercise all representable totals and both limits.
    for key, row in trials("stand_signal", map(str, range(321))):
        units = int(key)
        signal = 0 if units == 0 else 1 + (units * 14) // 320
        expect(row, f"stand_signal/{key}", clear=signal, stored=signal, saved=signal,
               potions=min(3, units // 64), reagent=units % 64 if units < 256 else 64,
               fuel=max(0, units - 256))


def validate_brewing_visits(cases):
    edits = "extra swap remove reagent restore_bottle restore_reagent".split()
    require("brew_edit", cases.get("brew_edit", {}).keys(),
            (f"{key}/{gesture}" for key in cases["brew"] for gesture in edits))

    gestures = "click quick forward reverse number internal full".split()
    for group, item in [("brew_pickup", 373), ("mist_pickup", 580)]:
        flasks = flask_doses(cases, item)
        rows = cases.get(group, {})
        require(group, rows.keys(), (f"{key}/{gesture}" for key in flasks for gesture in gestures))
        for key, row in rows.items():
            meta, op = key.split("/")
            owned = op not in ("internal", "full")
            has_effect = flasks[meta] is not None
            expect(row, f"{group}/{key}", owned=int(owned), awarded=owned and has_effect,
                   observer=False, local_brewery=owned, bystander=False)

    # A last-tick atomic exchange can continue. An empty slot followed by
    # refilling it is two gestures and interrupts the timer.
    alternates = {}
    for facts in cases["brew"].values():
        alternates.setdefault(facts["ingredient"], set()).add(facts["input"])
    for key, row in cases["brew_edit"].items():
        source, ingredient, op = key.split("/")
        initial = int(source)
        reagent = int(ingredient)
        output = cases["brew"][f"{source}/{ingredient}"]["output"]
        replacement = row["replacement"]
        choices = alternates[reagent] - {initial}
        if type(replacement) is not int or replacement not in (choices or {initial}):
            raise ValueError(f"brew_edit/{key} invalid replacement")
        other = cases["brew"][f"{replacement}/{ingredient}"]["output"]
        continued = op in ("extra", "swap")
        left = None if continued else reagent
        if op == "reagent":
            left = 331 if reagent == 348 else 348
        first = dict(extra=output, swap=other, remove=None, reagent=initial,
                     restore_bottle=replacement, restore_reagent=initial)[op]
        expect(row, f"brew_edit/{key}", bottles=[first, None, other if op == "extra" else None],
               ingredient=left, viewers=2, immediate=int(continued), remaining=0)


def validate_bottle_use(cases):
    validate_use(cases.get("bottle_use", {}), "bottle_use", 373, flask_doses(cases, 373))
    validate_use(cases.get("mist_use", {}), "mist_use", 580, flask_doses(cases, 580))


def validate_use(rows, group, item, flasks):
    require(group, rows.keys(),
            (f"{mode}/{meta}" for mode in ("Survival", "Hardcore", "Creative")
             for meta in flasks))
    for key, row in rows.items():
        mode, token = key.split("/")
        meta = int(token)
        splash = item == 580 or bool(meta & 0x4000)
        creative = mode == "Creative"
        dose = flasks[token]
        expected_health = 14
        if not splash and dose:
            if dose["effect"] == "Healing":
                expected_health = min(20, expected_health + (4 << dose["amplifier"]))
            elif dose["effect"] == "Harming" and not creative:
                expected_health -= 6 << dose["amplifier"]
        held = [item, meta] if creative else None if splash else [374, 0]
        cues = [] if splash else [[8, "Sip"], [16, "Sip"], [24, "Sip"], [32, "Gulp"]]
        expect(row, f"{group}/{key}", meta=meta, mode=mode, held=held, sounds=cues,
               cutoffs=[16] * len(cues), replays=36 if splash else 1188,
               health=expected_health, thrown=int(splash), ticks=0 if splash else 32,
               cancelled=0 if splash else 31, finished=0 if splash else 2)


def validate_generated_chests(cases):
    sources = {"Dungeon": 4, "Mine": 4, "Stronghold": 4}
    require("site_source", cases.get("site_source", {}).keys(),
            (f"{gen}/{kind}" for gen in ("Launch", "Millwater", "Riverbanks", "Uplands", "EmeraldHighlands",
                                         "MasonVillages", "Woodlands", "Quarry", "Bamboo") for kind in sources))
    for key, row in cases["site_source"].items():
        expect(row, f"site_source/{key}", floors=4, preserved=True, stacks=sources[key.split("/")[1]])
    require("site_pair", cases.get("site_pair", {}).keys(),
            (f"{kind}/{side}/{click}" for kind in sources for side in "west east north south".split()
             for click in ("site", "placed")))
    for key, row in cases["site_pair"].items():
        offset = 27 if key.split("/")[1] in ("west", "north") else 0
        expect(row, f"site_pair/{key}", slots=54, remaining=27, offset=offset)
    # Removal uses TALL_SITES. Its below-zero mine has one more stack
    # than the original gallery in the nine site_source fixtures.
    removal = {"Dungeon": 4, "Mine": 5, "Stronghold": 4}
    require("site_removal", cases.get("site_removal", {}).keys(),
            (f"{kind}/{action}/{state}" for kind in removal for action in ("mine", "world")
             for state in ("sealed", "partial", "empty", "replacement")))
    # The TNT control blows up an empty replacement on the same TALL_SITES
    # terrain. Include the chest block and the eligible rubble, separate from
    # the original inventory. Mining releases just the chest alongside it.
    crater = {"Dungeon": 3, "Mine": 7, "Stronghold": 8}
    for key, row in cases["site_removal"].items():
        kind, action, state = key.split("/")
        loose = {"sealed": removal[kind], "partial": removal[kind] - 1}.get(state, 0)
        terrain = 1 if action == "mine" else crater[kind]
        expect(row, f"site_removal/{key}", spilled=loose, drops=loose + terrain, replacement=0)
    overlaps = {"floor": (15901, 27), "overwrite": (17451, 27), "corridor": (98, 0),
                "north": (17884, 54), "south": (17884, 54)}
    require("site_overlap", cases.get("site_overlap", {}).keys(), overlaps.keys())
    for key, (seed, slots) in overlaps.items():
        expect(cases["site_overlap"][key], f"site_overlap/{key}", seed=seed, slots=slots)


def validate_craft_gestures(cases):
    actions = ("quick", "cursor", "drag", "number", "click", "secondary")
    layouts = ("full", "short", "split", "double")
    rows = cases.get("craft_gesture", {})
    require("craft_gesture", rows.keys(),
            (f"{panel}/{action}/{room}" for panel in ("pack", "table")
             for action in actions for room in layouts))
    for key, row in rows.items():
        _, action, room = key.split("/")
        # Four planks must fit together. A direct destination cannot spill
        # into another stack. Only quick move repeats the recipe.
        made = 0
        if room == "split" and action in ("quick", "click", "secondary"):
            made = 4
        if room == "double":
            made = 8 if action == "quick" else 4
        expect(row, f"craft_gesture/{key}", made=made, logs=3 - made // 4, recovered=made)


def validate_wharf(cases):
    # Encode only the two variable slots. Every other slot contains stone.
    def item(number, count=1):
        return dict(id=number, meta=0, count=count)

    stone = item(1)
    one, pair, spare = (item(124, n) for n in (1, 2, 3))
    loaf, loaves, almost, room, full = (item(297, n) for n in (1, 2, 63, 62, 64))
    visits = {
        "last": ([pair, stone], [loaves, stone], "Sold"),
        "split": ([one, one], [one, one], "NeedReeds"),
        "merge": ([spare, room], [one, full], "Sold"),
        "overflow": ([pair, almost], [loaf, full], "Sold"),
        "partial": ([spare, almost], [spare, almost], "Full"),
        "full": ([spare, stone], [spare, stone], "Full"),
        "free": ([spare, None], [one, loaves], "Sold"),
        "creative": ([pair, None], [pair, None], None),
        "spare_desk": ([pair, None], [pair, None], "WrongDesk"),
        "blocked": ([pair, None], [pair, None], None),
        "sheep": ([pair, None], [one, None], None),
    }
    samples = cases.get("wharf", {})
    require("wharf", samples.keys(), visits.keys())
    for key, (before, after, notice) in visits.items():
        sold = notice == "Sold"
        hit = [26, 67, -1] if key == "blocked" else [27 if key == "spare_desk" else 26, 66, -2]
        expect(samples[key], f"wharf/{key}", before=before, after=after, hit=hit, notice=notice,
               stock=int(not sold), buyer=7 if sold else None, fed=key == "sheep", clue=sold,
               mode="Creative" if key == "creative" else "Survival")
