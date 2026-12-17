"""Offline regression tests for version aliases, archive coverage and release searches."""

import contextlib
import html
import io
import json
import re
import sys
import tempfile
import unittest
from collections import Counter
from pathlib import Path
from unittest.mock import patch

import archives
import catalog
import citations
import early


class Citations(unittest.TestCase):
    def test_legacy_csv_exports_and_compact_tables_round_trip(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder)
            catalog.export_sources(target)
            for filename in ("catalog.csv", "console.csv"):
                source = catalog.DOCS / filename
                rows = catalog.read_csv(source)
                self.assertTrue(all(r["source"].startswith("https://") for r in rows))
                self.assertEqual((target / filename).read_text(encoding="utf-8"),
                                 catalog.csv_text(rows[0].keys(), rows))
                legacy = catalog.read_csv(target / filename)
                self.assertEqual(rows, legacy)
                self.assertEqual(source.read_text(encoding="utf-8"), catalog.compact_csv(legacy))

    def test_every_markdown_citation_leads_to_its_original_url(self):
        seen = set()
        urls = []
        for folder in (catalog.DOCS, catalog.DOCS.parent / "v1"):
            for path in folder.rglob("*.md"):
                expanded = citations.read(path)
                for label, key, guide in citations.LINK.findall(path.read_text(encoding="utf-8")):
                    link, _, anchor = guide.partition("#")
                    self.assertEqual((path.parent / link).resolve(), catalog.DOCS / "citations.md")
                    self.assertEqual(anchor, "direct-links" if key in citations.DIRECT else "")
                    url = citations.resolve(key)
                    self.assertEqual(citations.key(url), key)
                    self.assertIn(f"[{label}]({url})", expanded)
                    seen.add(key)
                    urls.append(url)
        self.assertTrue(set(citations.DIRECT) <= seen | {"snapshot:20w14infinite"})
        self.assertEqual({f"archive:{t}" for t in citations.ARCHIVE},
                         {key for key in seen if key.startswith("archive:")})
        links = re.findall(r'<a href="([^"]+)">', citations.index())
        self.assertCountEqual(urls, map(html.unescape, links))

    def test_captures_keep_original_protocol_port_and_slashes(self):
        for stamp, original in [
            ("20120302113924", f"http://www.mojang.com/2012/03/{citations.SLUG}1-2-is-out//"),
            ("20161011092417", f"http://mojang.com:80/2016/09/{citations.SLUG}snapshot-16w39a-the-exploration-update/"),
        ]:
            self.assertEqual(citations.resolve("archive:" + stamp), citations.WAYBACK + stamp + "/" + original)
        self.assertEqual(citations.resolve("feedback:360004167871"), catalog.FEEDBACK + "360004167871")
        self.assertEqual(citations.resolve("archive:20170511104218"),
                         early.ARCHIVE + "20170511104218" + early.PUBLISHER_FEED)

    def test_command_prints_links_in_order_or_reports_the_bad_key(self):
        output = io.StringIO()
        args = ["catalog", "resolve", "feedback:360004167871", "archive:20120302113924"]
        with patch.object(sys, "argv", args), contextlib.redirect_stdout(output):
            catalog.main()
        self.assertEqual(output.getvalue().splitlines(),
                         [catalog.FEEDBACK + "360004167871", citations.ARCHIVE["20120302113924"]])
        error = io.StringIO()
        with patch.object(sys, "argv", args + ["missing:42"]), contextlib.redirect_stderr(error):
            with self.assertRaises(SystemExit) as result:
                catalog.main()
        self.assertEqual(result.exception.code, 2)
        self.assertIn("missing:42", error.getvalue())

    def test_rejects_malformed_keys_and_duplicate_captures(self):
        for source in ("missing", "wiki:", "feedback:123x", "archive:0", "log:invalid", "log:ps3#:~:text=",
                       "launcher:1", "news:../topic", "news:title with spaces", "javascript:bad"):
            with self.subTest(source=source), self.assertRaises(ValueError):
                citations.resolve(source)
        with tempfile.TemporaryDirectory() as folder:
            table = Path(folder) / "captures.csv"
            for rows in ("123,android,\n", "20120302113924,bad,slug\n", "20120302113924,mojang,2011/04\n",
                         "20120302113924,original,javascript:bad\n", "20120302113924,feed,\n" * 2):
                table.write_text("capture,origin,article\n" + rows, encoding="utf-8")
                with self.subTest(rows=rows), self.assertRaises(ValueError):
                    citations.captures(table)


