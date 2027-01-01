"""Offline checks for the visual regression report. No GPU required."""
from contextlib import redirect_stderr, redirect_stdout
import hashlib
from io import StringIO
import json
from pathlib import Path
import struct
import tempfile
import unittest

import item_report as report


class SignPages(unittest.TestCase):
    def test_links_keep_the_original_materials_and_use_portable_variants_for_new_mounts(self):
        for material in (63, 68):
            original = dict(material=material, variant=0, base=True)
            self.assertEqual(report.material_key(original), f"{material}:0")
        for material, page in ((63, 323), (68, 323), (212, 600), (213, 600)):
            for variant in range(13):
                state = dict(material=material, variant=variant, base=False)
                self.assertEqual(report.material_key(state), f"{page}:{variant}")
        self.assertEqual(report.material_key(dict(material=212, variant=0, base=True)), "600:0")
        self.assertEqual(report.material_key(dict(material=214, variant=0)), "214:0")

    def test_tripwire_states_use_the_portable_hook_and_string_pages(self):
        for material, item in [(247, 642), (248, 287)]:
            for base in (True, False):
                self.assertEqual(report.material_key(dict(material=material, variant=0, base=base)),
                                 f"{item}:0")


class ItemReportTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.old = self.root / "old pack #1"
        self.new = self.root / "new"
        self.notes = self.root / "notes.csv"
        self.manifest = self.fixture(self.new)
        self.fixture(self.old)

    @staticmethod
    def fixture(folder):
        folder.mkdir()
        files = {}
        data = dict(format=1, version="test", adapter="cpu", backend="test",
                    terrain_sha256="a"*64, sprites_sha256="b"*64, counts={}, files=files)
        data["tile_sha256"] = {f"{atlas}:{i}": "d"*64
                               for atlas, size in (("sprite", 256), ("terrain", 384)) for i in range(size)}
        # Only the PNG signature, dimensions and digest are read by the report.
        header = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + struct.pack(">II", 1792, 168)
        for name in ("terrain.png", "sprites.png", "studio.png", "sheet-01.png",
                     "night-01.png", "states-01.png"):
            png = header[:16] + struct.pack(">II", 256, 256) if name == "sprites.png" else header
            (folder / name).write_bytes(png)
            files[name] = hashlib.sha256(png).hexdigest()
        for group in report.GROUPS:
            states = group == "states"
            width = 448 if states else 896
            prefix = "sheet" if group == "items" else group
            panes = report.BLOCK_PANES if states else report.PANES
            keys = ("0", "1") if states else ("1:0", "35:4")
            data[group] = []
            data["counts"][group] = len(keys)
            for i, key in enumerate(keys):
                row = dict(key=key, name="</script> & red", sheet=f"{prefix}-01.png",
                           rect=[i*width, 0, width, 168], sha256={pane: str(i)*64 for pane in panes})
                row["tiles"] = dict(sprite=None, terrain=[3, 4, 5] if not states or i else None)
                if states:
                    row["item_id"] = i
                else:
                    row.update(hand_pixels=10, creative=True)
                    if group == "items":
                        row["grip_pixels"] = dict.fromkeys(report.HAND_FRAMES, 10)
                data[group].append(row)
        (folder / "catalog.json").write_text(json.dumps(data), encoding="utf-8")
        return data

    def write(self):
        (self.new / "catalog.json").write_text(json.dumps(self.manifest), encoding="utf-8")

    def check(self, notes=None):
        self.write()
        with redirect_stdout(StringIO()), redirect_stderr(StringIO()):
            return report.build(self.new, self.old, check=True, notes=notes)

    def test_reordering_rows_does_not_change_pixels(self):
        self.manifest["items"].reverse()
        self.assertEqual(self.check(), 0)

    def test_diff_finds_one_pane_and_escapes_html_and_paths(self):
        self.manifest["night"][0]["sha256"]["hand"] = "f"*64
        self.assertEqual(self.check(), 1)
        html = (self.new / "index.html").read_text(encoding="utf-8")
        self.assertIn('"panes": ["hand"]', html)
        self.assertIn("old%20pack%20%231/night-01.png", html)
        self.assertNotIn("</script> & red", html)

    def test_switching_ids_is_an_addition_and_a_removal(self):
        for group in ("items", "night"):
            self.manifest[group][0]["key"] = "500:0"
        self.assertEqual(self.check(), 1)
        current = report.read_export(self.new, self.new)
        previous = report.read_export(self.old, self.new)
        rows = list(report.compare(current, previous))
        self.assertEqual([r["key"] for r in rows if r["status"] == "Removed"], ["1:0"]*2)
        self.assertEqual([r["key"] for r in rows if r["status"] == "Added"], ["500:0"]*2)
        self.notes.write_text("keys,subject,verdict,observation\n1:0,Stone,Pass,Visible\n", encoding="utf-8")
        self.assertEqual(self.check(self.notes), 1)
        self.assertIn("Visible", (self.new / "index.html").read_text(encoding="utf-8"))

    def test_connected_views_compare_only_when_available_and_flag_lost_views(self):
        name = "connections.png"
        header = (self.new / "states-01.png").read_bytes()[:16] + struct.pack(">II", 1024, 192)
        (self.new / name).write_bytes(header)
        self.manifest["files"][name] = hashlib.sha256(header).hexdigest()
        self.manifest["counts"]["connections"] = 1
        panes = {"row-x": "3"*64, "row-z": "4"*64, "corner": "5"*64}
        record = self.manifest["states"][1]["connections"] = {"row": 0, "sha256": panes}
        self.assertEqual(self.check(), 0)
        (self.old / name).write_bytes(header)
        (self.old / "catalog.json").write_bytes((self.new / "catalog.json").read_bytes())
        self.assertEqual(self.check(), 0)
        panes["corner"] = "9"*64
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["connection corner"]', (self.new / "index.html").read_text(encoding="utf-8"))
        del panes["corner"]
        self.assertEqual(self.check(), 1)
        record["row"] = 1
        with self.assertRaisesRegex(ValueError, "Invalid connection frames"):
            self.check()
        record["row"] = 0
        del panes["row-z"]
        with self.assertRaisesRegex(ValueError, "Invalid connection frames"):
            self.check()
        del self.manifest["states"][1]["connections"]
        with self.assertRaisesRegex(ValueError, "Incomplete connection catalog"):
            self.check()

    def test_stair_pages_verify_each_turn_and_support_older_baselines(self):
        name = "stairs-01.png"
        header = (self.new / "states-01.png").read_bytes()[:16] + struct.pack(">II", 1024, 192)
        (self.new / name).write_bytes(header)
        self.manifest["files"][name] = hashlib.sha256(header).hexdigest()
        self.manifest["counts"]["stair_turns"] = 1
        panes = {k: str(i)*64 for i, k in enumerate(("inner-left", "inner-right", "outer-left", "outer-right"))}
        row = self.manifest["states"][1]
        record = row["stair_turns"] = dict(sheet=name, row=0, sha256=panes)
        for item in (164, 166, 169, 173, 175, 177, 224, 244, 246, 4117, 4221):
            row["item_id"] = item
            with self.assertRaisesRegex(ValueError, "Incomplete stair catalog"):
                self.check()
        for item in (53, 67, 108, 109, 114, 140, 141, 146, 148, 165, 170, 176, 225, 245,
                     4118, 4119, 4120, 4129, 4130, 4131, 4142, 4143, 4144, 4151, 4157, 4161, 4220):
            row["item_id"] = item
            self.assertEqual(self.check(), 1)  # Item ID changed since the older baseline.
        (self.old / name).write_bytes(header)
        (self.old / "catalog.json").write_bytes((self.new / "catalog.json").read_bytes())
        self.assertEqual(self.check(), 0)
        panes["outer-right"] = "a"*64
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["connection outer-right"]', (self.new / "index.html").read_text(encoding="utf-8"))
        record["row"] = 1
        with self.assertRaisesRegex(ValueError, "Invalid stair frames"):
            self.check()
        record["row"] = 0
        del panes["inner-left"]
        with self.assertRaisesRegex(ValueError, "Invalid stair frames"):
            self.check()
        del row["stair_turns"]
        with self.assertRaisesRegex(ValueError, "Incomplete stair catalog"):
            self.check()
        # Dropping a whole page and its count still leaves a stair without views.
        del self.manifest["files"][name]
        self.manifest["counts"]["stair_turns"] = 0
        with self.assertRaisesRegex(ValueError, "Incomplete stair catalog"):
            self.check()

    def test_four_view_state_cards_compare_to_both_generations(self):
        file = "states-01.png"
        header = (self.new / file).read_bytes()[:16] + struct.pack(">II", 3*596, 168)
        (self.new / file).write_bytes(header)
        self.manifest["files"][file] = hashlib.sha256(header).hexdigest()
        self.manifest["counts"]["undersides"] = 2
        for i, row in enumerate(self.manifest["states"]):
            row["rect"] = [i*596, 0, 596, 168]
            row["sha256"]["underside"] = str(i)*64
        self.assertEqual(self.check(), 0)
        (self.old / file).write_bytes(header)
        (self.old / "catalog.json").write_bytes((self.new / "catalog.json").read_bytes())
        hashes = self.manifest["states"][1]["sha256"]
        hashes["underside"] = "7"*64
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["underside"]', (self.new / "index.html").read_text(encoding="utf-8"))
        del hashes["underside"]
        with self.assertRaisesRegex(ValueError, "Incomplete fingerprints"):
            self.check()
        self.manifest["counts"]["undersides"] = 1
        with self.assertRaisesRegex(ValueError, "Incomplete underside catalog"):
            self.check()

    def test_blank_hand_adapter_and_atlas_changes_fail_a_check(self):
        for obj, key, value in [(self.manifest["night"][0], "hand_pixels", 0),
                                (self.manifest, "adapter", "another device"),
                                (self.manifest, "sprites_sha256", "c"*64)]:
            old = obj[key]
            obj[key] = value
            self.assertEqual(self.check(), 1)
            obj[key] = old
        self.assertEqual(self.check(), 0)

    def test_sprite_growth_preserves_the_original_indices_and_requires_every_new_tile(self):
        name = "sprites.png"
        path = self.new / name
        hashes = self.manifest["tile_sha256"]

        def resize(height):
            header = path.read_bytes()[:16] + struct.pack(">II", 256, height)
            path.write_bytes(header)
            self.manifest["files"][name] = hashlib.sha256(header).hexdigest()

        for old, new in ((256, 1024), (1024, 1168), (1168, 1216)):
            resize(new)
            with self.assertRaisesRegex(ValueError, "Incomplete atlas"):
                self.check()
            hashes.update({f"sprite:{i}": "d"*64 for i in range(old, new)})
            self.assertEqual(self.check(), 0)
            digest = hashes.pop(f"sprite:{old}")
            with self.assertRaisesRegex(ValueError, "Incomplete atlas"):
                self.check()
            hashes[f"sprite:{old}"] = digest
        resize(1184)
        with self.assertRaisesRegex(ValueError, "Invalid sprite dimensions"):
            self.check()

    def test_only_the_complete_retired_state_range_can_be_omitted(self):
        states = self.manifest["states"]
        for i, key in enumerate([*range(2, 243), 266], 2):
            states.append(dict(states[1], key=str(key), rect=[448*(i % 4), 168*(i // 4), 448, 168]))
        self.manifest["counts"]["states"] = len(states)
        path = self.new / "states-01.png"
        header = path.read_bytes()[:16] + struct.pack(">II", 1792, 61*168)
        path.write_bytes(header)
        self.manifest["files"][path.name] = hashlib.sha256(header).hexdigest()
        self.write()
        self.assertIn("266", report.read_export(self.new, self.new)["states"])
        for key in ("265", "267"):
            states[-1]["key"] = key
            self.write()
            with self.assertRaisesRegex(ValueError, "Incomplete state IDs"):
                report.read_export(self.new, self.new)

    def test_only_air_and_operator_guides_can_omit_source_tiles(self):
        tiles = dict(sprite=None, terrain=None)
        row = dict(key="11561", item_id=4390, tiles=tiles)
        hashes = self.manifest["tile_sha256"]
        with self.assertRaisesRegex(ValueError, "Invalid source tiles"):
            report.validate_tiles(row, "states", hashes)
        for material in (4392, 4393):
            report.validate_tiles(dict(row, item_id=material), "states", hashes)
        tiles["procedural"] = "textures::indicators"
        for material in (4389, 4390, 4391):
            report.validate_tiles(dict(row, item_id=material), "states", hashes)
            report.validate_tiles(dict(row, key=f"{material}:0"), "items", hashes)
        tiles["water"] = 4
        report.validate_tiles(row, "states", hashes)
        with self.assertRaisesRegex(ValueError, "Invalid source tiles"):
            report.validate_tiles(dict(row, item_id=1), "states", hashes)
        tiles["water"] = 999
        with self.assertRaisesRegex(ValueError, "Invalid source tiles"):
            report.validate_tiles(row, "states", hashes)

    def test_rejects_duplicate_missing_and_out_of_bounds_rows(self):
        for group, key, value in [
            ("items", "key", "35:4"),
            ("night", "key", "36:4"),
            ("states", "key", "2"),
            ("states", "rect", [892, 200, 448, 168]),
            ("night", "sheet", "../night-01.png"),
            ("items", "sha256", {"hand": "a"*64}),
            ("items", "grip_pixels", {"16:9": 100}),
            ("items", "tiles", {"sprite": None, "terrain": [3, 4, 999]}),
        ]:
            row = self.manifest[group][0]
            old = row[key]
            row[key] = value
            with self.subTest(key=key, group=group), self.assertRaises(ValueError):
                self.check()
            row[key] = old
        self.manifest["states"].pop()
        with self.assertRaises(ValueError):
            self.check()

    def test_unseen_base_tile_marks_every_stack_and_state_using_it(self):
        self.manifest["tile_sha256"]["terrain:5"] = "e"*64
        self.assertEqual(self.check(), 1)
        html = (self.new / "index.html").read_text(encoding="utf-8")
        self.assertEqual(html.count('"panes": ["source"]'), 5)

    def test_secondary_materials_participate_in_source_comparisons(self):
        for group in report.GROUPS:
            self.manifest[group][1]["tiles"]["parts"] = {"Frame": [15, 16, 17], "Pillow": [105, 106, 107]}
        self.assertEqual(self.check(), 1)
        (self.old / "catalog.json").write_bytes((self.new / "catalog.json").read_bytes())
        self.assertEqual(self.check(), 0)
        self.manifest["tile_sha256"]["terrain:106"] = "e"*64
        self.assertEqual(self.check(), 1)
        html = (self.new / "index.html").read_text(encoding="utf-8")
        self.assertEqual(html.count('"panes": ["source"]'), 3)
        for bad in [None, {}, [15], [1, 2, 384], [105, 106, "107"]]:
            self.manifest["states"][1]["tiles"]["parts"]["Frame"] = bad
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, "Invalid source tiles"):
                self.check()

    def test_water_surface_is_a_separate_source_on_filled_states(self):
        self.manifest["states"][1]["tiles"]["water"] = 28
        self.write()
        (self.old / "catalog.json").write_bytes((self.new / "catalog.json").read_bytes())
        self.assertEqual(self.check(), 0)
        self.manifest["tile_sha256"]["terrain:28"] = "e"*64
        self.assertEqual(self.check(), 1)
        html = (self.new / "index.html").read_text(encoding="utf-8")
        self.assertEqual(html.count('"panes": ["source"]'), 1)
        self.manifest["states"][1]["tiles"]["water"] = 999
        with self.assertRaisesRegex(ValueError, "Invalid source tiles"):
            self.check()

    def test_kelp_and_seagrass_items_share_the_water_source_day_and_night(self):
        for group in ("items", "night"):
            for row, key in zip(self.manifest[group], ("4279:0", "4282:0")):
                row["key"] = key
                row["tiles"].update(procedural="textures::ocean", water=28)
        self.write()
        (self.old / "catalog.json").write_bytes((self.new / "catalog.json").read_bytes())
        self.assertEqual(self.check(), 0)
        self.manifest["tile_sha256"]["terrain:28"] = "e"*64
        self.assertEqual(self.check(), 1)
        html = (self.new / "index.html").read_text(encoding="utf-8")
        self.assertEqual(html.count('"panes": ["source"]'), 4)
        kelp = self.manifest["items"][0]
        for bad in (dict(kelp, key="4281:0"), dict(kelp, key="4279:1"),
                    dict(kelp, tiles=dict(kelp["tiles"], water=999)),
                    dict(kelp, tiles=dict(kelp["tiles"], water="28")),
                    dict(kelp, tiles=dict(kelp["tiles"], procedural="textures::flora"))):
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, "Invalid source tiles"):
                report.validate_tiles(bad, "items", self.manifest["tile_sha256"])

    def test_variant_row_is_optional_for_old_baselines_and_checked_when_present(self):
        data = self.manifest
        data["variants_sha256"] = "c"*64
        data["tile_sha256"].update({f"variant:{i}": "e"*64 for i in range(16)})
        data["items"][0]["tiles"]["variant"] = [2, 2, 2]
        with self.assertRaisesRegex(ValueError, "Missing variants"):
            self.check()
        (self.new / "variants.png").write_bytes((self.new / "terrain.png").read_bytes())
        data["files"]["variants.png"] = data["files"]["terrain.png"]
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["source"]', (self.new / "index.html").read_text(encoding="utf-8"))
        data["items"][0]["tiles"]["variant"] = [16, 16, 16]
        with self.assertRaisesRegex(ValueError, "Invalid source tiles"):
            self.check()

    def test_portrait_visibility_is_separate_from_the_card_crop(self):
        self.manifest["items"][0]["grip_pixels"]["9:16"] = 0
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["hand 9:16"]', (self.new / "index.html").read_text(encoding="utf-8"))
        with redirect_stdout(StringIO()):
            self.assertEqual(report.build(self.new, check=True), 1)

    def full_frames(self, meals=False):
        for folder, manifest in [(self.new, self.manifest),
                                 (self.old, json.loads((self.old / "catalog.json").read_text(encoding="utf-8")))]:
            for name, n in [("grip-bg.png", 1), ("grip-01.png", 2)]:
                header = (folder / "sheet-01.png").read_bytes()[:16] + struct.pack(
                    ">II", report.GRIP_WIDTH, report.GRIP_HEIGHT*n)
                (folder / name).write_bytes(header)
                manifest["files"][name] = hashlib.sha256(header).hexdigest()
            for i, row in enumerate(manifest["items"]):
                row.update(grip_sheet="grip-01.png", grip_row=i,
                           grip_sha256=dict.fromkeys(report.HAND_FRAMES, "1"*64),
                           grip_gap=dict.fromkeys(report.HAND_FRAMES, 0))
            if meals:
                header = (folder / "sheet-01.png").read_bytes()[:16] + struct.pack(
                    ">II", report.GRIP_WIDTH + report.OBSERVER_WIDTH, report.GRIP_HEIGHT)
                (folder / "meal-01.png").write_bytes(header)
                manifest["files"]["meal-01.png"] = hashlib.sha256(header).hexdigest()
                manifest["counts"]["meals"] = 1
                manifest["items"][0]["meal"] = dict(
                    sheet="meal-01.png", row=0, tick=16,
                    sha256=dict.fromkeys([*report.HAND_FRAMES, "explorer"], "6"*64),
                    pixels=dict.fromkeys(report.HAND_FRAMES, 10))
            (folder / "catalog.json").write_text(json.dumps(manifest), encoding="utf-8")

    def test_grip_sheets_keep_full_frame_changes_with_equal_counts(self):
        self.full_frames()
        self.assertEqual(self.check(), 0)
        first = self.manifest["items"][0]
        first["grip_sha256"]["4:3"] = "2"*64
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["hand 4:3"]', (self.new / "index.html").read_text(encoding="utf-8"))
        first["grip_row"] = 1
        with self.assertRaisesRegex(ValueError, "Invalid grip sheet"):
            self.check()
        first["grip_row"] = 0
        first["grip_gap"]["9:16"] = 144
        with self.assertRaisesRegex(ValueError, "Invalid grip measurements"):
            self.check()
        del first["grip_gap"]
        with self.assertRaisesRegex(ValueError, "Incomplete grip frames"):
            self.check()

    def test_dropping_entire_optional_series_fails_the_newer_baseline(self):
        self.full_frames(meals=True)
        self.assertEqual(self.check(), 0)
        del self.manifest["items"][0]["meal"]
        del self.manifest["counts"]["meals"]
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["meal"]', (self.new / "index.html").read_text(encoding="utf-8"))
        for row in self.manifest["items"]:
            for key in ("grip_sheet", "grip_row", "grip_gap", "grip_sha256"):
                del row[key]
        self.assertEqual(self.check(), 1)
        current = report.read_export(self.new, self.new)
        previous = report.read_export(self.old, self.new)
        a, b = list(report.compare(current, previous))[:2]
        self.assertEqual(b["panes"], ["hand " + ratio for ratio in report.HAND_FRAMES])
        self.assertEqual(a["panes"], b["panes"] + ["meal"])
        # In the other direction an expanded export compares shared views.
        self.assertTrue(all(r["status"] == "Unchanged" for r in report.compare(previous, current)))

    def test_lost_source_fingerprints_do_not_silently_pass(self):
        del self.manifest["tile_sha256"]
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["source"]', (self.new / "index.html").read_text(encoding="utf-8"))

    def test_first_person_and_observer_meals_are_compared_separately(self):
        self.full_frames(meals=True)
        self.assertEqual(self.check(), 0)
        meal = self.manifest["items"][0]["meal"]
        meal["sha256"]["explorer"] = "2"*64
        self.assertEqual(self.check(), 1)
        self.assertIn('"panes": ["meal explorer"]', (self.new / "index.html").read_text(encoding="utf-8"))
        meal["sha256"]["9:16"] = "1"*64
        with self.assertRaisesRegex(ValueError, "Missing meal pose"):
            self.check()
        del self.manifest["items"][0]["meal"]
        with self.assertRaisesRegex(ValueError, "Incomplete meal catalog"):
            self.check()

    def test_meal_gaps_support_older_exports_and_reject_missing_cameras(self):
        self.full_frames(meals=True)
        meal = self.manifest["items"][0]["meal"]
        meal["gap"] = dict.fromkeys(report.HAND_FRAMES, 0)
        self.assertEqual(self.check(), 0)
        current = report.read_export(self.new, self.new)
        previous = report.read_export(self.old, self.new)
        self.assertEqual(next(report.compare(previous, current))["panes"],
                         ["meal " + ratio for ratio in report.HAND_FRAMES])
        meal["gap"]["9:16"] = 144
        with self.assertRaisesRegex(ValueError, "Invalid meal gap"):
            self.check()
        del meal["gap"]["9:16"]
        with self.assertRaisesRegex(ValueError, "Incomplete meal frames"):
            self.check()

    def test_missing_or_damaged_sheet(self):
        sheet = self.new / "night-01.png"
        sheet.write_bytes(sheet.read_bytes() + b"damage")
        with self.assertRaisesRegex(ValueError, "Damaged sheet"):
            self.check()
        sheet.unlink()
        with self.assertRaises(FileNotFoundError):
            self.check()

    def simulation(self):
        self.path = self.root / "simulation.json"
        self.catalog = report.read_export(self.new, self.new)
        self.catalog["items"].update({"35:0": {"creative": True}, "373:0": {"creative": False},
                                      "373:16384": {"creative": False}})
        states = {
            key: dict(material=int(key), name=row["name"], variant=0,
                      pick=dict(id=35, meta=4) if key != "0" else None)
            for key, row in self.catalog["states"].items()
        }
        return dict(schema=1, commit="123456789abcdef", modified=True,
                    registry=dict(version="test", items=3, states=2, recipes=1, smelting=0),
                    cases=dict(item={"1": {}, "35": {}, "373": {}}, state=states,
                               bottle={"0": {}, "16384": {}}, smelt={},
                               craft={"0": dict(output=dict(id=35, meta=4))}))

    def match(self, sim):
        self.path.write_text(json.dumps(sim), encoding="utf-8")
        with redirect_stdout(StringIO()):
            return report.match_simulation(self.path, self.catalog)

    def test_tagged_recipes_and_picks_join_the_numeric_catalog(self):
        sim = self.simulation()
        sim["registry"]["items"] += 2
        sim["cases"]["item"].update({"149": {}, "512": {}})
        for key in ("149:0", "512:0"):
            self.catalog["items"][key] = {"creative": True}
        output = sim["cases"]["craft"]["0"]["output"]
        output.update(id=512, meta={"horse_item": 0})
        pick = sim["cases"]["state"]["1"]["pick"]
        pick.update(id=149, meta={"material": 0})
        self.assertEqual(self.match(sim)["links"]["1"]["pick"], "149:0")
        pick["meta"]["material"] = 3
        with self.assertRaisesRegex(ValueError, "Missing .*149:3"):
            self.match(sim)

    def test_simulation_links_material_and_distinct_portable_pick(self):
        sim = self.simulation()
        self.catalog["items"]["35:3"] = {"creative": True}
        self.assertEqual(self.match(sim), {
            "revision": "123456789 + edits",
            "links": {"1": {"material": "1:0", "pick": "35:4"}},
        })
        self.catalog["items"]["35:3"]["creative"] = False
        with self.assertRaisesRegex(ValueError, "extra .*35:3"):
            self.match(sim)

    def test_simulation_retains_the_retired_palette_but_studio_omits_it(self):
        sim = self.simulation()
        cases = sim["cases"]
        for key, material in enumerate([123]*16 + [124, 125, 125, 126, 126, 127, 127], 243):
            cases["item"][str(material)] = {}
            cases["state"][str(key)] = dict(material=material, name="Retired", variant=0, pick=None)
        sim["registry"].update(items=len(cases["item"]), states=len(cases["state"]))
        self.assertEqual(set(self.match(sim)["links"]), {"1"})
        cases["state"]["243"]["material"] = 1
        with self.assertRaisesRegex(ValueError, "Unexpected material"):
            self.match(sim)
        cases["state"]["243"]["material"] = 123
        self.catalog["items"]["123:0"] = {"creative": False}
        with self.assertRaisesRegex(ValueError, "Item IDs differ"):
            self.match(sim)
        for key, state in cases["state"].items():
            if key not in self.catalog["states"]:
                self.catalog["states"][key] = dict(item_id=state["material"], name=state["name"])
                self.catalog["items"][f'{state["material"]}:0'] = {"creative": False}
        self.assertEqual(self.match(sim)["links"]["243"]["material"], "123:0")

    def test_studio_material_pages_include_itemless_states_and_explicit_light_levels(self):
        sim = self.simulation()
        cases = sim["cases"]
        for key, (material, variant, page) in enumerate([
            (64, 2, "324:2"), (75, 0, "76:0"), (4178, 0, "652:0"), (4229, 0, "9:0"),
            (4233, 0, "51:0"), (4253, 0, "657:0"), (4283, 0, "4282:0"), (4308, 0, "653:0"),
            (4371, 0, "688:0"), (4386, 0, "79:0"), (4390, 0, "4390:16"), (4390, 1, "4390:1"),
            (4382, 0, None), (4392, 0, None), (4393, 0, None),
        ], 2):
            state = dict(material=material, name=str(material), variant=variant, base=False, pick=None)
            cases["state"][str(key)] = state
            self.catalog["states"][str(key)] = dict(item_id=material, name=state["name"])
            if page:
                item_id = page.partition(":")[0]
                cases["item"][item_id] = {}
                self.catalog["items"].update({item_id + ":0": {"creative": False}, page: {"creative": False}})
            sim["registry"].update(items=len(cases["item"]), states=len(cases["state"]))
            with self.subTest(material=material, variant=variant):
                link = self.match(sim)["links"].get(str(key))
                self.assertEqual(link, dict(material=page, pick=None) if page else None)

    def test_spawn_eggs_require_the_complete_creative_roster_and_no_zero_stack(self):
        sim = self.simulation()
        sim["registry"]["items"] += 1
        cases = sim["cases"]["item"]
        cases["383"] = {"egg_codes": [90, 27]}
        items = self.catalog["items"]
        items["383:90"] = {"creative": True}
        with self.assertRaisesRegex(ValueError, "Missing .*383:27"):
            self.match(sim)
        items["383:27"] = {"creative": False}
        with self.assertRaisesRegex(ValueError, "Creative eggs"):
            self.match(sim)
        items["383:27"]["creative"] = True
        self.match(sim)
        items["383:0"] = {"creative": True}
        with self.assertRaisesRegex(ValueError, "extra .*383:0"):
            self.match(sim)
        del items["383:0"]
        for bad in [[], [90, 0], [90, 90], [90, True], None]:
            cases["383"]["egg_codes"] = bad
            with self.assertRaisesRegex(ValueError, "spawn egg codes"):
                self.match(sim)
        del cases["383"]["egg_codes"], items["383:27"]
        for code in [*range(50, 53), *range(54, 63), *range(90, 98), 120]:
            items[f"383:{code}"] = {"creative": True}
        self.match(sim)
        del items["383:91"]
        with self.assertRaisesRegex(ValueError, "Missing .*383:91"):
            self.match(sim)

    def test_invalid_or_incomplete_simulations_cannot_back_a_report(self):
        sim = self.simulation()
        for obj, field, value, message in [
            (sim, "schema", 2, "successful simulation"),
            (sim["registry"], "version", "stale", "versions differ"),
            (sim["registry"], "states", 3, "Incomplete simulation"),
            (sim["cases"]["state"]["1"], "name", "Wrong", "state #1"),
            (sim["cases"]["state"]["1"], "material", 35, "state #1"),
            (sim["cases"]["state"]["1"], "variant", 2, "Missing .*1:2"),
            (sim["cases"]["state"]["1"]["pick"], "meta", 5, "Missing .*35:5"),
            (sim["cases"]["craft"]["0"]["output"], "meta", 9, "Missing .*35:9"),
            (sim["cases"], "bottle", {"0": {}}, "extra .*373:16384"),
            (sim["cases"], "item", {"1": {}, "9": {}, "373": {}}, "Item IDs differ"),
        ]:
            old, obj[field] = obj[field], value
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, message):
                self.match(sim)
            obj[field] = old
        sim["failure"] = {"stage": "Coverage"}
        with self.assertRaisesRegex(ValueError, "successful simulation"):
            self.match(sim)

    def test_current_throws_keep_the_historical_bottles_and_drink_poses(self):
        sim = self.simulation()
        cases, items = sim["cases"], self.catalog["items"]
        cases.update(meal_cue={}, bottle_use={"Survival/0": dict(meta=0, ticks=32)},
                     elixir={"373/0": dict(form="Drink"), "373/16384": dict(form="Splash"),
                             "373/4102": dict(form="Drink"), "373/20486": dict(form="Splash")},
                     elixir_use={"373/4102": dict(ticks=32), "373/20486": dict(ticks=3)})
        items["373:0"]["meal"] = {"tick": 16}
        items["373:4102"] = {"creative": False, "meal": {"tick": 16}}
        with self.assertRaisesRegex(ValueError, "Missing .*373:20486"):
            self.match(sim)
        items["373:20486"] = {"creative": True}
        self.match(sim)
        items["373:20486"]["meal"] = {"tick": 1}
        with self.assertRaisesRegex(ValueError, "extra .*373:20486"):
            self.match(sim)
        del items["373:20486"]["meal"], cases["elixir"]["373/0"]
        with self.assertRaisesRegex(ValueError, "Missing historical"):
            self.match(sim)

    def test_hold_poses_follow_the_simulated_duration_and_exclude_thrown_bottles(self):
        sim = self.simulation()
        sim["cases"].update(meal_cue={
            "1/33": dict(item=1, active=32, completed=True),
            "1/8": dict(item=1, active=8, completed=False),
        }, bottle_use={
            "Survival/0": dict(meta=0, ticks=32),
            "Survival/16384": dict(meta=16384, ticks=0),
        })
        items = self.catalog["items"]
        items["1:0"]["meal"] = {"tick": 16}
        with self.assertRaisesRegex(ValueError, "Missing .*373:0"):
            self.match(sim)
        items["373:0"]["meal"] = {"tick": 16}
        self.match(sim)
        items["373:16384"]["meal"] = {"tick": 16}
        with self.assertRaisesRegex(ValueError, "extra .*373:16384"):
            self.match(sim)
        del items["373:16384"]["meal"]
        items["373:0"]["meal"]["tick"] = 8
        with self.assertRaisesRegex(ValueError, "373:0 misses the midpoint"):
            self.match(sim)

    def test_honey_pose_uses_the_longer_simulated_hold(self):
        sim = self.simulation()
        sim["registry"]["items"] += 1
        sim["cases"]["item"]["620"] = {}
        sim["cases"].update(meal_cue={
            "620/40": dict(item=620, active=40, completed=True),
            "620/32": dict(item=620, active=32, completed=False),
        }, bottle_use={})
        items = self.catalog["items"]
        items["620:0"] = {"creative": True, "meal": {"tick": 20}}
        self.match(sim)
        items["620:0"]["meal"]["tick"] = 16
        with self.assertRaisesRegex(ValueError, "620:0 misses the midpoint"):
            self.match(sim)

    def test_every_ominous_bottle_strength_requires_the_same_drinking_pose(self):
        sim = self.simulation()
        sim["registry"]["items"] += 1
        sim["cases"]["item"]["677"] = {}
        sim["cases"].update(meal_cue={"677/32": dict(item=677, active=32, completed=True)}, bottle_use={})
        items = self.catalog["items"]
        for meta in range(5):
            items[f"677:{meta}"] = {"creative": True, "meal": {"tick": 16}}
        self.match(sim)
        items["677:4"]["meal"]["tick"] = 17
        with self.assertRaisesRegex(ValueError, "677:4 misses the midpoint"):
            self.match(sim)
        del items["677:4"]["meal"]
        with self.assertRaisesRegex(ValueError, "Missing .*677:4"):
            self.match(sim)

    def test_notes_cover_stacks_and_states_separately(self):
        partial = "keys,subject,verdict,observation\n1:0 35:4,Test,Pass,A grouped review\n"
        self.notes.write_text(partial, encoding="utf-8")
        self.assertEqual(self.check(self.notes), 1)
        self.notes.write_text(partial + "#0 #1,Scene,Pass,Two states\n", encoding="utf-8")
        self.assertEqual(self.check(self.notes), 0)
        self.notes.write_text(partial + "#0 1:0,Scene,Pass,Overlap\n", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "duplicate review"):
            self.check(self.notes)


if __name__ == "__main__":
    unittest.main()
