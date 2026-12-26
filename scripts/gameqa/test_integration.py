"""Offline integration verdicts. Real gameplay is only run by integration.py."""

from copy import deepcopy
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

if __package__:
    from . import integration as suite
else:
    import integration as suite


def case(key):
    result = {"status": "passed", "retry": 0, "errors": [], "stderr": []}
    test = {"expectedStatus": "passed", "status": "expected", "results": [result]}
    return {"title": suite.BROWSER[key], "file": "game.spec.js", "ok": True, "tests": [test]}


class Verdicts(unittest.TestCase):
    def test_browser_exact_success_only(self):
        wanted = ["farm", "meal"]
        specs = [case(key) for key in reversed(wanted)]

        def check(rows, errors=()):
            return suite.check_browser({"suites": [{"specs": rows}], "errors": errors}, wanted)

        self.assertEqual(check(specs), wanted)
        for rows in ([], specs[:1], [specs[0]] * 2, specs + [case("flock")]):
            with self.assertRaises(ValueError):
                check(rows)
        with self.assertRaises(ValueError):
            check(specs, ["worker died"])
        for field, value in [("status", "skipped"), ("status", "failed"), ("retry", 1),
                             ("stderr", ["page error"]), ("errors", ["assertion"])]:
            rows = deepcopy(specs)
            rows[0]["tests"][0]["results"][0][field] = value
            with self.assertRaisesRegex(ValueError, "meal"):
                check(rows)
        for field, value in [("expectedStatus", "failed"), ("status", "flaky"), ("results", [])]:
            rows = deepcopy(specs)
            rows[0]["tests"][0][field] = value
            with self.assertRaises(ValueError):
                check(rows)

    def test_touch_describe_is_part_of_the_verdict(self):
        nested = {"specs": [case("touch")]}
        report = {"suites": [{"specs": [], "suites": [nested]}]}
        self.assertEqual(suite.check_browser(report, ["touch"]), ["touch"])
        nested["specs"][0]["ok"] = False
        with self.assertRaisesRegex(ValueError, "touch"):
            suite.check_browser(report, ["touch"])
        nested["specs"] = [case("touch"), case("touch")]
        with self.assertRaisesRegex(ValueError, "duplicate"):
            suite.check_browser(report, ["touch"])

    def test_require_every_world_journey(self):
        output = "".join(f"test {name} ... ok\n" for name in sorted(suite.JOURNEYS))
        self.assertEqual(suite.check_world(output), sorted(suite.JOURNEYS))
        for bad in ("running 0 tests", output.splitlines()[0], output * 2,
                    output.replace("ok", "ignored"), output.replace("ok", "FAILED")):
            with self.assertRaises(ValueError):
                suite.check_world(bad)

    def test_nonzero_exit_beats_clean_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            result = subprocess.CompletedProcess([], 1, '{"ok":true}')
            with patch.object(subprocess, "run", return_value=result), self.assertRaisesRegex(ValueError, "exited 1"):
                suite.run(Path(tmp), "build", ["dummy"])
            self.assertEqual((Path(tmp) / "build.out").read_text(), result.stdout)

    def test_client_must_finish_after_the_first_save(self):
        data = dict(seed=64, initial=1, selected=5, overlay="inventory", closed=5, saved=5)
        client = dict(case="client", ok=True, observations=data)
        with self.assertRaises(ValueError):
            suite.check_client(client)
        data.update(restored=5, scrolled=6, resaved=6)
        with self.assertRaises(ValueError):
            suite.check_client(client)
        data.update(timer="absorption", award="first drink", drink=3)
        self.assertEqual(suite.check_client(client), data)
        for corrupt in (dict(timer="hidden"), dict(award="lost"), dict(drink=6)):
            with self.assertRaises(ValueError):
                suite.check_client(dict(client, observations={**data, **corrupt}))
        for invalid in (True, 1.0):
            with self.assertRaises(ValueError):
                suite.check_client(dict(client, observations=dict(data, initial=invalid)))
        data["restored"] = 1
        with self.assertRaises(ValueError):
            suite.check_client(client)

    def test_catalog_rejects_missing_or_empty_groups(self):
        groups = dict(item=2, registry=1, state=3, craft=2, smelt=1, fuel=1)
        profile = dict(ok=True, profile="catalog", groups=groups)
        self.assertEqual(suite.check_catalog(profile), 10)
        groups["fuel"] = 0
        with self.assertRaises(ValueError):
            suite.check_catalog(profile)
        del groups["fuel"]
        with self.assertRaises(ValueError):
            suite.check_catalog(profile)
