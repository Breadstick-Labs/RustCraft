"""Offline regression tests. Use small case maps and the Studio validator's fixtures."""

from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

if __package__:
    from . import qa
else:
    import qa

import test_item_report as studio


class Reports(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.base = self.root / "baseline.json"
        self.report = self.root / "result.json"

    def invoke(self, code, *args):
        out = io.StringIO()
        with redirect_stdout(out):
            result = qa.main(list(map(str, args)))
        self.assertEqual(result, code, out.getvalue())
        self.assertLess(len(out.getvalue()), 2048)
        data = json.loads(out.getvalue())
        self.assertEqual(data["ok"], code == 0)
        return data


class Simulation(Reports):
    def setUp(self):
        super().setUp()
        self.cases = {"registry": {"live": {"version": "old"}},
                      "food": {"1/2": {"meal": [1, True], "a": None}, "2": {"ticks": 3}}}
        self.run_probe = self.enter_patch(qa.probes, "run", return_value=self.cases)
        self.source = self.enter_patch(qa, "source", side_effect=lambda: dict(commit="rev", dirty=False))
        self.invoke(0, "check", "food", "--save", self.base)

    def enter_patch(self, module, name, **kwargs):
        mock = patch.object(module, name, **kwargs)
        self.addCleanup(mock.stop)
        return mock.start()

    def test_repeat_with_new_version_and_order_is_clean(self):
        self.cases["registry"]["live"]["version"] = "new"
        self.cases["food"] = dict(reversed(self.cases["food"].items()))
        result = self.invoke(0, "check", "food", "--baseline", self.base)
        self.assertEqual(result["groups"], {"registry": 1, "food": 2})
        self.assertEqual(result["baseline"]["version"], "old")
        self.assertEqual(result["source"]["version"], "new")

    def test_case_and_nested_field_changes_are_keyed_and_type_sensitive(self):
        self.cases["food"] = {"1/2": {"meal": [1, 1, None], "b": 4}, "3": {"ticks": 4}}
        result = self.invoke(1, "check", "food", "--baseline", self.base, "--report", self.report)
        self.assertEqual(result["counts"], dict(added=3, removed=2, changed=1))
        self.assertEqual(len(result["examples"]), 3)
        changes = json.loads(self.report.read_text())["changes"]
        self.assertEqual(len(changes), 6)
        self.assertIn(dict(group="food", key="1/2", status="changed", field=["meal", 1],
                           before=True, after=1), changes)
        self.assertIn(dict(group="food", key="2", status="removed", before={"ticks": 3}), changes)
        self.assertIn(dict(group="food", key="3", status="added", after={"ticks": 4}), changes)

    def test_immutable_and_fail_closed_before_starting_cargo(self):
        original = self.base.read_text()
        self.invoke(2, "check", "food", "--save", self.base)
        self.invoke(2, "check", "food", "--report", self.base)
        self.invoke(2, "check", "mobs", "--baseline", self.base)
        self.assertEqual(self.base.read_text(), original)
        data = json.loads(original)
        del data["cases"]["food"]
        for bad in ("{}", original[:-3], json.dumps(data), '{"x":1,"x":1}', '{"x":NaN}'):
            self.base.write_text(bad)
            self.invoke(2, "check", "food", "--baseline", self.base)
        self.run_probe.assert_called_once_with("food")

    def test_full_trims_failure_logs_from_both_python_and_child_process(self):
        script = """
import qa, subprocess, sys
def fail(profile):
    print("trace" * 1000, file=sys.stderr)
    subprocess.run([sys.executable, "-c", "import os; os.write(2, b'x' * 5000)"], check=True)
    raise qa.probes.validation.ProbeFailure(1, {}, ["validation::bad_case"])
qa.probes.run = fail
code = qa.main(["check", "full"])
print("restored", file=sys.stderr)
sys.exit(code)
"""
        result = subprocess.run([sys.executable, "-c", script], text=True, capture_output=True,
                                cwd=Path(qa.__file__).parent)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stderr.strip(), "restored")
        self.assertIn("validation::bad_case", json.loads(result.stdout)["error"])

    def test_no_evidence_on_probe_failure_or_head_change(self):
        self.run_probe.side_effect = RuntimeError("error" * 1000)
        self.invoke(2, "check", "food", "--save", self.report)
        self.run_probe.side_effect = None
        self.source.side_effect = [{"commit": "a"}, {"commit": "b"}]
        self.invoke(2, "check", "food", "--save", self.report)
        self.assertFalse(self.report.exists())


class Studio(Reports):
    def setUp(self):
        super().setUp()
        self.old, self.new = self.root / "a", self.root / "b"
        for directory in (self.old, self.new):
            self.data = studio.ItemReportTests.fixture(directory)
            self.data["look"] = "classic"
            (directory / "catalog.json").write_text(json.dumps(self.data))

    def compare(self, code):
        (self.new / "catalog.json").write_text(json.dumps(self.data))
        return self.invoke(code, "studio", self.old, self.new, "--report", self.report)

    def test_panes_and_invisible_grips(self):
        self.data["night"][0]["sha256"]["hand"] = "e" * 64
        self.data["items"][1]["grip_pixels"]["9:16"] = 0
        self.compare(1)
        changes = json.loads(self.report.read_text())["changes"]
        self.assertEqual([(c["group"], c["key"]) for c in changes], [("items", "35:4"), ("night", "1:0")])
        self.assertIn("candidate blank 9:16", changes[0]["panes"])
        self.assertEqual(changes[1]["panes"], ["hand"])

    def test_reordered_export(self):
        self.data["states"].reverse()
        self.compare(0)

    def test_mistyped_fields_cannot_compare_equal(self):
        for target, key, bad in (
            (self.data, "format", True), (self.data["counts"], "items", 2.0),
            (self.data["states"][0], "item_id", False), (self.data["items"][0], "name", ""),
            (self.data["night"][0], "creative", 1), (self.data["items"][0], "hand_pixels", 10.0),
        ):
            with self.subTest(key=key), patch.dict(target, {key: bad}):
                self.compare(2)
        self.assertFalse(self.report.exists())

    def test_duplicate_numeric_identity_in_both_exports(self):
        for group in ("items", "night"):
            self.data[group][1]["key"] = "01:0"
        (self.old / "catalog.json").write_text(json.dumps(self.data))
        self.compare(2)

    def test_environment_and_integrity(self):
        for key in ("look", "adapter", "backend"):
            with patch.dict(self.data, {key: "storybook"}):
                self.compare(2)
        with patch.dict(self.data["counts"], items=5):
            self.compare(2)
        (self.new / "studio.png").write_bytes(b"broken")
        self.compare(2)
        self.assertFalse(self.report.exists())
