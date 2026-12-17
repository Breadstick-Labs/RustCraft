"""Build and search RustCraft's release-note index with only the Python standard library."""

import argparse
import csv
import hashlib
import html
import io
import json
import re
from collections import Counter
from datetime import date
from pathlib import Path
from urllib.parse import unquote

import archives
import citations
import early

DOCS = Path(__file__).resolve().parents[2] / "docs" / "roadmap"
FEEDBACK = citations.PREFIXES["feedback"]
INDEX = DOCS / "catalog.csv"
BUILDS = DOCS / "java-builds.csv"
CONSOLES = ("Xbox 360", "Xbox One", "PS3", "PS4", "Vita", "Wii U", "Switch")
STUDIES = {"gravity": "falling.md", "fluids": "fluids.md"}
CHANNELS = ("releases", "snapshots", "previews", "archive", "news", "supplement", "development", "legacy",
            *archives.PRESERVED, *early.TABLES)
FIELDS = ("edition", "version", "channel", "stage", "source", "topics", "tickets", "digest")
TICKET = re.compile(r"\b(?:MC(?:PE|API|L)?|BDS|REALMS)-\d+\b", re.I)
ROW = re.compile(
    r"\| \[([\d.]+)\]\((https://[^)]+)\) \| ([^|]+) \| ([^|]+) \| "
    r"\[R(\d+)\]\(README\.md#r\5\) \|"
)
MOBILE = re.compile(
    r"\| \[(0\.\d+\.\d+(?:\.\d+)?)\]\((https://web\.archive\.org/web/\d{14}(?:if_)?/"
    r"https?://(?:(?:www\.)?mojang\.com|itunes\.apple\.com|play\.google\.com|twitter\.com)/[^)]+)\) "
    r"\| (Store|Listing|Rollout|Family|Mojang|Feed|Developer) \| ([^|]+) \| ([^|]+) \| "
    r"\[R(\d+)\]\(README\.md#r\6\) \|"
)
# These tags identify text to inspect, including known issues and experimental changes.
TERMS = {
    "access": r"permissions?|identity|identities|account\w*|sign.in|log.in|login|profiles?|allowlist|operators?|access control|security",
    "accessibility": r"accessib\w*|caption\w*|narrat\w*|text.to.speech|screen reader",
    "audio": r"sound\w*|music\w*|audio|jukebox\w*|volume sliders?",
    "building": r"place(?:d|ment|able)|placing|breaking|destroying|slabs?|stairs?|fences?|doors?|walls?|mining|wood|planks?",
    "camera": r"camera\w*|first.person|third.person|field of view|fov|view bobbing|crosshair|scaling",
    "controls": r"mouse|keybind\w*|key bind\w*|gestures?|controller\w*|gamepad|keyboard|cursor|input",
    "crafting": r"craft(?:ing|ed|able)|recipe\w*|furnaces?|smelt\w*|brewing|enchant\w*",
    "creative": r"creative|pick(?:ing)? (?:a (?:targeted )?)?block|palettes?|spectator",
    "creatures": r"mobs?|animals?|wildlife|breeding|villagers?|traders?|companions?|pathfind\w*|spawn eggs?",
    "explosions": r"tnt|explod\w*|explosi\w*|blast resistance|flint (?:and|&) steel",
    "farming": r"farm\w*|crops?|saplings?|pollina\w*|harvest\w*|bone ?meal|planting|seedlings?",
    "fluids": r"(?:under|flowing |still )?water\w*|lava(?! chicken)\w*|fluids?|liquids?|bubble columns?|aquifers?",
    "gravity": r"falling[ _-]?(?:blocks?|sand|gravel|anvils?)|gravity|(?<!soul )sand|gravel|concrete powder",
    "held": r"held|(?:main|off)[ -]?hands?|in (?:the |your )?hand|holding|(?:item|arm) swing\w*|first.person",
    "inventory": r"inventor(?:y|ies)|hot[ -]?bars?|slots?|containers?|item stacks?|bundles?|stacking|chests?|decorated pots?|shift[ -]?click\w*|quick (?:move|transfer)\w*",
    "machines": r"redstone|pistons?|hoppers?|dispensers?|repeaters?|comparators?|observers?|droppers?|circuits?",
    "movement": r"movement|sprint\w*|jump\w*|swim\w*|crouch\w*|sneak\w*|climb\w*|collision\w*|hitbox\w*",
    "multiplayer": r"multiplayer|servers?|realms?|hosted|network\w*|reconnect\w*|disconnect\w*|lan|split.screen|broadcast\w*",
    "packs": r"resource packs?|data ?packs?|textures? packs?|skin packs?|mash.up packs?|add.ons?|scripts?|behavior packs?|components?",
    "performance": r"performance|frame.?(?:time|rate)s?|fps|memory|lag\w*|stutter\w*|optimi[sz]\w*",
    "progression": r"achievements?|advancements?|quests?|rewards?|treasure|loot|trials?|unlock\w*|experience points?",
    "rendering": r"render\w*|graphics|textures?|lighting|shaders?|flicker\w*|transparen\w*|visuals?",
    "saves": r"sav(?:e|es|ing|ed)|migrat\w*|conver(?:sion|t)\w*|backups?|world (?:upgrades?|list|format)|data loss|(?:re)?loading (?:the )?worlds?",
    "stability": r"crash\w*|freez(?:es|ing)|soft.?lock\w*|stability|hard.?lock\w*|hangs?",
    "terrain": r"biomes?|terrain|world (?:gen\w*|height)|caves?|oceans?|seeds?|chunks?|structures?|mountains?|trees?|ores?",
    "touch": r"(?<!silk )touch(?:screen|pad| controls?| ui| input| devices?| scheme| layout)|(?:using|with) touch|gestures?|joysticks?|pocket ui|swip\w*|tap(?:ping|ped)?",
    "travel": r"portals?|teleport\w*|minecarts?|boats?|mounts?|riding|wings?|flight|gliding|rails?|dimension\w*",
}
PATTERNS = {key: re.compile(rf"(?<![A-Za-z])(?:{value})(?![A-Za-z])", re.I) for key, value in TERMS.items()}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def lines(body):
    # Keep link labels and join inline markup without letting words run across list items.
    text = re.sub(r"</?(?:li|p|h[1-6]|td|div|br|pre)\b[^>]*>", "\n", body, flags=re.I)
    text = re.sub(r"</?(?:code|a)\b[^>]*>", " ", text, flags=re.I)
    text = html.unescape(re.sub(r"<[^>]*>", "", text))
    for line in text.splitlines():
        line = " ".join(line.split())
        if line and not re.fullmatch(rf"(?:cross.platform )?(?:{citations.TITLE} )?server jar:?", line, re.I):
            yield line


