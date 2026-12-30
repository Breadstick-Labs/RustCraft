use super::*;
use rustcraft_survival::{life::Station, progress::Mode};
use rustcraft_voxel::Block;
use web_time::Duration;

fn runway() -> (World, Player, Input) {
    let mut world = World::new(42);
    let mut player = Player::new(42);
    player.feet = [8.5, 121., 12.5];
    for z in 0..16 {
        world.set(8, 120, z, Block::Stone);
    }
    (
        world,
        player,
        Input {
            movement: [0, 1],
            ..Default::default()
        },
    )
}

#[test]
fn preview_stays_on_the_living_deck_and_loses_support_when_it_leaves() {
    use rustcraft_survival::life::{Body, Creature, Life};
    let (mut world, mut player, walk) = runway();
    let mut life = Life::default();
    life.entity([8.5, 121., 10.5], Body::Creature(Creature::HappyGhast), 20);
    player.relocate([8.5, 125., 10.5]);
    Life::refresh_deck(&mut player, &life.entities);
    let actor = Explorer::default();
    let predicted = preview(player, walk, &actor, &mut world, 0).unwrap();
    assert_eq!(predicted.feet[1], 125.);
    assert!(predicted.grounded() && predicted.feet[2] < player.feet[2]);
    walk.step_player(&mut world, &mut player, &actor);
    assert_eq!(predicted.feet, player.feet);
    Life::refresh_deck(&mut player, &[] as &[rustcraft_survival::life::ActorView]);
    let fall = preview(player, walk, &actor, &mut world, 1).unwrap();
    assert!(!fall.grounded() && fall.feet[1] < player.feet[1]);
}

#[test]
fn a_stroke_replaces_the_previous_pose_before_the_next_draw() {
    for delta in [Vec3::X, Vec3::Y, Vec3::NEG_Z] {
        let (mut world, mut player, _) = runway();
        let actor = Explorer::default();
        let mut motion = Motion::default();
        let start = Instant::now();
        motion.receive(start, 1, player, 0, &actor, &mut world);
        motion.sent(start, Input::default(), None, &actor, &mut world);
        let pushed = Vec3::from(player.feet) + delta;
        player.feet = pushed.to_array();
        world.set(8, 121, 12, Block::piston_head(delta.as_ivec3().to_array()));
        world.unload(ChunkPos::at(8, 12));
        let now = start + TICK_DURATION;
        motion.receive(now, 2, player, 0, &actor, &mut world);
        assert_eq!(motion.position(now), Some(pushed));
        assert_eq!(world.loaded_count(), 0);
    }
}

#[test]
fn a_late_patch_stops_interpolation_inside_the_stroke() {
    let (mut world, mut player, _) = runway();
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let start = Instant::now();
    let previous = Vec3::from(player.feet);
    motion.receive(start, 1, player, 0, &actor, &mut world);
    player.feet[0] += 1.;
    let now = start + TICK_DURATION;
    motion.receive(now, 2, player, 0, &actor, &mut world);
    assert_eq!(motion.position(now), Some(previous));
    world.set(8, 121, 12, Block::Stone);
    motion.receive(now, 3, player, 0, &actor, &mut world);
    assert_eq!(motion.position(now).unwrap().to_array(), player.feet);
}

#[test]
fn steady_walking_advances_every_draw_at_different_refresh_rates() {
    for fps in [60, 120, 144] {
        let (mut world, mut player, input) = runway();
        let actor = Explorer::default();
        let start = Instant::now();
        let mut motion = Motion::default();
        motion.receive(start, 0, player, 0, &actor, &mut world);
        let mut next_tick = 0;
        let mut last = player.feet[2];
        for draw in 0..fps {
            let now = start + Duration::from_secs_f64(draw as f64 / fps as f64);
            if now >= start + TICK_DURATION * next_tick {
                if next_tick != 0 {
                    motion.receive(now, u64::from(next_tick), player, 0, &actor, &mut world);
                }
                motion.sent(
                    start + TICK_DURATION * next_tick,
                    input,
                    None,
                    &actor,
                    &mut world,
                );
                input.step_player(&mut world, &mut player, &actor);
                next_tick += 1;
            }
            let z = motion.position(now).unwrap().z;
            if draw > 0 {
                assert!((last - z - 4.317 / fps as f32).abs() < 0.00001);
            }
            last = z;
        }
    }
}

#[test]
fn newly_loaded_terrain_does_not_snap_the_view_to_a_distant_prediction() {
    let (mut loaded, player, input) = runway();
    let mut empty = World::new(42);
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.flying = true;
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, player, 0, &actor, &mut empty);
    for tick in 0..7 {
        motion.sent(
            start + TICK_DURATION * tick,
            input,
            None,
            &actor,
            &mut empty,
        );
    }
    let now = start + TICK_DURATION * 7;
    let before = motion.position(now).unwrap();
    let mut host = player;
    input.step_player(&mut loaded, &mut host, &actor);
    motion.receive(now, 1, host, 6, &actor, &mut loaded);
    assert!(motion.position(now).unwrap().distance(before) < 0.00001);
    assert!(
        motion
            .position(now + Duration::from_millis(8))
            .unwrap()
            .distance(before)
            < 0.08
    );
    for _ in 0..6 {
        input.step_player(&mut loaded, &mut host, &actor);
    }
    assert_eq!(
        motion
            .position(now + Duration::from_secs(1))
            .unwrap()
            .to_array(),
        host.feet
    );
}

#[test]
fn repeated_missed_ticks_cannot_accumulate_an_unbounded_camera_error() {
    let (mut world, mut player, input) = runway();
    for z in -64..16 {
        world.column(ChunkPos::at(8, z));
    }
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.flying = true;
    let mut now = Instant::now();
    let mut motion = Motion::default();
    motion.receive(now, 0, player, 0, &actor, &mut world);
    // A very slow tab may send once while the host performs four ticks.
    for i in 1..=20 {
        motion.sent(now, input, None, &actor, &mut world);
        for _ in 0..4 {
            input.step_player(&mut world, &mut player, &actor);
        }
        now += TICK_DURATION * 4;
        motion.receive(now, i * 4, player, 0, &actor, &mut world);
        let error = motion.position(now).unwrap().distance(player.feet.into());
        assert!(error < 3., "after {i} replies the camera trails by {error}");
    }
    assert_eq!(
        motion.position(now + TICK_DURATION * 5).unwrap().to_array(),
        player.feet
    );
}

#[test]
fn a_matched_reply_never_pulls_the_camera_through_a_low_ceiling() {
    let actor = Explorer::default();
    let start = Instant::now();
    let t = |ms| start + Duration::from_millis(ms);
    for lintel in [Block::Air, Block::Stone] {
        for release in [182, 199, 208, 214] {
            let (mut world, mut host, mut walk) = runway();
            host.relocate([8.5, 121., 9.8]);
            world.set(8, 122, 8, lintel);
            walk.sprint = true;
            let idle = Input {
                movement: [0, 0],
                ..walk
            };
            idle.step_player(&mut world, &mut host, &actor).unwrap();
            let mut motion = Motion::default();
            motion.receive(start, 0, host, 0, &actor, &mut world);
            for ms in 0..=215 {
                // The host folds two requests into one stride, then
                // folds the next repeat and the stop into a single rest.
                if ms == 166 || ms == 215 {
                    let before = motion.position(t(ms)).unwrap();
                    let step = if ms == 166 { walk } else { idle };
                    step.step_player(&mut world, &mut host, &actor).unwrap();
                    motion.receive(
                        t(ms),
                        if ms == 166 { 1 } else { 2 },
                        host,
                        0,
                        &actor,
                        &mut world,
                    );
                    let after = motion.position(t(ms)).unwrap();
                    assert!(before.abs_diff_eq(after, 1e-5), "{before} -> {after}");
                }
                if [0, 116, 166, release].contains(&ms) {
                    motion.sent(
                        t(ms),
                        if ms == release { idle } else { walk },
                        None,
                        &actor,
                        &mut world,
                    );
                }
                let drawn = motion.position(t(ms)).unwrap();
                assert!(
                    rustcraft_voxel::player::can_occupy_loaded(&world, drawn.into()),
                    "{drawn}"
                );
            }
            assert!(motion.pending.is_empty());
            assert_eq!(motion.predicted_feet(), Some(host.feet));
            assert!(
                motion
                    .position(t(1100))
                    .unwrap()
                    .abs_diff_eq(host.feet.into(), 1e-5)
            );
        }
    }
}

