"""Resolve the roadmap's source keys without network requests or downloaded data."""

import csv
import html
import re
from pathlib import Path

DOCS = Path(__file__).resolve().parents[2] / "docs"
TITLE = "Minecraft"
SLUG = TITLE.lower() + "-"
PUBLISHER = "Minecraft.net"
NEWS = "https://www.minecraft.net/en-us/"
FEEDBACK = "https://feedback.minecraft.net/"
EDUCATION = "https://edusupport.minecraft.net/"
WAYBACK = "https://web.archive.org/web/"
FORUM = "https://www.minecraftforum.net/forums/"
EDITION = FORUM + SLUG + "editions/" + SLUG
LEGACY_NEWS = "http://minecraft.net/en-us/article/" + SLUG
STORE = "itunes.apple.com/us/app/minecraft-pocket-edition/"

# One-off publications stay clickable on GitHub. The table is also the registry
# for these keys, so a source correction only needs to be made once.
DIRECT_LINKS = re.findall(
    r"^\| \[([\w-]+:[\w-]+)\]\((https://[^)\s]+)\) \|",
    (DOCS / "roadmap" / "citations.md").read_text(encoding="utf-8"), re.M,
)
DIRECT = dict(DIRECT_LINKS)
DIRECT_KEYS = {url: name for name, url in DIRECT_LINKS}
if len(DIRECT) != len(DIRECT_LINKS) or len(DIRECT_KEYS) != len(DIRECT_LINKS):
    raise ValueError("Duplicate source key or URL in citations.md")

# Keep stable article IDs, slugs, anchors and text fragments in the rows.
PREFIXES = {
    "feedback": FEEDBACK + "hc/en-us/articles/",
    "directory": FEEDBACK + "api/v2/help_center/",
    "section": FEEDBACK + "hc/en-us/sections/",
    "education": DIRECT["publisher:education"] + "#",
    "wiki": "https://minecraft.wiki/w/",
    "release": NEWS + "article/" + SLUG,
    "news": NEWS + "article/",
    "launcher": "https://mcupdate.tumblr.com/post/",
}
LOGS = {
    "xbox360": "xbox-360-edition/mcx360-discussion/2064202-mcxbla-title-update-change-logs",
    "xboxone": "xbox-one-edition/mcxone-discussion/2230175-xbox-one-content-update-change-logs",
    "ps3": f"playstation-3-edition/mcps3-discussion/2070908-{SLUG}playstation-3-edition-patch-change-logs",
    "ps4": "playstation-4-edition/mcps4-discussion/2230179-ps4-patch-change-logs",
    "vita": f"playstation-vita/mcpsvita-discussion-2/2242711-{SLUG}playstation-vita-edition-patch-change",
    "wiiu": f"wii-u-edition/mcwiiu-discussion/2600838-{SLUG}wiiu-edition-patch-change-logs",
    "switch": f"nintendo-switch/mcswitch-discussion/2822437-{SLUG}switch-edition-patch-change-logs",
}

# The original protocol, port, slash count and capture time all matter.
ORIGINS = {
    "original": "/",
    "mojang": "/https://mojang.com/{}/{}/" + SLUG,
    "mojang-http": "/http://mojang.com/{}/{}/" + SLUG,
    "mojang-www": "/https://www.mojang.com/{}/{}/" + SLUG,
    "mojang-www-http": "/http://www.mojang.com/{}/{}/" + SLUG,
    "developer": "/https://notch.tumblr.com/post/{}/" + SLUG,
    "developer-http": "/http://notch.tumblr.com/post/{}/" + SLUG,
    "ios": "/https://" + STORE,
    "ios-http": "/http://" + STORE,
    "android": "/https://play.google.com/store/apps/details?id=com.mojang.minecraftpe",
    "feed": "if_/https://minecraft.net/en-us/feeds/community-content/rss",
}


