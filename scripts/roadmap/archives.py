"""Read public Minecraft release metadata. Only the local, ignored cache stores prose."""

import json
import re
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import early

CACHE = Path(__file__).resolve().parent / ".cache"
FEEDBACK_API = "https://feedback.minecraft.net/api/v2/help_center/"
SECTIONS = {
    "releases": 360001186971,
    "snapshots": 360002267532,
    "previews": 360001185332,
    "archive": 360002480951,
    "education-index": 360001293291,
    "dungeons2": 49286492925453,
}
MANIFEST = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"
LAUNCHER = "https://launchercontent.mojang.com/"
SOURCES = {
    "manifest": MANIFEST,
    "java": LAUNCHER + "v2/javaPatchNotes.json",
    "bedrock": LAUNCHER + "v2/bedrockPatchNotes.json",
    "legacy-java": LAUNCHER + "javaPatchNotes.json",
    "legacy-bedrock": LAUNCHER + "bedrockPatchNotes.json",
    "locales": FEEDBACK_API + "locales.json",
    "directory": FEEDBACK_API + "en-us/sections.json?per_page=100",
    "education": "https://edusupport.minecraft.net/api/v2/help_center/en-us/articles/360047556451.json",
    "dungeons": LAUNCHER + "v2/dungeonsPatchNotes.json",
    "dungeons-old": LAUNCHER + "dungeonsPatchNotes.json",
    "dungeons2-launcher": LAUNCHER + "v2/dungeons2PatchNotes.json",
    "legends": LAUNCHER + "v2/legendsPatchNotes.json",
    "legends-old": LAUNCHER + "legendsPatchNotes.json",
}
ARTICLES = {
    "minecraft-1112-released": ["1.11.1", "1.11.2"],
    "world-color-released": ["1.12"],
    "minecraft-1121-released": ["1.12.1"],
    "minecraft-1122-released": ["1.12.2"],
    "minecraft-1131-released": ["1.13.1"],
    "minecraft-java-edition-1132": ["1.13.2"],
    "minecraft-java-edition-26-1-2": ["26.1.2"],
}
NEWS = "https://www.minecraft.net/en-us/article/"
SITEMAP = "https://www.minecraft.net/en-us/sitemap.xml"
LEGACY_NEWS = "https://mcupdate.tumblr.com/"
WAYBACK = "https://web.archive.org/web/"
# Some posts were updated in place. Pin the captures that cover each hotfix.
PRESERVED = {
    "mojang": {
        "20120302113924/http://www.mojang.com/2012/03/minecraft-1-2-is-out//": ["1.2.2"],
        "20140413185151/https://mojang.com/2014/04/minecraft-1-7-6/": ["1.7.6","1.7.7","1.7.8"],
        "20150219205751/https://mojang.com/2015/02/minecraft-1-8-2-is-now-available/": ["1.8.2"],
        "20150523180752/https://mojang.com/2015/05/minecraft-1-8-5-security-release/": ["1.8.5"],
        "20160330191727/https://mojang.com/2016/03/minecraft-191/": ["1.9.1","1.9.2"],
        "20160516005559/http://www.mojang.com/2016/05/minecraft-193/": ["1.9.3","1.9.4"],
        "20160623134608/http://www.mojang.com/2016/06/minecraft-1101/": ["1.10.1","1.10.2"],
    },
    "developer": {
        "20130731192133/https://twitter.com/jeb_/status/139688276922613761": ["1.0.1"],
        "20180610213249/https://twitter.com/SeargeDP/status/674573431317405696": ["1.8.9"],
    },
}

