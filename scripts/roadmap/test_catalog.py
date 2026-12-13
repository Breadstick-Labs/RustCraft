"""Offline regression tests for version aliases, archive coverage and release searches."""

import contextlib
import io
import re
import sys
import unittest
from collections import Counter
from unittest.mock import patch

import archives
import catalog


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
            "Minecraft - 1.20.70/71 (Bedrock)": {"1.20.70", "1.20.71"},
            "Minecraft - 1.2.13.60 / 1.2.16 iOS": {"1.2.13.60", "1.2.16"},
            "Minecraft Java 1.14.0": {"1.14"},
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

        first = page(1, "Minecraft 1.7.3 &amp; 1.7.4", "Fixes") + '<a href="/page/2" id="older">Older</a>'
        last = page(2, "Minecraft Beta 1.6.3", "1.6.2:<br />1.6.1:") + page(3, "Survey", "")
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
                         {"release": 104, "development": 569, "metadata": 259})
        counts = {c: len({r["source"] for r in self.rows if r["channel"] == c}) for c in catalog.CHANNELS}
        self.assertEqual(counts, {"releases": 277, "snapshots": 403, "previews": 468, "archive": 1,
                                  "news": 7, "supplement": 39, "development": 43, "legacy": 47,
                                  "mojang": 7, "developer": 2})
        self.assertEqual(len({t for r in self.rows for t in r["tickets"].split()}), 17343)
        self.assertEqual(len(self.rows), 1441)
        self.assertEqual(len({r["source"] for r in self.rows}), 1294)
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
        for n in range(1, 7):
            self.assertIn(f"https://github.com/Breadstick-Labs/RustCraft/milestone/{n})", roadmap)
            self.assertIn(f"https://github.com/Breadstick-Labs/RustCraft/issues/{46+n})", roadmap)
            count = sum(r["stage"] == f"R{n}" for r in self.rows)
            self.assertRegex(roadmap, rf"\(#r{n}\) \|[^\n]* \| {count} \|")
        for doc in catalog.DOCS.glob("*.md"):
            for link in re.findall(r"\]\(([^)]*)\)", doc.read_text(encoding="utf-8")):
                if not link.startswith(("https://", "#")):
                    self.assertTrue((doc.parent / link.split("#")[0]).is_file(), f"Broken {link} in {doc}")

    def test_separate_product_tables(self):
        def count(filename, prefix):
            text = (catalog.DOCS / filename).read_text(encoding="utf-8")
            return sum(line.startswith("| ") and prefix in line for line in text.splitlines())

        self.assertEqual(count("education.md", "edusupport.minecraft.net/"), 54)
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

    def test_cached_phrase_detects_source_drift(self):
        target = next(r for r in self.rows if r["edition"] == "Java" and r["version"] == "1.14.4")
        fake = [(target["source"], ("releases", "Java", ["1.14.4"], "<p>changed</p>"))]
        with patch.object(catalog, "documents", return_value=fake), self.assertRaisesRegex(ValueError, "changed"):
            self.search("--edition", "Java", "--version", "1.14.4", "--text", "falling")


if __name__ == "__main__":
    unittest.main()
