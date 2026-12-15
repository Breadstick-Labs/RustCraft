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
fn walking_advances_every_draw_even_with_uneven_replies() {
    let (mut world, mut player, input) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = None;
    let mut z = player.feet[2];
    // 120 Hz rendering, 20 Hz walking, with a reply one draw late then early.
    for draw in 0..120 {
        let now = start + Duration::from_secs_f64(draw as f64 / 120.);
        if [0, 7, 12, 17].contains(&(draw % 24)) {
            let tick = motion.as_ref().map_or(0, |m: &Motion| m.tick + 1);
            let next = Motion::receive(
                motion.as_ref(),
                now,
                tick,
                player,
                input,
                &actor,
                &mut world,
            );
            if let Some(old) = &motion {
                assert_eq!(next.position(now), old.position(now));
            }
            motion = Some(next);
            input.step_player(&mut world, &mut player, &actor);
        }
        let current = motion.as_ref().unwrap().position(now).z;
        if draw > 0 {
            let step = z - current;
            assert!((0.02..0.05).contains(&step), "draw {draw} moved {step}");
        }
        z = current;
    }
    assert!((z - 8.1).abs() < 0.12);
}

#[test]
fn an_unconfirmed_step_stops_after_one_collision_checked_request() {
    let (mut world, player, input) = runway();
    let now = Instant::now();
    let actor = Explorer::default();
    let walk = Motion::receive(None, now, 1, player, input, &actor, &mut world);
    let later = now + Duration::from_secs(10);
    assert_eq!(player.feet, [8.5, 121., 12.5]);
    assert!((walk.position(later).z - 12.28).abs() < 0.001);
    world.set(8, 121, 11, Block::Stone);
    let blocked = Motion::receive(None, now, 1, player, input, &actor, &mut world);
    assert!(blocked.position(later).z >= 12.29);
    let stopped = Motion::receive(
        Some(&walk),
        later,
        2,
        player,
        Input::default(),
        &actor,
        &mut world,
    );
    assert_eq!(stopped.position(later).to_array(), player.feet);
}

#[test]
fn held_walk_bridges_one_missed_reply_and_stops_even_if_the_link_goes_silent() {
    let (mut world, mut player, input) = runway();
    let actor = Explorer::default();
    let now = Instant::now();
    let first = Motion::receive(None, now, 0, player, input, &actor, &mut world);
    input.step_player(&mut world, &mut player, &actor);
    let walk = Motion::receive(
        Some(&first),
        now + TICK_DURATION,
        1,
        player,
        input,
        &actor,
        &mut world,
    );
    let mut z = walk.from.z;
    for draw in 1..=12 {
        let t = now + TICK_DURATION + Duration::from_secs_f64(draw as f64 / 120.);
        let next = walk.position(t).z;
        assert!((0.02..0.05).contains(&(z - next)));
        z = next;
    }
    for _ in 0..2 {
        input.step_player(&mut world, &mut player, &actor);
    }
    assert_eq!(
        walk.position(now + Duration::from_secs(5)).to_array(),
        player.feet
    );
    let resumed = now + TICK_DURATION * 3;
    let stop = Motion::receive(
        Some(&walk),
        resumed,
        3,
        player,
        Input::default(),
        &actor,
        &mut world,
    );
    assert_eq!(stop.position(resumed), walk.position(resumed));
    assert_eq!(
        stop.position(resumed + Duration::from_secs(1)).to_array(),
        player.feet
    );
}

#[test]
fn prediction_tracks_jump_and_landing_without_serialized_velocity() {
    let (mut world, mut player, _) = runway();
    let actor = Explorer::default();
    let start = Instant::now();
    let mut motion = None;
    for tick in 0..20 {
        let now = start + TICK_DURATION * tick;
        let input = Input {
            jump: tick == 1,
            ..Default::default()
        };
        let mut snapshot = Player::new(42);
        snapshot.feet = player.feet;
        let next = Motion::receive(
            motion.as_ref(),
            now,
            tick.into(),
            snapshot,
            input,
            &actor,
            &mut world,
        );
        input.step_player(&mut world, &mut player, &actor);
        assert_eq!(next.to.feet, player.feet);
        if tick == 6 {
            assert!(player.feet[1] > 122.);
        }
        motion = Some(next);
    }
    assert!(player.grounded());
}

#[test]
fn new_terrain_locked_controls_and_warps_never_invent_a_path() {
    let (mut world, mut player, input) = runway();
    let mut actor = Explorer::default();
    let now = Instant::now();
    let first = Motion::receive(None, now, 1, player, input, &actor, &mut world);
    actor.station = Station::Pack;
    player.feet[2] -= 4.;
    let locked = Motion::receive(
        Some(&first),
        now + TICK_DURATION,
        2,
        player,
        input,
        &actor,
        &mut world,
    );
    assert_eq!(locked.from.to_array(), player.feet);
    assert_eq!(locked.to.feet, player.feet);
    actor.station = Station::Closed;
    actor.mode = Mode::Creative;
    actor.flying = true;
    let fly = Motion::receive(
        Some(&locked),
        now + TICK_DURATION * 2,
        3,
        player,
        input,
        &actor,
        &mut world,
    );
    assert!((fly.to.feet[2] - (player.feet[2] - 0.545)).abs() < 0.001);
    let mut empty = World::new(42);
    let new = Motion::receive(None, now, 4, player, input, &actor, &mut empty);
    assert_eq!(new.to.feet, player.feet);
    assert_eq!(empty.loaded_count(), 0);
}

#[test]
fn a_batch_of_replies_cannot_drag_the_view_across_the_backlog() {
    let (mut world, mut player, input) = runway();
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.flying = true;
    let now = Instant::now();
    let mut motion = None;
    for tick in 0..8 {
        let next = Motion::receive(
            motion.as_ref(),
            now,
            tick,
            player,
            input,
            &actor,
            &mut world,
        );
        assert!(next.position(now).distance(player.feet.into()) < 1.);
        motion = Some(next);
        input.step_player(&mut world, &mut player, &actor);
    }
}
