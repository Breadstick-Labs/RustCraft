"""Cross-check interactions between the player, other occupants and the world."""
from itertools import product

from checks import expect, require


def validate_ranch(cases):
    modes = ("Creative", "Survival")
    dyes = cases.get("ranch_dye", {})
    require("ranch_dye", dyes.keys(), (f"{mode}/{i}" for mode, i in product(modes, range(16))))
    for key, row in dyes.items():
        mode, dye = key.split("/")
        dye = int(dye)
        wear = int(mode == "Survival")
        wool = dict(id=35, count=(2, 1, 3)[dye % 3], meta=15 - dye)
        expect(row, f"ranch_dye/{key}", item=721 if dye == 15 else 351, dye=dye, fleece=31 - dye, wool=wool,
               tool=359, wear=wear, damage=236+wear, dye_uses=1, shear_uses=1)

    containers = cases.get("ranch_container", {})
    sources = ("Cow/325/1", "Goat/325/1", "Mooshroom/325/1", "Mooshroom/281/1", "Mooshroom/281/2")
    location = {"belt": 0, "bag": 9, "full": None}
    require("ranch_container", containers.keys(),
            ("/".join(parts) for parts in product(sources, modes, location)))
    for key, row in containers.items():
        _, item, count, mode, space = key.split("/")
        item, count = int(item), int(count)
        filled = dict(id=335 if item == 325 else 282, count=1, meta=0)
        remaining = count - int(mode == "Survival")
        hand = dict(id=item, count=remaining, meta=0) if remaining else filled
        slot = location[space] if remaining else 5
        expect(row, f"ranch_container/{key}", item=item, uses=1, product=filled["id"],
               slot=slot, hand=hand, drops=[filled] if slot is None and mode == "Survival" else [],
               sound="FillMilk" if item == 325 else "FillBowl")


def validate_farm_pairs(cases):
    feeds = ("Cow/296", "Mooshroom/296", "Pig/659", "Pig/685", "Pig/585", "Sheep/124", "Sheep/296",
             "Chicken/295", "Chicken/361", "Chicken/362", "Chicken/684", "Chicken/687", "Chicken/688")
    modes = ("Survival", "Creative", "Hardcore")
    rows = cases.get("farm_pair", {})
    require("farm_pair", rows.keys(),
            ("/".join(parts) for parts in product(feeds, modes, ("lane", "gate"))))
    for key, row in rows.items():
        _, item, mode, _ = key.split("/")
        hand = dict(id=int(item), count=3 if mode == "Creative" else 1,
                    meta={"elixir_item": 0} if item == "585" else (
                        {"material": 0} if int(item) in (659, 684, 685, 687, 688) else 0))
        expect(row, f"farm_pair/{key}", separated=True, hand=hand, parents=2, young=1)


def validate_bed_placement(cases):
    rows = cases.get("bed_placement", {})
    offsets = dict(north=(0, -1), east=(1, 0), south=(0, 1), west=(-1, 0))
    modes = ("Survival", "Hardcore", "Creative")
    require("bed_placement", rows.keys(),
            ("/".join(parts) for parts in product(offsets, modes, ("26", "355"), ("ledge", "occupied"))))
    for key, row in rows.items():
        direction, mode, item, _ = key.split("/")
        dx, dz = offsets[direction]
        foot = [2 * dx, 116, 2 * dz]
        expect(row, f"bed_placement/{key}", material=26, item=int(item), uses=1,
               refusal="BedSite", low="AimBed", remaining=int(mode == "Creative"),
               floor=[2 * dx, 115, 2 * dz], mattress=foot, placed=foot,
               checkpoint=[3 * dx, 116, 3 * dz], resting=True)