def captures(path):
    by_id = {}
    with path.open(encoding="utf-8", newline="") as file:
        reader = csv.reader(file)
        if next(reader, None) != ["capture", "origin", "article"]:
            raise ValueError("Check the archive table header")
        for stamp, site, slug in reader:
            if not re.fullmatch("[0-9]{14}", stamp) or stamp in by_id:
                raise ValueError(f"Invalid or duplicate archive timestamp {stamp}")
            if site not in ORIGINS or (site == "original" and not slug.startswith(("http://", "https://"))):
                raise ValueError(f"Unknown archive source {site} at {stamp}")
            if re.search(r"\s", slug) or (not slug) != (site in {"feed", "android"}):
                raise ValueError(f"Invalid archive path at {stamp}")
            template = ORIGINS[site]
            *fields, suffix = slug.split("/", template.count("{}"))
            if len(fields) != template.count("{}") or not all(re.fullmatch("[0-9]+", f) for f in fields):
                raise ValueError(f"Invalid archived article {slug}")
            by_id[stamp] = WAYBACK + stamp + template.format(*fields) + suffix
    return by_id


ARCHIVE = captures(DOCS / "roadmap" / "captures.csv")
TIMESTAMPS = {url: stamp for stamp, url in ARCHIVE.items()}


def key(url):
    """Encode recurrent sources. Keep other URLs, including new captures, intact."""
    if url in DIRECT_KEYS:
        return DIRECT_KEYS[url]
    if url in TIMESTAMPS:
        return "archive:" + TIMESTAMPS[url]
    for platform, thread in LOGS.items():
        base = EDITION + thread
        if url == base or url.startswith(base + "#:~:text="):
            return "log:" + platform + url.removeprefix(base)
    for name, base in PREFIXES.items():
        if url.startswith(base):
            suffix = url.removeprefix(base)
            if not suffix or (name == "feedback" and not re.fullmatch("[0-9]+", suffix)):
                return url
            if name == "launcher":
                number, sep, title = suffix.partition("/")
                if not sep or not title.startswith(SLUG):
                    return url
                suffix = number + "/" + title.removeprefix(SLUG)
            return name + ":" + suffix
    return url


def resolve(source):
    """Accept both citation keys and direct HTTPS links in original exports."""
    if source in DIRECT:
        return DIRECT[source]
    if source.startswith("https://"):
        return source
    name, sep, suffix = source.partition(":")
    if not sep or not suffix or re.search(r"\s", suffix) or ".." in suffix.split("/") or suffix.startswith("/"):
        raise ValueError(f"Malformed source {source}")
    if name == "archive" and suffix in ARCHIVE:
        return ARCHIVE[suffix]
    if name == "log":
        platform, marker, heading = suffix.partition("#:~:text=")
        if platform in LOGS and (not marker or heading):
            return EDITION + LOGS[platform] + marker + heading
    if name in PREFIXES:
        if name == "feedback" and not re.fullmatch("[0-9]+", suffix):
            raise ValueError(f"Invalid feedback article {source}")
        if name == "launcher":
            number, _, title = suffix.partition("/")
            if not re.fullmatch("[0-9]+", number) or not title:
                raise ValueError(f"Invalid launcher article {source}")
            suffix = number + "/" + SLUG + title
        return PREFIXES[name] + suffix
    raise ValueError(f"Unknown source {source}")


LINK = re.compile(r"\[([^\]\n]+?) · `([^`\n]+)`\]\(((?:\.\./)*(?:roadmap/)?citations\.md(?:#direct-links)?)\)")


def read(path):
    """Restore Markdown links before checking the original editorial formats."""
    text = path.read_text(encoding="utf-8")
    return LINK.sub(lambda m: f"[{m[1]}]({resolve(m[2])})", text)


def index():
    """Generate an offline page of direct links for all keyed Markdown citations."""
    lines = [
        '<!doctype html><html lang="en"><meta charset="utf-8"><title>RustCraft sources</title>',
        '<meta name="viewport" content="width=device-width, initial-scale=1">',
        '<style>body{max-width:65em;margin:auto;padding:1em;font:1em/1.6 system-ui;overflow-wrap:anywhere}</style>',
        '<h1>RustCraft sources</h1><p>Find a source key or version on this page.</p>',
    ]
    for folder in ("roadmap", "v1"):
        for path in sorted((DOCS / folder).rglob("*.md")):
            rows = LINK.findall(path.read_text(encoding="utf-8"))
            if rows:
                lines.append(f"<h2>{html.escape(str(path.relative_to(DOCS)))}</h2><ul>")
                for label, source, _ in rows:
                    url = html.escape(resolve(source))
                    lines.append(f'<li><a href="{url}">{html.escape(label)}</a> · '
                                 f'<code>{html.escape(source)}</code></li>')
                lines.append("</ul>")
    lines.append("</html>")
    return "\n".join(lines) + "\n"
