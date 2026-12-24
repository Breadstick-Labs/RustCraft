//! Motion in blocks per 20 Hz world tick, with three player substeps per tick.
use rustcraft_survival::life::{Aim, Command, Explorer, Life, Ride};
use rustcraft_voxel::{Block, World, player::Player, vehicles::VehicleKind};

struct Lane {
    w: World,
    life: Life,
    actor: Explorer,
    p: Player,
}

impl Lane {
    fn new() -> Self {
        let mut w = World::new(22);
        for x in -25..=25 {
            for z in -1..=1 {
                w.set(x, 114, z, Block::Stone);
                w.set(x, 115, z, if z == 0 { Block::Rail } else { Block::Air });
                w.set(x, 116, z, Block::Air);
            }
        }
        let mut p = Player::new(22);
        p.feet = [-1.5, 115., 0.5];
        p.yaw = std::f32::consts::FRAC_PI_2;
        let mut life = Life::default();
        life.fleet
            .launch(&mut w, VehicleKind::Cart, [0, 115, 0], [-1., 0., 0.])
            .unwrap();
        let actor = Explorer::default();
        Self { w, life, actor, p }
    }

    fn x(&self) -> f32 {
        self.life.fleet.views().next().unwrap().at[0] - 0.5
    }

    fn tick(&mut self, walk: [f32; 2], cmd: Option<Command>) {
        for _ in 0..3 {
            let effort =
                self.actor
                    .move_player(&mut self.w, &mut self.p, walk, false, false, false);
            effort.apply(&mut self.actor);
        }
        self.life.control_carts(&mut self.actor, &self.p, walk);
        self.life
            .tick_players(&mut self.w, [(&self.actor, &self.p)]);
        self.life
            .tick_avatar(&mut self.w, &mut self.actor, &mut self.p, walk != [0.; 2]);
        let aim = Aim {
            feet: self.p.feet,
            direction: self.p.forward().to_array(),
            slot: 0,
            hit: None,
            can_place: true,
        };
        let effect =
            self.life
                .act_from(&mut self.w, &mut self.actor, aim, false, cmd, Some(&self.p));
        if let Some(seat) = effect.teleport {
            self.p.relocate(seat);
        }
    }
    fn board(&mut self) {
        self.p.pitch = -0.52;
        self.tick([0.; 2], Some(Command::Use));
        assert!(matches!(self.actor.mount, Some(Ride::Craft(_))));
        self.p.pitch = 0.;
    }
}

#[test]
fn idle_rider_and_walking_contact_have_distinct_traces() {
    let mut traces = [0.; 3];
    for (case, sample) in traces.iter_mut().enumerate() {
        let mut lane = Lane::new();
        if case < 2 {
            lane.board();
        }
        let mut before = lane.x();
        for t in 1..=40 {
            let forward = case == 1 || case == 2 && t <= 6;
            lane.tick([0., f32::from(forward)], None);
            let x = lane.x();
            println!("TRACE {case} {t} {x:.6} {:.6}", (x - before) * 20.);
            before = x;
        }
        *sample = before;
    }
    println!("DISTANCES {traces:?}");
    let [rest, riding, pushed] = traces;
    assert_eq!(rest, 0.);
    assert!((1.5..=2.1).contains(&riding));
    assert!(pushed > 3. * riding);
}

#[test]
fn controls_follow_the_camera_and_reverse_through_rest() {
    for (yaw, walk, sign) in [
        (0., [1., 0.], 1.),
        (0., [-1., 0.], -1.),
        (0., [0., 1.], 0.),
        (std::f32::consts::FRAC_PI_2, [0., -1.], -1.),
        (-std::f32::consts::FRAC_PI_2, [0., -1.], 1.),
    ] {
        let mut lane = Lane::new();
        lane.board();
        lane.p.yaw = yaw;
        lane.p.pitch = 1.54;
        for _ in 0..10 {
            lane.tick(walk, None);
        }
        if sign == 0. {
            assert_eq!(lane.x(), 0.);
            continue;
        }
        assert!(lane.x() * sign > 0.3);
        let peak = lane.x();
        let reverse = walk.map(|n| -n);
        lane.tick(reverse, None);
        assert!((lane.x() - peak) * sign > 0.);
        for _ in 0..20 {
            lane.tick(reverse, None);
        }
        assert!(lane.x() * sign < 0.);
    }
}