def validate_body_paths(cases):
    rows = cases.get("body_path", {})
    young = {"Chicken", "Sheep", "Pig", "Mooshroom", "Cow", "Wolf", "Slime", "MagmaCube", "Horse", "GlowSquid", "Bee",
             "HappyGhast", "Frog", "Sniffer", "Turtle"}
    adults = set(cases["health"])
    require("body_path", rows.keys(),
            [name + "/adult" for name in adults] + [name + "/young" for name in young])
    short = {"Chicken", "Pig", "Wolf", "Squid", "Spider", "CaveSpider", "Silverfish"}
    short.update(("Cod", "Salmon", "Pufferfish", "TropicalFish", "GlowSquid", "Bee", "Frog", "Turtle"))
    # A closed shulker fills its block. It fits under a one-block ceiling,
    # but the offset side passage catches the edge of its full-width shell.
    short.add("Shulker")
    wide = {"Cow", "Mooshroom", "Pig", "Sheep", "SnowGolem", "Squid", "Ghast", "Spider", "CaveSpider", "Slime", "MagmaCube", "Horse", "GlowSquid", "Turtle", "HappyGhast", "Sniffer", "Shulker"}
    for key, row in rows.items():
        kind, form = key.split("/")
        # A foal still needs more than one full block of headroom and shoulder clearance.
        small = form == "young" and kind != "Horse"
        broad = kind in ({"Horse", "Sniffer", "HappyGhast"} if form == "young" else wide)
        expect(row, f"body_path/{key}", open=[True, True], water=[True, True],
               wall=[False, False], fence=[False, False], one_high=[small or kind in short]*2,
               two_high=[key not in {"Enderman/adult", "Ghast/adult", "HappyGhast/adult"}]*2, side=[not broad]*2)


def validate_tree_space(cases):
    rows = cases.get("tree_space", {})
    require("tree_space", rows.keys(), ("6:0", "6:1", "6:2"))
    for key, row in rows.items():
        variant = int(key.split(":")[1])
        expect(row, f"tree_space/{key}", item=6, variant=variant, rejected=3, used=1,
               trunk=17, wood=variant)


def validate_direct_meals(cases):
    targets = ["state/" + k for k in cases["state"]] + ["body/" + k for k in cases["body_path"]]
    targets += [f"body/{k}/equipped" for k in ("Sheep", "Pig", "Wolf")]
    servings = {f"{k}:0": [r["food_gain"], r["container"], 1] for k, r in cases["food"].items()}
    servings["335:0"] = [0, 325, 1]
    servings["620:0"] = [6, 374, 1]
    servings["677:0"] = [0, None, 1]
    servings["682:0"] = [6, 281, 1]
    for meta in cases["bottle"]:
        if not int(meta) & 0x4000:
            servings["373:" + meta] = [0, 374, 1]
    for key, facts in cases.get("elixir", {}).items():
        if facts["form"] == "Drink":
            servings[key.replace("/", ":")] = [0, 374, 1]
    if "elixir" in cases:
        saved = cases.get("serving_stack", {})
        require("serving_stack", saved.keys(), servings.keys())
        for key in servings:
            item, meta = map(int, key.split(":"))
            if item in (199, 411, 412, 413, 423, 424, 620, 650, 656, 657, 659, 660, 661, 677, 682, 685, 686, 701, 720):
                meta = dict(material=meta)
            elif 515 <= item <= 518 or (item == 373 and meta in (8205, 8269)):
                meta = dict(aquatic_item=meta)
            elif item in (584, 585) or (item == 373 and meta >> 12 == 1):
                meta = dict(elixir_item=meta)
            expect(saved[key], f"serving_stack/{key}", id=item, meta=meta, count=1)
    rows = cases.get("direct_meal", {})
    require("direct_meal", rows.keys(), targets)
    for key, row in rows.items():
        label = f"direct_meal/{key}"
        expect(row, label, cancelled=len(servings), completed=len(servings))
        actual = row.get("servings", {})
        require(label, actual.keys(), servings.keys())
        for stack, result in servings.items():
            expect(actual, label, **{stack: result})


