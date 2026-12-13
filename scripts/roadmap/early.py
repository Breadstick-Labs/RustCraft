"""Index preserved Java development announcements separately from release assignments."""

import hashlib
import html
import json
import re
import time
import xml.etree.ElementTree as ET
from pathlib import Path

DOCS = Path(__file__).resolve().parents[2] / "docs" / "roadmap"
TABLES = {
    "historical": (DOCS / "development.md", {"snapshot"}),
    "alpha-beta": (DOCS / "alpha-beta.md", {"old_alpha", "old_beta"}),
}
ARCHIVE = "https://web.archive.org/web/"
POST = re.compile(
    re.escape(ARCHIVE) + r"\d{14}/https?://(?:"
    r"(?:www\.)?mojang\.com(?::80)?/20\d{2}/\d{2}/[a-zA-Z0-9_-]+/?|"
    r"notch\.tumblr\.com/post/\d+/(?:[a-zA-Z0-9_-]+/?)?|"
    r"twitter\.com/(?:Dinnerbone|notch)/status/\d+)", re.I,
)
# These archive frames expose the publisher's original RSS. Restrict each feed to
# a single dated item. The publishers later rewrote the linked pages in place.
MOJANG = "if_/https://mojang.com/feed/"
MINECRAFT = "if_/https://minecraft.net/en-us/feeds/community-content/rss"
FEEDS = {
    ARCHIVE + "20131122122320" + MOJANG: (
        "https://mojang.com/2013/11/minecraft-snapshot-13w47a-twitch-tv-broadcasting/", "13w47c",
    ),
    ARCHIVE + "20140407225009" + MOJANG: (
        "https://mojang.com/2014/04/minecraft-1-7-6-pre-release/", "1.7.6 pre-release 2",
    ),
    ARCHIVE + "20170511104218" + MINECRAFT: (
        "http://minecraft.net/en-us/article/minecraft-112-pre-release-1", "1.12 Pre-Release 1",
    ),
    ARCHIVE + "20170914095433" + MINECRAFT: (
        "http://minecraft.net/en-us/article/minecraft-java-edition-1122-pre-release", "1.12.2 Pre-release",
    ),
}
# Repeated setup instructions would tag almost every test build with access,
# multiplayer and saves. Keep substantive server notes and all ticket lines.
SETUP = re.compile(
    r"^(?:To get (?:snapshots?|pre-releases?|the (?:snapshot|pre-release))\b|"
    r"Snapshots can corrupt your world|Please report any and all bugs|"
    r"// The Minecraft\b|Server files\b|"
    r"(?:(?:Server )?Cross-platform (?:server )?jar|Windows(?: EXE)?|Mac/OSX|Linux/Other|"
    r"Client|Server|Minecraft server jar)(?::\s*https?://|:?$))", re.I,
)
PRE2 = ARCHIVE + "20181019100450/https://minecraft.net/nl-nl/article/minecraft-java-edition-1132"


def rows(channel):
    """The editorial table records the byline and exact builds covered by a grouped notice."""
    table, _ = TABLES[channel]
    for number, line in enumerate(table.read_text(encoding="utf-8").splitlines(), 1):
        if not line.startswith("| ["):
            continue
        row = re.fullmatch(r"\| \[([\w.-]+)\]\((https://[^)]+)\) \| ([^|]+) \| ([^|]+) \|", line)
        if not row or (row[2] not in FEEDS and row[2] != PRE2 and not POST.fullmatch(row[2])):
            raise ValueError(f"Check archived source on line {number} of {table.name}")
        yield row.groups()


def plain_text(raw):
    text = re.sub(r"<(?:script|style)\b[^>]*>.*?</(?:script|style)>", "", raw, flags=re.I | re.S)
    text = re.sub(r"</?(?:li|p|div|br|ul|article|blockquote|h[1-6])\b[^>]*>", "\n", text, flags=re.I)
    text = html.unescape(re.sub(r"<[^>]*>", "", text))
    return "\n".join(" ".join(line.split()) for line in text.splitlines() if line.strip())


def feed_item(url, page):
    permalink, identifier = FEEDS[url]
    items = [item for item in ET.fromstring(page).findall("./channel/item")
             if item.findtext("link") == permalink]
    if len(items) != 1:
        raise ValueError(f"Missing or ambiguous RSS item at {url}")
    item = items[0]
    title = plain_text(item.findtext("title", ""))
    byline = item.findtext("{http://purl.org/dc/elements/1.1/}creator")
    if url.endswith(MOJANG) and not byline:
        raise ValueError(f"Missing RSS byline at {url}")
    text = item.findtext("{http://purl.org/rss/1.0/modules/content/}encoded") or item.findtext("description")
    body = plain_text(text or "")
    if not body or identifier not in title + "\n" + body:
        raise ValueError(f"Missing build in RSS item at {url}")
    return {"html_url": url, "author": byline or "Minecraft.net", "title": title, "body": body}


