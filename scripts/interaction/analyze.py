"""Join a single graphical connection to the diagnostic server's monotonic timeline."""

import argparse
import csv
import json
import math
import statistics
from bisect import bisect_left, bisect_right
from collections import defaultdict, namedtuple
from pathlib import Path

Event = namedtuple("Event", "t kind a b order")
Packet = namedtuple(
    "Packet", "session seq tick start read queued clock changed locked view end"
)


def read_server(path):
    packets = defaultdict(dict)
    arrivals = {}
    ticks = {}
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if not line.startswith("RCT,"):
            continue
        _, kind, *fields = line.split(",")
        if kind == "tick":
            clock, *times = map(int, fields)
            ticks[clock] = times
        elif kind == "arrival":
            session, seq, at = map(int, fields)
            arrivals[(session, seq)] = at
        elif kind == "req":
            p = Packet(*map(int, fields))
            packets[p.session][p.seq] = p
    return packets, ticks, arrivals


def read_client(path):
    events = defaultdict(list)
    with path.open(encoding="utf-8-sig") as f:
        for order, row in enumerate(csv.DictReader(f)):
            e = Event(int(row["us"]), row["event"], int(row["a"]), int(row["b"]), order)
            events[e.kind].append(e)
    return events


EFFECTS = {1: ("place",), 2: ("crack", "gone"), 3: ("open",), 4: ("close",)}
COUNTERS = {
    "index", "effect", "request", "tick", "depth", "server_ticks",
    "neutral_before_sample", "first_paint_after_apply", "frames", "predicted",
    "failure", "rollback", "ack_count",
}


def stats(values):
    """Median, nearest-rank p95 and maximum over observations, never blanks."""
    samples = sorted(v for v in values if v is not None)
    if not samples:
        return None
    return {
        "n": len(samples),
        "p50": statistics.median(samples),
        "p95": samples[math.ceil(0.95 * len(samples)) - 1],
        "max": samples[-1],
    }


def milliseconds(row):
    return {
        k: round(v / 1000, 3) if v is not None and k not in COUNTERS else v
        for k, v in row.items()
    }


class Window:
    """One non-overlapping fixture action. Order disambiguates equal clocks."""

    def __init__(self, events, start, stop):
        self.events = events
        self.press = start
        self.stop = stop

    def matching(self, kind, after, a=None):
        events = self.events[kind]
        start = bisect_right(events, after.order, key=lambda e: e.order)
        for i in range(start, len(events)):
            e = events[i]
            if e.order >= self.stop:
                break
            if a is None or e.a == a:
                yield e

    def first(self, kind, after=None, a=None):
        return next(self.matching(kind, after or self.press, a), None)

    def before(self, kind, event):
        events = self.events[kind]
        i = bisect_left(events, event.order, key=lambda e: e.order)
        return events[i - 1] if i else None

    def visual(self, effect, applied, reply):
        # For predicted attempts, require separate proof of the intended local
        # result and acknowledgement. A hand animation cannot satisfy either.
        code = 5 if effect == "gone" else self.press.a
        prediction = self.first("predict", a=code)
        confirmed = self.first("confirm", reply, code)
        terrain = effect in ("place", "gone")
        patch = self.first("patch", reply, int(effect == "place")) if terrain else None
        if prediction and not confirmed:
            raise ValueError("unconfirmed prediction")
        update = self.first("applied", confirmed or patch) if confirmed or patch else applied
        if not update or update.order < applied.order:
            raise ValueError("missing authoritative update")
        local = prediction or update
        mesh = None
        if effect == "crack":
            paint = self.first("paint", a=1)
            aim = self.before("aim", paint) if paint else None
            if not aim or aim.a != 1 or aim.order <= self.press.order:
                raise ValueError("mining did not target the fixture")
        elif terrain:
            if not patch and not prediction:
                raise ValueError("missing terrain change")
            # A preview may be separate geometry. Otherwise demand a matching
            # chunk upload, even if a local edit already changed targeting.
            preview = self.first("preview", prediction, code) if prediction else None
            # An unrelated column upload is not a preview of this edit.
            mesh = self.first("upload", patch) if patch else None
            if preview and (not mesh or preview.order < mesh.order):
                mesh = None
                paint = self.first("paint", preview)
            else:
                paint = self.first("paint", mesh) if mesh else None
        else:
            expected = int(effect == "open")
            prev = self.before("ui", self.press)
            if prev and prev.a == expected:
                raise ValueError("pack already in requested state")
            ui = self.first("ui", a=expected)
            paint = self.first("paint", ui) if ui else None
            if paint and (ui.order < local.order or self.before("ui", paint).a != expected):
                raise ValueError("unverified pack transition")
        if not paint or paint.order < local.order:
            raise ValueError("missing render evidence")
        present = self.first("present", paint)
        if not present:
            raise ValueError("missing presentation")
        return update, paint, present, mesh