def validate_return(cases):
    rows = cases.get("return_spawn", {})
    require("return_spawn", rows.keys(), ("Uplands", "UplandsWilderness", "EmeraldHighlands",
                                          "EmeraldHighlandsWilderness", "MasonVillages",
                                          "Woodlands", "WoodlandsWilderness", "Quarry", "QuarryWilderness", "Bamboo", "BambooWilderness",
                                          "LushCaves", "LushCavesWilderness", "Reefs", "ReefsWilderness", "Apiaries", "ApiariesWilderness"))
    for key, row in rows.items():
        expect(row, f"return_spawn/{key}", missing_bed=[6, 119, 0], origin=[0, 119, 0],
               spawn=[-0.5, 119, 0.5], station_item=264, held=388)
    throws = cases.get("return_throw", {})
    require("return_throw", throws.keys(), ["same-layer", "new-visit"])
    for key, row in throws.items():
        resumed = key == "same-layer"
        expect(row, f"return_throw/{key}", teleport=[8.5, 116, 0.5] if resumed else None,
               health=15 if resumed else 20, pending=resumed, other_owner=8,
               other_arrival=[8.5, 116, 0.5], egg_owner=7)


def validate_cart_focus(cases):
    rows = cases.get("cart_focus", {})
    require("cart_focus", rows.keys(), (f"{mode}/{block}" for mode, block in product(
        ("Survival", "Creative"), (23, 54, 58, 61, 84, 116))))
    for key, facts in rows.items():
        expect(facts, f"cart_focus/{key}", hand=2,
               stored=[264, 0, 2], spills=[], receiver=dict(id=264, meta=0, count=2))


def validate_cart_meals(cases):
    rows = cases.get("cart_meal", {})
    consumables = (366, 335, 373)
    feeds = (295, 361, 362, 296, 124)
    require("cart_meal", rows.keys(),
            (f"{receiver}/{action}/{i}" for receiver in ("cart", "device")
             for action, items in (("direct", consumables), ("use", consumables + feeds))
             for i in items))
    for key, facts in rows.items():
        target, action, item = key.split("/")
        item = int(item)
        direct = action == "direct"
        held = {335: 325, 373: 374}.get(item) if direct else (item if target == "cart" else None)
        expect(facts, f"cart_meal/{key}", uses=int(direct),
               food=6 if direct and item == 366 else 0,
               cart=None,
               dispenser=[[[8, 116, 10], item, 0, 1]] if not direct and target == "device" else [],
               held=dict(id=held, count=1, meta=0) if held else None)


def validate_receipts(cases):
    goals = {"17:0": "mineWood", "17:1": "mineWood", "17:2": "mineWood", "264:0": "diamonds",
             "334:0": "killCow", "369:0": "blazeRod"}
    others = {"cart/334:0": dict(belt=2, drops=[], earned=True),
              "unpack/57:0": dict(cursor=9, made=9, before=False, earned=True),
              "furnace/264:0": dict(saved=[True, False], second=True, xp=[1, 2])}
    rows = cases.get("journal_receipt", {})
    require("journal_receipt", rows.keys(), [*others] + ["chest/" + key for key in goals])
    for key, facts in rows.items():
        label = f"journal_receipt/{key}"
        if key in others:
            expect(facts, label, **others[key])
        else:
            expect(facts, label, cursor=1, remaining=1, fresh=True, saved=[True, True],
                   goal=goals[key.split("/")[1]])


def validate_maps(cases):
    rows = cases.get("map", {})
    layers = {"Overworld": 65537, "Nether": 131073, "End": 196609}
    require("map", rows.keys(), (f"{kind}-{dest}" for kind, dest in
                                 product((*layers, "creative", "legacy"), layers)))
    for key, row in rows.items():
        source, dest = key.split("-")
        local = layers[dest]
        if source == "legacy":
            expect(row, key, old=1, bound=local, extra_sheet=False)
        elif source == "creative":
            expect(row, key, first=local, second=local + 1, first_pixel=1)
        else:
            expect(row, key, sheet=layers[source], local=local,
                   saved_pixel=12 if source == dest else 1, returned_pixel=1)