def parse(url, page):
    """Keep the author's notice only. Neither binaries nor linked media are requested."""
    if url in FEEDS:
        return feed_item(url, page)
    if url == PRE2:
        # The Dutch edition preserved the English article with a separate section for each build.
        text = plain_text(page)
        section = re.search(r"Changes in 1\.13\.2-pre2\n(.+?)\nGet the snapshot", text, re.S)
        by = re.search(r"Geschreven door\n([^\n]+)\nGepubliceerd", text)
        if not section or not by:
            raise ValueError(f"Missing pre-release section or byline at {url}")
        return {"html_url": url, "author": by[1], "title": "1.13.2-pre2", "body": section[1]}
    if not POST.fullmatch(url):
        raise ValueError(f"Unexpected development source {url}")
    if "/notch.tumblr.com/" in url:
        number = url.split("/post/")[1].split("/")[0]
        article = re.search(rf'<article\b[^>]*data-post-id="{number}"[^>]*>(.+?)</article>', page, re.S)
        post = article and re.search(r'<div class="post-content">(.+?)</section>', article[1], re.S)
        body = post and plain_text(post[1].partition('<section')[0])
        if not body:
            raise ValueError(f"Missing original developer blog entry at {url}")
        return {"html_url": url, "author": "Notch", "title": body.splitlines()[0], "body": body}
    if "/twitter.com/" in url:
        author, _, status = url.split("/twitter.com/")[1].split("/")
        # Only the exact permalink, never a quoted message or a bystander's reply.
        post = re.search(rf'<div\b[^>]*\bdata-tweet-id="{status}"[^>]*>', page, re.S)
        if not post or f'data-screen-name="{author}"'.casefold() not in post[0].casefold():
            raise ValueError(f"Missing developer post at {url}")
        section = page[post.end():].partition('data-tweet-id="')[0]
        item = re.search(r'<p[^>]*class="[^"]*\btweet-text\b[^"]*"[^>]*>(.*?)</p>', section, re.S)
        if not item or not plain_text(item[1]):
            raise ValueError(f"Missing developer text at {url}")
        return {"html_url": url, "author": author, "title": "", "body": plain_text(item[1])}

    title = re.search(r"<title>(.*?)</title>", page, re.S)
    body = re.search(
        r'<(?:div class="format_text entry-content"|article class="single-post post-content")>'
        r'(.*?)</(?:div|article)>', page, re.S,
    )
    if not title or not body:
        raise ValueError(f"Missing Mojang post at {url}")
    header = re.search(r"<h1[^>]*>.*?</h1>(.{1,2500}?)$", page[:body.start()], re.S)
    by = header and re.search(r"\bby\s+(.+?)(?:\s+on\b|\n|$)", plain_text(header[1]), re.I)
    if not by:
        raise ValueError(f"Missing byline at {url}")
    return {"html_url": url, "title": plain_text(title[1]), "author": by[1].strip(),
            "body": plain_text(body[1])}


def cache_file(cache, url):
    return cache / "development" / (hashlib.sha256(url.encode()).hexdigest() + ".json")


def identifies_build(version, text):
    # The 2010 post names the Halloween Update. The publisher later supplied
    # its numbered title, linked in alpha-beta.md. All other rows require
    # the exact version to avoid assigning a family post to an unnamed hotfix.
    if version == "a1.2.0":
        return "Halloween Update" in text
    number = re.escape(version[1:])
    return bool(re.search(rf"(?<![\d.]){number}(?!\.\d|[_\da-z])", text))


def refresh(cache, fetch, resume=False):
    """Each capture has an immutable URL. Save per page so long downloads can resume."""
    (cache / "development").mkdir(exist_ok=True)
    urls = dict.fromkeys(url for channel in TABLES for _, url, _, _ in rows(channel))
    count = 0
    for url in urls:
        path = cache_file(cache, url)
        if resume and path.is_file():
            continue
        if count:
            time.sleep(1.5)
        article = parse(url, fetch(url, html=True))
        path.write_text(json.dumps(article, ensure_ascii=False), encoding="utf-8")
        count += 1
        if count % 10 == 0:
            print(f"Archived development notices downloaded: {count}", flush=True)
    print(f"Archived development sources: {len(urls)}", flush=True)


def articles(cache, channel):
    groups = {}
    for version, url, author, _ in rows(channel):
        if url not in groups:
            path = cache_file(cache, url)
            if not path.exists():
                raise ValueError(f"Missing {url}. Run archives.py --resume")
            article = json.loads(path.read_text(encoding="utf-8"))
            if article["html_url"] != url or not article["body"]:
                raise ValueError(f"Check cached snapshot {url}")
            text = "\n".join(line for line in article["body"].splitlines() if not SETUP.match(line))
            groups[url] = dict(article, versions=[], body=html.escape(text))
        if groups[url]["author"].casefold() != author.casefold():
            raise ValueError(f"Byline mismatch for {version}")
        body = groups[url]["body"]
        if channel == "alpha-beta" and not identifies_build(version, body):
            raise ValueError(f"Developer post does not identify {version}")
        if channel == "historical" and "/twitter.com/" in url and version not in body:
            raise ValueError(f"Developer post does not identify {version}")
        groups[url]["versions"].append(version)
    return groups.values()