#[test]
fn a_late_held_step_never_adds_a_burst_or_a_slow_tail_to_a_stop() {
    for extra in [1_u32, 2] {
        let (mut world, mut host, walk) = runway();
        let actor = Explorer::default();
        let start = Instant::now();
        let mut motion = Motion::default();
        motion.receive(start, 0, host, 0, &actor, &mut world);
        motion.sent(start, walk, None, &actor, &mut world);
        let mut previous = Vec3::from(host.feet);

        // One sample was held longer than predicted while another was in flight.
        for _ in 0..=extra {
            walk.step_player(&mut world, &mut host, &actor);
        }
        let mut tick = u64::from(extra + 1);
        for draw in 1..=48 {
            let now = start + Duration::from_secs_f64(draw as f64 / 120.);
            match draw {
                6 => motion.sent(now, walk, None, &actor, &mut world),
                8 => motion.receive(now, tick, host, 1, &actor, &mut world),
                12 => motion.sent(now, walk, None, &actor, &mut world),
                14 | 20 => {
                    walk.step_player(&mut world, &mut host, &actor);
                    tick += 1;
                    motion.receive(now, tick, host, 1, &actor, &mut world);
                }
                15 => motion.sent(now, Input::default(), None, &actor, &mut world),
                26 => motion.receive(now, tick + 1, host, 0, &actor, &mut world),
                _ => {}
            }
            let shown = motion.position(now).unwrap();
            let step = previous.z - shown.z;
            assert!(
                (0.0..=4.317 / 120. + 0.00001).contains(&step),
                "draw {draw} moved {step}"
            );
            if draw >= 6 * (3 + extra) {
                assert_eq!(shown.to_array(), host.feet);
            }
            previous = shown;
        }
        assert!(motion.pending.is_empty());
    }
}

#[test]
fn one_view_retires_the_entire_batch_and_replays_only_remaining_controls() {
    let (mut world, mut host, forward) = runway();
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let start = Instant::now();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    for step in 0..5 {
        motion.sent(
            start + TICK_DURATION * step,
            forward,
            None,
            &actor,
            &mut world,
        );
    }
    forward.step_player(&mut world, &mut host, &actor);
    let now = start + TICK_DURATION * 5;
    motion.receive(now, 1, host, 1, &actor, &mut world);
    assert_eq!(motion.pending.len(), 1);
    let mut expected = host;
    forward.step_player(&mut world, &mut expected, &actor);
    assert_eq!(motion.path.as_ref().unwrap().to.feet, expected.feet);
    motion.receive(now + TICK_DURATION, 2, expected, 0, &actor, &mut world);
    assert!(motion.pending.is_empty());
}

#[test]
fn a_burst_of_replies_after_a_stall_does_not_double_walking_speed() {
    let (mut world, mut host, forward) = runway();
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let start = Instant::now();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    for step in 0..4 {
        motion.sent(
            start + TICK_DURATION * step,
            forward,
            None,
            &actor,
            &mut world,
        );
    }
    let resumed = start + TICK_DURATION * 12;
    let mut prior = motion.position(resumed).unwrap();
    // The host held the first two controls over separate gaps. All four
    // replies arrive together, leaving eight steps of confirmed movement.
    for (tick, pending, steps) in [(5, 3, 5), (10, 2, 5), (11, 1, 1), (12, 0, 1)] {
        for _ in 0..steps {
            forward.step_player(&mut world, &mut host, &actor);
        }
        motion.receive(resumed, tick, host, pending, &actor, &mut world);
        assert_eq!(motion.position(resumed).unwrap(), prior);
    }
    for frame in 1..=48 {
        let now = resumed + Duration::from_secs_f64(frame as f64 / 120.);
        let shown = motion.position(now).unwrap();
        assert!(prior.distance(shown) <= 1.05 * 4.317 / 120. + 0.00001);
        prior = shown;
    }
    assert_eq!(prior.to_array(), host.feet);
}

#[test]
fn a_queued_reversal_uses_the_last_draw_and_keeps_moving_until_the_next_tick() {
    let (mut world, host, walk) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, walk, None, &actor, &mut world);
    let pressed = start + Duration::from_millis(19);
    let shown = motion.position(start + Duration::from_millis(33)).unwrap();
    let sent = start + TICK_DURATION;
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    motion.sent(sent, reverse, Some(pressed), &actor, &mut world);
    let mut last = shown.z;
    for ms in [51, 67, 84, 100] {
        let z = motion
            .position(start + Duration::from_millis(ms))
            .unwrap()
            .z;
        assert!(z > last, "expected continuous reversal at {ms} ms");
        assert!(z <= host.feet[2] + 0.00001);
        last = z;
    }
    assert!((last - host.feet[2]).abs() < 0.00001);
}

#[test]
fn a_late_send_cannot_rewrite_the_last_displayed_frame() {
    let (mut world, host, walk) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, walk, None, &actor, &mut world);
    let drawn = start + Duration::from_millis(56);
    let before = motion.position(drawn).unwrap();
    motion.sent(start + TICK_DURATION, walk, None, &actor, &mut world);
    let next = drawn + Duration::from_millis(2);
    let preview = motion.preview_position(next).unwrap();
    assert_eq!(motion.path.as_ref().unwrap().drawn, drawn);
    let after = motion.position(next).unwrap();
    assert_eq!(after, preview);
    assert!((before.z - after.z - 4.317 * 0.002).abs() < 0.00001);
}

#[test]
fn a_fast_strafe_change_mid_jump_keeps_the_current_height() {
    let (mut world, host, mut walk) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    walk.jump = true;
    motion.sent(start, walk, None, &actor, &mut world);
    let turn = start + Duration::from_millis(15);
    let shown = motion.position(turn).unwrap();
    assert!(shown.y > host.feet[1]);
    walk.movement = [1, 0];
    motion.sent(turn, walk, None, &actor, &mut world);
    assert_eq!(motion.position(turn).unwrap(), shown);
}

#[test]
fn replacing_an_unsent_stride_during_a_corrected_jump_keeps_the_camera_continuous() {
    let (mut world, spawn, mut walk) = runway();
    walk.jump = true;
    let actor = Explorer::default();
    let start = Instant::now();
    let t = |ms| start + Duration::from_millis(ms);
    #[derive(Debug)]
    enum Change {
        Menu,
        ReleaseSprint,
        SentStop,
    }
    for merged in [false, true] {
        for change in [Change::Menu, Change::ReleaseSprint, Change::SentStop] {
            let mut motion = Motion::default();
            motion.receive(start, 0, spawn, 0, &actor, &mut world);
            for ms in [0, 50, 100] {
                motion.sent(t(ms), walk, None, &actor, &mut world);
            }

            // A delayed first jump can share the second host tick. The third
            // request is still in flight when we preview a brief sprint.
            let mut host = spawn;
            let first = if merged { Input::default() } else { walk };
            first.step_player(&mut world, &mut host, &actor);
            walk.step_player(&mut world, &mut host, &actor);
            motion.position(t(105));
            motion.sampled_at(2);
            motion.receive(t(106), 2, host, 1, &actor, &mut world);
            walk.step_player(&mut world, &mut host, &actor);
            let base = host.feet;
            assert_eq!(motion.predicted_feet(), Some(base));
            motion.live(
                t(110),
                Input {
                    sprint: true,
                    ..walk
                },
                &actor,
                &mut world,
            );
            assert_ne!(motion.predicted_feet(), Some(base));

            let now = t(127);
            let drawn = motion.position(now);
            match change {
                Change::Menu => motion.cancel_draft(now),
                Change::ReleaseSprint => motion.live(now, walk, &actor, &mut world),
                Change::SentStop => {
                    let stop = Input::default();
                    motion.sent(now, stop, None, &actor, &mut world);
                    stop.step_player(&mut world, &mut host, &actor);
                }
            }
            assert!(motion.draft.is_none());
            assert_eq!(motion.position(now), drawn, "{change:?} merged={merged}");
            assert_eq!(motion.pending[0].expected.unwrap().feet, base);
            assert_eq!(motion.predicted_feet(), Some(host.feet));
            assert_eq!(motion.position(t(1000)).unwrap().to_array(), host.feet);
        }
    }
}

