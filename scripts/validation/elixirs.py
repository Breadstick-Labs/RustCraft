"""Check live deliveries, timed doses and stand operation against fixed expectations."""

from math import ceil, hypot, isclose, radians, sin

from checks import expect, require

# Each row names a primary effect, its duration in ticks, its zero-based
# amplifier, the historical drink metadata if one exists, and the level
# of any secondary Resistance effect. Instant events last a single tick.
FORMULAS = (
    (None, 0, 0, 0, 0),
    (None, 0, 0, 16, 0),
    (None, 0, 0, 64, 0),
    (None, 0, 0, 32, 0),
    (None, 0, 0, None, 0),
    ("NightVision", 3600, 0, None, 0),
    ("NightVision", 9600, 0, None, 0),
    ("Invisibility", 3600, 0, None, 0),
    ("Invisibility", 9600, 0, None, 0),
    ("JumpBoost", 3600, 0, None, 0),
    ("JumpBoost", 9600, 0, None, 0),
    ("JumpBoost", 1800, 1, None, 0),
    ("FireResistance", 3600, 0, 8195, 0),
    ("FireResistance", 9600, 0, 8259, 0),
    ("Speed", 3600, 0, 8194, 0),
    ("Speed", 9600, 0, 8258, 0),
    ("Speed", 1800, 1, 8226, 0),
    ("Slowness", 1800, 0, 8202, 0),
    ("Slowness", 4800, 0, 8266, 0),
    ("Slowness", 400, 3, None, 0),
    ("WaterBreathing", 3600, 0, 8205, 0),
    ("WaterBreathing", 9600, 0, 8269, 0),
    ("Healing", 1, 0, 8197, 0),
    ("Healing", 1, 1, 8229, 0),
    ("Harming", 1, 0, 8204, 0),
    ("Harming", 1, 1, 8236, 0),
    ("Poison", 900, 0, 8196, 0),
    ("Poison", 1800, 0, 8260, 0),
    ("Poison", 432, 1, 8228, 0),
    ("Regeneration", 900, 0, 8193, 0),
    ("Regeneration", 1800, 0, 8257, 0),
    ("Regeneration", 450, 1, 8225, 0),
    ("Strength", 3600, 0, 8201, 0),
    ("Strength", 9600, 0, 8265, 0),
    ("Strength", 1800, 1, 8233, 0),
    ("Weakness", 1800, 0, 8200, 0),
    ("Weakness", 4800, 0, 8264, 0),
    ("Luck", 6000, 0, None, 0),
    ("Slowness", 400, 3, None, 3),
    ("Slowness", 800, 3, None, 3),
    ("Slowness", 400, 5, None, 4),
    ("SlowFalling", 1800, 0, None, 0),
    ("SlowFalling", 4800, 0, None, 0),
    ("Infested", 3600, 0, None, 0),
    ("Oozing", 3600, 0, None, 0),
    ("Weaving", 3600, 0, None, 0),
    ("WindCharged", 3600, 0, None, 0),
    ("Freezing", 900, 0, None, 0),
    ("Freezing", 1800, 0, None, 0),
)
ALIASES = {
    8192: 64, 8227: 8195, 8232: 8200, 8234: 8202, 8261: 8197, 8268: 8204,
    16419: 16387, 16424: 16392, 16426: 16394, 16453: 16389, 16460: 16396,
    24584: 16392, 24586: 16394, 24588: 16396, 24616: 16392, 24618: 16394,
    24620: 16428, 24648: 16456, 24650: 16458, 24652: 16396,
}
DIVISOR = {"Drink": 1, "Splash": 1, "Lingering": 4, "Tipped": 8}


def identity(code, form):
    old = FORMULAS[code][3]
    if form == "Drink":
        return 373, old if old is not None else 4096 + code
    if form == "Splash":
        if code == 0:
            return 373, 16384
        return 373, old + 8192 if old and old > 64 else 20480 + code
    return (580 if form == "Lingering" else 581), code