def verify_turn_hold(events, hold):
    """Match the short tap pair to the gap before the withheld callback."""
    views = events["ws"][2:]
    before = hold["delivered"]
    if not (0 < before <= len(views) - hold["replies"] and hold["replies"] > 1):
        raise ValueError("Incomplete held reply burst")
    window = Window(events, views[before - 1], views[before].order)
    axes = list(window.matching("axis", window.press))
    changes = [e for e in axes if e.a]
    if [e.a for e in changes] != [1, 2] or axes[-1].a:
        raise ValueError("Missing tap, turn or release before the first resumed view")
    for change, stop in zip(changes, [changes[1].order, window.stop]):
        held = Window(events, change, stop)
        step = held.first("stride", a=change.a)
        if not step or not held.first("present", step):
            raise ValueError("Missing presented direction before the first resumed view")
    # Motion can look responsive and still disappear behind a full send
    # window. Match the actual direction on each request before the burst.
    for index, axis in enumerate(axes):
        stop = axes[index + 1].order if index + 1 < len(axes) else window.stop
        sent = Window(events, axis, stop).first("send")
        if not sent or sent.b != axis.a:
            raise ValueError("Missing transmitted direction or release before the resumed view")


def responses(events):
    """Expand ordered cumulative acknowledgements without inventing extra views."""
    rx, ws, ack = events["rx"], events["ws"][2:], events["ack"]
    if (events["ws"] and len(ws) < len(rx)) or (ack and len(ack) != len(rx)):
        raise ValueError("Incomplete response stream")
    replies = []
    for i, reply in enumerate(rx):
        count = ack[i].a if ack else 1
        if ack and not (
            1 <= count <= 8
            and (rx[i - 1].order if i else -1) < ack[i].order < reply.order
        ):
            raise ValueError("Invalid acknowledgement")
        arrival = ws[i] if ws else reply
        replies.extend([(reply, arrival, count)] * count)
    if len(replies) > len(events["send"]) or any(
        send.order >= arrival.order
        for send, (_, arrival, _) in zip(events["send"], replies)
    ):
        raise ValueError("Acknowledged an unsent request")
    return replies