class Archives(unittest.TestCase):
    def test_pagination(self):
        pages = [
            {"articles": [{"id": 100}], "count": 2, "next_page": "next"},
            {"articles": [{"id": 101}], "count": 2, "next_page": None},
        ]
        with patch.object(archives, "fetch", side_effect=pages) as fetch:
            self.assertEqual(archives.section(123), [{"id": 100}, {"id": 101}])
            self.assertEqual(fetch.call_count, 2)
            self.assertIn("/123/articles.json?page=2", fetch.call_args.args[0])

    def test_pagination_refuses_duplicates_or_missing_entries(self):
        for ids in ([100, 100], [100]):
            page = {"articles": [{"id": n} for n in ids], "next_page": None, "count": 2}
            with patch.object(archives, "fetch", return_value=page), self.assertRaisesRegex(ValueError, "pagination"):
                archives.section(123)

    def test_combined_releases(self):
        cases = {
            "Bedrock 26.41/42/43 Hotfix": {"26.41", "26.42", "26.43"},
            f"{citations.TITLE} - 1.20.70/71 (Bedrock)": {"1.20.70", "1.20.71"},
            f"{citations.TITLE} - 1.2.13.60 / 1.2.16 iOS": {"1.2.13.60", "1.2.16"},
            f"{citations.TITLE} Java 1.14.0": {"1.14"},
        }
        for title, versions in cases.items():
            self.assertEqual(catalog.release_versions({"title": title, "id": 1}), versions)
        self.assertEqual(catalog.release_versions({"id": 360044911972}), {"1.16"})
        with self.assertRaisesRegex(ValueError, "unnumbered"):
            catalog.release_versions({"id": 2, "title": "An unnamed update"})

    def test_development_build_labels(self):
        self.assertEqual(archives.snapshot_version("1.21.3 Release Candidate 1"), "1.21.3-rc1")
        self.assertEqual(archives.snapshot_version("26.4 Release Candidate 1"), "26.4-rc-1")
        self.assertEqual(archives.snapshot_version("26.4 Snapshot 4"), "26.4-snapshot-4")
        self.assertEqual(catalog.preview_versions({"id": 1, "title": "Beta 1.2 Build 7"}), {"1.2-build-7"})
        self.assertEqual(catalog.preview_versions({"id": 2, "title": "Preview 26.30.29/31"}),
                         {"26.30.29", "26.30.31"})

    def test_snapshot_grouping(self):
        def versions(title, body=""):
            return catalog.snapshot_versions({"title": title, "body": body, "id": 1})

        self.assertEqual(versions("1.20 Pre-Release 3, 4"), {"1.20-pre3", "1.20-pre4"})
        self.assertEqual(versions("22w16a/22w16b"), {"22w16a", "22w16b"})
        self.assertEqual(versions("1.14 PRE-RELEASE 5", "<h3>Changes in 1.14 Pre-release 4</h3>"),
                         {"1.14 Pre-Release 5", "1.14 Pre-Release 4"})
        self.assertEqual(versions("Snapshot 19W03C", "<h2>Changes in 19W03B</h2><li>Since 19w01a</li>"),
                         {"19w03c", "19w03b"})
        # An old identifier accidentally left in an unrelated article heading.
        self.assertEqual(versions("Snapshot 23w42a", "Fixed Bugs in Snapshot 23w34a"), {"23w42a"})
        mislabeled = {"id": 360046692751, "title": "Snapshot 20W29A", "body": "Changes in 20W30A"}
        self.assertEqual(catalog.snapshot_versions(mislabeled), {"20w30a"})

    def test_old_launcher_archive(self):
        def page(number, title, body):
            return (f'<div class="post text"><h3><a href="{archives.LEGACY_NEWS}post/{number}/post">'
                    f'{title}</a></h3>{body}<div class="meta"></div></div>')

        first = page(1, f"{citations.TITLE} 1.7.3 &amp; 1.7.4", "Fixes") + '<a href="/page/2" id="older">Older</a>'
        last = page(2, f"{citations.TITLE} Beta 1.6.3", "1.6.2:<br />1.6.1:") + page(3, "Survey", "")
        with patch.object(archives, "fetch", side_effect=[first, last]):
            entries = archives.launcher_blog()
        self.assertEqual(len(entries), 2)
        self.assertEqual(catalog.legacy_versions(entries[0]), {"1.7.3", "1.7.4"})
        self.assertEqual(catalog.legacy_versions(entries[1]), {"b1.6.1", "b1.6.2", "b1.6.3"})
        with patch.object(archives, "fetch", side_effect=[first, first]), self.assertRaisesRegex(ValueError, "Repeated"):
            archives.launcher_blog()
        with patch.object(archives, "fetch", return_value=""), self.assertRaisesRegex(ValueError, "markup"):
            archives.launcher_blog()

    def test_topics_and_tickets(self):
        source = (
            "<p>Silk Touch and Lava Chicken</p><p>Server Jar</p>"
            "<li>Falling <b>sand</b> &amp; water</li>"
            '<div><a href="https://invalid/MC-12">mcpe-5</a> MCPE-5</div>'
        )
        record = catalog.describe("Java", "x", "news", "R3", "example", source)
        self.assertEqual(set(record["topics"].split()), {"fluids", "gravity"})
        self.assertEqual(record["tickets"], "MCPE-5")
        self.assertEqual(list(catalog.lines("<p>water<span>logged</span></p><li>ice</li>")),
                         ["waterlogged", "ice"])

    def test_archived_posts_ignore_surrounding_material(self):
        source = ('<p class="tweet-text">Server 1.0.1</p>'
                  '<p class="tweet-text">Report 1.8.9</p>'
                  '<div class="QuoteTweet-text tweet-text">Realms in 1.8.9</div>'
                  '<p class="tweet-text">A reply</p>')
        with patch.object(archives, "fetch", return_value=source):
            articles = archives.preserved_posts("developer")
        self.assertEqual(articles[0]["body"], "Server 1.0.1")
        self.assertIn("Realms in 1.8.9", articles[1]["body"])
        self.assertNotIn("reply", articles[1]["body"])
        with patch.object(archives, "fetch", return_value="<p>unavailable</p>"), self.assertRaises(ValueError):
            archives.preserved_posts("mojang")


