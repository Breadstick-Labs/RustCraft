"""Validate correlation, independent clocks and the presentation boundary."""

import json
import tempfile
import unittest
from pathlib import Path

from analyze import analyze, performance, read_client, stats, verify_turn_hold
from pixels import compare, visible
from report import read_run, render


class Trial(unittest.TestCase):
    def trace(
        self, offset=9000000, missing="", arrivals=True, action=3,
        early=(), confirmed=False, coalesce=0, failures=False, path=None,
    ):
        host = []
        events = ["us,event,a,b", "1,ws,0,0", "2,ws,0,0"]
        for i in range(6):
            t = i * 150000
            s = t + offset
            if arrivals:
                host.append(f"RCT,arrival,42,{i},{s + 25000}")
            host.append(f"RCT,tick,{i},{s + 89800},{s + 89800},{s + 89950},{s + 89980}")
            host.append(
                f"RCT,req,42,{i},{i + 100},{s},{s + 40000},{s + 40001},{i},{s + 90000},{s + 90001},{s + 90010},{s + 90100}"
            )
            a = action if i == 5 else 0
            if a:
                events.extend([f"{t},age,1000,0", f"{t},press,{a},0", f"{t},sample,{a},0"])
                events.extend(f"{t + 1000},{event}" for event in early)
                if coalesce:
                    # Cover a movement packet immediately before the press.
                    host.append(host[-1].replace("req,42,5,", "req,42,6,"))
                    events.append(f"{t + 2500},send,0,0")
            events.extend(
                [
                    f"{t + 5000},send,{a},0",
                    f"{t + 110100},ws,0,0",
                ]
            )
            if coalesce:
                events.append(f"{t + 111100},ack,{coalesce if a else 1},0")
            events.append(f"{t + 111100},rx,{i + 100},0")
            if confirmed and a:
                events.append(f"{t + 111100},confirm,{a},0")
            if a == 1:
                events.append(f"{t + 111100},patch,1,0")
            events.append(f"{t + 111100},applied,{i + 100},0")
            if a == 1:
                events.append(f"{t + 111100},upload,0,120")
        events.extend(
            [
                f"{t + 111100},ui,1,0",
                f"{t + 111100},paint,0,0",
                f"{t + 111100},present,0,0",
            ]
        )
        with tempfile.TemporaryDirectory() as tmp:
            server, client = Path(tmp) / "host.csv", Path(tmp) / "player.csv"
            server.write_text("\n".join(host))
            client.write_text(
                "\n".join(e for e in events if not missing or missing not in e)
            )
            if path:
                Path(str(client) + ".path.json").write_text(json.dumps(path))
            return next(iter(analyze(client, server, keep_failures=failures)))

    def test_distinct_clocks_and_equal_timestamp_order(self):
        result = self.trace()
        self.assertEqual(result, self.trace(offset=100000000000))
        self.assertEqual(result["total"], 112.1)
        self.assertEqual(result["server_backlog"], 15)
        self.assertEqual(result["path_residual"], 40)
        self.assertEqual(result["tick_work"], 0.15)

    def test_ordered_delay_counts_one_reply_per_batch(self):
        controls = {
            "injected_us": [1000] * 6 + [1020],
            "inbound_us": [2000] * 5 + [2020],
            "simulated_rtt_ms": 3,
        }
        result = self.trace(coalesce=2, path=controls)
        self.assertEqual(result["injected"], 3.04)
        self.assertEqual(result["confirmation"], 112.1)
        controls["inbound_us"].pop()
        with self.assertRaisesRegex(ValueError, "Missing artificial reply"):
            self.trace(coalesce=2, path=controls)

    def test_standard_loop_keeps_unknowns(self):
        result = self.trace(arrivals=False)
        self.assertIsNone(result["server_backlog"])
        self.assertIsNone(result["path_residual"])
        self.assertEqual(result["path_and_backlog"], 55)

    def test_unpainted_state_is_not_a_result(self):
        with self.assertRaisesRegex(ValueError, "render evidence"):
            self.trace(missing=",paint,")

    def test_acknowledgements_cover_earlier_sends_in_the_same_tick(self):
        row = self.trace(coalesce=2)
        self.assertEqual((row["request"], row["depth"], row["ack_count"]), (6, 2, 2))
        self.assertEqual(row["confirmation"], 112.1)
        with self.assertRaisesRegex(ValueError, "unsent"):
            self.trace(coalesce=3)
        with self.assertRaisesRegex(ValueError, "Invalid acknowledgement"):
            self.trace(coalesce=9)

    def test_early_state_and_network_paths_are_independent(self):
        for action, seen in [(3, "ui,1,0"), (4, "ui,0,0"), (1, "preview,1,0"), (2, "aim,1,1")]:
            early = [f"predict,{action},0", seen, f"paint,{int(action == 2)},0", "present,0,0"]
            row = self.trace(action=action, early=early, confirmed=True)
            self.assertEqual((row["total"], row["prediction"], row["frames"]), (2, 2, 1))
            self.assertEqual(row["predicted"], 1)
            self.assertEqual(row["confirmation"], 112.1)
            self.assertLess(row["after_apply"], 0)
            if action == 1:
                self.assertEqual(row["replicated_upload_work"], 0.12)

    def test_placement_requires_own_receipt_and_specific_preview(self):
        early = ["predict,1,0", "upload,0,100", "paint,0,0", "present,0,0"]
        with self.assertRaisesRegex(ValueError, "unconfirmed"):
            self.trace(action=1, early=early)
        row = self.trace(action=1, early=early, confirmed=True)
        self.assertEqual(row["predicted"], 0)
        self.assertGreaterEqual(row["total"], row["confirmation"])

    def test_animation_alone_and_wrong_target_do_not_count(self):
        for event in ("aim,0,1", "aim,1,1"):
            early = ["predict,2,0", event, f"paint,{int(event == 'aim,0,1')},0", "present,0,0"]
            row = self.trace(action=2, early=early, confirmed=True, failures=True)
            self.assertTrue(row["failure"])
            self.assertNotIn("total", row)

    def test_missing_confirmation_and_rollbacks_are_failures(self):
        early = ["predict,3,0", "ui,1,0", "paint,0,0", "present,0,0"]
        with self.assertRaisesRegex(ValueError, "unconfirmed"):
            self.trace(early=early)
        row = self.trace(early=early + ["rollback,3,0"], failures=True)
        self.assertEqual(row["rollback"], 1)
        self.assertEqual(row["correction"], 2)
        self.assertNotIn("total", row)

    def test_immediate_pixel_transition_needs_a_real_prior_sample(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "trial.csv"
            path.with_suffix(".actions.csv").write_text(
                "index,effect,total,confirmation\n0,open,1,101\n"
            )
            frames = Path(str(path) + ".pixels.csv")
            records = "0,1,2,0,0,8000,0\n0,9,10,0,0,8000,0\n"
            header = "index,begin_ms,end_ms,brown,dark,blue,stone\n"
            frames.write_text(header + records)
            with self.assertRaisesRegex(ValueError, "baseline"):
                list(compare(path))
            frames.write_text(header + "0,-8,-7,0,0,0,0\n" + records)
            self.assertEqual(next(compare(path))["observed_ms"], 2)

    def test_closed_inventory_can_reveal_sky_above_stone(self):
        self.assertTrue(visible("close", {"blue": 4096, "stone": 12000}))
        self.assertFalse(visible("close", {"blue": 4096, "stone": 540}))
        self.assertFalse(visible("close", {"blue": 15000, "stone": 0}))

    def test_movement_requires_the_right_direction_and_an_actual_presentation(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,present,0,0\n110000,press,1,0\n"
                "110500,applied,9,6\n111000,axis,1,0\n112000,stride,2,120\n"
                "113000,present,0,0\n114000,stride,1,41\n119000,present,0,0\n"
                "120000,axis,2,0\n130000,reconcile,0,2\n135500,applied,10,4\n"
                "140000,present,0,0\n150000,stride,2,15\n"
            )
            result = performance(read_client(path), {9: [0, 3, 55003, 55004]}, 60)
            self.assertEqual(result["present_interval_ms_60fps"]["over_budget"], 1)
            self.assertEqual(result["host_tick_work_ms"]["p99"], 55)
            self.assertEqual(result["pending"]["below_first_peak_ms"], 25)
            self.assertEqual(result["matched_error_milliblocks"]["nonzero"], 0)
            self.assertEqual(result["walk_to_present_ms"]["requested"], 2)
            self.assertEqual(result["walk_to_present_ms"]["observed"]["n"], 1)
            self.assertEqual(result["walk_to_present_ms"]["observed"]["p50"], 8)
            self.assertEqual(result["walk_to_present_ms"]["presents"]["max"], 2)
            self.assertEqual(result["movement_phase_error_milliblocks"]["n"], 1)

    def test_depth_is_measured_at_send_and_a_batched_reply_drains_it_once(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,send,0,0\n2,press,1,0\n500,send,1,0\n"
                "7500,ack,2,0\n7500,rx,20,0\n8000,applied,20,0\n"
                "9000,send,0,0\n10000,send,0,0\n"
            )
            result = performance(read_client(path), {}, 60)
            self.assertEqual(result["pending"]["peak"], 0)
            peak = result["outstanding_at_send"]
            self.assertEqual((peak["peak"], peak["visits"], peak["unobserved"]), (2, 2, 1))
            self.assertEqual(peak["next_reply_ms"], {"n": 1, "p50": 7, "p95": 7, "max": 7})

    def test_ninth_outstanding_send_is_an_invalid_capture(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text("us,event,a,b\n1,press,1,0\n" + "100,send,0,0\n" * 9)
            with self.assertRaisesRegex(ValueError, "bounded send window"):
                performance(read_client(path), {}, 60)

    def test_route_counts_only_completed_draws_and_backsteps_after_a_real_stride(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,press,1,0\n2,axis,1,0\n3,stride,2,10\n"
                "4,present,0,0\n5,stride,1,80\n6,stride,2,20\n7,present,0,0\n"
                "8,stride,2,3\n9,present,0,0\n10,axis,2,0\n11,stride,1,20\n"
                "12,present,0,0\n13,stride,2,60\n14,present,0,0\n"
                "15,stride,2,80\n16,jump,1,0\n17,present,0,0\n"
            )
            route = performance(read_client(path), {}, 60)["walk_route_milliblocks"]
            self.assertEqual(route, {
                "forward": 80, "backward": 73, "peak": 60, "against_held_frames": 1,
                "largest_opposing": 3,
            })

    def test_final_release_counts_only_subsequent_presented_motion_until_jump(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,press,1,0\n2,axis,1,0\n3,stride,1,80\n"
                "4,axis,0,0\n5,present,0,0\n6,axis,2,0\n7,stride,2,40\n"
                "1000,axis,0,0\n1100,stride,1,3\n1200,stride,2,7\n"
                "2000,present,0,0\n3000,stride,1,33\n4000,present,0,0\n"
                "5000,present,0,0\n6000,stride,1,777\n7000,jump,1,0\n8000,present,0,0\n"
            )
            route = performance(read_client(path), {}, 60)["walk_route_milliblocks"]
            self.assertEqual(route["after_release"], {
                "forward": 33, "backward": 4, "last_change_ms": 3., "observed_ms": 4.,
            })

    def test_an_earlier_release_cannot_hide_a_correction_before_the_last_tap(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,press,1,0\n2,axis,2,0\n3,stride,2,80\n"
                "4,present,0,0\n1000,axis,0,0\n1500,stride,1,71\n"
                "2000,present,0,0\n3000,present,0,0\n4000,axis,1,0\n"
                "4500,stride,1,40\n5000,axis,0,0\n6000,present,0,0\n"
                "7000,jump,1,0\n8000,present,0,0\n"
            )
            route = performance(read_client(path), {}, 60)["walk_route_milliblocks"]
            first, second = route["release_windows"]
            self.assertEqual(first, {
                "forward": 71, "backward": 0, "last_change_ms": 1., "observed_ms": 2.,
            })
            self.assertEqual(second, route["after_release"])
            self.assertEqual(second, {
                "forward": 0, "backward": 0, "last_change_ms": None, "observed_ms": 1.,
            })

    def test_turn_and_jump_need_matching_camera_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,press,1,0\n2,jump,1,3000\n3,look,1,4000\n"
                "4,turn,2,0\n5,present,0,0\n6,turn,1,0\n7,present,0,0\n"
                "8,rise,1,0\n9,present,0,0\n10,look,2,0\n11,turn,2,0\n"
            )
            result = performance(read_client(path), {}, 60)
            self.assertEqual(result["jump_to_present_ms"]["sampled"]["p50"], 0.007)
            self.assertEqual(result["jump_to_present_ms"]["observed"]["p50"], 3.007)
            self.assertEqual(result["look_to_present_ms"]["requested"], 2)
            self.assertEqual(result["look_to_present_ms"]["observed"]["n"], 1)
            self.assertEqual(result["look_to_present_ms"]["sampled"]["p50"], 0.004)
            self.assertEqual(result["look_to_present_ms"]["observed"]["p50"], 4.004)

    def test_two_presented_taps_and_release_must_precede_the_resumed_view(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,ws,0,0\n2,ws,0,0\n3,ws,0,0\n"
                "4,axis,1,0\n4,send,0,1\n5,stride,1,22\n6,present,0,0\n"
                "7,axis,2,0\n7,send,0,2\n8,stride,2,42\n9,present,0,0\n"
                "10,axis,0,0\n10,send,0,0\n11,ws,0,0\n11,ws,0,0\n"
            )
            events = read_client(path)
            hold = {"delivered": 1, "replies": 2}
            verify_turn_hold(events, hold)
            with self.assertRaisesRegex(ValueError, "Incomplete"):
                verify_turn_hold(events, {"delivered": 2, "replies": 2})
            for missed in range(3):
                sent = events["send"].pop(missed)
                with self.assertRaisesRegex(ValueError, "transmitted"):
                    verify_turn_hold(events, hold)
                events["send"].insert(missed, sent)
            events["present"].pop()
            with self.assertRaisesRegex(ValueError, "presented"):
                verify_turn_hold(events, hold)
            events["axis"].pop()
            with self.assertRaisesRegex(ValueError, "release"):
                verify_turn_hold(events, hold)

    def test_peer_samples_follow_presented_draws(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,press,1,0\n2,peer,22,484\n3,present,0,0\n"
                "4,peer,87,1000\n5,present,0,0\n6,present,0,0\n"
                "7,peer,0,243\n8,present,0,0\n9,peer,70,223\n"
            )
            result = performance(read_client(path), {}, 60)["peer_steps_milliblocks"]
            self.assertEqual(result["samples"], 3)
            self.assertEqual(result["intermediate"], 1)
            self.assertEqual(result["moving"]["n"], 2)
            self.assertEqual(result["moving"]["max"], 87)

    def test_peer_speed_uses_consecutive_draws_and_keeps_stops(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "client.csv"
            path.write_text(
                "us,event,a,b\n1,press,1,0\n2,pose,10,62500\n"
                "1000,peer,0,0\n1100,present,0,0\n"
                "11000,peer,40,160\n12500,present,0,0\n"
                "31000,peer,80,480\n31500,present,0,0\n"
                "41000,peer,0,640\n41500,present,0,0\n"
                "42000,peer,50,660\n43000,peer,50,680\n44000,present,0,0\n"
                "45000,present,0,0\n46000,peer,80,720\n46000,present,0,0\n"
                "46000,peer,90,720\n49000,present,0,0\n"
            )
            result = performance(read_client(path), {}, 60)
            self.assertEqual(result["peer_blocks_per_second"], stats([4, 4, 0]))
            self.assertEqual(result["pose_span_ms"], stats([62.5]))

    def test_statistics_and_report_safety(self):
        self.assertEqual(stats([1, 2, None, 3, 100]), {"n": 4, "p50": 2.5, "p95": 100, "max": 100})
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "trial.actions.csv"
            path.write_text("index,effect,total,confirmation\n0,open,1,101\n")
            run = read_run("</script><script>alert(1)</script>", path)
            page = render([run])
            self.assertNotIn("<script>alert", page)
            payload = page.split('type="application/json">')[1].split("</script>")[0]
            self.assertEqual(json.loads(payload), [run])


if __name__ == "__main__":
    unittest.main()