#[test]
fn sampling_a_new_aim_when_leaving_a_wall_does_not_snap_one_stride_ahead() {
    let (mut world, mut host, walk) = runway();
    let actor = Explorer::default();
    for y in 121..=124 {
        world.set(8, y, 11, Block::Stone);
    }
    for _ in 0..2 {
        walk.step_player(&mut world, &mut host, &actor);
    }
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.live(start, walk, &actor, &mut world);
    assert_eq!(motion.predicted_feet(), Some(host.feet));
    let turned = Input {
        yaw: std::f32::consts::PI,
        ..walk
    };
    let now = start + Duration::from_millis(24);
    let drawn = motion.position(now);
    // The sender took a different aim just before this frame was drawn.
    motion.sent(
        start + Duration::from_millis(22),
        turned,
        None,
        &actor,
        &mut world,
    );
    assert_eq!(motion.position(now), drawn);
    let before = host.feet[2];
    turned.step_player(&mut world, &mut host, &actor);
    assert!(host.feet[2] > before + 0.2);
    assert_eq!(motion.predicted_feet(), Some(host.feet));
    assert_eq!(
        motion.position(now + TICK_DURATION).unwrap().to_array(),
        host.feet
    );
}

#[test]
fn an_early_release_does_not_complete_a_whole_tick_in_one_draw() {
    let (mut world, mut host, forward) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, forward, None, &actor, &mut world);
    let released = start + Duration::from_millis(10);
    let at_release = motion.position(released);
    motion.sent(released, Input::default(), None, &actor, &mut world);
    assert_eq!(motion.position(released), at_release);
    forward.step_player(&mut world, &mut host, &actor);
    for ms in [50, 58, 80, 100, 500] {
        let shown = motion.position(start + Duration::from_millis(ms)).unwrap();
        assert_eq!(shown.to_array(), host.feet);
    }
}

#[test]
fn a_stop_never_predicts_an_unsent_step() {
    let (mut world, mut player, walk) = runway();
    let actor = Explorer::default();
    let now = Instant::now();
    let mut motion = Motion::default();
    motion.receive(now, 1, player, 0, &actor, &mut world);
    motion.sent(now, walk, None, &actor, &mut world);
    walk.step_player(&mut world, &mut player, &actor);
    motion.sent(
        now + TICK_DURATION,
        Input::default(),
        None,
        &actor,
        &mut world,
    );
    for ms in [50, 66, 80, 100, 120, 200, 500] {
        let at = now + Duration::from_millis(ms);
        assert_eq!(motion.position(at).unwrap().to_array(), player.feet);
    }
}

#[test]
fn fast_turns_and_stops_follow_sent_inputs_even_when_seven_replies_arrive_together() {
    for batch in [1, 2, 4, 7] {
        let (mut world, mut player, _) = runway();
        let mut actor = Explorer::default();
        actor.mode = Mode::Creative;
        actor.flying = true;
        let start = Instant::now();
        let mut motion = Motion::default();
        motion.receive(start, 0, player, 0, &actor, &mut world);
        let mut replies = VecDeque::new();
        for step in 0..28 {
            let now = start + TICK_DURATION * step;
            let input = Input {
                movement: [
                    match step {
                        0..=5 | 15..=17 => 1,
                        6..=11 | 18..=20 => -1,
                        _ => 0,
                    },
                    0,
                ],
                ..Default::default()
            };
            let from = Vec3::from(player.feet);
            motion.sent(now, input, None, &actor, &mut world);
            input.step_player(&mut world, &mut player, &actor);
            let to = Vec3::from(player.feet);
            replies.push_back((u64::from(step + 1), player));
            for draw in 0..6 {
                let t = now + Duration::from_secs_f64(draw as f64 / 120.);
                let shown = motion.position(t).unwrap();
                let wanted = from + (to - from) * (draw as f32 / 6.);
                assert!(
                    shown.distance(wanted) < 0.00001,
                    "batch {batch}, step {step}, draw {draw}"
                );
                if draw == 3 && replies.len() == batch {
                    while let Some((tick, snapshot)) = replies.pop_front() {
                        motion.receive(t, tick, snapshot, replies.len(), &actor, &mut world);
                        assert_eq!(motion.position(t).unwrap(), shown);
                    }
                }
            }
        }
        assert!(motion.pending.is_empty());
        assert_eq!(
            motion
                .position(start + Duration::from_secs(3))
                .unwrap()
                .to_array(),
            player.feet
        );
    }
}

#[test]
fn a_missed_input_tick_corrects_gradually_without_restarting_a_reversal() {
    let (mut world, mut player, forward) = runway();
    let reverse = Input {
        movement: [0, -1],
        ..forward
    };
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let start = Instant::now();
    motion.receive(start, 0, player, 0, &actor, &mut world);
    motion.sent(start, forward, None, &actor, &mut world);
    motion.sent(start + TICK_DURATION, reverse, None, &actor, &mut world);
    // At the server an old control was held for an extra tick.
    for _ in 0..2 {
        forward.step_player(&mut world, &mut player, &actor);
    }
    let t = start + Duration::from_millis(66);
    let before = motion.position(t).unwrap();
    motion.receive(t, 2, player, 1, &actor, &mut world);
    assert!(motion.position(t).unwrap().distance(before) < 0.00001);
    let next = motion.position(t + Duration::from_millis(8)).unwrap();
    assert!(next.z > before.z && next.z - before.z < 0.04);
    reverse.step_player(&mut world, &mut player, &actor);
    motion.receive(t + TICK_DURATION, 3, player, 0, &actor, &mut world);
    assert_eq!(
        motion
            .position(t + Duration::from_secs(1))
            .unwrap()
            .to_array(),
        player.feet
    );
}

#[test]
fn reversing_during_a_long_gap_cannot_accelerate_the_return_to_the_host() {
    for flying in [false, true] {
        let (mut world, mut host, walk) = runway();
        let mut actor = Explorer::default();
        actor.mode = Mode::Creative;
        actor.flying = flying;
        let start = Instant::now();
        let mut motion = Motion::default();
        motion.receive(start, 0, host, 0, &actor, &mut world);
        motion.sent(start, walk, None, &actor, &mut world);
        let reverse = Input {
            movement: [0, -1],
            ..walk
        };
        let turn = start + TICK_DURATION * 5;
        motion.sent(turn, reverse, Some(turn), &actor, &mut world);
        for _ in 0..5 {
            walk.step_player(&mut world, &mut host, &actor);
        }
        let now = turn + Duration::from_millis(16);
        let mut previous = motion.position(now).unwrap();
        motion.receive(now, 5, host, 1, &actor, &mut world);
        reverse.step_player(&mut world, &mut host, &actor);
        motion.receive(now, 6, host, 0, &actor, &mut world);
        let speed = if flying { 10.9 } else { 4.317 };
        for draw in 1..=48 {
            let at = now + Duration::from_secs_f64(draw as f64 / 120.);
            let shown = motion.position(at).unwrap();
            let distance = previous.distance(shown);
            assert!(
                distance <= 1.05 * speed / 120. + 0.00001,
                "at draw {draw}, camera speed was {}",
                distance * 120.
            );
            previous = shown;
        }
        assert_eq!(previous.to_array(), host.feet);
    }
}

#[test]
fn movement_checks_collisions_and_does_not_generate_missing_terrain() {
    let (mut world, player, input) = runway();
    let actor = Explorer::default();
    let now = Instant::now();
    world.set(8, 121, 11, Block::Stone);
    let stopped = preview(player, input, &actor, &mut world, 0).unwrap();
    assert!(stopped.feet[2] >= 12.29);
    let mut empty = World::new(42);
    let mut motion = Motion::default();
    motion.receive(now, 1, player, 0, &actor, &mut empty);
    motion.sent(now, input, None, &actor, &mut empty);
    assert_eq!(
        motion.position(now + TICK_DURATION).unwrap().to_array(),
        player.feet
    );
    assert_eq!(empty.loaded_count(), 0);
}

#[test]
fn a_jump_and_release_against_a_wall_survive_a_burst_of_delayed_views() {
    let (mut world, mut host, forward) = runway();
    for y in 121..=124 {
        world.set(8, y, 11, Block::Stone);
    }
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    let mut views = VecDeque::new();
    let mut peak = host.feet[1];
    for step in 0..24 {
        let now = start + TICK_DURATION * step;
        // Both jump and movement are released before the first burst.
        let input = Input {
            jump: step == 1,
            movement: if step < 3 { forward.movement } else { [0; 2] },
            ..Default::default()
        };
        motion.live(now, input, &actor, &mut world);
        motion.sent(now, input, None, &actor, &mut world);
        input.step_player(&mut world, &mut host, &actor);
        peak = peak.max(host.feet[1]);
        assert_eq!(motion.predicted_feet(), Some(host.feet));
        assert!(host.feet[2] >= 12.29);
        assert!(motion.position(now + TICK_DURATION / 2).unwrap().z >= 12.29);
        views.push_back((u64::from(step + 1), host));
        if views.len() < 4 {
            continue;
        }
        while let Some((tick, snapshot)) = views.pop_front() {
            motion.receive(
                now + TICK_DURATION,
                tick,
                snapshot,
                views.len(),
                &actor,
                &mut world,
            );
            assert_eq!(motion.predicted_feet(), Some(host.feet));
            assert!(motion.position(now + TICK_DURATION).unwrap().z >= 12.29);
        }
    }
    assert!(peak > 122. && host.grounded());
    assert!(motion.pending.is_empty() && motion.draft.is_none());
}