def analyze(client, server, *, keep_failures=False):
    """Yield one record per intended effect. Only verified rows have a total."""
    sessions, ticks, arrivals = read_server(server)
    ev = read_client(client)
    replies = responses(ev)
    if not ev["present"] or not ev["press"] or len(replies) <= 5:
        raise ValueError("Incomplete capture or missing presentation hook")
    matched = [
        s for s in sessions.values()
        if all(i in s and s[i].tick == r.a for i, (r, _, _) in enumerate(replies))
    ]
    if len(matched) != 1:
        raise ValueError("Missing or ambiguous connection. Capture a single server lifetime.")
    packets = matched[0]
    if ev["age"] and len(ev["age"]) != len(ev["press"]):
        raise ValueError("Incomplete request or input event stream")
    turn = Path(str(client) + ".turn.json")
    if turn.is_file():
        verify_turn_hold(ev, json.loads(turn.read_text()))
    sidecar = Path(str(client) + ".path.json")
    controls = json.loads(sidecar.read_text()) if sidecar.exists() else {}
    injected = controls.get("injected_us", [])
    if controls.get("simulated_rtt_ms"):
        inbound = controls["inbound_us"]
        if len(inbound) < len(ev["rx"]):
            raise ValueError("Missing artificial reply delays")
        # A single delayed response can cover several distinct sends.
        delays = {event.order: delay for event, delay in zip(ev["rx"], inbound)}
        injected = [out + delays[reply.order] for out, (reply, _, _) in zip(injected, replies)]
    if sidecar.exists() and len(injected) < len(replies):
        raise ValueError("Missing artificial delay samples")
    for i, press in enumerate(ev["press"]):
        end = (
            ev["press"][i + 1].order if i + 1 < len(ev["press"])
            else ev["present"][-1].order + 1
        )
        window = Window(ev, press, end)
        age = ev["age"][i].a if ev["age"] else 0
        origin = press.t - age
        for effect in EFFECTS[press.a]:
            code = 5 if effect == "gone" else press.a
            prediction = window.first("predict", a=code)
            rollback = window.first("rollback", a=code)
            correction = rollback or window.first("correct", a=code)
            row = {
                "index": i, "effect": effect, "failure": "",
                "event_at": origin, "event_queue": age,
                "prediction": prediction.t - origin if prediction else None,
                "correction": correction.t - origin if correction else None,
                "rollback": int(bool(rollback)),
            }
            try:
                reply, applied = _request(window, row, origin, packets, ticks, arrivals, replies, injected)
                if rollback:
                    raise ValueError("prediction rolled back")
                update, paint, present, mesh = window.visual(effect, applied, reply)
                local = prediction or update
                if prediction and effect == "place":
                    patch = window.first("patch", reply, 1)
                    uploaded = window.first("upload", patch) if patch else None
                    if not uploaded:
                        raise ValueError("missing replicated placement upload")
                    row["replicated_upload_at"] = uploaded.t - origin
                    row["replicated_upload_work"] = uploaded.b or None
                row.update(
                    server_ticks=update.a - reply.a,
                    first_paint_after_apply=int(window.first("paint", update) == paint),
                    extra_updates=update.t - applied.t,
                    mesh=mesh.t - local.t if mesh else 0,
                    mesh_upload=mesh.b if mesh and mesh.b else None,
                    upload_at=mesh.t - origin if mesh else None,
                    render=present.t - (mesh or local).t,
                    total=present.t - origin,
                    confirmation=update.t - origin,
                    after_apply=present.t - update.t,
                    predicted=int(bool(prediction) and paint.order < update.order),
                    frames=sum(e.order <= present.order for e in window.matching("present", press)),
                )
            except ValueError as exc:
                if not keep_failures:
                    raise ValueError(f"{effect} {i}: {exc}") from exc
                row["failure"] = str(exc)
            yield milliseconds(row)


