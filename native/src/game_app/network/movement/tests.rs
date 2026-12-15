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
                motion.sent(start + TICK_DURATION * next_tick, input, &actor, &mut world);
                input.step_player(&mut world, &mut player, &actor);
                next_tick += 1;
            }
            let z = motion.position(now).unwrap().z;
            if draw > 0 {
                assert!((last - z - 4.4 / fps as f32).abs() < 0.00001);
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
        motion.sent(start + TICK_DURATION * tick, input, &actor, &mut empty);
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
        motion.sent(now, input, &actor, &mut world);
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
fn a_stop_never_predicts_an_unsent_step() {
    let (mut world, mut player, walk) = runway();
    let actor = Explorer::default();
    let now = Instant::now();
    let mut motion = Motion::default();
    motion.receive(now, 1, player, 0, &actor, &mut world);
    motion.sent(now, walk, &actor, &mut world);
    walk.step_player(&mut world, &mut player, &actor);
    motion.sent(now + TICK_DURATION, Input::default(), &actor, &mut world);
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
            motion.sent(now, input, &actor, &mut world);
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
    motion.sent(start, forward, &actor, &mut world);
    motion.sent(start + TICK_DURATION, reverse, &actor, &mut world);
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
fn movement_checks_collisions_and_does_not_generate_missing_terrain() {
    let (mut world, player, input) = runway();
    let actor = Explorer::default();
    let now = Instant::now();
    world.set(8, 121, 11, Block::Stone);
    let stopped = preview(player, input, &actor, &mut world).unwrap();
    assert!(stopped.feet[2] >= 12.29);
    let mut empty = World::new(42);
    let mut motion = Motion::default();
    motion.receive(now, 1, player, 0, &actor, &mut empty);
    motion.sent(now, input, &actor, &mut empty);
    assert_eq!(
        motion.position(now + TICK_DURATION).unwrap().to_array(),
        player.feet
    );
    assert_eq!(empty.loaded_count(), 0);
}

#[test]
fn prediction_tracks_jump_and_landing_without_serialized_velocity() {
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
        motion.sent(now, input, &actor, &mut world);
        input.step_player(&mut world, &mut player, &actor);
        assert_eq!(motion.path.as_ref().unwrap().to.feet, player.feet);
        let mut snapshot = Player::new(42);
        snapshot.feet = player.feet;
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
    motion.sent(start, input, &actor, &mut world);
    player.feet[2] -= 4.;
    actor.station = Station::Pack;
    let now = start + TICK_DURATION;
    motion.receive(now, 1, player, 0, &actor, &mut world);
    assert_eq!(motion.position(now).unwrap().to_array(), player.feet);
    motion.sent(now, input, &actor, &mut world);
    assert_eq!(
        motion.position(now + TICK_DURATION).unwrap().to_array(),
        player.feet
    );
}