#[test]
fn a_turn_before_sending_a_jump_keeps_the_preview_off_the_ground() {
    use crate::connection::Controls;
    use rustcraft_survival::life::Command;
    let actor = Explorer::default();
    let start = Instant::now();
    let at = |tick| start + TICK_DURATION * tick;
    for click in [false, true] {
        let (mut world, mut host, walk) = runway();
        let idle = Input::default();
        idle.step_player(&mut world, &mut host, &actor);
        assert!(host.grounded());
        let mut keys = Controls::default();
        let mut motion = Motion::default();
        motion.receive(start, 0, host, 0, &actor, &mut world);
        let jump = Input { jump: true, ..idle };
        keys.push_frame(jump, Some(true), false);
        motion.live(start, jump, &actor, &mut world);
        let up = motion.position(at(1)).unwrap();
        assert!(up.y > host.feet[1]);
        let released = Input {
            command: click.then_some(Command::Attack),
            ..idle
        };
        keys.push_frame(released, Some(false), false);
        motion.live(at(1), released, &actor, &mut world);
        for (tick, input) in [(2, walk), (3, idle)] {
            keys.push_frame(input, Some(false), false);
            motion.live(at(tick), input, &actor, &mut world);
            assert!(motion.position(at(tick + 1)).unwrap().y >= up.y);
        }
        for tick in 4..=6 {
            let packet = keys.sample(at(tick), at(tick)).unwrap();
            assert_eq!(packet.input.jump, tick == 4);
            packet.input.step_player(&mut world, &mut host, &actor);
            motion.sent_sample(at(tick), packet, &actor, &mut world);
            assert!(motion.position(at(tick)).unwrap().y >= up.y);
            if tick > 4 || !click {
                assert_eq!(motion.predicted_feet(), Some(host.feet));
            }
        }
        assert!(motion.draft.is_none());
        assert!(!keys.urgent());
    }
}

#[test]
fn prediction_tracks_jump_and_landing_with_authoritative_velocity() {
    let (mut world, mut player, _) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, player, 0, &actor, &mut world);
    for tick in 0..20 {
        let now = start + TICK_DURATION * tick;
        let input = Input {
            jump: tick == 1,
            ..Default::default()
        };
        motion.sent(now, input, None, &actor, &mut world);
        input.step_player(&mut world, &mut player, &actor);
        assert_eq!(motion.path.as_ref().unwrap().to.feet, player.feet);
        let mut snapshot = Player::new(42);
        snapshot.feet = player.feet;
        assert!(snapshot.restore_kinematics(player.kinematics(), player.launch_velocity()));
        motion.receive(
            now + TICK_DURATION,
            u64::from(tick + 1),
            snapshot,
            0,
            &actor,
            &mut world,
        );
        if tick == 6 {
            assert!(player.feet[1] > 122.);
        }
    }
    assert!(player.grounded());
}

#[test]
fn locked_controls_and_warps_use_the_host_position() {
    let (mut world, mut player, input) = runway();
    let mut actor = Explorer::default();
    let mut motion = Motion::default();
    let start = Instant::now();
    motion.receive(start, 0, player, 0, &actor, &mut world);
    motion.sent(start, input, None, &actor, &mut world);
    player.feet[2] -= 4.;
    actor.station = Station::Pack;
    let now = start + TICK_DURATION;
    motion.receive(now, 1, player, 0, &actor, &mut world);
    assert_eq!(motion.position(now).unwrap().to_array(), player.feet);
    motion.sent(now, input, None, &actor, &mut world);
    assert_eq!(
        motion.position(now + TICK_DURATION).unwrap().to_array(),
        player.feet
    );
}

#[test]
fn hunger_and_held_meals_use_the_same_speed_when_predicting_and_stepping() {
    use rustcraft_survival::life::Activity;
    for (food, eating, sprint, factor) in [
        (0, false, false, 1.),
        (6, false, false, 1.),
        (7, false, true, 1.3),
        (19, true, false, 0.2),
    ] {
        let (mut world, mut player, mut input) = runway();
        let mut actor = Explorer::default();
        actor.vitals.food = food;
        input.sprint = true;
        if eating {
            actor.interaction.activity = Activity::Eating {
                started: 5,
                slot: 0,
                item: 366,
            };
        }
        let start = player.feet[2];
        let expected = preview(player, input, &actor, &mut world, 0).expect("resident terrain");
        assert_eq!(
            input.step_player(&mut world, &mut player, &actor),
            Some(sprint)
        );
        assert_eq!(player.feet, expected.feet);
        assert!(
            (start - player.feet[2] - 4.317 * factor / 20.).abs() < 1e-5,
            "{food}"
        );
    }
}

#[test]
fn climbing_hanging_and_sliding_match_the_host_through_touchdown() {
    for rung in [Block::Ladder, Block::Vines] {
        let (mut world, mut host, _) = runway();
        for y in 121..126 {
            world.set(8, y, 12, rung);
            world.set(8, y, 11, Block::Stone);
        }
        let mut life = rustcraft_survival::life::Life::default();
        let mut actor = Explorer::default();
        let mut now = Instant::now();
        let mut motion = Motion::default();
        motion.receive(now, 0, host, 0, &actor, &mut world);
        for tick in 0..65 {
            let input = Input {
                movement: if tick < 10 { [0, 1] } else { [0, 0] },
                jump: (10..20).contains(&tick),
                descend: (20..30).contains(&tick),
                ..Default::default()
            };
            let previous = host.feet[1];
            motion.sent(now, input, None, &actor, &mut world);
            input.step_player(&mut world, &mut host, &actor);
            life.tick_avatar(&mut world, &mut actor, &mut host, false);
            assert_eq!(
                motion.pending.back().unwrap().expected.unwrap().feet,
                host.feet
            );
            match tick {
                2..20 => assert!(host.feet[1] > previous),
                20..30 => assert_eq!(host.feet[1], previous),
                30..42 => assert!(host.feet[1] < previous),
                _ => {}
            }
            now += TICK_DURATION;
            let mut frame = Player::new(42);
            frame.feet = host.feet;
            assert!(frame.restore_kinematics(host.kinematics(), host.launch_velocity()));
            motion.receive(now, tick + 1, frame, 0, &actor, &mut world);
        }
        assert!(host.grounded());
        assert_eq!(host.feet[1], 121.);
        assert_eq!(actor.vitals.health, 20);
    }
}

#[test]
fn levitation_expires_in_queued_and_replayed_inputs_without_aging_the_frame() {
    let (mut world, mut host, _) = runway();
    host.relocate([8.5, 122., 12.5]);
    let mut actor = Explorer::default();
    actor.levitate(2);
    let mut motion = Motion::default();
    let now = Instant::now();
    motion.receive(now, 0, host, 0, &actor, &mut world);
    let input = Input::default();
    for t in 0..4 {
        motion.sent(now + TICK_DURATION * t, input, None, &actor, &mut world);
    }
    assert_eq!(actor.gear.effects[0].ticks, 2);
    input.step_player(&mut world, &mut host, &actor);
    let confirmed = host;
    input.step_player(&mut world, &mut host, &actor);
    for _ in 0..2 {
        input.step_player(&mut world, &mut host, &Explorer::default());
    }
    assert_eq!(motion.path.as_ref().unwrap().to.feet, host.feet);
    actor.gear.effects[0].ticks = 1;
    motion.receive(now + TICK_DURATION * 4, 1, confirmed, 3, &actor, &mut world);
    assert_eq!(motion.path.as_ref().unwrap().to.feet, host.feet);
    assert_eq!(actor.gear.effects[0].ticks, 1);
}