def validate_signs(cases):
    rows = cases.get("sign_edit", {})
    require("sign_edit", rows.keys(), (f"{kind}/{line}" for kind, line in
                                      product(("StandingSign", "WallSign"), range(4))))
    for key, row in rows.items():
        index = int(key.split("/")[1])
        lines = [""] * 4
        lines[index] = "β" * 15
        lines[(index + 1) % 4] = "海" * 15
        expect(row, key, kept="水"*15, neighbor="海"*15, saved=lines, closed=True, clean=True)


def validate_sign_dyes(cases):
    modes = ("Survival", "Hardcore", "Creative")
    mounts = ("Post", "Wall", "Parallel", "Converging", "Bracket")
    rows = cases.get("sign_dye", {})
    require("sign_dye", rows.keys(),
            (f"{mode}/{mount}/{side}/{dye}"
             for mode, mount, side, dye in product(modes, mounts, ("false", "true"), range(16))))
    for key, row in rows.items():
        mode, _, face, dye = key.split("/")
        back = face == "true"
        # The front was left red when the player walked around.
        dyes = [1, int(dye)] if back else [int(dye), 0]
        lines = [("B" if back else "F") + str(n) for n in range(1, 5)]
        expect(row, f"sign_dye/{key}", dyes=dyes, hand=2 if mode == "Creative" else 1,
               uses=1, rows=lines, wet=True)


def validate_boards(cases):
    mounts = ((63, "Post", 1), (68, "Wall", 4), (212, "Parallel", 1),
              (212, "Converging", 1), (213, "Bracket", 4))
    poses = cases.get("sign_pose", {})
    boards = {k: s for k, s in cases["state"].items() if s["material"] in (63, 68, 212, 213)}
    require("sign_pose", poses.keys(), boards.keys())
    turns = "S Ssw Sw Wsw W Wnw Nw Nnw N Nne Ne Ene E Ese Se Sse".split()
    observed = []
    for key, state in boards.items():
        row = poses[key]
        label = f"sign_pose/{key}"
        material, variant = state["material"], state["variant"]
        if type(row["wet"]) is not bool or type(row["turn"]) is not int or type(variant) is not int:
            raise ValueError(f"{label} invalid pose")
        observed.append((material, variant, row["mount"], row["turn"], row["wet"]))
        suffix = state["name"].partition("Sign")[2]
        turn = turns.index(suffix) if suffix else 8 if material in (68, 213) else 0
        expect(row, label, turn=turn, wet=state["name"].startswith("Wet"))
        if material == 212:
            expect(row, label, mount="Converging" if "Tied" in state["name"] else "Parallel")
        hanging = material in (212, 213)
        fuel = 0 if variant in (10, 11) else 800 if hanging else 200
        expect(row, label, front="F"*10, back="B"*10,
               long=[0 if hanging else 15] * 2, fuel=fuel)
        meta = {"material": variant} if hanging or variant else 0
        pick = dict(id=600 if hanging else 323, meta=meta, count=1)
        expect(state, label, height=16 if material == 213 else 0, instrument="Bass",
               hardness=1, light=0, pick=pick)
        expect(cases["piston"][key], label, response="stop")
        expect(cases["harvest"][key], label, drops=[pick], tool=279, ticks=4)
    require("board rotations", observed,
            ((item, variant, mount, turn, wet) for item, mount, stride in mounts
             for variant, turn, wet in product(range(13), range(0, 16, stride), (False, True))))

    chains = {k: s for k, s in cases["state"].items() if s["material"] == 214}
    require("chain axes", (s["name"] for s in chains.values()),
            (f"{wet}IronChain{axis}" for wet, axis in product(("", "Wet"), ("", "X", "Z"))))
    for key, state in chains.items():
        label = f"chain/{key}"
        pick = dict(id=214, meta={"material": 0}, count=1)
        expect(state, label, variant=0, height=16 if state["name"].endswith("Chain") else 10,
               instrument="Harp", hardness=5, light=0, pick=pick)
        expect(cases["piston"][key], label, response="move")
        expect(cases["harvest"][key], label, drops=[pick], tool=278, ticks=19)