def release_rows():
    """Use the editorial tables as the single source of stage and release assignments."""
    for filename, edition in [("java.md", "Java"), ("bedrock.md", "Pocket")]:
        for number, line in enumerate(citations.read(DOCS / filename).splitlines(), 1):
            if line == "## Bedrock":
                edition = "Bedrock"
            if line == "## New Nintendo 3DS":
                edition = "3DS"
            if line.startswith("| ["):
                match = ROW.fullmatch(line)
                require(match, f"Malformed {filename} row at line {number}")
                version, url, summary, check, stage = match.groups()
                yield edition, version, url, summary, check, f"R{stage}"


def platform_rows():
    """Manually reviewed tables with per-patch links, outside the full-text cache."""
    for line in citations.read(DOCS / "early-mobile.md").splitlines():
        if line.startswith("| ["):
            match = MOBILE.fullmatch(line)
            require(match, f"Malformed early-mobile.md row {line}")
            version, url, evidence, summary, check, stage = match.groups()
            topics = " ".join(key for key, pattern in PATTERNS.items() if pattern.search(summary))
            yield dict(edition="Pocket", version=version, source=url, stage=f"R{stage}", channel="mobile",
                       evidence=evidence, summary=summary, check=check, topics=topics, tickets="")
    for row in read_csv(DOCS / "console.csv"):
        yield dict(row, channel="console")