#[test]
fn cart_exit_uses_the_platform_immediately_even_one_cell_away() {
    let (mut world, mut player, _) = runway();
    let mut actor = Explorer::default();
    actor.mount = Some(rustcraft_survival::life::Ride::Craft(7));
    let mut motion = Motion::default();
    let start = Instant::now();
    motion.receive(start, 1, player, 0, &actor, &mut world);
    actor.mount = None;
    player.feet[0] += 1.;
    world.set(9, 120, 12, Block::Stone);
    let now = start + TICK_DURATION;
    motion.receive(now, 2, player, 0, &actor, &mut world);
    for when in [now, now + TICK_DURATION / 2] {
        assert_eq!(motion.position(when), Some(Vec3::from(player.feet)));
    }
}

#[test]
fn pending_strokes_lose_grace_independently_of_slowness_and_replay_the_same_path() {
    use rustcraft_survival::alchemy::Dose;
    for (grace, slow) in [(2, 4), (4, 1), (3, 3)] {
        let (mut world, mut host, mut input) = runway();
        for z in 0..16 {
            for y in 121..=125 {
                world.set(8, y, z, Block::Water);
            }
        }
        host.relocate([8.5, 122., 12.5]);
        input.sprint = true;
        let mut actor = Explorer::default();
        for (effect, ticks) in [(Effect::DolphinsGrace, grace), (Effect::Slowness, slow)] {
            actor.gear.effects.push(Dose {
                effect,
                ticks,
                amplifier: 0,
                splash: false,
            });
        }
        let mut motion = Motion::default();
        let now = Instant::now();
        motion.receive(now, 0, host, 0, &actor, &mut world);
        let mut actual = actor.clone();
        let mut acknowledged = None;
        for t in 0..5 {
            motion.sent(now + TICK_DURATION * t, input, None, &actor, &mut world);
            input.step_player(&mut world, &mut host, &actual).unwrap();
            assert_eq!(
                motion.path.as_ref().unwrap().to.feet,
                host.feet,
                "stroke {t}, grace {grace}, slow {slow}"
            );
            actual.gear.effects.retain_mut(|d| {
                d.ticks -= 1;
                d.ticks > 0
            });
            if t == 0 {
                acknowledged = Some((host, actual.clone()));
            }
        }
        assert_eq!(actor.gear.effects[0].ticks, grace);
        assert_eq!(actor.gear.effects[1].ticks, slow);
        let (first, remaining) = acknowledged.unwrap();
        motion.receive(now + TICK_DURATION * 5, 1, first, 4, &remaining, &mut world);
        assert_eq!(motion.path.as_ref().unwrap().to.feet, host.feet);
        assert_eq!(remaining.gear.effects[0].ticks, grace - 1);
    }
}

#[test]
fn predicted_and_confirmed_glides_pick_from_the_low_eye_with_live_controls() {
    use super::super::with_live_controls;
    let (mut world, _, _) = runway();
    for z in 8..=11 {
        world.set(8, 122, z, Block::Stone);
    }
    world.set(8, 121, 9, Block::Log);
    let mut actor = Explorer::default();
    actor.gear.armor[1] = Some(rustcraft_survival::Stack::one(842));
    let mut host = Player::from_pose([8.5, 121.22, 12.5], 0., 0., 0);
    host.reconcile_launch(Some([0., -2., -20.]));
    let mut live = host;
    live.yaw = 0.02;
    live.pitch = -0.01;
    live.slot = 4;
    live.sneaking = true;
    let now = Instant::now();
    let mut motion = Motion::default();
    motion.receive(now, 0, host, 0, &actor, &mut world);
    let input = Input {
        jump: true,
        ..Input::default()
    };
    motion.sent(now, input, None, &actor, &mut world);
    let prediction = motion.predicted_player().unwrap();
    assert!(!live.prone() && prediction.gliding());
    input.step_player(&mut world, &mut host, &actor).unwrap();
    motion.receive(now + TICK_DURATION, 1, host, 0, &actor, &mut world);
    let loaded = world.loaded_count();
    for sample in [prediction, host, motion.predicted_player().unwrap()] {
        let view = with_live_controls(sample, live);
        assert_eq!(view.feet, host.feet);
        assert_eq!(view.eye(), host.eye());
        assert_eq!(view.forward(), live.forward());
        assert!(view.sneaking && view.slot == live.slot);
        assert!(view.can_occupy_loaded_at(&world, view.feet));
        assert!(!rustcraft_voxel::player::can_occupy_loaded(
            &world, view.feet
        ));
        assert_eq!(
            view.target(&mut world).unwrap().cell.to_array(),
            [8, 121, 9]
        );
    }
    assert_eq!(world.loaded_count(), loaded);
}

#[test]
fn pending_glide_turns_lose_rocket_thrust_on_the_same_tick_as_the_host() {
    let (mut world, _, _) = runway();
    let mut host = Player::from_pose([8.5, 130., 12.5], 0., 0., 0);
    let mut actor = Explorer::default();
    actor.gear.armor[1] = Some(rustcraft_survival::Stack::one(842));
    actor
        .move_player(&mut world, &mut host, [0.; 2], true, false, false)
        .apply(&mut actor);
    assert!(host.gliding());
    actor.rocket_boost = 6;
    let mut motion = Motion::default();
    let now = Instant::now();
    motion.receive(now, 0, host, 0, &actor, &mut world);
    let mut actual = actor.clone();
    let mut first = None;
    for t in 0..3 {
        // Turn on the first unpowered tick. A stale boost would pull
        // the player sharply sideways instead of banking gradually.
        let input = Input {
            yaw: if t == 2 {
                std::f32::consts::FRAC_PI_2
            } else {
                0.
            },
            ..Default::default()
        };
        motion.sent(now + TICK_DURATION * t, input, None, &actor, &mut world);
        host.yaw = input.yaw;
        for _ in 0..STEPS_PER_TICK {
            actual
                .move_player(&mut world, &mut host, [0.; 2], false, false, false)
                .apply(&mut actual);
        }
        assert_eq!(motion.predicted_feet(), Some(host.feet));
        if t == 0 {
            first = Some((host, actual.clone()));
        }
    }
    assert_eq!(actor.rocket_boost, 6);
    let (confirmed, remaining) = first.unwrap();
    motion.receive(
        now + TICK_DURATION * 3,
        1,
        confirmed,
        2,
        &remaining,
        &mut world,
    );
    assert_eq!(remaining.rocket_boost, 3);
    assert_eq!(motion.predicted_feet(), Some(host.feet));
    // A delayed acknowledgement spans the last powered tick and the turn.
    assert_eq!(actual.rocket_boost, 0);
    let replay = motion.retire(3, 2, &actual, &mut world).unwrap();
    assert_eq!(replay.feet, host.feet);
    assert_eq!(replay.launch_velocity(), host.launch_velocity());
}

#[test]
fn soul_speed_jumps_keep_up_with_each_confirmed_launch_and_landing() {
    use rustcraft_survival::Stack;
    for sprint in [false, true] {
        let (mut world, mut host, mut input) = runway();
        for z in -8..0 {
            world.set(8, 120, z, Block::Stone);
        }
        world.set(8, 120, 12, Block::SoulSoil);
        let mut actor = Explorer::default();
        let mut boots = Stack::one(309);
        boots.enchant(
            Stack {
                meta: 448,
                ..Stack::one(403)
            }
            .spells(),
        );
        assert_eq!(boots.soul_speed_boots(), 3);
        actor.gear.armor[3] = Some(boots);
        let mut motion = Motion::default();
        let mut now = Instant::now();
        motion.receive(now, 0, host, 0, &actor, &mut world);
        input.sprint = sprint;
        for tick in 0..18 {
            input.jump = tick == 0;
            let z = host.feet[2];
            motion.sent(now, input, None, &actor, &mut world);
            input.step_player(&mut world, &mut host, &actor);
            let expected = motion.pending.back().unwrap().expected.unwrap();
            assert_eq!(expected.feet, host.feet, "sprint {sprint} tick {tick}");
            if tick == 6 {
                assert!(!host.grounded());
                assert!(z - host.feet[2] > 0.34);
            }
            now += TICK_DURATION;
            // Start from the public pose and restore the extra wire sample.
            let mut frame = Player::new(42);
            frame.feet = host.feet;
            assert!(frame.restore_kinematics(host.kinematics(), host.launch_velocity()));
            motion.receive(now, tick + 1, frame, 0, &actor, &mut world);
        }
        assert!(host.grounded());
        assert!(host.feet[2] < 7.5);
    }
}