#[test]
fn boarding_a_rolling_cart_preserves_speed_across_release_reload_and_dismount() {
    let mut lane = Lane::new();
    for _ in 0..6 {
        lane.tick([0., 1.], None);
    }
    assert!(lane.x() > 0.2);
    lane.p.pitch = -0.85;
    lane.tick([0.; 2], Some(Command::Use));
    assert!(lane.actor.mount.is_some());
    for (walk, cmd) in [
        ([0., 1.], None),
        ([0., 0.], None),
        ([0., 0.], Some(Command::Use)),
        ([0., 0.], None),
    ] {
        lane.life = serde_json::from_slice(&serde_json::to_vec(&lane.life).unwrap()).unwrap();
        let x = lane.x();
        lane.tick(walk, cmd);
        assert!((0.19..0.22).contains(&(lane.x() - x)));
        assert!(lane.actor.mount.is_some());
        assert_eq!(lane.p.feet[0], lane.x() + 0.5);
    }
    lane.tick([0.; 2], Some(Command::Dismount));
    assert!(lane.actor.mount.is_none());
}

#[test]
fn contact_requires_approach_at_body_height_and_is_not_a_teleport() {
    for (from, to) in [
        ([0., 115., 0.5], [0., 115., 0.5]),
        ([0., 115., 0.5], [-0.2, 115., 0.5]),
        ([-5., 115., 0.5], [0., 115., 0.5]),
        ([-0.2, 116., 0.5], [0., 116., 0.5]),
        ([-0.2, 115., 1.5], [0., 115., 1.5]),
        ([0.5, 115., -0.2], [0.5, 115., 0.]),
    ] {
        let mut lane = Lane::new();
        lane.life.fleet.push_carts(from, to);
        lane.tick([0.; 2], None);
        assert_eq!(lane.x(), 0., "{from:?} to {to:?}");
    }
}

#[test]
fn a_rider_can_climb_and_coast_through_a_bend_and_brake_on_a_slope() {
    let mut lane = Lane::new();
    lane.board();
    // One block up to a right turn, with room to coast beyond the bend.
    for x in 2..=25 {
        lane.w.set(x, 115, 0, Block::Air);
    }
    for z in 0..=15 {
        lane.w.set(2, 115, z, Block::Stone);
        lane.w.set(2, 116, z, Block::Rail);
    }
    let mut y = 115.14;
    for tick in 1..=100 {
        lane.tick([0., 1.], None);
        let at = lane.life.fleet.views().next().unwrap().at;
        assert!((at[1] - y).abs() <= 0.0501, "tick {tick} {at:?}");
        y = at[1];
        assert_eq!(lane.p.feet, [at[0], at[1] + 0.45, at[2]]);
    }
    assert_eq!(y, 116.14);
    assert!(lane.p.feet[2] > 2.);

    let mut lane = Lane::new();
    lane.board();
    lane.w.set(1, 115, 0, Block::PoweredRail);
    lane.w.set(2, 115, 0, Block::Stone);
    lane.w.set(2, 116, 0, Block::Rail);
    for _ in 0..40 {
        lane.tick([0., 1.], None);
    }
    let stop = lane.x();
    assert!((0.5..0.7).contains(&stop), "{stop}");
    for _ in 0..20 {
        lane.tick([0., -1.], None);
    }
    assert_eq!(lane.x(), stop);
    lane.w.set(1, 115, 0, Block::Rail);
    // The brake stops at the toe. Move up most of the grade so the
    // downhill check measures gravity across more than a single tick.
    for _ in 0..21 {
        lane.tick([0., 1.], None);
    }
    assert!(lane.x() > 1.);
    let mut peak = 0_f32;
    for _ in 0..15 {
        let before = lane.x();
        lane.tick([0., -1.], None);
        peak = peak.max(before - lane.x());
    }
    assert!(peak > 0.09, "peak downhill speed {peak}");
}

#[test]
fn a_tap_in_any_solo_substep_gives_the_same_impulse_as_one_host_sample() {
    let mut reference = None;
    for pressed in [0, 1, 2, 3] {
        let mut lane = Lane::new();
        lane.board();
        for substep in 0..3 {
            let down = pressed == substep || pressed == 3;
            lane.life
                .control_carts(&mut lane.actor, &lane.p, [0., f32::from(down)]);
        }
        // Mid-tick controls stay ephemeral even in a manual save.
        let mut saved: Life =
            serde_json::from_slice(&serde_json::to_vec(&lane.life).unwrap()).unwrap();
        saved.tick_players(&mut lane.w, [(&lane.actor, &lane.p)]);
        assert_eq!(saved.fleet.views().next().unwrap().at[0], 0.5);
        lane.life
            .tick_players(&mut lane.w, [(&lane.actor, &lane.p)]);
        let impulse = lane.x();
        assert!(impulse > 0. && impulse < 0.013);
        assert_eq!(*reference.get_or_insert(impulse), impulse);
        lane.life
            .tick_players(&mut lane.w, [(&lane.actor, &lane.p)]);
        assert!((0. ..impulse).contains(&(lane.x() - impulse)));
    }
}