def _request(window, row, origin, packets, ticks, arrivals, replies, injected):
    press = window.press
    send = window.events["send"]
    sample = window.first("sample", a=press.a)
    req = window.first("send", a=press.a)
    if not sample or not req:
        raise ValueError("missing sampled or transmitted input")
    j = bisect_left(send, req.order, key=lambda e: e.order)
    if j >= len(replies) or req.order < sample.order:
        raise ValueError("missing ordered response")
    reply, received, count = replies[j]
    applied = window.first("applied", reply, reply.a)
    if applied is None:
        raise ValueError("missing applied response")
    p = packets[j]
    wake, step, done, notify = ticks[p.clock]
    receipt = arrivals.get((p.session, p.seq))
    arrival = received.t
    if not (
        p.read <= p.queued <= p.changed <= p.locked <= p.view <= p.end
        and req.t <= arrival <= reply.t
        and (receipt is None or receipt <= p.read)
    ):
        raise ValueError("inconsistent packet timeline")
    swing = next((e for e in window.matching("aim", press) if e.b), None)
    handpaint = window.first("paint", swing) if swing else None
    handframe = window.first("present", handpaint) if handpaint else None
    # Never subtract a host timestamp from a client timestamp. Client markers
    # are relative to the input event, host markers to the first read start.
    server_origin = packets[0].start
    synthetic = injected[j] if injected else None
    residual = arrival - req.t - (p.end - receipt) if receipt is not None else None
    row.update(
        request=j,
        tick=reply.a,
        depth=j - bisect_left(replies, req.order, key=lambda item: item[0].order) + 1,
        ack_count=count,
        server_arrival=receipt - server_origin if receipt is not None else None,
        server_read=p.read - server_origin,
        server_write=p.end - server_origin,
        server_backlog=p.read - receipt if receipt is not None else None,
        path_residual=residual,
        injected=synthetic,
        observed_residual=residual - (synthetic or 0) if residual is not None else None,
        transport_rtt=reply.b or None,
        swing=handframe.t - origin if handframe else None,
        read_wait=p.read - p.start,
        server_lock=p.locked - p.changed,
        tick_work=done - step,
        timer_to_lock=step - wake,
        step_to_notify=notify - done,
        neutral_before_sample=int(any(e.order < sample.order for e in window.matching("send", press, 0))),
        input=sample.t - press.t,
        pacing=req.t - sample.t,
        path_and_backlog=arrival - req.t - (p.end - p.read),
        enqueue=p.queued - p.read,
        tick_wait=p.changed - p.queued,
        view_write=p.end - p.changed,
        browser_delivery=reply.t - arrival,
        apply=applied.t - reply.t,
        sampled_at=sample.t - origin,
        sent_at=req.t - origin,
        press_to_reply=reply.t - origin,
        applied_at=applied.t - origin,
    )
    return reply, applied


def outstanding(events, start):
    """Depth at each send attempt, before any later frame can retire it."""
    replies = responses(events)
    depths = []
    for i, request in enumerate(events["send"]):
        if request.order <= start:
            continue
        first = bisect_left(replies, request.order, key=lambda row: row[0].order)
        depth = i + 1 - first
        if not 1 <= depth <= 8:
            raise ValueError("Request outside the bounded send window")
        # Include the reply to a previous request. One batch can retire
        # several at once. The last visit may have no measurable recovery.
        wait = (replies[first][0].t - request.t) / 1000 if first < len(replies) else None
        depths.append((depth, wait))
    if not depths:
        return None
    peak = max(depth for depth, _ in depths)
    waits = [wait for depth, wait in depths if depth == peak]
    return {
        "peak": peak, "visits": len(waits), "next_reply_ms": stats(waits),
        "unobserved": waits.count(None),
    }