def observations(topic):
    """Look up the reviewed observation for every release tagged in a topic study."""
    result = {}
    for line in citations.read(DOCS / STUDIES[topic]).splitlines():
        if line.startswith("| ["):
            match = re.fullmatch(r"\| \[([\d.]+)\]\((https://[^)]+)\) \| ([^|]+) \| ([^|]+) \|", line)
            require(match, f"Malformed {topic} row {line}")
            version, url, area, note = match.groups()
            require((version, url) not in result, f"Repeated {topic} observation at {url}")
            result[version, url] = (area, note)
    return result


def release_versions(article):
    """Allow explicit exceptions for the two unnumbered Java titles and shared hotfix posts."""
    if article["id"] in {360044911972, 360037384972}:
        return {"1.16" if article["id"] == 360044911972 else "1.15"}
    title = article["title"]
    match = re.search(r"\d+(?:\.\d+)+(?:\s*/\s*\d+(?:\.\d+)*)*", title)
    require(match, f"Review unnumbered release {title}")
    primary, *aliases = re.split(r"\s*/\s*", match.group())
    if "Java" in title and primary == "1.14.0":
        primary = "1.14"
    prefix = primary.rsplit(".", 1)[0] + "."
    return {primary, *(v if "." in v else prefix + v for v in aliases)}


def preview_versions(article):
    title = article["title"]
    if match := re.search(r"(\d+(?:\.\d+)+) build (\d+)", title, re.I):
        return {f"{match[1]}-build-{match[2]}"}
    if re.search(r"\d+\.\d+", title):
        return release_versions(article)
    return {title.strip()}  # The archive includes FAQ and transition notices.


def legacy_versions(article):
    title = html.unescape(article["title"])
    if title.startswith(citations.TITLE + " Beta "):
        labels = {title.split()[2], *re.findall(r"\b(1\.[\d._]+):", article["body"])}
        return {"b1.3b" if v == "1.3" else "b" + v for v in labels}
    versions = set(re.findall(r"1(?:\.\d+)+", title))
    # These entries explicitly roll earlier pre-releases into the final post.
    if versions == {"1.7.2"}:
        return {"1.7", "1.7.1", "1.7.2"}
    if versions == {"1.4.4"}:
        return {"1.4.3", "1.4.4"}
    return {"1.2.1"} if versions == {"1.2"} else versions


def snapshot_versions(article):
    """Recover grouped releases from change headings, never from incidental bug references."""
    # The publisher reused titles on these two pages. The body identifies
    # the newer snapshot in each case.
    corrected = {360027735772: "1.14.1-pre2", 360046692751: "20w30a"}
    title = article["title"].strip()
    primary = corrected.get(article["id"], archives.snapshot_version(title))
    labels = {primary}
    if "/" in title:
        labels.update(re.findall(r"\b\d{2}w\d{2}[a-z]\b", title.lower()))
    if match := re.search(r"(.*(?:pre-release|release candidate|snapshot) )\d+\s*,\s*(\d+)$", title, re.I):
        labels.add(archives.snapshot_version(match[1] + match[2]))

    def series(version):
        return re.sub(r"[a-z]$|-(?:rc|pre|snapshot)-?\d+$", "", version)

    for line in lines(article["body"]):
        heading = re.fullmatch(
            r"(?:changes|bugs fixed|new features|technical changes|fixed bugs|fixed issues) "
            rf"(?:in|for) (?:snapshot )?(?:{citations.TITLE}:?\s*(?:java edition)?[ -]*)?(\d.+)",
            line, re.I,
        )
        if not heading:
            continue
        value = archives.snapshot_version(heading[1])
        # Some issue headings retain a different week's identifier. Match
        # only this week or pre-release family when the title identifies it.
        if primary != title and series(value) != series(primary):
            continue
        if re.fullmatch(r"\d{2}w\d{2}[a-z]|[\d.]+-(?:rc|pre|snapshot)-?\d+", value):
            labels.add(value)
    if len(labels) > 1:
        labels.discard(title)
    # Early pre-releases use spaces in the manifest identifier.
    return {re.sub(r"^(1\.14(?:\.[12])?)-pre(\d+)$", r"\1 Pre-Release \2", v) for v in labels}