#[test]
fn a_full_window_draws_one_unsent_stride_and_adopts_it_once() {
    use rustcraft_net::Edit;
    use rustcraft_survival::life::Command;
    for fps in [30, 60, 144] {
        let (mut world, mut host, mut walk) = runway();
        let actor = Explorer::default();
        let now = Instant::now();
        let mut motion = Motion::default();
        motion.receive(now, 0, host, 0, &actor, &mut world);
        for _ in 0..crate::connection::MAX_PENDING {
            motion.sent(now, Input::default(), None, &actor, &mut world);
        }
        walk.command = Some(Command::Use);
        walk.edit = Some(Edit::Place([8, 121, 9]));
        motion.live(now, walk, &actor, &mut world);
        let before = host.feet;
        let drawn = motion
            .position(now + Duration::from_secs_f32(1. / fps as f32))
            .unwrap();
        assert!(drawn.z < before[2]);
        let expected = preview(host, walk, &actor, &mut world, 0).unwrap();
        for _ in 0..fps {
            motion.live(now + TICK_DURATION, walk, &actor, &mut world);
        }
        assert_eq!(motion.pending.len(), crate::connection::MAX_PENDING);
        assert_eq!(motion.predicted_feet(), Some(expected.feet));
        assert_eq!(host.feet, before);
        Input::default().step_player(&mut world, &mut host, &actor);
        motion.receive(now + TICK_DURATION, 1, host, 0, &actor, &mut world);
        motion.sent(now + TICK_DURATION, walk, None, &actor, &mut world);
        assert_eq!(motion.predicted_feet(), Some(expected.feet));
        assert_eq!(motion.pending.len(), 1);
        assert!(motion.pending[0].input.command.is_none());
        assert!(motion.pending[0].input.edit.is_none());
        assert_eq!(world.loaded_block([8, 121, 9]), Some(Block::Air));
    }
}

#[test]
fn sending_an_earlier_click_keeps_one_visible_tap_until_its_own_send() {
    use crate::connection::Controls;
    use rustcraft_net::Edit;
    use rustcraft_survival::life::Command;
    let actor = Explorer::default();
    let now = Instant::now();
    let gap = [8, 120, 11];
    for accepted in [false, true] {
        let (mut world, mut host, _) = runway();
        host.feet[2] = 11.78;
        let mut motion = Motion::default();
        let mut keys = Controls::default();
        let idle = Input {
            sprint: true,
            slot: 1,
            ..Default::default()
        };
        let tap = Input {
            movement: [0, 1],
            ..idle
        };
        motion.receive(now, 0, host, 0, &actor, &mut world);
        keys.push(idle);
        keys.push(Input {
            command: Some(Command::Use),
            edit: Some(Edit::Place(gap)),
            ..idle
        });
        keys.push(tap);
        keys.push(idle);
        motion.live(now, tap, &actor, &mut world);
        motion.live(now, idle, &actor, &mut world);
        let step = motion.predicted_feet().unwrap();
        assert!(step[2] < 11.6);
        // The client is standing on the temporary bridge. Only the selection
        // and the click can go out before the next reply.
        for sequence in 1..=2 {
            let at = now + TICK_DURATION * sequence;
            let packet = keys.sample(at, at).unwrap();
            assert_eq!(packet.sequence, u64::from(sequence));
            assert_eq!(packet.input.movement, [0, 0]);
            motion.sent_sample(at, packet, &actor, &mut world);
            assert_eq!(motion.predicted_feet(), Some(step));
            assert_eq!(
                motion.position(at + TICK_DURATION).unwrap().to_array(),
                step
            );
            let sent = motion.pending.back().unwrap();
            assert_eq!(sent.expected.unwrap().feet, host.feet);
            assert!(sent.input.command.is_none() && sent.input.edit.is_none());
        }
        // An authoritative denial removes support before the tap is sent.
        if !accepted {
            world.set(gap[0], gap[1], gap[2], Block::Air);
        }
        let at = now + TICK_DURATION * 4;
        motion.receive(at, 2, host, 0, &actor, &mut world);
        let packet = keys.sample(at, at).unwrap();
        assert_eq!(packet.input.movement, tap.movement);
        motion.sent_sample(at, packet, &actor, &mut world);
        tap.step_player(&mut world, &mut host, &actor);
        assert_eq!(motion.predicted_feet(), Some(host.feet));
        assert_eq!(host.grounded(), accepted);
        assert!(motion.draft.is_none());
        assert_eq!(motion.pending.len(), 1);
    }
}

#[test]
fn a_short_reversal_waits_for_capacity_without_visually_returning_to_the_old_heading() {
    let (mut world, mut host, walk) = runway();
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    let limit = crate::connection::MAX_PENDING as u32;
    for step in 0..limit {
        let input = if step + 1 == limit {
            walk
        } else {
            Input::default()
        };
        motion.sent(
            start + TICK_DURATION * step,
            input,
            None,
            &actor,
            &mut world,
        );
        input.step_player(&mut world, &mut host, &actor);
    }
    let now = start + TICK_DURATION * limit;
    let resting = motion.position(now).unwrap();
    motion.live(now, reverse, &actor, &mut world);
    let expected = preview(host, reverse, &actor, &mut world, 0).unwrap().feet;
    motion.live(
        now + Duration::from_millis(34),
        Input::default(),
        &actor,
        &mut world,
    );
    assert_eq!(motion.predicted_feet(), Some(expected));
    let resumed = now + 3 * TICK_DURATION;
    assert!(motion.position(resumed).unwrap().z > resting.z);
    motion.receive(resumed, u64::from(limit), host, 0, &actor, &mut world);
    motion.sent(resumed, reverse, None, &actor, &mut world);
    motion.sent(resumed, Input::default(), None, &actor, &mut world);
    assert_eq!(motion.predicted_feet(), Some(expected));
    assert_eq!(motion.pending.len(), 2);
    assert!(motion.draft.is_none());
}

#[test]
fn opening_chat_cancels_an_unsent_tap_but_keeps_the_sent_stride() {
    let (mut world, mut host, walk) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, walk, None, &actor, &mut world);
    walk.step_player(&mut world, &mut host, &actor);
    let now = start + TICK_DURATION;
    motion.live(
        now,
        Input {
            movement: [0, -1],
            ..walk
        },
        &actor,
        &mut world,
    );
    let press = now + Duration::from_millis(20);
    let shown = motion.position(press);
    assert_ne!(motion.predicted_feet(), Some(host.feet));
    motion.cancel_draft(press);
    assert_eq!(motion.predicted_feet(), Some(host.feet));
    assert_eq!(motion.position(press), shown);
    assert_eq!(motion.pending.len(), 1);
    assert_eq!(
        motion.position(now + 3 * TICK_DURATION).unwrap().to_array(),
        host.feet
    );
}

#[test]
fn visual_recovery_never_moves_the_physics_origin() {
    let (mut world, mut host, walk) = runway();
    let actor = Explorer::default();
    let now = Instant::now();
    let mut motion = Motion::default();
    motion.receive(now, 0, host, 0, &actor, &mut world);
    motion.sent(now, walk, None, &actor, &mut world);
    host.feet[2] += 0.5;
    motion.receive(now + TICK_DURATION, 1, host, 0, &actor, &mut world);
    assert_ne!(
        motion.position(now + TICK_DURATION).unwrap().to_array(),
        host.feet
    );
    assert_eq!(motion.predicted_feet(), Some(host.feet));
    motion.live(
        now + TICK_DURATION,
        Input {
            movement: [0, -1],
            ..walk
        },
        &actor,
        &mut world,
    );
    assert!(motion.predicted_feet().unwrap()[2] > host.feet[2]);
}

#[test]
fn a_latched_tap_matches_the_step_between_a_late_send_and_a_late_read() {
    let (mut world, mut host, forward) = runway();
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let now = Instant::now();
    let rest = Input::default();
    motion.receive(now, 0, host, 0, &actor, &mut world);
    // The first two requests share a tick. The view is not built until
    // two more ticks later. A third request is still outstanding then.
    for input in [forward, rest, forward] {
        motion.sent(now, input, None, &actor, &mut world);
    }
    motion.sampled_at(2);
    for input in [rest, forward, rest, rest] {
        input.step_player(&mut world, &mut host, &actor);
    }
    let compared = motion.retire(4, 2, &actor, &mut world).unwrap();
    assert_eq!(compared.feet, host.feet);
    assert_eq!(compared.grounded(), host.grounded());
    assert_eq!(motion.held.movement, [0, 0]);
    assert_eq!(motion.pending.len(), 1);
    motion.sampled_at(5);
    assert!(motion.retire(20, 1, &actor, &mut world).is_none());
    assert!(motion.pending.is_empty());
}