# These articles fill launcher build gaps. Slugs often retain the first build
# even after the publisher adds notes for more builds to the same article.
DEVELOPMENT = {
    "snapshot-16w50a": ["16w50a"],
    "minecraft-snapshot-17w06a": ["17w06a"],
    "minecraft-snapshot-17w13a": ["17w13a","17w13b"],
    "minecraft-snapshot-17w14a": ["17w14a"],
    "minecraft-snapshot-17w15a": ["17w15a"],
    "minecraft-snapshot-17w16b": ["17w16a","17w16b"],
    "minecraft-snapshot-17w17a": ["17w17a","17w17b"],
    "minecraft-snapshot-17w18a": ["17w18a","17w18b"],
    "minecraft-snapshot-17w31a": ["17w31a","1.12.1-pre1"],
    "minecraft-snapshot-17w43a": ["17w43a","17w43b"],
    "minecraft-snapshot-17w45a": ["17w45a","17w45b"],
    "minecraft-snapshot-17w46a": ["17w46a"],
    "minecraft-snapshot-17w47a": ["17w47a","17w47b"],
    "minecraft-snapshot-17w48a": ["17w48a"],
    "minecraft-snapshot-17w49a": ["17w49a","17w49b"],
    "minecraft-snapshot-17w50a": ["17w50a"],
    "minecraft-snapshot-18w01a": ["18w01a"],
    "minecraft-snapshot-18w03a": ["18w03a","18w03b"],
    "minecraft-snapshot-18w05a": ["18w05a"],
    "minecraft-snapshot-18w06a": ["18w06a"],
    "minecraft-snapshot-18w07a": ["18w07a","18w07b","18w07c"],
    "minecraft-snapshot-18w08a": ["18w08a","18w08b"],
    "minecraft-snapshot-18w09a": ["18w09a"],
    "minecraft-snapshot-18w30a": ["18w30a","18w30b"],
    "minecraft-snapshot-18w31a": ["18w31a"],
    "minecraft-snapshot-18w32a": ["18w32a"],
    "minecraft-snapshot-18w33a": ["18w33a","1.13.1-pre1","1.13.1-pre2"],
    "minecraft-snapshot-18w44a": ["18w44a"],
    "minecraft-snapshot-19w11": ["19w11b"],
    "minecraft-snapshot-19w45a": ["19w45b"],
    "minecraft-snapshot-19w46a": ["19w46b"],
    "minecraft-112-pre-release-2": ["1.12-pre2"],
    "minecraft-112-pre-release-3": ["1.12-pre3","1.12-pre4","1.12-pre5"],
    "minecraft-112-pre-release-6": ["1.12-pre6","1.12-pre7"],
    "minecraft-java-edition-1122-pre-release": ["1.12.2-pre2"],
    "minecraft-1-14-3-pre-release-1": ["1.14.3-pre3","1.14.3-pre4"],
    "minecraft-3d-rediscovered": ["3D Shareware v1.34"],
    "every-update-imaginable-coming-minecraft": ["20w14infinite"],
    "mojang-studios-release-new-astonishing-update": ["22w13oneblockatatime"],
    "vote-update": ["23w13a_or_b"],
    "poisonous-potato-update": ["24w14potato"],
    "the-craftmine-update": ["25w14craftmine"],
    "the-herdcraft-update": ["26w14a"],
}


def fetch(url, html=False):
    headers = {"User-Agent": "RustCraft-release-catalog/1.0", "Cache-Control": "no-cache"}
    try:
        with urlopen(Request(url, headers=headers), timeout=60) as response:
            return response.read().decode("utf-8") if html else json.load(response)
    except HTTPError as error:
        if error.code != 304:
            raise
        # Some CDNs revalidate even for a request without a conditional header.
        variant = url + ("&" if "?" in url else "?") + "format=json"
        with urlopen(Request(variant, headers=headers), timeout=60) as response:
            return response.read().decode("utf-8") if html else json.load(response)


def articles(slugs):
    result = []
    for slug in slugs:
        url = NEWS + slug
        page = fetch(url, html=True)
        sections = re.findall(r'<section [^>]*data-mc-ref="mc_grids_articleGridA"[^>]*>(.*?)</section>', page, re.S)
        if not sections:
            raise ValueError(f"Could not locate article text at {url}")
        result.append({"html_url": url, "body": "\n".join(sections)})
    return result


def section(section_id):
    base = f"{FEEDBACK_API}en-us/sections/{section_id}/articles.json"
    articles = []
    for page in range(1, 101):
        data = fetch(f"{base}?page={page}&per_page=100")
        articles.extend(data["articles"])
        if not data["next_page"]:
            if len(articles) != data["count"] or len({a["id"] for a in articles}) != len(articles):
                raise ValueError("Archive changed during pagination. Retry the download.")
            return articles
    raise ValueError("Too many pages")