def documents():
    """Yield source URL, channel, edition, version, and raw body exactly once per source."""
    for channel in CHANNELS:
        sources = early.articles(archives.CACHE, channel) if channel in early.TABLES else archives.read(channel)
        for article in sources:
            url = FEEDBACK + str(article["id"]) if "id" in article else article["html_url"]
            body = article["body"]
            require(body, f"No article content at {url}")
            if channel == "previews":
                title = article["title"]
                versions = preview_versions(article)
                edition = "Pocket" if title.startswith(("MCPE", "WIN 10")) else "Bedrock"
            elif channel in {"snapshots", "archive"}:
                edition, versions = "Java", snapshot_versions(article)
            elif channel == "supplement":
                edition, versions = "Java", {article["version"]}
            elif channel == "development":
                edition, versions = "Java", archives.DEVELOPMENT[url.removeprefix(archives.NEWS)]
            elif channel == "legacy":
                edition, versions = "Java", legacy_versions(article)
            elif channel == "news":
                edition, versions = "Java", archives.ARTICLES[url.removeprefix(archives.NEWS)]
            elif channel in archives.PRESERVED:
                edition, versions = "Java", archives.PRESERVED[channel][url.removeprefix(archives.WAYBACK)]
            elif channel in early.TABLES:
                edition, versions = "Java", article["versions"]
            else:
                title = article["title"]
                edition = "Java" if "Java" in title else "3DS" if "3DS" in title else "Bedrock"
                if title.startswith("MCPE"):
                    edition = "Pocket"
                versions = release_versions(article)
            yield url, (channel, edition, sorted(versions), body)


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:16]


def describe(edition, version, channel, stage, source, body):
    text = "\n".join(lines(body))
    topics = " ".join(name for name, pattern in PATTERNS.items() if pattern.search(text))
    tickets = " ".join(sorted(set(m.upper() for m in TICKET.findall(text))))
    return dict(zip(FIELDS, [edition, version, channel, stage, source, topics, tickets, digest(text)]))


def csv_text(fields, records):
    buffer = io.StringIO()
    writer = csv.DictWriter(buffer, fieldnames=fields, lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
    return buffer.getvalue()


def build():
    docs = dict(documents())
    rows = []
    covered = set()
    for edition, version, url, _, _, stage in release_rows():
        require(url in docs, f"Unrecognized release source {url}")
        channel, expected_edition, versions, body = docs[url]
        require(edition == expected_edition, f"Edition mismatch at {url}")
        require(version in versions, f"{version} not in {versions} at {url}")
        covered.add((url, version))
        rows.append(describe(edition, version, channel, stage, url, body))
    for url, (channel, edition, versions, body) in docs.items():
        if channel in ("releases", "news", *archives.PRESERVED):
            for v in versions:
                require((url, v) in covered, f"Missing {edition} {v} at {url}")
        else:
            require(versions, f"Unidentified version at {url}")
            for version in versions:
                if (url, version) not in covered:
                    rows.append(describe(edition, version, channel, "", url, body))

    java = {r["version"] for r in rows if r["edition"] == "Java" and r["stage"]}
    bedrock = {r["version"] for r in rows if r["edition"] == "Bedrock" and r["stage"]}
    snapshots = {r["version"] for r in rows if r["edition"] == "Java" and not r["stage"]}
    for name in ("java", "legacy-java", "bedrock", "legacy-bedrock"):
        for entry in archives.read(name)["entries"]:
            v = entry["version"]
            if "bedrock" in name:
                present = ("1.21" if v == "1.21.0" else v) in bedrock
            else:
                present = v in (snapshots if entry["type"] == "snapshot" else java)
            require(present, f"Missing {name} launcher entry {v}")

    builds = []
    for entry in reversed(archives.read("manifest")["versions"]):
        v = entry["id"]
        builds.append({
            "version": v,
            "type": entry["type"],
            "timestamp": entry["releaseTime"],
            "coverage": "release" if v in java else "development" if v in snapshots else "metadata",
            "metadata": entry["url"],
        })
    return rows, builds


def read_csv(path):
    with path.open(encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source))
    for row in rows:
        if "source" in row:
            row["source"] = citations.resolve(row["source"])
    return rows