#[test]
fn a_reversal_turns_on_the_next_draw_even_when_the_old_path_is_two_samples_ahead() {
    for hz in [30, 60, 144] {
        let (mut world, mut host, forward) = runway();
        let reverse = Input {
            movement: [0, -1],
            ..forward
        };
        let actor = Explorer::default();
        let start = Instant::now();
        let mut motion = Motion::default();
        motion.receive(start, 0, host, 0, &actor, &mut world);
        for ms in [0, 7] {
            motion.sent(
                start + Duration::from_millis(ms),
                forward,
                None,
                &actor,
                &mut world,
            );
        }
        let turn = start + Duration::from_millis(14);
        let before = motion.position(turn).unwrap();
        motion.live(turn, reverse, &actor, &mut world);
        motion.sent(turn, reverse, Some(turn), &actor, &mut world);

        // Two forward samples followed by one back still have a physical
        // destination north of the displayed point. The view turns south.
        let physical = motion.predicted_feet().unwrap();
        assert!(physical[2] < before.z);
        let at = turn + Duration::from_secs_f64(1. / f64::from(hz));
        let after = motion.position(at).unwrap();
        assert!(after.z > before.z, "{hz}");
        assert!(after.z - before.z <= 4.318 / hz as f32);
        assert_eq!(motion.predicted_feet(), Some(physical));

        // The host folds the first two samples. The reverse then retires
        // normally, without any additional movement from the camera turn.
        forward.step_player(&mut world, &mut host, &actor);
        motion.receive(at, 1, host, 1, &actor, &mut world);
        reverse.step_player(&mut world, &mut host, &actor);
        motion.receive(at + TICK_DURATION, 2, host, 0, &actor, &mut world);
        assert_eq!(
            motion
                .position(at + Duration::from_secs(1))
                .unwrap()
                .to_array(),
            host.feet
        );
    }
}

#[test]
fn reversing_after_a_fresh_forward_send_cannot_round_away_the_first_step() {
    let (mut world, host, forward) = runway();
    let actor = Explorer::default();
    let reverse = Input {
        movement: [0, -1],
        ..forward
    };
    for hz in [30, 60, 144, 200] {
        for gap in [50, 56, 67, 90, 100] {
            let start = Instant::now();
            let mut motion = Motion::default();
            motion.receive(start, 0, host, 0, &actor, &mut world);
            motion.sent(start, forward, None, &actor, &mut world);
            let sent = start + TICK_DURATION;
            motion.position(sent);
            motion.sent(sent, forward, None, &actor, &mut world);
            // An almost exact one-step lead leaves the displayed point less
            // than a milliblock behind the predicted reversal destination.
            let turn = sent + Duration::from_micros(100);
            let before = motion.position(turn).unwrap().z;
            motion.live(turn, reverse, &actor, &mut world);
            motion.sent(turn, reverse, Some(turn), &actor, &mut world);
            let physical = motion.predicted_feet().unwrap();
            assert!((physical[2] - before).abs() < 0.001);
            let after = motion
                .position(turn + Duration::from_secs_f64(1. / f64::from(hz)))
                .unwrap()
                .z;
            let speed = (after - before) * hz as f32;
            assert!((1.5..=4.318).contains(&speed), "{hz} Hz, {speed} blocks/s");
            assert_eq!(motion.predicted_feet(), Some(physical));
            let mut last = after;
            let mut frame = 2;
            for packet in 0..3 {
                // Include a browser wakeup delayed by a complete send interval.
                let next_send = turn + Duration::from_millis(gap * (packet + 1));
                loop {
                    let at = turn + Duration::from_secs_f64(frame as f64 / f64::from(hz));
                    if at >= next_send {
                        break;
                    }
                    let shown = motion.position(at).unwrap().z;
                    assert!(
                        shown >= last - 0.0001,
                        "{hz} Hz, {gap} ms, packet {packet}, {last} -> {shown}"
                    );
                    last = shown;
                    frame += 1;
                }
                motion.sent(next_send, reverse, None, &actor, &mut world);
            }
        }
    }
}

#[test]
fn two_merged_reversals_after_a_missed_tick_cannot_drag_the_camera_back() {
    let (mut world, mut host, walk) = runway();
    let actor = Explorer::default();
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    let mut motion = Motion::default();
    let start = Instant::now();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, walk, None, &actor, &mut world);
    walk.step_player(&mut world, &mut host, &actor);
    let turn = start + TICK_DURATION;
    let at = |us| turn + Duration::from_micros(us);
    motion.receive(turn, 1, host, 0, &actor, &mut world);
    let mut prev = motion.position(turn).unwrap().z;
    motion.live(turn, reverse, &actor, &mut world);
    motion.sent(turn, reverse, Some(turn), &actor, &mut world);
    for us in [
        16500, 33300, 50000, 66500, 83300, 99900, 116700, 133300, 149900, 166700,
    ] {
        let t = at(us);
        if us == 50000 {
            // The old direction ran once more while two reverse packets
            // reached the host in a single later simulation tick.
            walk.step_player(&mut world, &mut host, &actor);
            reverse.step_player(&mut world, &mut host, &actor);
            motion.receive(t, 3, host, 0, &actor, &mut world);
        }
        if us == 116700 {
            reverse.step_player(&mut world, &mut host, &actor);
            motion.receive(t, 4, host, 0, &actor, &mut world);
        }
        let shown = motion.position(t).unwrap().z;
        assert!(
            shown >= prev - 0.0001,
            "at {us} us moved {} blocks against the held key",
            prev - shown
        );
        prev = shown;
        if [33300, 83300, 133300].contains(&us) {
            motion.sent(t, reverse, None, &actor, &mut world);
        }
    }
}

#[test]
fn a_stop_behind_a_repeat_avoids_finishing_then_undoing_the_same_stride() {
    for merged in [true, false] {
        let (mut world, mut host, walk) = runway();
        let actor = Explorer::default();
        let start = Instant::now();
        let t = |ms| start + Duration::from_millis(ms);
        let mut motion = Motion::default();
        motion.receive(start, 0, host, 0, &actor, &mut world);
        motion.sent(start, walk, None, &actor, &mut world);
        walk.step_player(&mut world, &mut host, &actor);
        motion.sent(t(50), walk, None, &actor, &mut world);
        let released = motion.position(t(57)).unwrap();
        motion.sent(t(57), Input::default(), None, &actor, &mut world);
        let physical = motion.predicted_feet().unwrap();
        assert!(physical[2] < released.z && released.z < host.feet[2]);

        // The displayed stop cannot move the physics used for picking.
        motion.receive(t(200), 1, host, 2, &actor, &mut world);
        assert_eq!(motion.position(t(245)).unwrap(), released);
        assert_eq!(motion.predicted_feet(), Some(physical));
        if !merged {
            walk.step_player(&mut world, &mut host, &actor);
        }
        motion.receive(t(250), 2, host, usize::from(!merged), &actor, &mut world);

        // Move only toward the actual step. In the separate case, a later
        // confirmation of the neutral input must not add another stride.
        let mut previous = released;
        for ms in (250..=500).step_by(5) {
            if ms == 300 && !merged {
                motion.receive(t(ms), 3, host, 0, &actor, &mut world);
            }
            let pos = motion.position(t(ms)).unwrap();
            let step = (pos.z - previous.z) * if merged { 1. } else { -1. };
            assert!((0.0..=4.317 * 0.005 + 0.00001).contains(&step));
            previous = pos;
        }
        assert_eq!(previous.to_array(), host.feet);
        assert!(motion.pending.is_empty());
    }
}

#[test]
fn a_new_press_resumes_from_a_pending_stop_before_the_reply() {
    let (mut world, host, walk) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, walk, None, &actor, &mut world);
    motion.sent(start + TICK_DURATION, walk, None, &actor, &mut world);
    let release = start + Duration::from_millis(58);
    motion.sent(release, Input::default(), None, &actor, &mut world);
    let stopped = motion.position(release).unwrap();
    let turn = release + Duration::from_millis(16);
    assert_eq!(motion.position(turn), Some(stopped));
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    motion.live(turn, reverse, &actor, &mut world);
    motion.sent(turn, reverse, None, &actor, &mut world);
    assert_eq!(motion.position(turn), Some(stopped));
    let next = motion.position(turn + Duration::from_millis(16)).unwrap();
    assert!(next.z > stopped.z);
}