def launcher_blog():
    """Read every page of the old launcher's news feed, retaining numbered game posts."""
    records = []
    seen = set()
    for number in range(1, 101):
        url = LEGACY_NEWS + (f"page/{number}" if number > 1 else "")
        page = fetch(url, html=True)
        posts = re.findall(
            r'<h3><a href="(https://mcupdate\.tumblr\.com/post/[^"]+)">(.*?)</a></h3>'
            r'(.*?)<div class="meta">', page, re.S,
        )
        if not posts or len(posts) != page.count('class="post '):
            raise ValueError(f"Review old launcher markup at {url}")
        for link, title, body in posts:
            if link in seen:
                raise ValueError(f"Repeated launcher post {link}")
            seen.add(link)
            if re.match(r"Minecraft (?:Beta )?\d+\.", title):
                records.append({"html_url": link, "title": title, "body": body})
        if 'id="older"' not in page:
            return records
        if f'href="/page/{number + 1}"' not in page:
            raise ValueError(f"Review old launcher pagination at {url}")
    raise ValueError("Too many launcher pages")


def preserved_posts(channel):
    result = []
    for path, versions in PRESERVED[channel].items():
        url = WAYBACK + path
        page = fetch(url, html=True)
        if channel == "mojang":
            # The publisher used two different blog templates between 2012 and 2016.
            blocks = re.findall(
                r'<(?:div class="format_text entry-content"|article class="single-post post-content")>'
                r'(.*?)</(?:div|article)>', page, re.S,
            )
        else:
            blocks = re.findall(r'<p[^>]*class="[^"]*tweet-text[^"]*"[^>]*>(.*?)</p>', page, re.S)
        body = next((block for block in blocks if all(v in block for v in versions)), None)
        if not body:
            raise ValueError(f"Cannot find archived {versions} notice at {url}")
        if versions == ["1.8.9"]:
            # Only the quoted Realms announcement contains the change details.
            quote = re.search(r'<div class="QuoteTweet-text [^"]+"[^>]*>(.*?)</div>', page, re.S)
            if not quote or "1.8.9" not in quote[1] or "Realms" not in quote[1]:
                raise ValueError("Review archived Realms announcement")
            body += "\n" + quote[1]
        result.append({"html_url": url, "body": body})
    return result


def snapshot_version(title):
    """Match launcher spellings without collapsing grouped or ambiguous announcements."""
    label = title.lower()
    if match := re.search(r"\d{2}w\d{2}[a-z]", label):
        return match.group()
    match = re.search(
        r"(\d+(?:\.\d+)+)[, -]+(pre(?:[ -]release)?|release candidate|snapshot|rc)[ -]?(\d+)",
        label,
    )
    if not match:
        return title.strip()
    v, label, number = match.groups()
    kind = "pre" if label.startswith("pre") else "snapshot" if label == "snapshot" else "rc"
    return f"{v}-{kind}{'' if v.startswith('1.') else '-'}{number}"


def launcher_supplement():
    """Fill named snapshot gaps, including entries sharing a Feedback article."""
    seen = {snapshot_version(a["title"]) for a in read("snapshots")}
    result = []
    for entry in read("java")["entries"]:
        if entry["type"] != "snapshot" or entry["version"] in seen:
            continue
        url = LAUNCHER + "v2/" + entry["contentPath"]
        article = fetch(url)
        if article["version"] != entry["version"]:
            raise ValueError(f"Unexpected version at {url}")
        result.append({"html_url": url, "body": article["body"], "version": article["version"]})
    return result


def read(name):
    return json.loads((CACHE / f"{name}.json").read_text(encoding="utf-8"))


def refresh(missing_only=False):
    CACHE.mkdir(exist_ok=True)
    sitemap = CACHE / "sitemap.xml"
    if not missing_only or not sitemap.is_file():
        sitemap.write_text(fetch(SITEMAP, html=True), encoding="utf-8")
    for name in [*SECTIONS, *SOURCES, "news", "supplement", "development", "legacy", *PRESERVED]:
        if missing_only and (CACHE / f"{name}.json").is_file():
            continue
        if name in SECTIONS:
            data = section(SECTIONS[name])
        elif name == "news":
            data = articles(ARTICLES)
        elif name == "development":
            data = articles(DEVELOPMENT)
        elif name == "legacy":
            data = launcher_blog()
        elif name in PRESERVED:
            data = preserved_posts(name)
        elif name == "supplement":
            data = launcher_supplement()
        else:
            data = fetch(SOURCES[name])
        (CACHE / f"{name}.json").write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
        count = len(data) if isinstance(data, list) else len(data.get("entries", data.get("versions", [data])))
        print(f"{name}: {count}", flush=True)
    early.refresh(CACHE, fetch, missing_only)


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--resume", action="store_true", help="download only missing files")
    refresh(parser.parse_args().resume)