def walk_route(events, presents, start):
    """Observed camera displacement on the straight, north-facing route."""
    axes = [e for e in events["axis"] if e.order > start]
    first = next((e for e in axes if e.a), None)
    if not first:
        return None
    stop = next((e.order for e in events["jump"] if e.order > first.order), math.inf)
    release = axes[bisect_left(axes, stop, key=lambda e: e.order) - 1]
    release_windows = {}
    steps = events["stride"]
    index = bisect_right(steps, first.order, key=lambda e: e.order)
    active = None
    forward = backward = against = largest_reverse = peak = 0
    for frame in presents:
        if frame.order <= first.order or frame.order >= stop:
            continue
        # A redrawn frame can contain several pose samples before it is
        # presented. Measure the net change over the completed interval.
        end = bisect_left(steps, frame.order, lo=index, key=lambda e: e.order)
        changes = steps[index:end]
        delta = sum(e.b if e.a == 1 else -e.b for e in changes)
        control = axes[bisect_left(axes, frame.order, key=lambda e: e.order) - 1]
        if not control.a:
            settling = release_windows.setdefault(
                control.order, {"forward": 0, "backward": 0, "last_change_ms": None},
            )
            # A key can come up between draws. Do not charge a stride
            # sampled before that release to the subsequent coast.
            coast = sum(e.b if e.a == 1 else -e.b for e in changes if e.order > control.order)
            settling["observed_ms"] = (frame.t - control.t) / 1000
            if coast:
                settling["forward" if coast > 0 else "backward"] += abs(coast)
                settling["last_change_ms"] = settling["observed_ms"]
        index = end
        forward += max(0, delta)
        backward += max(0, -delta)
        peak = max(peak, abs(delta))
        # Exclude the initial response delay and deliberate reversals.
        # Count motion against a held key only after it began to move us.
        if delta and control.a:
            if (delta > 0) == (control.a == 1):
                active = control.order
            elif active == control.order:
                against += 1
                largest_reverse = max(largest_reverse, abs(delta))
    route = {
        "forward": forward, "backward": backward, "peak": peak,
        "against_held_frames": against, "largest_opposing": largest_reverse,
    }
    if release_windows:
        route["release_windows"] = list(release_windows.values())
    if release.order in release_windows:
        route["after_release"] = release_windows[release.order]
    return route