def validate_uses(cases):
    rows = cases.get("use_receipt", {})
    items = ["post/323", "wall/323", "picture/321", "saddle/329"]
    items += [f"record/{n}" for n in range(2256, 2279)]
    modes = ("Creative", "Survival", "Hardcore")
    require("use_receipt", rows.keys(), (f"{mode}/{key}" for mode, key in product(modes, items)))
    for key, row in rows.items():
        mode, _, item = key.split("/")
        expect(row, key, rejected=0, uses=1, saved=1, hand=int(item) if mode == "Creative" else None)


def validate_young_aim(cases):
    focus = {"Chicken": 295, "Cow": 296, "Pig": 585, "Sheep": 124, "Mooshroom": 296, "Wolf": 366}
    faces = cases.get("young_feed", {})
    require("young_feed", faces.keys(), focus.keys())
    for kind, row in faces.items():
        expect(row, kind, item=focus[kind], hint=kind, age=2400, used=1, spills=[], hand=1)

    modes = ("Survival", "Hardcore", "Creative")
    chicks = cases.get("chick_feed", {})
    dimensions = (modes, (295, 361, 362, 684, 687, 688), ("wall", "clear"), ("standing", "crouched"),
                  (-1, 0, 1), (12, 22, 30, 40, 48))
    require("chick_feed", chicks.keys(), ("/".join(map(str, parts)) for parts in product(*dimensions)))
    for key, row in chicks.items():
        mode, seed, sight, *_ = key.split("/")
        grew = sight == "clear"
        expect(row, key, item=int(seed), age=2400 if grew else 0, ready=False,
               used=int(grew), hand=2-int(grew and mode != "Creative"), spills=[])


def validate_catalog_edit(cases):
    kept = {"item": dict(id=264, count=1, meta=0), "empty": None,
            "variant": dict(id=17, count=1, meta=2), "count": dict(id=17, count=2, meta=0)}
    rows = cases.get("catalog_edit", {})
    require("catalog_edit", rows.keys(), (f"{pos}/{action}/{state}" for pos, action, state in
                                         product(range(9), ("return", "assign"), kept)))
    for key, row in rows.items():
        _, action, state = key.split("/")
        result = None if action == "return" else dict(id=1, count=64, meta=0)
        expect(row, key, kept=kept[state], result=result, cursor=dict(id=4, count=1, meta=0))


def validate_conduction(cases):
    sides = ("north", "east", "south", "west")
    ends = cases.get("wire_end", {})
    rear = ("through", "side_back", "capped")
    disconnected = ("weak", "glass", "reverse", "parallel", "corner", "raised",
                    "recess", "side_lock", "two_blocks")
    layouts = rear + disconnected + ("last_unit",)
    require("wire_end", ends.keys(), (f"{d}/{name}" for d, name in product(sides, layouts)))
    for key, row in ends.items():
        name = key.split("/")[1]
        # The switch is on for ticks 1 through 8. Repeaters add two ticks.
        power, start = (15, 3) if name in rear else (int(name == "last_unit"), 1)
        levels = [power if start <= tick < start+8 else 0 for tick in range(13)]
        expect(row, f"wire_end/{key}", levels=levels)

    branches = cases.get("wire_branch_load", {})
    events = {"Dispenser": [5, 16], "NoteBlock": [1, 12], "Repeater": []}
    require("wire_branch_load", branches.keys(), (f"{d}/{name}" for d, name in product(sides, events)))
    for key, row in branches.items():
        receiver = key.split("/")[1]
        delay = 2 if receiver == "Repeater" else 0
        levels = [15 if 1 <= t < 7 or 12 <= t < 18 else 0 for t in range(-delay, 23-delay)]
        expect(row, f"wire_branch_load/{key}", levels=levels, events=events[receiver])

    upper = cases.get("wire_upper", {})
    devices = ("Piston", "StickyPiston", "WoodDoor", "IronDoor")
    shapes = ("end", "parallel", "bend", "junction", "edit")
    require("wire_upper", upper.keys(), ("/".join(key) for key in product(sides, devices, shapes)))
    for key, row in upper.items():
        shape = key.split("/")[-1]
        levels = [0]*21
        if shape in ("end", "edit"):
            levels[1:16] = [15]*15
        if shape == "edit":
            levels[6:11] = [0]*5
        expect(row, f"wire_upper/{key}", levels=levels)

    floors = cases.get("wire_floor", {})
    supports = ("Stone", "Glass", "DoubleSlab", "Glowstone", "PistonHeadUp", "SoulSand")
    blocked = ("Cauldron", "CauldronFull", "Fence", "GlassPane", "Leaves", "LilyPad",
               "PistonHeadEast", "PlacedBirchLeaves", "Slab", "WoodenSlab")
    require("wire_floor", floors.keys(), supports + blocked)
    for key, row in floors.items():
        expect(row, f"wire_floor/{key}", placed=[key in supports]*2)