def compact_csv(rows):
    records = (dict(row, source=citations.key(row["source"])) for row in rows)
    return csv_text(rows[0].keys(), records)


def export_sources(target):
    """Offer direct links and the original CSV schema to users and downstream tools."""
    target.mkdir(exist_ok=True)
    for path in (INDEX, DOCS / "console.csv"):
        rows = read_csv(path)
        text = csv_text(rows[0].keys(), rows)
        (target / path.name).write_text(text, encoding="utf-8", newline="\n")
    (target / "index.html").write_text(citations.index(), encoding="utf-8", newline="\n")


def verify_sources():
    """Check section discovery, localization and related products against the local cache."""
    require(archives.read("locales")["locales"] == ["en-us"], "Review additional Feedback locales")
    directory = archives.read("directory")
    sections = {v["id"] for v in directory["sections"] if re.search("changelog|snapshot", v["name"], re.I)}
    require(not directory["next_page"] and sections == set(archives.SECTIONS.values()),
            "Review changed Feedback changelog sections")
    for name, number in archives.SECTIONS.items():
        for article in archives.read(name):
            require(article["locale"] == article["source_locale"] == "en-us" and article["section_id"] == number,
                    f"Review source language or section of article {article['id']}")

    sitemap = (archives.CACHE / "sitemap.xml").read_text(encoding="utf-8")
    canonical = set(re.findall(r"<loc>[^<]+?/article/([^<]+)</loc>", sitemap))
    alternatives = set(re.findall(r'href="[^"]+?/article/([^"]+)"', sitemap))
    require(canonical and alternatives and alternatives <= canonical,
            f"Review localized articles {alternatives - canonical}")
    require(set(archives.DEVELOPMENT) | set(archives.ARTICLES) <= canonical, "Recheck publisher sources")

    education = citations.read(DOCS / "education.md")
    article = archives.read("education")["article"]
    require(len(archives.read("education-index")) == 1 and
            article["html_url"] in archives.read("education-index")[0]["body"], "Review Education source")
    headings = re.findall(r'<h2 id="([^"]+)"[^>]*>(.*?)</h2>', article["body"], re.S)
    for anchor, raw in headings:
        heading = " ".join(lines(raw))
        if match := re.search(r"version ([\d.X]+)", heading):
            require(f"[{match[1]}]({article['html_url']}#{anchor})" in education, f"Missing {heading}")
    for version, source in re.findall(r"\[([\d.X]+)\]\((https://[^)]+)\)", education):
        require(source.startswith(article["html_url"] + "#") and source.split("#")[-1] in article["body"]
                and version in " ".join(lines(article["body"])), f"Recheck Education {version}")

    related = citations.read(DOCS / "dungeons.md")
    for game in ("dungeons", "legends", "dungeons2-launcher"):
        entries = archives.read(game)["entries"]
        if game != "dungeons2-launcher":
            legacy = archives.read(game + "-old")["entries"]
            require([(v["date"], v["version"]) for v in entries] == [(v["date"], v["version"]) for v in legacy],
                    f"Reconcile the two {game} feeds")
        for entry in entries:
            url = archives.LAUNCHER + "v2/" + entry["contentPath"]
            version = entry["version"]
            if version == ": November 2026 Balance Update":
                version = "Balance update"
            require(f"| {entry['date']} | [{version}]({url})" in related, f"Check {game} {version}")
    for article in archives.read("dungeons2"):
        require(FEEDBACK + str(article["id"]) in related, f"Missing Dungeons II article {article['id']}")
    print(f"Reviewed {len(canonical)} sitemap article paths and {len(alternatives)} alternate paths")