def performance(events, ticks, fps):
    """Separate client and host clocks. Skip client startup through first press."""
    start = events["press"][0].order
    presents = [e for e in events["present"] if e.order > start]
    intervals = [(b.t - a.t) / 1000 for a, b in zip(presents, presents[1:])]
    pending = [e for e in events["applied"] if e.order > start]
    matches = [e.a for e in events["reconcile"] if e.order > start]

    def first_draw(controls, responses):
        changes = [e for e in events[controls] if e.a and e.order > start]
        if not changes:
            return None
        shown = []
        sampled = []
        draws = []
        for i, change in enumerate(changes):
            end = changes[i + 1].order if i + 1 < len(changes) else math.inf
            response = next(
                (e for e in events[responses] if change.order < e.order < end and e.a == change.a),
                None,
            )
            if response:
                frame = next((p for p in presents if response.order < p.order < end), None)
                if frame:
                    sampled.append((frame.t - change.t) / 1000)
                    draws.append(sum(change.order < p.order <= frame.order for p in presents))
                    # Browser controls carry physical press age in column b.
                    # Desktop injection and older captures use zero.
                    shown.append((frame.t - change.t + change.b) / 1000)
        return {
            "requested": len(changes), "observed": stats(shown),
            "sampled": stats(sampled), "presents": stats(draws),
        }

    def timed(series, budget):
        result = stats(series)
        if result:
            result["p99"] = sorted(series)[math.ceil(0.99 * len(series)) - 1]
            result["over_budget"] = sum(v > budget for v in series)
            result["over_1.5x_budget"] = sum(v > 1.5 * budget for v in series)
        return result

    summary = {
        f"present_interval_ms_{fps}fps": timed(intervals, 1000 / fps),
        "host_tick_work_ms": timed([(end - step) / 1000 for _, step, end, _ in ticks.values()], 50),
    }
    # Keep the final sampled shader uniform for each completed present.
    # A queued draw without a corresponding present cannot count.
    samples = events["peer"]
    shown = []
    speeds = []
    previous = start
    last_draw = None
    for frame in presents:
        index = bisect_left(samples, frame.order, key=lambda e: e.order)
        if index and samples[index - 1].order > previous:
            sample = samples[index - 1]
            shown.append(sample)
            # Each displacement is from the immediately preceding sample.
            # Skip gaps and superseded uniforms. Milliblocks / ms gives blocks / s.
            if last_draw == index - 1:
                elapsed = sample.t - samples[index - 2].t
                if elapsed > 0:
                    speeds.append(sample.a * 1000 / elapsed)
            last_draw = index
        else:
            last_draw = None
        previous = frame.order
    if shown:
        moving = [sample for sample in shown if sample.a]
        summary["peer_steps_milliblocks"] = {
            "samples": len(shown),
            "moving": stats([sample.a for sample in moving]),
            "intermediate": sum(0 < sample.b < 1000 for sample in moving),
        }
        summary["peer_blocks_per_second"] = stats(speeds)
        spans = [e.b / 1000 for e in events["pose"] if e.order > start]
        if spans:
            summary["pose_span_ms"] = stats(spans)
    if pending:
        peak = max(pending, key=lambda e: e.b)
        below = next((e for e in pending if e.order > peak.order and e.b < peak.b), None)
        summary["pending"] = {
            "peak": peak.b,
            "last": pending[-1].b,
            "below_first_peak_ms": (below.t - peak.t) / 1000 if below else None,
        }
    offered = outstanding(events, start)
    if offered:
        summary["outstanding_at_send"] = offered
    route = walk_route(events, presents, start)
    if route:
        summary["walk_route_milliblocks"] = route
        moving = next(e.order for e in events["axis"] if e.order > start and e.a)
        errors = [e.a for e in events["reconcile"] if e.order > moving]
        if errors:
            summary["movement_phase_error_milliblocks"] = {
                **stats(errors), "nonzero": sum(v > 0 for v in errors),
            }
    if matches:
        summary["matched_error_milliblocks"] = {**stats(matches), "nonzero": sum(v > 0 for v in matches)}
    for name, control, response in (
        ("walk", "axis", "stride"), ("look", "look", "turn"), ("jump", "jump", "rise"),
    ):
        observed = first_draw(control, response)
        if observed:
            summary[f"{name}_to_present_ms"] = observed
    return summary


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("server", type=Path)
    args.add_argument("clients", type=Path, nargs="+")
    args.add_argument("--expect", type=int, help="Expected trials per effect")
    args.add_argument("--fps", type=int, choices=[30, 60, 120, 144], default=60,
                      help="Budget used for reporting only. Does not limit the client.")
    opts = args.parse_args()
    failed = False
    for client in opts.clients:
        results = list(analyze(client, opts.server, keep_failures=True))
        if opts.expect:
            for name in ("place", "crack", "gone", "open", "close"):
                count = sum(row["effect"] == name for row in results)
                if count > opts.expect:
                    raise ValueError(f"{name}: unexpected extra inputs")
                results.extend(
                    {"effect": name, "failure": "missing input", "index": None}
                    for _ in range(opts.expect - count)
                )
        with client.with_suffix(".actions.csv").open("w", newline="") as f:
            fields = dict.fromkeys(k for r in results for k in r)
            writer = csv.DictWriter(f, fieldnames=list(fields))
            writer.writeheader()
            writer.writerows(results)
        print(client.name)
        _, ticks, _ = read_server(opts.server)
        for label, summary in performance(read_client(client), ticks, opts.fps).items():
            print(label, summary)
        for effect in ("place", "crack", "gone", "open", "close"):
            subset = [r for r in results if r["effect"] == effect]
            valid = [r for r in subset if not r["failure"]]
            misses = len(subset) - len(valid)
            failed |= bool(misses)
            print(effect, len(valid), "failures", misses)
            for k in ("total", "frames", "prediction", "confirmation", "server_backlog",
                      "path_residual", "injected", "observed_residual", "transport_rtt",
                      "pacing", "tick_wait", "tick_work", "mesh", "render"):
                summary = stats(r[k] for r in valid)
                if summary:
                    print(" ", k, summary)
    if failed:
        raise SystemExit("Incomplete or rejected interactions. See failure column.")


if __name__ == "__main__":
    main()