def validate_upper_dispenser(cases):
    rows = cases.get("dispenser_upper", {})
    layouts = ("wall", "overhead", "end", "parallel", "repeater", "outward")
    require("dispenser_upper", rows.keys(), ("/".join(p) for p in product(
        ("east", "west", "north", "south"), ("Air", "Glass", "Stone", "Slab"), layouts)))
    for key, row in rows.items():
        layout = key.split("/")[-1]
        start = {"wall": 1, "overhead": 1, "end": 1, "repeater": 3}.get(layout)
        levels = [0] * 24
        events = []
        if start:
            for t, item in ((start, 4), (start + 12, 5)):
                levels[t:t+6] = [15] * 6
                events.append([t+4, item])
        expect(row, f"dispenser_upper/{key}", levels=levels, events=events)


def validate_dispenser_saves(cases):
    rows = cases.get("dispenser_save", {})
    require("dispenser_save", rows.keys(), ("/".join(p) for p in product(
        ("east", "west", "north", "south"), ("Air", "Glass", "Stone", "Slab"),
        ("lever", "repeater", "dust"))))
    for key, row in rows.items():
        expect(row, f"dispenser_save/{key}", powered=8, delivered=12,
               saves=[[6, []], [11, []], [12, [[4, 1]]], [22, [[4, 1]]], [28, [[4, 1]]]],
               recovered=[[4, 1], [5, 1], [35, 1]])