def verify_platforms(platforms, labels):
    guide = citations.read(DOCS / "console.md")
    seen = set()
    for row in platforms:
        edition, version, url = row["edition"], row["version"], row["source"]
        require(row["summary"] and row["check"] and row["stage"] in labels, f"Check case for {url}")
        require(set(row["topics"].split()) <= TERMS.keys(), f"Unknown platform topic at {url}")
        key = edition, version, row.get("date", "")
        require(key not in seen, f"Duplicate platform entry {key}")
        seen.add(key)
        if row["channel"] == "mobile":
            continue
        base, _, heading = url.partition("#:~:text=")
        require(edition in CONSOLES and base.startswith(citations.FORUM)
                and f"[{edition}]({base})" in guide, f"Check developer log for {edition} {version}")
        prefix = {"Xbox 360": "TU", "Xbox One": "CU"}.get(edition, "")
        number = version.removeprefix(prefix)
        require(version.startswith(prefix) and re.fullmatch(r"\d+(?:\.\d+)?", number)
                and re.search(rf"(?<![\d.]){re.escape(number)}(?![\d.])", unquote(heading)),
                f"Check patch heading at {url}")
        require(all(re.fullmatch(r"MCCE-\d+", ticket) for ticket in row["tickets"].split()),
                f"Check console ticket at {url}")
        if row["date"]:
            date.fromisoformat(row["date"])
        else:
            require(edition == "Xbox 360" and version in {"TU2", "TU3", "TU4", "TU5"}, f"Missing date at {url}")
    consoles = [r for r in platforms if r["channel"] == "console"]
    for edition in CONSOLES:
        count = sum(r["edition"] == edition for r in consoles)
        require(re.search(rf"\| \[{edition}\]\([^)]+\) \| {count} \|", guide), f"Check {edition} count")
    for label in labels:
        count = sum(r["stage"] == label for r in consoles)
        require(f"| [{label}](README.md#{label.lower()}) | {count} |" in guide, f"Check console {label} count")


def verify(rows, builds):
    stages = json.loads((DOCS / "milestones.json").read_text(encoding="utf-8"))
    labels = {f"R{i}" for i in range(1, len(stages) + 1)}
    for i, stage in enumerate(stages, 1):
        require(stage["title"].startswith(f"R{i} "), "Roadmap stages must be ordered")
        require(stage["issues"] and all("- [ ]" in issue["body"] for issue in stage["issues"]),
                f"R{i} needs an acceptance checklist")
    require({r["stage"] for r in rows if r["stage"]} == labels, "Stage references disagree")
    keys = {(r["edition"], r["version"], r["source"]) for r in rows}
    require(len(keys) == len(rows), "Repeated version and source")
    published = [(e, v, url, s) for e, v, url, _, _, s in release_rows()]
    indexed = [(r["edition"], r["version"], r["source"], r["stage"]) for r in rows if r["stage"]]
    require(published == indexed and len(set(published)) == len(published), "Release tables and CSV disagree")
    for topic in STUDIES:
        reviewed = set(observations(topic))
        tagged = {(r["version"], r["source"]) for r in rows if r["stage"] and topic in r["topics"].split()}
        require(reviewed == tagged, f"Review {topic} entries: {reviewed ^ tagged}")
    origins = {c: FEEDBACK for c in archives.SECTIONS}
    origins.update({c: archives.WAYBACK for c in archives.PRESERVED})
    origins.update({c: early.ARCHIVE for c in early.TABLES})
    origins.update(news=archives.NEWS, legacy=archives.LEGACY_NEWS,
                   development=archives.NEWS, supplement=archives.LAUNCHER + "v2/")
    for row in rows:
        require(row["channel"] in CHANNELS, f"Unknown channel for {row['source']}")
        require(row["source"].startswith(origins[row["channel"]]), f"Unexpected source {row['source']}")
        require(all(TICKET.fullmatch(t) for t in row["tickets"].split()), f"Bad ticket at {row['source']}")
        require(set(row["topics"].split()) <= TERMS.keys(), f"Unknown topic at {row['source']}")
        require(re.fullmatch("[a-f0-9]{16}", row["digest"]), "Missing article digest")
    release_ids = {b["version"] for b in builds if b["type"] == "release"}
    java = {v for e, v, _, _ in indexed if e == "Java"}
    require(java == (release_ids - {"1.7.3"}) | {"1.0.1", "1.5"}, "Java release roster differs from manifest")
    require(len({b["version"] for b in builds}) == len(builds), "Duplicate launcher build")
    for channel, (table, kinds) in early.TABLES.items():
        historic = [(v, url) for v, url, _, _ in early.rows(channel)]
        indexed_history = [(r["version"], r["source"]) for r in rows if r["channel"] == channel]
        require(Counter(historic) == Counter(indexed_history), f"{table.name} differs from CSV")
        require({v for v, _ in historic} <= {b["version"] for b in builds if b["type"] in kinds},
                f"Check {channel} identifiers against launcher metadata")
        require(all(r["edition"] == "Java" and not r["stage"] for r in rows if r["channel"] == channel),
                "Archived test builds cannot receive release assignments")
    development = {r["version"] for r in rows if r["edition"] == "Java" and not r["stage"]}
    for build in builds:
        version = build["version"]
        expected = "release" if version in java else "development" if version in development else "metadata"
        require(build["coverage"] == expected, f"Incorrect coverage for {version}")
        metadata = re.fullmatch(r"https://piston-meta.mojang.com/v1/packages/[a-f0-9]{40}/([^/]+)\.json",
                                build["metadata"])
        require(metadata and unquote(metadata[1]) == version, f"Invalid metadata link for {version}")
    platforms = list(platform_rows())
    verify_platforms(platforms, labels)
    stats = Counter(r["edition"] for r in rows + platforms if r["stage"])
    archives_seen = Counter({c: len({r["source"] for r in rows if r["channel"] == c}) for c in CHANNELS})
    print(f"Release and platform rows {sum(stats.values())} {dict(stats)}")
    print(f"Articles {dict(archives_seen)}")
    print(f"Java builds {len(builds)} {dict(Counter(b['coverage'] for b in builds))}")
    print(f"Unique ticket labels {len({t for r in rows + platforms for t in r['tickets'].split()})}")


