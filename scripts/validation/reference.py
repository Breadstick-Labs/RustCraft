"""Optional local comparisons. Graph links identify candidates, never test results."""

from collections import defaultdict
from contextlib import closing
from decimal import Decimal
import json
import re
import sqlite3
from urllib.parse import quote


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
        active = pairs[conditional[2]].get(state)
        return None if active is None else amount(conditional[1]) if active else 0
    if state == "Cake" and re.fullmatch(r"With a candle : Yes \([0-9]+\) when lit Otherwise : No", text):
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


def measurement(group, key, field, observed, expected, url, *, basis="Page property", reason=None, stale=False):
    if stale:
        status = "stale"
    elif expected is None:
        status = "unknown"
    elif equal(observed, expected):
        status = "match"
    else:
        status = "different"
    return {"group": group, "case": key, "field": field, "observed": observed,
            "expected": expected, "status": status, "url": url, "reason": reason, "basis": basis}


def linked_pages(db):
    links = {}
    for source, target, title, url, attr, value in db.execute("""
        SELECT src.key, dst.key, dst.title, dst.url, p.name, p.value
        FROM node src JOIN edge e ON e.src=src.id
        JOIN node dst ON dst.id=e.dst LEFT JOIN property p ON p.node=dst.id
        WHERE src.kind IN ('item','entity') AND e.rel='related_page' AND dst.kind='wiki'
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


def properties(cases, links):
    for key, state in cases["state"].items():
        if not state["base"]:
            continue
        page = links.get(f"item:{state['material']}")
        if not page:
            continue
        fields = page["attrs"]
        for field, expected in [
            ("hardness", hardness(java_value(fields.get("Hardness", "")), page["title"])),
            ("light", emission(fields, state["name"])),
            ("instrument", instrument(java_value(fields.get("Note block instrument", "")))),
        ]:
            observed = state[field]
            if field == "hardness" and observed is None:
                if expected == -1 and cases["harvest"][key]["ticks"] is None:
                    observed = "unbreakable"
                    expected = "unbreakable"
                else:
                    expected = None
            yield measurement("state", key, field, observed, expected, page["url"])

    # Technical blocks can share a page with their portable counterparts.
    technical = {s["material"] for s in cases["state"].values() if s["base"]
                 and (not s["pick"] or s["pick"]["id"] != s["material"])}
    for key, item in cases["item"].items():
        page = links.get(f"item:{key}")
        if not page or int(key) in technical:
            continue
        stack = capacity(java_value(page["attrs"].get("Stackable", "")))
        yield measurement("item", key, "limit", item["limit"], stack, page["url"])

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
            if not isinstance(rule.get(name), str) or not rule[name]:
                raise ValueError(f"invalid review field {name}")
        group, key, field = rule["group"], rule["case"], rule["field"]
        identity = group, key, field
        if identity in seen or rule.get("expected") is None:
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
            yield measurement(group, key, field, observed, rule["expected"], None,
                              basis="Reviewed section", reason="Missing section or changed revision", stale=True)
            continue
        url = page[0] + "#" + quote(rule["anchor"], safe="_()")
        reason = rule.get("scope", "Reviewed section")
        if not isinstance(reason, str):
            raise ValueError(f"invalid scope for {identity}")
        yield measurement(group, key, field, observed, rule["expected"], url,
                          basis="Reviewed section", reason=reason)


def compare(cases, path, review_path):
    with closing(sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        db.execute("PRAGMA query_only=ON")
        db.execute("PRAGMA trusted_schema=OFF")
        meta = dict(db.execute("SELECT name,value FROM meta WHERE name IN ('archive','source','commit')"))
        links = linked_pages(db)
        if not links:
            raise ValueError("no related pages in the supplied graph")
        checks = list(properties(cases, links))
        checks.extend(recipes(db, cases, links))
        checks.extend(breaking(db, cases, links))
        if review_path:
            reviews = json.loads(review_path.read_text(encoding="utf8"))
            checks.extend(reviewed(db, cases, reviews))
        summary = {
            "date": json.loads(meta["archive"])["Date"], "source": json.loads(meta["source"]),
            "index_commit": json.loads(meta["commit"]),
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


def recipes(db, cases, links):
    # Compare families and occupied positions only. Historical metadata
    # encodes many variants which share the same article.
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
            target = links.get(f"item:{output['id']}")
            if not target:
                continue
            ids = [i for i, _ in case["inputs"]] if group == "craft" else [int(key)]
            ingredients = [links.get(f"item:{i}", {}).get("key", "?") if i else None for i in ids]
            matches = {}
            for url, raw in diagrams[target["key"]]:
                diagram = json.loads(raw)
                station = "Crafting Table" if group == "craft" else "Furnace"
                if diagram["station"] != station:
                    continue
                slots = [{page(choice) if str(choice[1]) == "1" else "multiple" for choice in slot}
                         for slot in diagram["inputs"]]
                if group == "smelt":
                    fits = slots and ingredients[0] in slots[0]
                elif diagram["shapeless"]:
                    fits = not case["width"] and shapeless_match(ingredients, [s for s in slots if s])
                else:
                    fits = case["width"] and shaped_match(ingredients, case["width"], slots)
                if fits:
                    for results in diagram["outputs"]:
                        for option in results:
                            if page(option) == target["key"] and str(option[1]).isdigit():
                                matches[int(option[1])] = url
            if len(matches) == 1:
                count, url = next(iter(matches.items()))
                reason = "Matched material families and layout. Variant metadata excluded."
            else:
                count, url = None, target["url"]
                reason = "No unique diagram for the measured ingredient layout"
            yield measurement(group, key, "output count", output["count"], count, url,
                              basis="Recipe diagram", reason=reason)