def validate_surfaces(cases):
    floors = cases.get("floor_mount", {})
    upper = ("UpperSlab", "WetUpperSpruceSlab")
    doubles = ("DoubleSlab", "DoubleEndStoneBrickSlab")
    lower = ("Slab", "WetBirchSlab")
    full = ("Stone", "Glass", "Glowstone", "Ice", "SoulSand", "PistonHead",
            "PistonHeadUp") + doubles + upper
    rims = ("Cauldron", "CauldronOne", "CauldronTwo", "CauldronFull")
    posts = ("IronBars", "GlassPane", "Fence", "NetherFence", "FenceGate")
    blocked = lower + ("Leaves", "PlacedBirchLeaves", "WoodStairs", "Cactus", "LilyPad",
               "Farmland", "PistonHeadEast", "PistonHeadDown")
    parts = (27, 28, 66, 356, 70, 72, 331, 324, 330)
    require("floor_mount", floors.keys(),
            (f"{base}/{i}" for base, i in product(full + rims + posts + blocked, parts)))
    for key, row in floors.items():
        base, part = key.split("/")
        allowed = (base in full or base in rims and int(part) in (27, 28, 66, 356, 70, 72)
                   or base in posts and int(part) in (70, 72))
        expect(row, f"floor_mount/{key}", placed=allowed)

    mounts = cases.get("face_mount", {})
    directions = ("east", "west", "north", "south", "up", "down")
    cubes = ("Stone", "Glass", "SoulSand") + doubles
    walls = {"WoodStairs": "south", "WoodStairsEast": "east", "WoodStairsWest": "west",
             "WoodStairsNorth": "north", "PistonHeadEast": "east"}
    centers = ("GlassPane", "Fence", "IronBars")
    bases = (cubes + tuple(walls) + centers + lower + upper
             + ("Leaves", "Cauldron", "Cactus", "PistonHeadUp", "PistonHeadDown"))
    require("face_mount", mounts.keys(),
            (f"{base}/{face}/{i}" for base, face, i in product(bases, directions, (50, 65, 69, 76, 77))))
    for key, row in mounts.items():
        base, face, raw = key.split("/")
        part = int(raw)
        if face == "up":
            allowed = (part != 65 and (base in cubes + upper or base == "PistonHeadUp")
                       or part in (50, 76) and base in centers)
        elif face == "down":
            allowed = (part in (69, 77) and (base in cubes or base == "PistonHeadDown")
                       or part == 77 and (base in lower or base.startswith("WoodStairs")))
        else:
            allowed = base in cubes or walls.get(base) == face
        expect(row, f"face_mount/{key}", placed=allowed)

    loss = cases.get("mount_loss", {})
    floor = (50, 69, 76, 77, *parts)
    require("mount_loss", loss.keys(),
            [f"wall/{i}" for i in (50, 65, 69, 76, 77)] + [f"floor/{i}" for i in floor]
            + ["fallback/50", "fallback/76"])
    for key, row in loss.items():
        click, raw = key.split("/")
        stable = click != "wall" and int(raw) in (50, 70, 72, 76)
        expect(row, f"mount_loss/{key}", retained=stable, first_drops=int(not stable), total_drops=1)


def validate_followers(cases):
    packs = cases.get("pet_arrival", {})
    require("pet_arrival", packs.keys(), ("2", "3", "5"))
    for key, row in packs.items():
        expect(row, f"pet_arrival/{key}", owners=1, trials=128, arrivals=int(key)*128, overlaps=0)
    lane = cases.get("follow_water", {})
    species = {"Pig": 90, "Sheep": 91, "Cow": 92, "Chicken": 93, "Wolf": 95, "Mooshroom": 96}
    require("follow_water", lane.keys(), species.keys())
    for name, row in lane.items():
        expect(row, f"follow_water/{name}", entity=species[name], lure_count=1, owner=name == "Wolf")
        tick = row["bank_tick"]
        if type(tick) is not int or not 13 < tick <= 110:
            raise ValueError(f"follow_water/{name}/bank_tick outside the post-reload window")


def validate_shelter(cases):
    rows = cases.get("shelter", {})
    kinds = {"Zombie": 54, "Skeleton": 51, "Villager": 120}
    layouts = ("clear", "gap", "flood", "lost_floor", "lost_roof")
    require("shelter", rows.keys(), (f"{name}/{scene}" for name, scene in product(kinds, layouts)))
    for key, row in rows.items():
        name, scene = key.split("/")
        if name == "Zombie":
            expect(row, f"shelter/{key}", entity=kinds[name], day=True, sought_cover=False)
            continue
        expect(row, f"shelter/{key}", entity=kinds[name], day=name != "Villager",
               first_x=3 if scene in ("gap", "flood") else -1, final_x=-1 if scene == "clear" else 3,
               dry=True, covered=True)


