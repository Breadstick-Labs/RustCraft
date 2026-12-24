"""Exercise the CLI with tiny, original NBT compounds built in memory."""

import gzip
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile


def integer(n):
    return struct.pack(">i", n)


def string(s):
    raw = s.encode()
    return struct.pack(">H", len(raw)) + raw


def field(kind, key, value):
    return bytes([kind]) + string(key) + value


def items(kind, values):
    return bytes([kind]) + integer(len(values)) + b"".join(values)


def fixture(positions, variants=False):
    point = field(8, "Name", string("demo:point")) + field(
        10, "Properties", field(8, "z", string("1")) + field(8, "a", string("0")) + b"\0"
    ) + b"\0"
    palette = items(10, [point, field(8, "Name", string("demo:blank")) + b"\0"])
    palettes = (field(9, "palettes", items(9, [items(10, [point]), palette]))
                if variants else field(9, "palette", palette))
    blocks = [
        field(9, "pos", items(3, [integer(x), integer(0), integer(0)]))
        + field(3, "state", integer(index))
        + field(10, "nbt", field(7, "bytes", integer(3) + b"abc") + b"\0") + b"\0"
        for x, index in positions
    ]
    return field(10, "", field(9, "size", items(3, [integer(6), integer(1), integer(1)]))
                 + palettes + field(9, "blocks", items(10, blocks)) + b"\0")


