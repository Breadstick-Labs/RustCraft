"""Optional local comparisons. Graph links identify candidates, never test results."""

from collections import defaultdict
from contextlib import closing
from decimal import Decimal
import json
from math import isfinite
import re
import sqlite3
from urllib.parse import quote


def decode(content):
    """Reject ambiguous keys and values that cannot be written to a JSON report."""
    def distinct(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError(f"duplicate JSON field {key}")
            result[key] = value
        return result

    def finite(literal):
        value = float(literal)
        if not isfinite(value):
            raise ValueError(f"non-finite JSON number {literal}")
        return value

    return json.loads(content, object_pairs_hook=distinct, parse_float=finite, parse_constant=finite)


def number(text):
    if re.fullmatch(r"-?[0-9]+(?:\.[0-9]+)?", text):
        return float(text)
    return None


def amount(text):
    if text == "No":
        return 0
    match = re.fullmatch(r"Yes \(([0-9]+)\)", text)
    return int(match[1]) if match else None


def health(text, form=None):
    # Resolve only the exact form exercised by the simulation. A general
    # record cannot stand in for a tame animal, smaller form or leader.
    hp = r"([0-9]+) HP(?: × [0-9]+)?"
    patterns = {
        "wild": rf"Wild: {hp} Tamed: {hp}",
        "large": rf"Large: {hp} (?:Semi-large: {hp} )?Medium: {hp} Small: {hp}",
        "ordinary": rf"{hp} {hp} to {hp} \(leaders\)\s*\[ JE only \]",
    }
    text = text.replace("\u200c", "")
    match = re.fullmatch(hp + r"(?: \[ note [0-9]+ \])?", text)
    if not match and form in patterns:
        match = re.fullmatch(patterns[form], text)
    return int(match[1]) if match else None


def capacity(text):
    # This probe stacks identical items in the player's inventory.
    plain = re.sub(r"(?: \(same species only\)|, same (?:color|type) only|, except in furnace fuel slot)$",
                   "", text)
    value = amount(plain)
    return 1 if value == 0 else value


def emission(fields, state):
    # Both labels exist in the snapshot. Conflicting sources stay unresolved.
    values = {fields[k] for k in ("Luminous", "Luminance") if k in fields}
    if len(values) != 1:
        return None
    text = java_value(values.pop())
    conditional = re.fullmatch(r"(Yes \([0-9]+\)) \(when (active|lit)\)", text)
    if conditional:
        pairs = {"active": {"Furnace": False, "LitFurnace": True},
                 "lit": {"RedstoneOre": False, "GlowingOre": True,
                         "UnlitRedstoneTorch": False, "RedstoneTorch": True}}
        # Facing changes a furnace's orientation, not its burning state.
        base = re.sub(r"(?<=Furnace)(?:East|North|South|West)$", "", state)
        active = pairs[conditional[2]].get(base)
        return None if active is None else amount(conditional[1]) if active else 0
    if (re.fullmatch(r"Cake(?:One|Two|Three|Four|Five)?", state)
            and re.fullmatch(r"With a candle : Yes \([0-9]+\) when lit Otherwise : No", text)):
        return 0
    return amount(text)


def instrument(text):
    names = {"Bass Drum": "Drum", "Default (Harp)": "Harp", "Snare Drum": "Snare"}
    return names.get(text, text) if re.fullmatch(r"[A-Za-z ()]+", text) else None


def equal(observed, expected):
    # In Python, True == 1 even inside lists and dictionaries.
    if isinstance(expected, list):
        return (isinstance(observed, list) and len(observed) == len(expected)
                and all(equal(a, b) for a, b in zip(observed, expected)))
    if isinstance(expected, dict):
        return (isinstance(observed, dict) and observed.keys() == expected.keys()
                and all(equal(observed[k], v) for k, v in expected.items()))
    return observed == expected and isinstance(observed, bool) == isinstance(expected, bool)


def numeric(value):
    # bool is a subclass of int. It never represents a count in a review.
    return type(value) is int or (type(value) is float and isfinite(value))


def measurement(group, key, field, observed, expected, url, *, basis="Page property",
                reason=None, stale=False, interval=False):
    if interval and not (isinstance(expected, list) and len(expected) == 2
                         and all(map(numeric, expected)) and expected[0] <= expected[1]):
        raise ValueError(f"invalid interval for {group}/{key}/{field}")
    if stale:
        status = "stale"
    elif expected is None:
        status = "unknown"
    elif interval:
        inside = numeric(observed) and expected[0] <= observed <= expected[1]
        status = "match" if inside else "different"
    elif equal(observed, expected):
        status = "match"
    else:
        status = "different"
    return {"group": group, "case": key, "field": field, "observed": observed,
            "expected": expected, "status": status, "url": url, "reason": reason, "basis": basis,
            **({"interval": True} if interval else {})}


def linked_pages(db):
    links = {}
    for source, target, title, url, attr, value in db.execute("""
        SELECT src.key, dst.key, dst.title, dst.url, p.name, p.value
        FROM node src JOIN edge e ON e.src=src.id
        JOIN node dst ON dst.id=e.dst LEFT JOIN property p ON p.node=dst.id
        WHERE src.kind IN ('item','entity','state','variant','enchantment') AND e.rel='related_page' AND dst.kind='wiki'
    """):
        page = links.setdefault(source, {"key": target, "title": title, "url": url, "attrs": {}})
        if page["key"] != target:
            raise ValueError(f"ambiguous graph mapping for {source}")
        if attr:
            fields = page["attrs"]
            fields[attr] = value if fields.get(attr, value) == value else ""
    return links


def java_value(text):
    """Only select an edition if both sides have a simple, explicit label."""
    matched = re.fullmatch(r"JE : ([^:]+) BE : [^:]+", text)
    return matched[1] if matched else text


def hardness(text, title):
    # Some ore pages list the ordinary and alternate forms on one line.
    pair = re.fullmatch(re.escape(title) + r" : ([0-9.]+) Deepslate " +
                        re.escape(title) + r" : [0-9.]+", text)
    return number(pair[1] if pair else text)


def break_ticks(body, title):
    """Only accept a clearly identified first column and explicit Java seconds."""
    header = (r"(?:^|\n)Block " + re.escape(title)
              + r"(?: Deepslate " + re.escape(title) + r")? Hardness [0-9. ]+"
              + r"(?:Tool )?Breaking time \(secs?\)(?: \[ [A-Z] \])? (Default .+?) Options\b")
    tables = re.findall(header, body)
    if len(tables) != 1:
        return {}
    tiers = {"Default": "hand", "Wooden": "wood", "Stone": "stone",
             "Iron": "iron", "Diamond": "diamond", "Golden": "gold"}
    times = {}
    for label, seconds in re.findall(r"\b(\w+) 1 ([0-9]+(?:\.[0-9]+)?) \(JE\)", tables[0]):
        if label not in tiers:
            continue
        ticks = Decimal(seconds) * 20
        if ticks != int(ticks) or label in times:
            return {}
        times[label] = int(ticks)
    return {tiers[label]: ticks for label, ticks in times.items()}


def breaking(db, cases, links):
    tools = {"Pickaxe": "pick", "Shovel": "shovel", "Axe": "axe", "Hoe": "hoe"}
    for key, case in cases["tools"].items():
        page = links.get(f"item:{key}")
        if not page:
            continue
        rows = db.execute("""
            SELECT n.id, s.id, s.body FROM node n JOIN section s ON s.node=n.id
            WHERE n.key=? AND s.anchor='Breaking'
        """, (page["key"],)).fetchall()
        if len(rows) != 1:
            continue
        source, section, body = rows[0]
        times = break_ticks(body, page["title"])
        if not times:
            continue
        linked = {title for title, in db.execute("""
            SELECT dst.title FROM edge e JOIN node dst ON e.dst=dst.id
            WHERE e.src=? AND e.section=? AND e.rel='links'
        """, (source, section)) if title in tools}
        for tier, ticks in times.items():
            if tier == "hand":
                tool = "hand"
            elif len(linked) == 1:
                tool = tier + "_" + tools[next(iter(linked))]
            else:
                # An image-only tool icon or multiple linked tool families
                # cannot identify a table column reliably.
                continue
            yield measurement("tools", key, "ticks." + tool, case["ticks"][tool],
                              ticks, page["url"] + "#Breaking", basis="Breaking time",
                              reason="Java breaking time in 20 Hz ticks. No enchantments or penalties.")


def stack_meta(value):
    """Read the numeric variant from a legacy or downgrade-protected stack."""
    if isinstance(value, dict) and len(value) == 1:
        tag, number = next(iter(value.items()))
        if tag in ("horse_item", "material", "aquatic_item"):
            value = number
    if type(value) is not int or not 0 <= value < 1 << 64:
        raise ValueError("Invalid stack metadata")
    return value


def material_page(links, item, meta=None):
    # A wildcard requests the family, never an arbitrary first subtype.
    if meta is not None and meta != -1:
        meta = stack_meta(meta)
        specific = links.get(f"variant:{item}:{meta}")
        if specific:
            return specific
    return links.get(f"item:{item}")


def moving_hardness(db, page):
    """The carrier and the head share one article with separate property tables."""
    if db is None or page["key"] != "wiki:Piston/Technical_components":
        return None
    rows = db.execute("""
        SELECT s.body FROM node n JOIN section s ON n.id=s.node
        WHERE n.key=? AND n.kind='wiki' AND s.anchor='Moving_piston'
    """, (page["key"],)).fetchall()
    if len(rows) != 1 or not rows[0][0]:
        return None
    header = rows[0][0].splitlines()[0]
    if header.startswith("Moving Piston ") and re.findall(r"\bHardness (\S+)", header) == ["-1"]:
        return -1
    return None


def properties(cases, links, db=None):
    for key, state in cases["state"].items():
        page = links.get("state:" + state["name"])
        if not page and state["base"]:
            page = material_page(links, state["material"], state.get("variant"))
        if not page:
            continue
        fields = page["attrs"]
        for field, expected in [
            ("hardness", hardness(java_value(fields.get("Hardness", "")), page["title"])),
            ("light", emission(fields, state["name"])),
            ("instrument", instrument(java_value(fields.get("Note block instrument", "")))),
        ]:
            # Air is never a mining target or a supporting instrument.
            if state["material"] == 0 and field != "light":
                continue
            observed = state[field]
            url = page["url"]
            if (field == "hardness" and expected is None and key == "36"
                    and state["base"] and state["name"] == "MovingPiston" and state["material"] == 36
                    and observed is None and cases["harvest"][key]["ticks"] is None):
                expected = moving_hardness(db, page)
                if expected is not None:
                    url += "#Moving_piston"
            if field == "hardness" and observed is None:
                if expected == -1 and cases["harvest"][key]["ticks"] is None:
                    observed = "unbreakable"
                    expected = "unbreakable"
                else:
                    expected = None
            scope = None if state["base"] else "Property of the material linked to this block state."
            yield measurement("state", key, field, observed, expected, url, reason=scope)

    # Technical blocks can share a page with their portable counterparts.
    technical = {s["material"] for s in cases["state"].values() if s["base"]
                 and (not s["pick"] or s["pick"]["id"] != s["material"])}
    for key, item in cases["item"].items():
        page = links.get(f"item:{key}")
        if not page or int(key) in technical:
            continue
        stack = capacity(java_value(page["attrs"].get("Stackable", "")))
        yield measurement("item", key, "limit", item["limit"], stack, page["url"])

    for key, sample in cases.get("wear", {}).items():
        page = links.get(f"item:{key}")
        if page:
            text = java_value(page["attrs"].get("Durability", ""))
            limit = int(text) if re.fullmatch(r"[1-9][0-9]{0,4}", text) else None
            yield measurement("wear", key, "points_to_break", sample["points_to_break"], limit, page["url"],
                              reason="Single points of wear from fresh to broken. The current Java table "
                                     "counts uses. RustCraft retains the older last use at maximum damage.")

    for key, sample in cases.get("enchantment", {}).items():
        page = links.get(f"enchantment:{key}")
        if page:
            text = java_value(page["attrs"].get("Maximum level", ""))
            levels = {"I": 1, "II": 2, "III": 3, "IV": 4, "V": 5}
            level = int(text) if re.fullmatch(r"[1-9][0-9]?", text) else levels.get(text)
            yield measurement("enchantment", key, "maximum rank", max(sample["ranks"]), level,
                              page["url"], reason="Highest rank obtained in the seeded equipment trials.")

    for group in ("health", "encounter"):
        for key, creature in cases[group].items():
            page = links.get(f"entity:{creature['entity']}")
            if page:
                observed = creature["health"]
                hp = health(java_value(page["attrs"].get("Health points", "")), creature.get("form"))
                yield measurement(group, key, "health", observed, hp, page["url"])


def resolve(facts, field):
    """Look up a field such as 'output.count' or 'drops.0.id' without executing a query."""
    current = facts
    for segment in field.split("."):
        if isinstance(current, dict) and segment in current:
            current = current[segment]
        elif isinstance(current, list) and segment.isdecimal() and int(segment) < len(current):
            current = current[int(segment)]
        else:
            raise ValueError(f"missing observation {field}")
    return current


def reviewed(db, cases, entries):
    if not isinstance(entries, list) or not entries:
        raise ValueError("reviews must be a nonempty array")
    seen = set()
    for rule in entries:
        if not isinstance(rule, dict):
            raise ValueError("each review must be an object")
        for name in ("group", "case", "field", "page", "anchor"):
            if not isinstance(rule.get(name), str) or (name != "anchor" and not rule[name]):
                raise ValueError(f"invalid review field {name}")
        group, key, field = rule["group"], rule["case"], rule["field"]
        identity = group, key, field
        interval = "interval" in rule
        expected = rule.get("interval" if interval else "expected")
        if identity in seen or expected is None or (interval and "expected" in rule):
            raise ValueError(f"invalid or duplicate review {identity}")
        if type(rule.get("revision")) is not int or rule["revision"] <= 0:
            raise ValueError(f"invalid revision for {identity}")
        seen.add(identity)
        observed = resolve(cases[group][key], field)
        page = db.execute("""
            SELECT n.url, n.details FROM node n JOIN section s ON s.node=n.id
            WHERE n.key=? AND n.kind='wiki' AND s.anchor=? AND length(trim(s.body))>0
        """, (rule["page"], rule["anchor"])).fetchone()
        if not page or json.loads(page[1])["revision"] != rule["revision"]:
            yield measurement(group, key, field, observed, expected, None, interval=interval,
                              basis="Reviewed section", reason="Missing section or changed revision", stale=True)
            continue
        url = page[0]
        if rule["anchor"]:
            url += "#" + quote(rule["anchor"], safe="_()")
        reason = rule.get("scope", "Reviewed section")
        if not isinstance(reason, str):
            raise ValueError(f"invalid scope for {identity}")
        yield measurement(group, key, field, observed, expected, url, interval=interval,
                          basis="Reviewed section", reason=reason)


def with_reviews(automatic, reviews):
    """Resolve a gap only for the same observation with current, scoped evidence."""
    def identity(check):
        field = check["field"]
        if check["basis"] == "Recipe diagram" and field == "output count":
            field = "output.count"
        return check["group"], check["case"], field

    reviews = list(reviews)
    answered = {identity(r): r for r in reviews if r["status"] in ("match", "different")}
    results = []
    for check in automatic:
        review = answered.get(identity(check))
        if (check["status"] == "unknown" and review is not None
                and equal(check["observed"], review["observed"])):
            continue
        results.append(check)
    return results + reviews


def compare(cases, path, review_path):
    with closing(sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        db.execute("PRAGMA query_only=ON")
        db.execute("PRAGMA trusted_schema=OFF")
        meta = dict(db.execute("SELECT name,value FROM meta WHERE name IN ('archive','source','commit')"))
        links = linked_pages(db)
        if not links:
            raise ValueError("no related pages in the supplied graph")
        checks = list(properties(cases, links, db))
        checks.extend(recipes(db, cases, links))
        checks.extend(breaking(db, cases, links))
        if review_path:
            reviews = decode(review_path.read_text(encoding="utf8"))
            checks = with_reviews(checks, reviewed(db, cases, reviews))
        summary = {
            "date": decode(meta["archive"])["Date"], "source": decode(meta["source"]),
            "index_commit": decode(meta["commit"]),
            "pages": {k: {"title": page["title"], "url": page["url"]} for k, page in links.items()},
        }
        return summary, checks


def shapeless_match(ingredients, slots):
    """One ingredient per occupied position, including repeated ingredients."""
    if not ingredients:
        return not slots
    return any(ingredients[0] in choices and
               shapeless_match(ingredients[1:], slots[:i] + slots[i+1:])
               for i, choices in enumerate(slots))


def shaped_match(inputs, width, slots):
    # Diagrams use a padded 3x3 grid. Crop it without losing interior gaps.
    occupied = [i for i, cell in enumerate(slots) if cell]
    if not occupied or len(slots) != 9:
        return False
    left = min(i % 3 for i in occupied)
    right = max(i % 3 for i in occupied)
    if right - left + 1 != width:
        return False
    rows = [slots[3*y + left:3*y + right + 1]
            for y in range(occupied[0] // 3, occupied[-1] // 3 + 1)]
    for direction in (1, -1):
        cropped = [c for row in rows for c in row[::direction]]
        if len(inputs) == len(cropped) and all(
                (name in cell if name else not cell) for name, cell in zip(inputs, cropped)):
            return True
    return False


def current_diagram(diagram, group):
    # Limit the comparison to acquisition tables. A recipe shown as a
    # historical example, a different edition or a use can have other rules.
    if diagram.get("scope") not in ("java", "unmarked"):
        return False
    allowed = {
        "craft": ("Crafting Table", ("Crafting", "Crafting dye")),
        "smelt": ("Furnace", ("Smelting", "Cooking", "Smelting or blasting")),
    }
    station, topics = allowed[group]
    section = diagram.get("section", "")
    return (diagram["station"] == station
            and any(section == "Obtaining / " + topic for topic in topics))


def recipes(db, cases, links):
    # Metadata can select distinct articles. Where several variants share
    # a page the diagram supports only a family-level comparison.
    aliases = dict(db.execute("SELECT a.name,n.key FROM alias a JOIN node n ON n.id=a.node"))

    def page(option):
        label, _, target = option
        name = (target or label).replace(" ", "_").split("#")[0]
        return aliases.get(name, "wiki:" + name)

    diagrams = defaultdict(list)
    for key, url, details in db.execute("SELECT key,url,details FROM node WHERE kind='diagram'"):
        article = "wiki:" + key.removeprefix("diagram:").rsplit(":", 1)[0]
        diagrams[article].append((url, details))

    for group in ("craft", "smelt"):
        for key, case in cases[group].items():
            output = case["output"]
            target = material_page(links, output["id"], output.get("meta"))
            if not target:
                continue
            if group == "craft":
                inputs = case["inputs"]
            else:
                item, _, meta = key.partition(":")
                inputs = [(int(item), int(meta or -1))]
            ingredients = [(material_page(links, i, meta) or {}).get("key", "?") if i else None
                           for i, meta in inputs]
            occupied = [name for name in ingredients if name]
            matches, other_layout = {}, {}
            for url, raw in diagrams[target["key"]]:
                diagram = json.loads(raw)
                if not current_diagram(diagram, group):
                    continue
                slots = [{page(choice) if str(choice[1]) == "1" else "multiple" for choice in slot}
                         for slot in diagram["inputs"]]
                candidates = matches
                if group == "smelt":
                    if not slots or ingredients[0] not in slots[0]:
                        continue
                elif len(occupied) == 1 or diagram["shapeless"] or not case["width"]:
                    # A single ingredient works anywhere. With multiple
                    # ingredients, distinguish a different layout rule.
                    if not shapeless_match(occupied, [s for s in slots if s]):
                        continue
                    if len(occupied) > 1 and diagram["shapeless"] != (case["width"] == 0):
                        candidates = other_layout
                elif not shaped_match(ingredients, case["width"], slots):
                    continue
                for results in diagram["outputs"]:
                    for option in results:
                        if page(option) == target["key"] and str(option[1]).isdigit():
                            candidates[int(option[1])] = (url, diagram["shapeless"], diagram["scope"])
            if not matches and other_layout:
                source, shapeless, _ = next(iter(other_layout.values()))
                yield measurement(group, key, "shapeless", case["width"] == 0, shapeless, source,
                                  basis="Recipe diagram",
                                  reason="Same material families but a different grid requirement.")
                matches = other_layout
                reason = "Quantity for the same materials under a different grid requirement."
            else:
                reason = "Matched layout and material pages. A shared page cannot verify a color or subtype."
            if len(matches) == 1:
                count, (url, _, scope) = next(iter(matches.items()))
                if scope == "unmarked":
                    reason += " This row has no edition label."
            else:
                count, url = None, target["url"]
                reason = "No unique output count for these ingredients in an eligible acquisition diagram."
            yield measurement(group, key, "output count", output["count"], count, url,
                              basis="Recipe diagram", reason=reason)