#[test]
fn a_late_forward_tick_does_not_rewind_a_turn_at_its_endpoint() {
    let (mut world, mut host, walk) = runway();
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let origin = Instant::now();
    let t = |us| origin + Duration::from_micros(us);
    motion.receive(origin, 0, host, 0, &actor, &mut world);
    for (tick, send, ack) in [(1, 0, 33900), (2, 66600, 83500), (3, 100000, 133400)] {
        let _ = motion.position(t(send));
        motion.sent(t(send), walk, None, &actor, &mut world);
        walk.step_player(&mut world, &mut host, &actor);
        motion.receive(t(ack), tick, host, 0, &actor, &mut world);
    }
    let turn = t(150000);
    let mut z = motion.position(turn).unwrap().z;
    motion.live(turn, reverse, &actor, &mut world);
    motion.sent(turn, reverse, Some(turn), &actor, &mut world);
    for us in [
        16600, 33200, 50000, 66600, 83300, 100000, 133500, 150000, 166800,
    ] {
        let at = turn + Duration::from_micros(us);
        if us == 133500 {
            // Two previous forward steps precede a coalesced reversal.
            walk.step_player(&mut world, &mut host, &actor);
            walk.step_player(&mut world, &mut host, &actor);
            reverse.step_player(&mut world, &mut host, &actor);
            motion.receive(at, 6, host, 0, &actor, &mut world);
        }
        let next = motion.position(at).unwrap().z;
        assert!(next >= z - 0.0001, "{us}: {}", z - next);
        z = next;
        if us == 50000 || us == 133500 {
            motion.sent(at, reverse, None, &actor, &mut world);
        }
    }
}

#[test]
fn a_previous_held_step_cannot_pull_against_an_outstanding_reversal() {
    let (mut world, mut host, walk) = runway();
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let origin = Instant::now();
    motion.receive(origin, 0, host, 0, &actor, &mut world);
    for us in [0, 66500, 116600, 150000] {
        let at = origin + Duration::from_micros(us);
        let _ = motion.position(at);
        motion.sent(at, walk, None, &actor, &mut world);
    }
    let turn = origin + Duration::from_micros(164700);
    let mut z = motion.position(turn).unwrap().z;
    motion.live(turn, reverse, &actor, &mut world);
    motion.sent(turn, reverse, Some(turn), &actor, &mut world);
    for us in [
        18600, 35300, 52000, 66800, 85300, 101900, 118800, 135300, 151700,
    ] {
        let at = turn + Duration::from_micros(us);
        if us == 18600 {
            walk.step_player(&mut world, &mut host, &actor);
            motion.receive(at, 1, host, 4, &actor, &mut world);
        } else if us == 118800 {
            // The host repeated forward once. The next pair of forward
            // samples is still awaiting a single combined receipt.
            walk.step_player(&mut world, &mut host, &actor);
            walk.step_player(&mut world, &mut host, &actor);
            motion.receive(at, 3, host, 4, &actor, &mut world);
        }
        let next = motion.position(at).unwrap().z;
        assert!(next >= z - 0.0001, "{us}: {}", z - next);
        z = next;
        if us == 52000 || us == 118800 {
            motion.sent(at, reverse, None, &actor, &mut world);
        }
    }
}

#[test]
fn release_preserves_the_last_draw_while_a_turn_is_still_in_flight() {
    let (mut world, mut host, walk) = runway();
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let start = Instant::now();
    let t = |ms| start + Duration::from_millis(ms);
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, walk, None, &actor, &mut world);
    walk.step_player(&mut world, &mut host, &actor);
    motion.receive(t(1), 1, host, 0, &actor, &mut world);
    motion.position(t(1));
    motion.live(t(1), reverse, &actor, &mut world);
    motion.sent(t(1), reverse, Some(t(1)), &actor, &mut world);
    motion.position(t(26));
    motion.sent(t(26), reverse, None, &actor, &mut world);
    let released = motion.position(t(77));
    motion.sent(t(77), Input::default(), None, &actor, &mut world);
    assert_eq!(motion.position(t(77)), released);
}

#[test]
fn release_after_a_late_reversal_cannot_finish_an_extra_stride() {
    let (mut world, mut host, walk) = runway();
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    let actor = Explorer::default();
    let mut motion = Motion::default();
    let origin = Instant::now();
    let t = |us| origin + Duration::from_micros(us);
    motion.receive(origin, 0, host, 0, &actor, &mut world);
    motion.sent(origin, walk, None, &actor, &mut world);
    let start = host.feet[2];
    walk.step_player(&mut world, &mut host, &actor);
    let stride = start - host.feet[2];
    motion.receive(t(50_000), 1, host, 0, &actor, &mut world);
    let turn = t(50_000);
    let mut z = motion.position(turn).unwrap().z;
    motion.live(turn, reverse, &actor, &mut world);
    motion.sent(turn, reverse, Some(turn), &actor, &mut world);
    for us in [
        16_900, 33_400, 50_100, 66_700, 83_400, 100_100, 116_800, 133_300, 150_200, 166_800,
    ] {
        let at = turn + Duration::from_micros(us);
        if us == 100_100 {
            // The host applied the prior heading, then one merged reversal.
            walk.step_player(&mut world, &mut host, &actor);
            reverse.step_player(&mut world, &mut host, &actor);
            motion.receive(at, 3, host, 0, &actor, &mut world);
        } else if us == 150_200 {
            reverse.step_player(&mut world, &mut host, &actor);
            motion.receive(at, 4, host, 0, &actor, &mut world);
        }
        let next = motion.position(at).unwrap().z;
        assert!(next >= z - 0.0001);
        z = next;
        if matches!(us, 50_100 | 100_100 | 150_200) {
            motion.sent(at, reverse, None, &actor, &mut world);
        }
    }
    let up = turn + Duration::from_micros(166_800);
    assert!(z > host.feet[2] && z - host.feet[2] <= 2. * stride);
    motion.sent(up, Input::default(), None, &actor, &mut world);
    for ms in [0, 16, 32] {
        let shown = motion.position(up + Duration::from_millis(ms)).unwrap().z;
        assert_eq!(
            shown,
            z,
            "{ms} ms, already {} blocks ahead",
            z - host.feet[2]
        );
    }
    // Neutral shares the last repeat’s tick. Recover at walking speed.
    motion.receive(
        up + Duration::from_millis(33),
        5,
        host,
        0,
        &actor,
        &mut world,
    );
    for ms in 34..=400 {
        let shown = motion.position(up + Duration::from_millis(ms)).unwrap().z;
        assert!(shown <= z + 0.00001 && z - shown <= stride / 50. + 0.00001);
        z = shown;
    }
    assert!((z - host.feet[2]).abs() < 0.00001);
}

#[test]
fn a_confirmed_stop_ends_the_turn_without_a_second_easing_tail() {
    let (mut world, mut host, walk) = runway();
    let actor = Explorer::default();
    let reverse = Input {
        movement: [0, -1],
        ..walk
    };
    let mut motion = Motion::default();
    let start = Instant::now();
    let t = |ms| start + Duration::from_millis(ms);
    motion.receive(start, 0, host, 0, &actor, &mut world);
    motion.sent(start, walk, None, &actor, &mut world);
    let z = host.feet[2];
    walk.step_player(&mut world, &mut host, &actor);
    let stride = z - host.feet[2];
    motion.receive(t(50), 1, host, 0, &actor, &mut world);
    motion.live(t(50), reverse, &actor, &mut world);
    motion.sent(t(50), reverse, Some(t(50)), &actor, &mut world);
    motion.sent(t(100), reverse, None, &actor, &mut world);

    // The host used the previous heading twice before these two
    // reverse requests arrived together. The camera has already turned.
    for step in [walk, walk, reverse] {
        step.step_player(&mut world, &mut host, &actor);
    }
    let shown = motion.position(t(150)).unwrap();
    assert!((shown.z - host.feet[2] - 3. * stride).abs() < 0.00001);
    motion.receive(t(150), 4, host, 0, &actor, &mut world);
    let stop = Input::default();
    motion.sent(t(150), stop, None, &actor, &mut world);
    stop.step_player(&mut world, &mut host, &actor);
    let mut last = motion.position(t(200)).unwrap().z;
    motion.receive(t(200), 5, host, 0, &actor, &mut world);
    assert_eq!(motion.position(t(200)).unwrap().z, last);
    assert_eq!(motion.predicted_feet(), Some(host.feet));

    // The server has resolved the stop. Three strides should now
    // take three ticks, without a jump or an extra turn allowance.
    for ms in (205..=350).step_by(5) {
        let z = motion.position(t(ms)).unwrap().z;
        assert!((0.0..=stride / 10. + 0.00001).contains(&(last - z)));
        last = z;
    }
    assert!((last - host.feet[2]).abs() < 0.00001);
}