class HistoricalNotices(unittest.TestCase):
    def test_original_blog_excludes_replies_and_other_updates(self):
        url = early.ARCHIVE + f"20160912193531/http://notch.tumblr.com/post/2389820531/{citations.SLUG}beta"
        post = ('<article data-post-id="2389820531"><section><div class="post-content">'
                '<h2>Beta 1.0</h2><p>Test detail</p></div></section>'
                '<footer>Not a change</footer></article>')
        other = post.replace("2389820531", "42").replace("Test detail", "Other")
        self.assertEqual(early.parse(url, other + post)["body"], "Beta 1.0\nTest detail")
        with self.assertRaisesRegex(ValueError, "blog entry"):
            early.parse(url, other)
        self.assertTrue(early.identifies_build("a1.2.0", "The Halloween Update"))
        self.assertTrue(early.identifies_build("b1.0_01", "Beta 1.0_01."))
        self.assertFalse(early.identifies_build("b1.0", "Beta 1.0_01"))
        self.assertFalse(early.identifies_build("a1.2.2a", "Alpha v1.2.2"))
        self.assertFalse(early.identifies_build("a1.2.3", "Patch 1.2.30"))

    def test_publisher_byline_and_text(self):
        url = early.ARCHIVE + f"20140131052758/https://mojang.com/2014/01/{citations.SLUG}snapshot-14w04a/"
        header = "<title>Weekly notice</title><h1>Test</h1>By <b>Author</b> on Friday"
        for tag in ('div class="format_text entry-content"', 'article class="single-post post-content"'):
            page = f'{header}<{tag}><p>One &amp; two</p><li>MC-7</li></{tag.split()[0]}>Outside'
            post = early.parse(url, page)
            self.assertEqual(post["author"], "Author")
            self.assertEqual(post["body"], "One & two\nMC-7")
            with self.assertRaisesRegex(ValueError, "byline"):
                early.parse(url, page.replace("By ", ""))
            with self.assertRaisesRegex(ValueError, "Unexpected"):
                early.parse(url.replace("mojang.com", "invalid.example"), page)
        self.assertTrue(early.SETUP.match("Server: https://example.invalid/binary.jar"))
        self.assertFalse(early.SETUP.match("Server changes affect saved worlds"))

    def test_developer_post_matches_id_and_author(self):
        url = early.ARCHIVE + "20190710043135/https://twitter.com/Dinnerbone/status/403884836429234176"
        tag = '<div data-tweet-id="403884836429234176" data-screen-name="Dinnerbone">'
        other = '<div data-tweet-id="1"><p class="tweet-text">Other message</p></div>'
        page = other + tag + '<p class="tweet-text">A short update</p></div>' + other
        self.assertEqual(early.parse(url, page)["body"], "A short update")
        for invalid in (tag + other, page.replace("Dinnerbone", "Somebody"), other):
            with self.assertRaisesRegex(ValueError, "developer"):
                early.parse(url, invalid)

    def test_publisher_feed_uses_only_the_identified_item(self):
        url = early.ARCHIVE + "20170511104218" + early.PUBLISHER_FEED
        link, title = early.FEEDS[url]
        other = "<item><link>other</link><title>Older</title><description>MC-7</description></item>"
        item = f"<item><link>{link}</link><title>{title}</title><description>A notice</description></item>"
        feed = f"<rss><channel>{other}{item}</channel></rss>"
        self.assertEqual(early.parse(url, feed)["body"], "A notice")
        for invalid in (feed.replace(title, "Newer build"), feed.replace(item, ""), feed.replace(item, item * 2)):
            with self.assertRaisesRegex(ValueError, "RSS"):
                early.parse(url, invalid)

    def test_two_sections_in_an_archived_region_page(self):
        page = ("<h2>Changes in 1.13.2-pre1</h2><p>MC-1</p>"
                "<h2>Changes in 1.13.2-pre2</h2><p>MC-2</p><h2>Get the snapshot</h2>"
                "<div>Geschreven door</div><p>Author</p><div>Gepubliceerd</div>")
        self.assertEqual(early.parse(early.PRE2, page)["body"], "MC-2")
        with self.assertRaisesRegex(ValueError, "section"):
            early.parse(early.PRE2, page.replace("pre2", "pre1"))