class StructureQA(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.template = Path(folder.name) / "demo.nbt"
        self.sample = Path(folder.name) / "studio.json"
        self.mapping = Path(folder.name) / "states.json"
        self.mapping.write_text('{"demo:point[a=0,z=1]":"Stone","demo:blank":"Air"}')
        self.sample.write_text('{"blocks":[]}')

    def check(self, code, *options):
        proc = subprocess.run(
            [sys.executable, "-B", Path(__file__).with_name("structure_qa.py"),
             self.template, self.sample, *options], capture_output=True, text=True,
        )
        self.assertEqual(proc.returncode, code, proc.stderr or proc.stdout)
        if code == 2:
            self.assertIn("error:", proc.stderr)
            self.assertFalse(proc.stdout)
            return proc.stderr
        return json.loads(proc.stdout)

    def test_structure_subdirectory_keeps_its_full_identifier(self):
        from compile_structures import pieces
        path = self.template.with_suffix(".zip")
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("data/demo/structure/city/structures/room.nbt", fixture([(0, 0)]))
            archive.writestr("data/demo/structures/room.nbt", fixture([(0, 0)]))
        with zipfile.ZipFile(path) as archive:
            self.assertEqual([name for name, _ in pieces(archive)], ["city/structures/room", "room"])

    def test_lowercase_palette(self):
        data = fixture([(0, 0)]).replace(string("Name"), string("id")).replace(
            string("Properties"), string("properties"))
        self.template.write_bytes(data)
        self.sample.write_text('{"blocks":[{"pos":[0,0,0],"state":"Stone"}]}')
        self.assertEqual(self.check(0, "--map", self.mapping)["counts"]["matched"], 1)

    def test_variant_translation_and_explicit_crop(self):
        data = gzip.compress(fixture([(0, 0), (1, 1)], variants=True))
        self.template.write_bytes(data)
        self.sample.write_text('{"blocks":[{"pos":[-1,2,0],"state":"Stone"},'
                               '{"pos":[5,2,0],"state":"Dirt"}]}')
        self.assertIn("--palette", self.check(2))
        opts = ("--palette", "1", "--map", self.mapping, "--offset", "-1", "2", "0")
        self.assertEqual(self.check(1, *opts)["differences"][0]["pos"], [5, 2, 0])
        report = self.check(0, *opts, "--crop")
        self.assertEqual(report["counts"]["matched"], 2)
        self.assertEqual(report["excluded"], 1)
        self.assertEqual(self.template.read_bytes(), data)

    def test_source_states_do_not_imply_an_in_game_mapping(self):
        self.template.write_bytes(fixture([(0, 0)]))
        self.sample.write_text('{"blocks":[{"pos":[0,0,0],"state":"demo:point[a=0,z=1]"}]}')
        self.assertEqual(self.check(1)["counts"]["unmapped"], 1)
        self.assertEqual(self.check(0, "--source")["counts"]["matched"], 1)

    def test_source_checks_markers_dimensions_and_palette(self):
        data = fixture([(0, 0)]).replace(
            field(7, "bytes", integer(3) + b"abc"), field(8, "final_state", string("demo:floor")))
        self.template.write_bytes(data)
        cell = dict(pos=[0, 0, 0], state="demo:point[a=0,z=1]")
        doc = dict(blocks=[cell], size=[6, 1, 1], palette=0)
        self.sample.write_text(json.dumps(doc))
        self.assertEqual(self.check(1, "--source")["counts"]["changed"], 1)
        cell["marker"] = "demo:floor"
        self.sample.write_text(json.dumps(doc))
        self.assertEqual(self.check(0, "--source")["counts"]["matched"], 1)
        cell.update(state="rustcraft:point[a=0,z=1]", marker="rustcraft:floor")
        self.sample.write_text(json.dumps(doc))
        self.assertEqual(self.check(0, "--source", "--source-namespace", "demo")["counts"]["matched"], 1)
        from compile_structures import compile_pack
        path = self.template.with_suffix(".zip")
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("structure/room.nbt", data)
        self.assertEqual(compile_pack(path, "demo")["states.txt"], "rustcraft:point[a=0,z=1]|rustcraft:floor\n")
        for key, val in (("size", [7, 1, 1]), ("palette", 1)):
            self.sample.write_text(json.dumps({**doc, key: val}))
            self.assertIn("different source", self.check(2, "--source"))

    def test_full_counts_with_limited_details(self):
        self.template.write_bytes(fixture([(0, 0), (1, 0), (2, 1), (3, 0)]))
        self.sample.write_text('{"blocks":[{"pos":[0,0,0],"state":"Stone"},'
                               '{"pos":[1,0,0],"state":"Dirt"},'
                               '{"pos":[2,0,0],"state":"Stone"},'
                               '{"pos":[4,0,0],"state":"Stone"}]}')
        report = self.check(1, "--map", self.mapping, "--limit", "1")
        self.assertEqual(report["counts"], dict(matched=1, changed=1, extra=2, missing=1, unmapped=0))
        self.assertEqual(report["omitted"], 3)
        self.assertEqual(report["differences"], [dict(pos=[1, 0, 0], kind="changed",
                         reference="demo:point[a=0,z=1]", expected="Stone", actual="Dirt")])

    def test_unmapped_is_never_a_match(self):
        self.template.write_bytes(fixture([(2, 1)]))
        self.assertEqual(self.check(1)["unmapped_states"], {"demo:blank": 1})
        self.mapping.write_text('{"demo:blank[x=3]":"Air"}')
        self.assertEqual(self.check(1, "--map", self.mapping)["counts"]["unmapped"], 1)

    def test_bad_inputs_are_errors(self):
        data = fixture([(0, 0)])
        for payload in (data[:-1], data + b"junk", gzip.compress(data)[:-5], fixture([]),
                        fixture([(0, -1)]), fixture([(6, 0)]), fixture([(0, 0), (0, 0)])):
            with self.subTest(payload=payload):
                self.template.write_bytes(payload)
                self.check(2)
        self.template.write_bytes(data)
        self.mapping.write_text('{"demo:blank":"Air","demo:blank":"Stone"}')
        self.assertIn("duplicate", self.check(2, "--map", self.mapping))
        self.sample.write_text('{"blocks":[{"pos":[1,2,3],"state":"Stone"},'
                               '{"pos":[1,2,3],"state":"Stone"}]}')
        self.assertIn("duplicate", self.check(2))


if __name__ == "__main__":
    unittest.main()
