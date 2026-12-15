"""Offline fixtures for the coverage gate and optional local evidence."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

import reference
import run


class Probes(unittest.TestCase):
    def test_collect_ignores_test_harness_but_rejects_duplicates(self):
        line = 'test ... RC_CASE {"group":"item","case":"1","facts":{"limit":12}}'
        self.assertEqual(run.collect(["running 2 tests", line, "ok"]),
                         {"item": {"1": {"limit": 12}}})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            run.collect([line, line])
        with self.assertRaises(ValueError):
            run.collect(["RC_CASE {"])

    def test_coverage_compares_identity_and_multiplicity(self):
        run.require("states", ["a", "b", "b"], ["b", "b", "a"])
        with self.assertRaisesRegex(ValueError, "Missing.*b.*extra.*a"):
            run.require("states", ["a", "a"], ["a", "b"])

    def test_untrusted_text_is_data_in_the_offline_view(self):
        sample = {"raw": "</script><script>void(0)</script>"}
        with tempfile.TemporaryDirectory() as folder, patch.object(run, "OUTPUT", Path(folder)):
            run.write_report(sample)
            html = (run.OUTPUT / "index.html").read_text(encoding="utf8")
            self.assertNotIn(sample["raw"], html)
            payload = html.split('id="data">', 1)[1].split("</script>", 1)[0]
            self.assertEqual(json.loads(payload), sample)
            self.assertEqual(json.loads((run.OUTPUT / "report.json").read_text()), sample)

    def test_strict_writes_report_before_failing_on_a_difference_or_stale_review(self):
        for status, fails in [("unknown", False), ("match", False),
                              ("different", True), ("stale", True)]:
            with (
                self.subTest(status=status),
                patch("sys.argv", ["run.py", "--graph", "local", "--strict"]),
                patch.object(run, "simulate", return_value={"registry": {"live": {"version": "v"}}}),
                patch.object(run, "validate"),
                patch.object(run, "git", return_value=""),
                patch.object(reference, "compare", return_value=({}, [{"status": status}])),
                patch.object(run, "write_report") as save,
                redirect_stdout(StringIO()),
            ):
                if fails:
                    with self.assertRaises(SystemExit) as stop:
                        run.main()
                    self.assertEqual(stop.exception.code, 1)
                else:
                    run.main()
                save.assert_called_once()


class Evidence(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.executescript("""
            CREATE TABLE node(id INTEGER PRIMARY KEY, key TEXT, kind TEXT, title TEXT,
                              url TEXT, details TEXT);
            CREATE TABLE section(node INTEGER, anchor TEXT, body TEXT);
            CREATE TABLE property(node INTEGER, name TEXT, value TEXT);
            CREATE TABLE edge(src INTEGER, rel TEXT, dst INTEGER);
            CREATE TABLE alias(name TEXT, node INTEGER);
            INSERT INTO node VALUES (1,'item:9','item','Tile',NULL,'{}'),
                (2,'wiki:Tile','wiki','Tile','https://minecraft.wiki/w/Tile?oldid=7','{"revision":7}');
            INSERT INTO section VALUES (2,'Making','Fixture');
            INSERT INTO edge VALUES (1,'related_page',2);
            INSERT INTO property VALUES (2,'Hardness','1.25');
        """)
        self.case = {"craft": {"8": {"inputs": [[9, 0]], "width": 1, "output": {"id": 9, "count": 3}}},
                     "smelt": {}}
        self.rule = {"group": "craft", "case": "8", "field": "output.count", "expected": 3,
                     "page": "wiki:Tile", "anchor": "Making", "revision": 7}

    def test_review_is_scoped_to_a_pinned_section(self):
        for edits, status in [({}, "match"), ({"expected": 4}, "different"),
                              ({"anchor": "absent"}, "stale"), ({"revision": 8}, "stale")]:
            check, = reference.reviewed(self.db, self.case, [self.rule | edits])
            self.assertEqual(check["status"], status)
            self.assertEqual(check["observed"], 3)
            if status == "stale":
                self.assertIsNone(check["url"])
            else:
                self.assertTrue(check["url"].endswith("?oldid=7#Making"))
        self.assertEqual(reference.resolve(self.case["craft"]["8"], "inputs.0.0"), 9)
        self.assertFalse(reference.equal([True], [1]))

    def test_review_rejects_duplicates_and_invalid_fields(self):
        for reviews in ([], [self.rule] * 2, [self.rule | {"field": "inputs.-1"}],
                        [self.rule | {"revision": True}], [self.rule | {"expected": None}]):
            with self.assertRaises(ValueError):
                list(reference.reviewed(self.db, self.case, reviews))

    def test_ambiguous_links_fail_and_conflicting_properties_are_unresolved(self):
        self.assertEqual(reference.linked_pages(self.db)["item:9"]["attrs"]["Hardness"], "1.25")
        self.db.execute("INSERT INTO property VALUES (2, 'Hardness', '2')")
        self.assertEqual(reference.linked_pages(self.db)["item:9"]["attrs"]["Hardness"], "")
        self.db.execute("INSERT INTO node VALUES (3,'wiki:Other','wiki','Other','','{}')")
        self.db.execute("INSERT INTO edge VALUES (1,'related_page',3)")
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            reference.linked_pages(self.db)

    def test_only_unambiguous_scalars(self):
        self.assertEqual(reference.amount("Yes (16)"), 16)
        self.assertEqual(reference.health("4 HP × 2"), 4)
        self.assertEqual(reference.number("0.5"), 0.5)
        self.assertIsNone(reference.amount("Yes (16) or No"))
        self.assertIsNone(reference.health("Small 5 HP"))
        self.assertIsNone(reference.number("4–5"))

    def test_shaped_layout_retains_gaps_and_accepts_mirror(self):
        slots = [set(), set(), set(), set(), {"A"}, {"B"}, set(), {"C"}, set()]
        self.assertTrue(reference.shaped_match(["B", "A", None, "C"], 2, slots))
        self.assertFalse(reference.shaped_match(["A", "B", "C"], 2, slots))
        self.assertFalse(reference.shaped_match(["B", "A", "C", None], 2, slots))

    def test_shapeless_assigns_each_position_once(self):
        self.assertTrue(reference.shapeless_match(["A", "B"], [{"A", "B"}, {"A"}]))
        self.assertFalse(reference.shapeless_match(["A", "A"], [{"A"}, {"B"}]))
        self.assertFalse(reference.shapeless_match(["A"], [{"A"}, {"A"}]))

    def test_recipe_uses_layout_and_unique_output_on_the_linked_page(self):
        links = reference.linked_pages(self.db)
        for count, status in ((3, "match"), (4, "unknown")):
            diagram = {"inputs": [[["Tile", 1, None]]] + [[]] * 8,
                       "outputs": [[["Tile", count, None]]],
                       "shapeless": False, "station": "Crafting Table"}
            self.db.execute("INSERT INTO node(key,kind,url,details) VALUES (?,'diagram','',?)",
                            (f"diagram:Tile:{count}", json.dumps(diagram)))
            check, = reference.recipes(self.db, self.case, links)
            self.assertEqual(check["status"], status)


if __name__ == "__main__":
    unittest.main()