class Catalog(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = catalog.read_csv(catalog.INDEX)
        cls.builds = catalog.read_csv(catalog.BUILDS)

    def test_release_and_build_coverage(self):
        with contextlib.redirect_stdout(io.StringIO()):
            catalog.verify(self.rows, self.builds)
        self.assertEqual(Counter(r["edition"] for r in self.rows if r["stage"]),
                         {"Java": 105, "Pocket": 28, "Bedrock": 211, "3DS": 9})
        self.assertEqual(Counter(r["coverage"] for r in self.builds),
                         {"release": 104, "development": 802, "metadata": 26})
        counts = {c: len({r["source"] for r in self.rows if r["channel"] == c}) for c in catalog.CHANNELS}
        self.assertEqual(counts, {"releases": 277, "snapshots": 403, "previews": 468, "archive": 1,
                                  "news": 7, "supplement": 39, "development": 43, "legacy": 47,
                                  "mojang": 7, "developer": 2, "historical": 122, "alpha-beta": 22})
        self.assertEqual(len({t for r in self.rows for t in r["tickets"].split()}), 19384)
        self.assertEqual(len(self.rows), 1674)
        self.assertEqual(len({r["source"] for r in self.rows}), 1438)
        self.assertEqual(sum(1 for r in self.rows if r["channel"] == "mojang" and r["stage"]), 12)
        self.assertEqual(sum(1 for r in self.rows if r["channel"] == "legacy" and r["stage"]), 34)
        self.assertEqual(len([r for r in self.rows if r["edition"] == "Bedrock" and r["stage"]
                              and r["version"] == "1.4.1"]), 2)

    def test_rejects_missing_or_invalid_entries(self):
        for rows, builds, error in [
            (self.rows[1:], self.builds, "Release tables"),
            ([dict(self.rows[0], stage="R9"), *self.rows[1:]], self.builds, "Stage references"),
            ([*self.rows, self.rows[-1]], self.builds, "Repeated version"),
            (self.rows, [dict(self.builds[0], metadata="wrong"), *self.builds[1:]], "Invalid metadata"),
            (self.rows, [dict(self.builds[0], coverage="release"), *self.builds[1:]], "Incorrect coverage"),
        ]:
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                catalog.verify(rows, builds)

    def test_milestone_links_and_counts(self):
        roadmap = (catalog.DOCS / "README.md").read_text(encoding="utf-8")
        rows = self.rows + list(catalog.platform_rows())
        for n in range(1, 7):
            self.assertIn(f"https://github.com/Breadstick-Labs/RustCraft/milestone/{n})", roadmap)
            self.assertIn(f"https://github.com/Breadstick-Labs/RustCraft/issues/{46+n})", roadmap)
            count = sum(r["stage"] == f"R{n}" for r in rows)
            self.assertRegex(roadmap, rf"\(#r{n}\) \|[^\n]* \| {count} \|")
        for doc in catalog.DOCS.glob("*.md"):
            for link in re.findall(r"\]\(([^)]*)\)", doc.read_text(encoding="utf-8")):
                if not link.startswith(("https://", "#")):
                    self.assertTrue((doc.parent / link.split("#")[0]).is_file(), f"Broken {link} in {doc}")

    def test_separate_product_tables(self):
        def count(filename, prefix):
            text = citations.read(catalog.DOCS / filename)
            return sum(line.startswith("| ") and prefix in line for line in text.splitlines())

        self.assertEqual(count("education.md", citations.EDUCATION), 54)
        self.assertEqual(count("dungeons.md", "v2/dungeonsPatchNotes/"), 24)
        self.assertEqual(count("dungeons.md", "v2/dungeons2PatchNotes/"), 5)
        self.assertEqual(count("dungeons.md", "v2/legendsPatchNotes/"), 9)

    def search(self, *args):
        out = io.StringIO()
        with patch.object(sys, "argv", ["catalog", "find", *args]), contextlib.redirect_stdout(out):
            catalog.main()
        return out.getvalue()

    def test_reviewed_topics_and_ticket_search(self):
        flow = self.search("--topic", "fluids", "--area", "flow", "--edition", "Java")
        self.assertIn("Java 1.14.3 R3", flow)
        self.assertIn("[Flow]", flow)
        self.assertNotIn("Bedrock", flow)
        self.assertIn("Java 1.0 R1", flow)
        self.assertIn("Java 1.2.5 R1", self.search("--topic", "inventory", "--edition", "Java", "--version", "1.2.5"))
        self.assertIn("[Landing]", self.search("--topic", "gravity", "--area", "Landing"))
        self.assertNotIn("previews", self.search("--ticket", "MCPE-190308"))
        self.assertIn("1.21.70.23 previews", self.search("--ticket", "mcpe-190308", "--include-development"))
        with self.assertRaisesRegex(ValueError, "--area"):
            self.search("--topic", "held", "--area", "Flow")

    def test_console_and_early_mobile_sources(self):
        rows = list(catalog.platform_rows())
        self.assertEqual(Counter(r["channel"] for r in rows), {"mobile": 43, "console": 367})
        self.assertEqual(len({r["source"] for r in rows if r["channel"] == "mobile"}), 41)
        self.assertEqual(len({t for r in rows for t in r["tickets"].split()}), 161)
        self.assertEqual(len({(r["edition"], r["version"], r["source"]) for r in self.rows + rows}), 2084)
        self.assertEqual(sum(bool(r["stage"]) for r in self.rows + rows), 763)
        labels = {f"R{i}" for i in range(1, 7)}
        with self.assertRaisesRegex(ValueError, "Duplicate platform"):
            catalog.verify_platforms(rows + [rows[-1]], labels)
        with self.assertRaisesRegex(ValueError, "patch heading"):
            catalog.verify_platforms([dict(rows[-1], version="888")], labels)

    def test_platform_lookup(self):
        mobile = self.search("--edition", "Pocket", "--version", "0.6.0", "--topic", "gravity", "--summary")
        self.assertIn("Pocket 0.6.0 R3", mobile)
        self.assertIn("Remove support", mobile)
        self.assertIn("Flint and Steel", self.search("--edition", "Pocket", "--topic", "explosions", "--summary"))
        self.assertIn("(Rollout)", self.search("--edition", "Pocket", "--version", "0.1.0"))
        self.assertIn("Xbox 360 TU50", self.search("--ticket", "mcce-4227"))
        self.assertIn("PS3 1.10 ", self.search("--edition", "PS3", "--version", "1.10"))
        patches = self.search("--edition", "Wii U", "--version", "24", "--summary")
        self.assertIn("2017-06-27", patches)
        self.assertIn("2017-06-29", patches)
        self.assertEqual(patches.count("[RustCraft check]"), 2)
        with patch.object(catalog, "documents", return_value=[]):
            self.assertEqual(self.search("--edition", "Wii U", "--text", "crash"), "")

    def test_offline_explorer(self):
        page = catalog.explorer()
        data = json.loads(page.split('<script type="application/json" id="data">')[1].split("</script>")[0])
        self.assertEqual([s["issue"] for s in data["stages"]], [str(i) for i in range(47, 53)])
        rows = data["rows"]
        self.assertEqual(len([r for r in rows if r.get("gap")]), 26)
        self.assertEqual(len([r for r in rows if not r.get("gap")]), 2084)
        cases = [r for r in rows if r.get("stage")]
        self.assertEqual(len(cases), 763)
        self.assertTrue(all(r["summary"] and r["check"] for r in cases))
        self.assertTrue(any("Flow" in r.get("fluids", "") for r in cases))
        self.assertTrue(any("Dinnerbone" in r.get("summary", "") for r in rows))
        self.assertNotIn("<!--DATA-->", page)

    def test_historical_development_lookup(self):
        rows = {r["version"]: r for r in self.rows if r["channel"] == "historical"}
        self.assertEqual(len(rows), 210)
        self.assertTrue(all(not r["stage"] and r["edition"] == "Java" for r in rows.values()))
        gaps = {b["version"] for b in self.builds if b["type"] == "snapshot" and b["coverage"] == "metadata"}
        self.assertEqual(gaps, {"13w38b", "13w47b"})
        self.assertEqual(rows["1.13.2-pre2"]["source"], early.PRE2)
        self.assertIn("MC-137229", rows["1.13.2-pre2"]["tickets"])
        self.assertNotIn("MC-134115", rows["1.13.2-pre2"]["tickets"])
        self.assertIn("MC-11607", rows["1.7.6-pre2"]["tickets"])
        for version in ("1.12-pre1", "1.12.2-pre1"):
            self.assertIn(rows[version]["source"], early.FEEDS)
            self.assertIn("Announcement only", self.search("--version", version, "--include-development", "--summary"))
        self.assertEqual(self.search("--version", "14w04b"), "")
        result = self.search("--version", "14w04b", "--include-development", "--ticket", "MC-45470", "--summary")
        self.assertIn("14w04b historical", result)
        self.assertIn("Dinnerbone", result)

    def test_early_java_builds_exclude_context_only_links(self):
        rows = {r["version"]: r for r in self.rows if r["channel"] == "alpha-beta"}
        self.assertEqual(len(rows), 23)
        self.assertEqual(rows["a1.2.1"]["source"], rows["a1.2.1_01"]["source"])
        self.assertIn("c0.0.11a", rows)
        self.assertNotIn("a1.2.2a", rows)
        self.assertNotIn("b1.3_01", rows)
        self.assertEqual(Counter(b["type"] for b in self.builds if b["coverage"] == "metadata"),
                         {"old_alpha": 21, "old_beta": 3, "snapshot": 2})
        self.assertEqual(self.search("--version", "b1.8.1"), "")
        result = self.search("--version", "b1.8.1", "--include-development", "--summary")
        self.assertIn("Shift", result)
        self.assertIn("Notch", result)

    def test_cached_phrase_detects_source_drift(self):
        target = next(r for r in self.rows if r["edition"] == "Java" and r["version"] == "1.14.4")
        fake = [(target["source"], ("releases", "Java", ["1.14.4"], "<p>changed</p>"))]
        with patch.object(catalog, "documents", return_value=fake), self.assertRaisesRegex(ValueError, "changed"):
            self.search("--edition", "Java", "--version", "1.14.4", "--text", "falling")


if __name__ == "__main__":
    unittest.main()