def profile(code, form):
    effect, ticks, power, _, resistance = FORMULAS[code]
    if not effect:
        return []
    main = dict(effect=effect, ticks=max(1, ticks // DIVISOR[form]),
                amplifier=power, splash=form == "Splash")
    return [main] + ([dict(main, effect="Resistance", amplifier=resistance - 1)] if resistance else [])


def key(*args):
    return "/".join(map(str, args))


def conversions(code, form):
    if code in (4, 37) or form == "Tipped":
        return
    if form == "Drink":
        yield 289, identity(code, "Splash")
    elif form == "Splash":
        yield 583, identity(code, "Lingering")
    if code == 0:
        for reagent in (1, 30, 181, 331, 353, 370, 375, 377, 378, 382, 586, 590, 591):
            yield reagent, identity(2, form)
        for reagent, result in [(372, 1), (348, 3), (376, 35)]:
            yield reagent, identity(result, form)
    elif code == 1:
        for reagent, result in [
            (584, 5), (586, 9), (378, 12), (353, 14), (518, 20), (382, 22),
            (375, 26), (370, 29), (377, 32), (588, 38), (587, 41),
            (1, 43), (181, 44), (30, 45), (591, 46), (590, 47),
        ]:
            yield reagent, identity(result, form)
    corruption = {5: 7, 6: 8, 9: 17, 10: 18, 14: 17, 15: 18,
                  22: 24, 23: 25, 26: 24, 27: 24, 28: 25}
    if code in corruption:
        yield 376, identity(corruption[code], form)
    if code in (5, 7, 9, 12, 14, 17, 20, 26, 29, 32, 35, 38, 41, 47):
        yield 331, identity(code + 1, form)
    if code in (9, 14, 17, 22, 24, 26, 29, 32, 38):
        yield 348, identity(code + (1 if code in (22, 24) else 2), form)


def coverage(cases, group, keys):
    rows = cases.get(group, {})
    require(group, rows.keys(), keys)
    return rows


def validate_formulas(cases):
    catalog = {identity(i, form): (i, form) for form in DIVISOR for i in range(len(FORMULAS))}
    for alias, main in ALIASES.items():
        catalog[373, alias] = catalog[373, main]
    rows = coverage(cases, "elixir", (key(*s) for s in catalog))
    labels = set()
    transitions = {}
    for stack, (code, form) in catalog.items():
        canonical = identity(code, form)
        item, meta = stack
        raw = key(item, meta)
        row = rows[raw]
        protected = item != 373 or meta >> 12 in (1, 5)
        historical = None if protected else cases["bottle"][str(meta)]["dose"]
        expect(row, f"elixir/{raw}", index=code, form=form, canonical=list(canonical),
               protected=protected, measured=historical, live=profile(code, form))
        if stack == canonical:
            label = row.get("label")
            if not isinstance(label, str) or not label.strip() or label in labels:
                raise ValueError(f"elixir/{raw} missing or repeated canonical label")
            labels.add(label)
        for reagent, result in conversions(code, form):
            transitions[key(item, meta, reagent)] = list(result)
    # A saved Mundane alias and its canonical bottle brew the same splash.
    if len(transitions) != 334 or transitions["373/8192/289"] != [373, 20482]:
        raise ValueError("live stand transitions changed")
    for name, row in coverage(cases, "elixir_brew", transitions.keys()).items():
        expect(row, "elixir_brew/" + name, result=transitions[name], ticks=400, charges=19,
               returned=[374, 0] if name.endswith("/583") else None)


def stack(item, meta=0, count=1):
    tag = {"elixir_item": meta} if 580 <= item <= 591 else meta
    return dict(id=item, meta=tag, count=count)


def impact(maximum, physical, effects, *, undead=False, cloud=False, start=None):
    health = maximum if start is None else start
    if effects and effects[0]["ticks"] == 1:
        first = effects[0]
        if (first["effect"] == "Healing") != undead:
            amount = (2 if cloud else 4) << first["amplifier"]
            return min(maximum, health - physical + amount), physical, []
        physical = max(physical, (3 if cloud else 6) << first["amplifier"])
        effects = []
    if undead:
        effects = [d for d in effects if d["effect"] not in ("Poison", "Regeneration", "Freezing")]
    return health - physical, physical, effects


def validate_delivery(cases):
    formulas = range(len(FORMULAS))
    for case, row in coverage(cases, "elixir_arrow", map(str, formulas)).items():
        expect(row, f"elixir_arrow/{case}", input=stack(580, int(case)), made=stack(581, int(case), 8))
    uses = {key(*identity(i, form)): (i, form)
            for i in formulas for form in ("Drink", "Splash", "Lingering")}
    for case, row in coverage(cases, "elixir_use", uses.keys()).items():
        code, form = uses[case]
        effects = profile(code, form)
        drink = form == "Drink"
        cloud = form == "Lingering"
        delay = 20 if cloud and code else 0
        health, _, active = impact(20, 0, effects, cloud=cloud, start=12)
        expect(row, f"elixir_use/{case}", delay=delay, impact=0 if drink else 3,
               ticks=32 if drink else 3 + delay, reloaded=True, effects=active, health=health,
               held=stack(374) if drink and health > 0 else None)
    arrows = {"262/0": [], "582/0": [dict(effect="Glowing", ticks=200, amplifier=0, splash=False)]}
    arrows.update({f"581/{i}": profile(i, "Tipped") for i in formulas})
    hits = coverage(cases, "elixir_shot", arrows.keys())
    pickups = coverage(cases, "elixir_pickup", arrows.keys())
    targets = {"Pigman": 20, "Creeper": 20, "Enderman": 40}
    mobs = coverage(cases, "elixir_creature_shot", (k + "/" + name for k in arrows for name in targets))
    for case, effects in arrows.items():
        health, _, active = impact(20, 7, effects)
        expect(hits[case], "elixir_shot/" + case, physical=7, health=health,
               owner=29, reloaded=True, effects=active)
        item, meta = map(int, case.split("/"))
        original = stack(item, meta)
        expect(pickups[case], "elixir_pickup/" + case, tick599=original,
               tick600=stack(262) if item == 581 else original)
        for name, maximum in targets.items():
            if name == "Enderman":
                hp, damage, active = maximum, 0, []
            else:
                hp, damage, active = impact(maximum, 8, effects, undead=name == "Pigman")
                # Two points of natural armor reduce the eight-point arrow to
                # 7.872. The fractional loss carries over. Recovery still tracks
                # the full hit, and inverted healing cannot exceed maximum HP.
                if name == "Pigman":
                    hp = min(maximum, hp + 1)
            target = case + "/" + name
            expect(mobs[target], "elixir_creature_shot/" + target, damage=damage, health=hp, effects=active)


def close(label, sample, expected):
    if type(sample) not in (int, float) or not isclose(sample, expected, abs_tol=1e-5):
        raise ValueError(f"{label} read {sample}, expected {expected}")


def validate_effects(cases):
    blocked = {
        "Freezing": ("Zombie", "Skeleton", "Pigman", "SnowGolem"),
        "Poison": ("Zombie", "Skeleton", "Pigman", "Spider", "CaveSpider"),
        "Regeneration": ("Zombie", "Skeleton", "Pigman"),
        "Infested": ("Silverfish",),
        "Weaving": ("Spider", "CaveSpider"),
        "Oozing": ("Slime",),
    }
    pairs = (key(name, target) for name, immune in blocked.items() for target in (*immune, "Cow"))
    for case, row in coverage(cases, "elixir_immunity", pairs).items():
        allowed = case.endswith("/Cow")
        expect(row, "elixir_immunity/" + case, arrow=allowed, splash=allowed)

    checks = {
        "Invisibility": {},
        "JumpBoost": dict(health=[15, 17]),
        "SlowFalling": dict(fall=[[120, 49, 15], [120, 139, 20]]),
        "Speed": {},
        "Weaving/motion": {},
        "Weaving": dict(count=2, supported=True, saved=True),
        "WindCharged": dict(fire=False, saved=True, before=[1.5, 112, 0.5]),
        "Oozing": dict(count=2, health=4, limit=24, saved=True),
        "Infested": dict(hits=2500, facing=True, saved=True),
        "Infested/snowball": dict(health=10, spawned=1),
        "Weakness": dict(live=[4800, 4], old=[3601, 2], cleared=True, saved=True),
        "Freezing": dict(damage=[180, 220], slow=[70, 140], loss=[3, 15],
                         fire=True, leather=True, saved=True),
        "Resistance/Base": dict(saved=True, incoming=5, loss=2),
        "Resistance/Strong": dict(saved=True, incoming=5, loss=1),
        "Luck/weights": dict(pools=[84, 8, 7], supported_junk=12,
                             supported_treasure=[261, 329, 346, 403, 421, 691]),
        "Luck/cast/true/true": dict(saved=True, retrieved=stack(280)),
        "Luck/cast/true/false": dict(saved=True, retrieved=stack(329)),
        "Luck/cast/false/false": dict(saved=True, retrieved=dict(id=516, count=1, meta={"aquatic_item": 0})),
    }
    samples = coverage(cases, "elixir_behavior", checks.keys())
    for label, sample in samples.items():
        expect(sample, "elixir_behavior/" + label, **checks[label])
    for field, value in [("bare", 0.07), ("worn", 0.70), ("sneaking", 0.56)]:
        close("Invisibility/" + field, samples["Invisibility"][field], value)
    for level, speed in [("Base", 0.40), ("Strong", 0.10)]:
        close("Resistance/" + level, samples["Resistance/" + level]["speed"], speed)
    walk_distance = 4.317 * 0.2  # Unobstructed walking for 200 ms.
    for name, field, factor in [("Speed", "slow", 0.40), ("Speed", "swift", 1.40),
                                ("Weaving/motion", "plain", 0.25), ("Weaving/motion", "woven", 0.50)]:
        close(name + "/normal", samples[name]["normal"], walk_distance)
        close(name + "/" + field, samples[name][field], walk_distance * factor)
    launch = samples["WindCharged"]["after"]
    if not (launch[0] > 1.5 and launch[1] > 112 and launch[2] == 0.5):
        raise ValueError("Wind Charged impulse did not carry the target away")
    normal, first, second = samples["JumpBoost"]["peaks"]
    if not normal < first < second:
        raise ValueError("Jump Boost did not raise the peak at each level")
    misses, singles, pairs = samples["Infested"]["rolls"]
    if misses + singles + pairs != 2500 or not (180 < singles + pairs < 320 and singles and pairs):
        raise ValueError("Infested outcome counts fall outside the tested band")


def validate_launches(cases):
    modes = ("standing", "walking", "running", "retreating", "relocated", "dispenser")
    rows = coverage(cases, "elixir_launch", [f"{i}-{mode}" for i in (373, 580) for mode in modes])
    up = sin(radians(20))
    speed = 0.5 / hypot(1, up)
    aim = (0., up * speed, -speed)
    for form in ("Splash", "Lingering"):
        item, meta = identity(6, form)
        trials = {mode: rows[f"{item}-{mode}"] for mode in modes}
        for mode, trial in trials.items():
            label = f"{form}/{mode}"
            expect(trial, label, stack=[item, meta], reload=True)
            if mode == "dispenser":
                for i, v in enumerate((0., 0., -1.375)):
                    launch = trial["initial"][i]
                    if not abs(launch - v) <= 1.375 * 3 * 0.0172275:
                        raise ValueError(f"Dispenser launch out of bounds for {label}")
                    travel = (launch - (0.05 if i == 1 else 0.)) * 0.99
                    close(label, trial["velocity"][i], travel)
                    close(label, trial["at"][i], (0.5, 112.6, -0.2)[i] + travel)
            else:
                close(label, trial["at"][1], 113.52)
                for i, v in enumerate(aim):
                    release = trial["velocity"][i] - trial["motion"][i]
                    if not abs(release - v) <= 0.5 * 0.0172275:
                        raise ValueError(f"Thrown bottle out of bounds for {label}")
                    close(label, release, trials["standing"]["velocity"][i])
        if (any(trials["standing"]["motion"]) or any(trials["relocated"]["motion"])
                or not trials["running"]["motion"][2] < trials["walking"]["motion"][2]
                < 0 < trials["retreating"]["motion"][2]):
            raise ValueError(f"Incomplete player motion controls for {form}")


def validate_impacts(cases):
    rows = coverage(cases, "elixir_impact", ("flight", "peer", "feet", "creeper"))
    inherited = [dict(effect=effect, amplifier=0, ticks=ticks, splash=False)
                 for effect, ticks in [("Glowing", 143), ("Speed", 330)]]
    expect(rows["creeper"], "Cloud inheritance", effects=inherited, initial=2.5, after=2.0,
           reload=True, wait=10)
    expect(rows["feet"], "Cloud placement", target=[1.5, 112, 0.5], cloud=[1.5, 112, 0.5], duration=900)
    expect(rows["peer"], "Peer impact", direct=3600, nearby=3240)
    close("Player contact", rows["peer"]["at"][0], 1.2)
    expect(rows["flight"], "Bottle flight", reloaded=True)
    for axis, position, velocity in [(0, 0.5, 1.375), (1, 113.5, 0.), (2, 0.5, 0.)]:
        for _ in range(2):
            velocity = (velocity - (0.05 if axis == 1 else 0.)) * 0.99
            position += velocity
        close(f"Position {axis}", rows["flight"]["at"][axis], position)
        close(f"Velocity {axis}", rows["flight"]["velocity"][axis], velocity)


def validate_ingredients(cases):
    inputs = coverage(cases, "elixir_ingredient", ("583", "585"))
    expect(inputs["583"], "Dragon breath", filled=2, drop=1, reloaded=True)
    expect(inputs["585"], "Carrot", direct=True, age=7, food=3)
    close("Carrot/saturation", inputs["585"]["saturation"], 3.6)
    crop = coverage(cases, "elixir_crop", ("stages", "yield"))
    starts = [int(i) for i, state in cases.get("state", {}).items() if state["name"] == "Carrots"]
    if len(starts) != 1:
        raise ValueError("Expected exactly one base carrot state")
    start = starts[0]
    expect(crop["stages"], "Carrot stages", plant=8, grow=9, start=start)
    for i in range(8):
        expect(cases["state"][str(start+i)], f"Carrot {i}", material=180, pick=stack(585))
    visits = crop["stages"]["visits"]
    if len(visits) != 8 or visits[0] or sorted(set(visits)) != visits:
        raise ValueError("Some carrot stages never appeared")
    rows = crop["yield"]["counts"]
    expect(crop["yield"], "Carrot samples", attempts=12000)
    if len(rows) != 4:
        raise ValueError("Missing Fortune grade")
    for grade, counts in enumerate(rows):
        if sum(counts) != 12000 or [i for i, n in enumerate(counts) if n] != list(range(2, 6+grade)):
            raise ValueError(f"Carrot yield for Fortune {grade}")
        mean = sum(i*n for i, n in enumerate(counts))/12000
        if abs(mean - (2 + (3+grade)*4/7)) > 0.06:
            raise ValueError(f"Unexpected average yield for Fortune {grade}")
    bounce = coverage(cases, "elixir_slime", ("bounce/true", "bounce/false"))
    expect(bounce["bounce/true"], "Crouched", launch=False, health=20, peak=112)
    expect(bounce["bounce/false"], "Bounced", launch=True, health=20)
    if not 116 < bounce["bounce/false"]["peak"] < 120:
        raise ValueError("Slime block rebound out of range")
    for amount, row in coverage(cases, "shell", "0 1 3 4 7 8 11 12 25 255".split()).items():
        hit = int(amount)
        expect(row, "shell/" + amount, incoming=hit, wear=max(1, hit // 4) if hit else 0, budget=275)


def validate_ice(cases):
    rows = coverage(cases, "elixir_ice", (
        "standing", "walking", "running", "retreating", "sweep", "wall",
        "pvp", "safe", "creative", "lethal", "return", "dispenser",
    ))
    for name, expected in (("standing", 2), ("walking", 3), ("running", 3), ("retreating", 2)):
        row = rows[name]
        expect(row, name, source=590, carrier=332, damage=expected, target="Blaze",
               spent=1, reload=True)
        x, y, z = row["velocity"]
        mx, my, mz = row["motion"]
        if not max(abs(x - mx), abs(y - my), abs(z - mz + 1.5)) <= 1.5 * 0.0172275:
            raise ValueError(f"Wrong release motion for {name}")
        if not 0.35 <= row["knockback"] <= 0.401:
            raise ValueError(f"Missing ice ball knockback for {name}")
        impact = 0.99 * hypot(x, y - 0.03, z)
        if ceil(impact * 1.3) != row["damage"]:
            raise ValueError(f"Wrong speed-based ice ball damage for {name}")
    if not (rows["running"]["motion"][2] < rows["walking"]["motion"][2]
            < 0 < rows["retreating"]["motion"][2]) or any(rows["standing"]["motion"]):
        raise ValueError("Ice ball controls did not exercise player motion")
    for name, blocked, near in (("sweep", False, 5), ("wall", True, 10)):
        expect(rows[name], name, far=10, near=near, wall=blocked)
        if (rows[name]["at"][2] >= 0) != blocked:
            raise ValueError(f"Ice ball crossed an earlier impact for {name}")
    for name, pvp, creative, before, after in [
        ("pvp", True, False, 20, 18), ("safe", False, False, 20, 20),
        ("creative", True, True, 20, 20), ("lethal", True, False, 2, 0),
    ]:
        expect(rows[name], name, pvp=pvp, creative=creative, health=[before, after],
               owner=20, deaths=int(after == 0))
    expect(rows["return"], "Returning ice ball", pvp=False, health=19)
    if not 15 < rows["return"]["tick"] <= 50:
        raise ValueError("The returning ball hit the release body")
    row = rows["dispenser"]
    expect(row, "Dispensed ice ball", source=590, damage=2, owner=None, reload=True)
    if not abs(row["velocity"][2] + 1.1 * 0.99) < 0.114:
        raise ValueError("Incorrect dispenser launch speed")


def validate_dispensers(cases):
    mud = coverage(cases, "elixir_mud", ("hand", "373/0", "373/16384", "580/0"))
    expect(mud["hand"], "elixir_mud/hand", cases=36)
    for case in ("373/0", "373/16384", "580/0"):
        thrown = case != "373/0"
        expect(mud[case], "elixir_mud/" + case, thrown=thrown, held=[] if thrown else [[374, 0, 1]])

    shots = ["262/0", "582/0"] + [f"581/{i}" for i in range(len(FORMULAS))]
    rows = coverage(cases, "elixir_dispenser_arrow", shots)
    hits = coverage(cases, "elixir_dispenser_hit", ("262", "581", "582"))
    # All 51 loads start at the same nozzle during the same simulation tick.
    # The first velocity should be repeatable and have dispenser uncertainty.
    aim = [0, 0, -1.1]
    velocity = rows["262/0"]["velocity"]
    if velocity == aim or len(velocity) != 3 or any(
            abs(v - n) > 0.0172275 * 6 * 1.1 + 1e-5 for v, n in zip(velocity, aim)):
        raise ValueError("elixir_dispenser_arrow/262/0 invalid launch spread")
    for case in shots:
        label = "elixir_dispenser_arrow/" + case
        item, meta = map(int, case.split("/"))
        row = rows[case]
        expect(row, label, recovered=stack(item, meta), velocity=velocity)
        for i, origin in enumerate((0.5, 112.6, -0.2)):
            close(label + "/position", row["position"][i], origin + velocity[i])
            close(label + "/next", row["next"][i], 0.99 * velocity[i] - (0.05 if i == 1 else 0))
        if meta == 0:
            effects = [dict(effect="Glowing", ticks=200, amplifier=0, splash=False)] if item == 582 else []
            expect(hits[str(item)], f"elixir_dispenser_hit/{item}", velocity=velocity,
                   damage=ceil(2 * hypot(*velocity)), effects=effects)


def validate_survey(cases):
    ink = coverage(cases, "elixir_map", ("ink",))["ink"]
    expect(ink, "elixir_map/ink", carrots=[0, 124, 0], slime=[127, 178, 56], legacy=[
        [17, [49, 96, 53]], [180, [86, 44, 62]], [181, [189, 48, 49]],
        [182, [22, 126, 134]], [183, [20, 180, 133]], [190, [151, 109, 77]],
        [191, [247, 233, 163]], [192, [112, 2, 0]],
    ])


def validate(cases):
    validate_formulas(cases)
    validate_delivery(cases)
    validate_effects(cases)
    validate_launches(cases)
    validate_impacts(cases)
    validate_ingredients(cases)
    validate_ice(cases)
    validate_dispensers(cases)
    validate_survey(cases)