def search_rows(include_platforms=True):
    """Reuse the same editorial summaries in the command line and browser views."""
    summaries = {(v, url): (summary, check) for _, v, url, summary, check, _ in release_rows()}
    for channel in early.TABLES:
        summaries.update({(v, url): (f"{summary} ({author})", "") for v, url, author, summary in early.rows(channel)})
    for row in read_csv(INDEX):
        key = row["version"], row["source"]
        if key in summaries:
            row["summary"], row["check"] = summaries[key]
        yield row
    if include_platforms:
        yield from platform_rows()


def explorer():
    """Render one portable page without fetching or embedding the original articles."""
    stages = json.loads((DOCS / "milestones.json").read_text(encoding="utf-8"))
    roadmap = citations.read(DOCS / "README.md")
    issues = re.findall(r"\[Tracking issue #(\d+)\]", roadmap)
    require(len(issues) == len(stages), "Check milestone issue links")
    for stage, issue in zip(stages, issues):
        del stage["issues"]
        stage["description"] = stage["description"].partition(" [Research")[0]
        stage["issue"] = issue
    studies = {topic: observations(topic) for topic in STUDIES}
    rows = list(search_rows())
    for row in rows:
        row.pop("digest", None)
        for topic, study in studies.items():
            key = row["version"], row["source"]
            if key in study:
                row[topic] = " · ".join(study[key])
    for build in read_csv(BUILDS):
        if build["coverage"] == "metadata":
            rows.append(dict(edition="Java", version=build["version"], channel=build["type"],
                             source=build["metadata"], gap=build["timestamp"][:10], topics="", tickets=""))
    require(all(r["source"].startswith("https://") for r in rows), "Expected HTTPS links in export")
    # Prevent text inside a JSON string from closing the script element.
    data = json.dumps(dict(stages=stages, rows=rows), separators=(",", ":")).replace("<", "\\u003c")
    template = Path(__file__).with_name("explorer.html").read_text(encoding="utf-8")
    require(template.count("<!--DATA-->") == 1, "Check explorer template")
    return template.replace("<!--DATA-->", data)