def validate_leather(cases):
    """Verify the item, network appearance and washed item independently."""
    pigments = (
        0x1D1D21, 0xB02E26, 0x5E7C16, 0x835432, 0x3C44AA, 0x8932B8, 0x169C9C, 0x9D9D97,
        0x474F52, 0xF38BAA, 0x80C71F, 0xFED83D, 0x3AB3DA, 0xC74EBD, 0xF9801D, 0xF9FFFE,
    )
    modes = ("Survival", "Hardcore", "Creative")
    rows = cases.get("leather", {})
    require("leather", rows.keys(), (f"{mode}/{item}/{dye}"
                                     for mode, item, dye in product(modes, range(298, 302), range(16))))
    # Three prior repairs, Wild pattern, resin, Protection III and Unbreaking II.
    shared = 17 | 31 << 34 | 7 << 40 | 11 << 43 | 17 << 47
    washed = shared | 3 << 13 | 2 << 58
    for key, row in rows.items():
        _, item, dye = key.split("/")
        dye = int(dye)
        pigment = pigments[dye]
        rgb = list(pigment.to_bytes(3, "big"))
        colored = shared | 2 << 7 | 4 << 13 | (pigment & 8191) << 21 | (pigment >> 13) << 52 | 1 << 63
        word = 0x4000 + (17*11 + 11)*64 + dye*4 + int(item) - 298
        expect(row, f"leather/{key}", item=colored, rgb=rgb, word=word, washed=washed,
               uses=1, water=dye % 3)


# Indices are persisted independently of the menu order. Pin every new
# identity here, as the historical CSV only covers the original release.
JOURNAL_ADDITIONS = """
stoneTools ironPick ironArmor lavaBucket obsidian diamondArmor witherSkull ancientDebris
cryingObsidian netheriteArmor netheriteHoe froglights snifferEgg dragonBreath dragonEgg
salvageSherd adventure monsters shootArrow throwTrident deflectArrow shootCrossbow
pillagerShot bullseye spearMany totem dragonKill uneasyAlliance blowback iceReturn
voluntaryExile raidHero sculkKill tame catCatalogue wolfPack breed breedAll leashFrogs
fishBucket axolotlBucket tadpoleBucket catchFish axolotlAssist allayDelivery allayCake
brushArmadillo feedSnifflet shearWolf repairWolf goatBoat explosiveCube distractPiglin
boostStrider trade highTrade cureVillager overworldTour netherTour stronghold trialChambers
fortress bastion endCity gateway fastTravel striderLava levitate highFall windJump honeySlide
powderWalk sleep beacon fullBeacon allPotions allEffects glowSign honeyHarvest silkNest
waxOn waxOff scrapeBulb driedGhast ancientSeeds heart bookshelfSignal trialVault ominousVault
lodestone anchor meadowMusic sherdPot crafterCraft trimArmor enchantItem bastionLoot
summonGolem summonWither respawnDragon avoidVibration safeLightning
elytra spyParrot spyGhast spyDragon trimSet
""".split()
CHECKLISTS = dict(balancedDiet=40, salvageSherd=2, monsters=42, catCatalogue=11, wolfPack=9,
                  breedAll=26, leashFrogs=3, overworldTour=57, netherTour=5, trimSet=8)
REWARDS = {
    40: ("blowback",),
    50: ("snipeSkeleton", "ghast", "bullseye", "catCatalogue", "wolfPack", "levitate"),
    100: ("balancedDiet", "netheriteArmor", "netheriteHoe", "monsters", "uneasyAlliance",
          "raidHero", "breedAll", "fastTravel", "allPotions"),
    150: ("trimSet",),
    500: ("overworldTour", "netherTour"),
    1000: ("allEffects",),
}


def validate_journal(rows, historical):
    keys = [row["goal_key"] for row in historical] + JOURNAL_ADDITIONS
    require("goal", rows.keys(), keys)
    rewards = {key: xp for xp, group in REWARDS.items() for key in group}
    for index, key in enumerate(keys):
        facts = rows[key]
        path, parent = facts["path"], facts["parent"]
        if parent is not None and parent not in rows or len(set(path)) != len(path):
            raise ValueError(f"Invalid journal path for {key}")
        expected = rows[parent]["path"] if parent else []
        expect(facts, f"goal/{key}", path=[*expected, key], index=index, saved=True,
               required=CHECKLISTS.get(key, 1), xp=rewards.get(key, 0))
    for row in historical:
        key = row["goal_key"]
        expect(rows[key], f"goal/{key}", map_parent=row["prerequisite_key"] or None,
               cell=[int(row["map_column"]), int(row["map_row"])])