def find(args):
    docs = dict(documents()) if args.text else None
    reviewed = observations(args.topic) if args.topic in STUDIES else {}
    if args.area:
        require(reviewed, f"--area requires a topic study: {', '.join(STUDIES)}")
    for row in search_rows(include_platforms=docs is None and not args.area):
        if not row["stage"] and not args.include_development:
            continue
        if args.edition and row["edition"] != args.edition:
            continue
        if args.version and row["version"] != args.version:
            continue
        if args.topic and args.topic not in row["topics"].split():
            continue
        if args.ticket and args.ticket.upper() not in row["tickets"].split():
            continue
        if args.stage and args.stage != row["stage"]:
            continue
        url = row["source"]
        key = row["version"], url
        area, observation = reviewed.get(key, ("", ""))
        if args.area and area.casefold() != args.area.casefold():
            continue
        suffix = ""
        if docs is not None:
            require(url in docs, f"Missing article at {url}. Refresh the source cache.")
            fragments = list(lines(docs[url][3]))
            require(digest("\n".join(fragments)) == row["digest"], f"Source changed at {url}. Rebuild first.")
            matches = [str(i) for i, line in enumerate(fragments, 1) if args.text.casefold() in line.casefold()]
            if not matches:
                continue
            suffix = " fragments " + ", ".join(matches)
        context = row.get("date") or row.get("evidence")
        if context:
            suffix += f" ({context})"
        print(f"{row['edition']} {row['version']} {row['stage'] or row['channel']} {url}{suffix}")
        if observation:
            print(f"  [{area}] {observation}")
        if args.summary:
            if row.get("summary"):
                print("  " + row["summary"])
            if row.get("check"):
                print("  [RustCraft check] " + row["check"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("build", help="regenerate CSV files from the downloaded sources")
    actions.add_parser("export", help="export an offline explorer, clickable source index and full-URL CSV files")
    resolve = actions.add_parser("resolve", help="print direct URLs for roadmap source keys")
    resolve.add_argument("keys", nargs="+")
    check = actions.add_parser("check", help="validate the checked-in tables offline")
    check.add_argument("--cache", action="store_true", help="also reproduce the CSV files from the archive cache")
    search = actions.add_parser("find", help="search local metadata and print direct source links")
    search.add_argument("--edition", choices=["Java", "Pocket", "Bedrock", "3DS", *CONSOLES])
    search.add_argument("--version")
    search.add_argument("--topic", choices=TERMS)
    search.add_argument("--area", help="narrow a reviewed fluids or gravity study, e.g. Flow")
    search.add_argument("--summary", action="store_true", help="also show reviewed summaries where available")
    search.add_argument("--ticket")
    search.add_argument("--stage")
    search.add_argument("--include-development", action="store_true",
                        help="include test builds, supporting pages and secondary announcements")
    search.add_argument("--text", help="literal phrase in cached articles only, excluding early mobile and console")
    args = parser.parse_args()
    if args.action == "find":
        find(args)
    elif args.action == "resolve":
        try:
            print(*(citations.resolve(key) for key in args.keys), sep="\n")
        except ValueError as error:
            parser.error(str(error))
    elif args.action == "export":
        verify(read_csv(INDEX), read_csv(BUILDS))
        # dist/ is reserved for the exact set of signed-off release assets.
        path = DOCS.parents[1] / "target" / "release-explorer.html"
        path.parent.mkdir(exist_ok=True)
        path.write_text(explorer(), encoding="utf-8", newline="\n")
        export_sources(path.parent / "references")
        print(f"Open {path} or {path.parent / 'references/index.html'} in a browser")
    elif args.action == "check" and not args.cache:
        verify(read_csv(INDEX), read_csv(BUILDS))
    else:
        verify_sources()
        rows, builds = build()
        verify(rows, builds)
        for path, data in [(INDEX, rows), (BUILDS, builds)]:
            result = compact_csv(data) if path == INDEX else csv_text(data[0].keys(), data)
            if args.action == "build":
                path.write_text(result, encoding="utf-8", newline="\n")
            else:
                require(path.read_text(encoding="utf-8") == result, f"Regenerate {path.name} and review changes")


if __name__ == "__main__":
    main()
