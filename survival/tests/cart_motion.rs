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
        self.step(walk, cmd, false);
    }

    fn step(&mut self, walk: [f32; 2], cmd: Option<Command>, run: bool) {
        for _ in 0..3 {
            let effort = self
                .actor
                .move_player(&mut self.w, &mut self.p, walk, false, false, run);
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
    // A rider covers 75% of the stored speed, even at the input limit.
    assert!((1.439..1.441).contains(&riding));
    // One aligned contact on tick six, then 96% retention.
    let expected = 0.05 * (1. - 0.96_f32.powi(35)) / 0.04;
    assert!((pushed - expected).abs() < 0.00001);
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
    let id = lane.life.fleet.views().next().unwrap().id;
    for t in 1..=10 {
        let before = lane.x();
        lane.tick([0., 1.], None);
        if t >= 6 {
            let expected = [0.05, 0.098, 0.14408, 0.1883168, 0.21585][t - 6];
            assert!((lane.x() - before - expected).abs() < 0.0001);
        }
    }
    assert!(lane.x() > 0.69);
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
        let before = lane.life.fleet.cart_motion(id).unwrap().0;
        assert!((0.19..0.20).contains(&before));
        lane.tick(walk, cmd);
        assert!((lane.x() - x - 0.75 * before).abs() < 0.00001);
        assert!((lane.life.fleet.cart_motion(id).unwrap().0 - before * 0.997).abs() < 0.00001);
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
    for _ in 0..20 {
        if lane.x() >= 0.5 {
            break;
        }
        lane.tick([0., 1.], None);
    }
    for _ in 0..10 {
        lane.tick([0.; 2], None);
    }
    let stop = lane.x();
    assert!((0.5..0.7).contains(&stop), "{stop}");
    for _ in 0..10 {
        lane.tick([0.; 2], None);
    }
    assert_eq!(lane.x(), stop);
    // A deliberate rider input releases the brake at low speed.
    lane.tick([0., -1.], None);
    assert!(lane.x() < stop);
    lane.tick([0., 1.], None);
    lane.tick([0., 1.], None);
    assert!(lane.x() >= stop);
    lane.w.set(1, 115, 0, Block::Rail);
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

const EAST: [f32; 3] = [1., 0., 0.];
const WATCHER: [f32; 3] = [0., 115., 6.];

impl Lane {
    fn roll(&mut self, t: u64) {
        self.life
            .fleet
            .tick(&mut self.w, &mut self.life.machines, &[WATCHER], t);
    }

    fn launch(&mut self, kind: VehicleKind, x: i32) -> u64 {
        self.life
            .fleet
            .launch(&mut self.w, kind, [x, 115, 0], EAST)
            .unwrap()
    }

    fn cart(&self, id: u64) -> [f32; 3] {
        self.life.fleet.views().find(|v| v.id == id).unwrap().at
    }

    fn shove(&mut self, x: f32, speed: f32) {
        let hand = x - speed.signum() * 0.5;
        self.life
            .fleet
            .push_carts([hand - speed, 115., 0.5], [hand, 115., 0.5]);
    }
}

#[test]
fn a_rolling_cart_transfers_momentum_instead_of_crossing_a_parked_cart() {
    for id in [328, 342, 343, 408] {
        let mut lane = Lane::new();
        let front = lane.launch(VehicleKind::from_item(id).unwrap(), 2);
        for t in 1..=18 {
            if t <= 5 {
                lane.shove(lane.x() + 0.5, 0.22);
            }
            lane.roll(t);
            let gap = lane.cart(front)[0] - (lane.x() + 0.5);
            assert!(gap >= 0.979, "item {id} tick {t} gap {gap}");
        }
        assert!(lane.cart(front)[0] > 3., "item {id}");
    }
}

#[test]
fn a_player_standing_in_the_lane_stops_an_oncoming_cart() {
    let mut lane = Lane::new();
    lane.p.feet = [3.5, 115., 0.5];
    for t in 1..=20 {
        if t <= 5 {
            lane.shove(lane.x() + 0.5, 0.22);
        }
        lane.tick([0.; 2], None);
        assert!(lane.x() <= 2.2201, "tick {t} distance {}", lane.x());
    }
    assert!(lane.x() > 1.9);
}

#[test]
fn a_furnace_moves_a_loaded_train_across_a_brake_in_both_orders() {
    for reverse in [false, true] {
        let mut lane = Lane::new();
        lane.life.fleet = Default::default();
        let mut ids = [0; 4];
        for i in 0..4 {
            let n = if reverse { 3 - i } else { i };
            let kind = VehicleKind::from_item([343, 342, 328, 408][n]).unwrap();
            ids[n] = lane.launch(kind, n as i32);
        }
        for id in [ids[1], ids[3]] {
            assert!(lane.life.fleet.store(id, 4, 0, 64));
        }
        lane.w.set(6, 115, 0, Block::PoweredRail);
        assert!(lane.life.fleet.fuel(ids[0], EAST));
        for t in 1..=65 {
            lane.roll(t);
            let positions = ids.map(|id| lane.cart(id)[0]);
            for pair in positions.windows(2) {
                assert!(pair[1] - pair[0] >= 0.979, "tick {t} {positions:?}");
            }
            if t == 22 {
                lane.life =
                    serde_json::from_slice(&serde_json::to_vec(&lane.life).unwrap()).unwrap();
            }
        }
        assert!(lane.cart(ids[0])[0] > 8.);
        for id in [ids[1], ids[3]] {
            assert_eq!(lane.life.fleet.take_cargo_if(id, |_, _| true), Some((4, 0)));
        }
    }
}

#[test]
fn opposing_carts_separate_and_never_change_tracks_or_sides() {
    let mut lane = Lane::new();
    // Use identical empty carts so that drag is symmetric.
    let front = lane.launch(VehicleKind::Cart, 4);
    let mut gap = 4.;
    let mut touched = false;
    for t in 1..=30 {
        if t <= 5 {
            lane.shove(lane.x() + 0.5, 0.22);
            lane.shove(lane.cart(front)[0], -0.22);
        }
        lane.roll(t);
        gap = lane.cart(front)[0] - lane.x() - 0.5;
        assert!(gap >= 0.979, "{t} {gap}");
        touched |= gap < 0.981;
    }
    assert!(touched && gap > 2., "{gap}");
    assert!((lane.cart(front)[0] + lane.x() - 4.5).abs() < 0.01);
}

#[test]
fn a_furnace_does_not_push_a_parallel_lane_or_a_stopped_train_through_a_wall() {
    let mut lane = Lane::new();
    for x in -8..=8 {
        for z in [0, 1] {
            lane.w
                .set(x, 115, z, Block::activator(true, None, false, false));
        }
    }
    let parallel = lane
        .life
        .fleet
        .launch(&mut lane.w, VehicleKind::Cart, [2, 115, 1], EAST)
        .unwrap();
    let engine = lane.launch(VehicleKind::FurnaceCart, -2);
    let first = lane.launch(VehicleKind::ChestCart, 2);
    lane.w.set(5, 115, 0, Block::Stone);
    assert!(lane.life.fleet.fuel(engine, EAST));
    for t in 1..=80 {
        lane.roll(t);
        let x = lane.x() + 0.5;
        assert_eq!(lane.cart(parallel)[0], 2.5, "tick {t}");
        assert!(x - lane.cart(engine)[0] >= 0.979);
        assert!(lane.cart(first)[0] - x >= 0.979);
        assert!(lane.cart(first)[0] <= 4.511);
    }
    assert!(lane.cart(first)[0] > 4.);
    lane.w.set(5, 115, 0, Block::Rail);
    assert!(lane.life.fleet.fuel(engine, [-1., 0., 0.]));
    let stopped = lane.cart(engine)[0];
    for t in 81..=92 {
        lane.roll(t);
    }
    assert!(lane.cart(engine)[0] < stopped - 2.);
}

#[test]
fn a_train_rounds_a_bend_via_a_grade_without_dropping_cargo() {
    let mut lane = Lane::new();
    for x in 3..=25 {
        lane.w.set(x, 115, 0, Block::Air);
    }
    for z in 0..=15 {
        lane.w.set(3, 115, z, Block::Stone);
        lane.w.set(3, 116, z, Block::Rail);
    }
    let front = lane.launch(VehicleKind::ChestCart, 1);
    assert!(lane.life.fleet.store(front, 4, 0, 64));
    let engine = lane.launch(VehicleKind::FurnaceCart, -1);
    assert!(lane.life.fleet.fuel(engine, EAST));
    let middle = lane.life.fleet.views().next().unwrap().id;
    for t in 1..=100 {
        lane.roll(t);
        let positions = [engine, middle, front].map(|id| lane.cart(id));
        for pair in positions.windows(2) {
            let dx = pair[1][0] - pair[0][0];
            let dz = pair[1][2] - pair[0][2];
            assert!(dx.max(dz) >= 0.979, "tick {t} {positions:?}");
        }
    }
    assert!(lane.cart(engine)[2] > 4., "engine {:?}", lane.cart(engine));
    assert_eq!(
        lane.life.fleet.take_cargo_if(front, |_, _| true),
        Some((4, 0))
    );
}

#[test]
fn impact_distinguishes_horizontal_stone_a_missing_rail_and_a_three_block_landing() {
    let mut lane = Lane::new();
    let id = lane.life.fleet.views().next().unwrap().id;
    lane.w.set(2, 115, 0, Block::Stone);
    let mut impacts = 0;
    for t in 1..=12 {
        if t <= 5 {
            lane.shove(lane.x() + 0.5, 0.22);
        }
        lane.roll(t);
        let (_, impact, derailed, fall) = lane.life.fleet.cart_motion(id).unwrap();
        assert!(!derailed && fall == 0.);
        impacts += usize::from(impact >= 0.1);
    }
    assert_eq!(impacts, 1);
    for x in 0..=1 {
        lane.w.set(x, 111, 0, Block::Stone);
        for y in 112..=115 {
            lane.w.set(x, y, 0, Block::Air);
        }
    }
    let mut landings = 0;
    for t in 13..=40 {
        lane.roll(t);
        let (_, impact, derailed, fall) = lane.life.fleet.cart_motion(id).unwrap();
        assert!(derailed && impact == 0.);
        landings += usize::from(fall >= 3.);
    }
    assert_eq!(landings, 1);
    assert_eq!(lane.cart(id)[1], 112.);
}

#[test]
fn one_oblique_contact_is_projected_onto_the_rail_once_per_tick() {
    for (x, z, expected) in [(0.2, 0.1, 0.03), (0.8, 0.1, -0.03), (0.5, 0., 0.)] {
        let mut lane = Lane::new();
        for delta in [0.07, 0.14, 0.21] {
            lane.life
                .fleet
                .push_carts([x, 115., z - delta], [x, 115., z]);
        }
        lane.roll(1);
        assert!((lane.x() - expected).abs() < 0.00001);
        lane.roll(2);
        assert!((lane.x() - expected * 1.96).abs() < 0.00001);
    }
}

#[test]
fn inventory_loaded_carts_use_real_stack_limits_after_a_reload() {
    use rustcraft_survival::{Slot, Stack};
    for (kind, filled, drag) in [
        (VehicleKind::ChestCart, 13, 0.988_f32),
        (VehicleKind::HopperCart { enabled: true }, 2, 0.989),
        (VehicleKind::HopperCart { enabled: true }, 5, 0.98),
    ] {
        let mut lane = Lane::new();
        lane.life.fleet = Default::default();
        lane.launch(kind, 0);
        lane.p.pitch = -0.52;
        lane.tick([0.; 2], Some(Command::Use));
        for i in 0..filled {
            // A single pickaxe and a full stack of stone each fill one slot.
            let stack = if i % 2 == 0 {
                Stack::one(257)
            } else {
                Stack {
                    count: 64,
                    ..Stack::one(4)
                }
            };
            lane.actor.pack.items.belt[0] = Some(stack);
            lane.tick(
                [0.; 2],
                Some(Command::MoveStack(Slot::Belt(0), Slot::Chest(i))),
            );
            assert_eq!(lane.actor.pack.items.belt[0], None);
            assert_eq!(
                lane.life.viewer_storage(&lane.actor).unwrap()[i as usize],
                Some(stack)
            );
        }
        lane.tick([0.; 2], Some(Command::Close));
        lane.life = serde_json::from_slice(&serde_json::to_vec(&lane.life).unwrap()).unwrap();
        for t in 1..=105 {
            lane.tick([0., f32::from(t <= 6)], None);
        }
        let expected = 0.05 * (1. - drag.powi(100)) / (1. - drag);
        assert!(
            (lane.x() - expected).abs() < 0.0001,
            "{kind:?} {filled} {}",
            lane.x()
        );
    }
}

#[test]
fn sprinting_cannot_overtake_a_cart_on_a_straight_line() {
    for kind in [
        VehicleKind::Cart,
        VehicleKind::ChestCart,
        VehicleKind::FurnaceCart,
    ] {
        let mut lane = Lane::new();
        lane.life.fleet = Default::default();
        let id = lane.launch(kind, 0);
        for t in 1..=40 {
            lane.step([0., 1.], None, true);
            let gap = lane.cart(id)[0] - lane.p.feet[0];
            assert!(gap >= 0.7799, "{kind:?} tick {t} gap {gap}");
        }
        assert!(lane.x() > 6.5);
        let feet = lane.p.feet;
        let x = lane.x();
        lane.tick([0.; 2], None);
        assert_eq!(lane.p.feet, feet);
        assert!(lane.x() > x + 0.15);
        lane.tick([0., -1.], None);
        assert!(lane.p.feet[0] < feet[0] - 0.2);
        assert!(lane.x() > x + 0.3);
    }
}

#[test]
fn a_walker_can_move_away_from_a_blocked_cart_or_pass_alongside() {
    let mut lane = Lane::new();
    lane.w.set(1, 115, 0, Block::Stone);
    for _ in 0..20 {
        lane.tick([0., 1.], None);
    }
    let at = lane.x() + 0.5;
    let stop = lane.p.feet[0];
    assert!((at - stop - 0.78).abs() < 0.0001);
    for _ in 0..6 {
        lane.tick([1., 0.], None);
    }
    assert!(lane.p.feet[2] > 1.5);
    for _ in 0..12 {
        lane.tick([0., 1.], None);
    }
    assert!(lane.p.feet[0] > at + 1.);
}

#[test]
fn cart_clearance_respects_a_slab_floor_and_its_ceiling() {
    let mut lane = Lane::new();
    lane.w.set(-1, 115, 0, Block::Slab);
    lane.w.set(-1, 117, 0, Block::Air);
    // A half-step still meets the cart. A full block passes over the roof.
    for (height, expected) in [(115.5, -0.28), (116., -0.15)] {
        let mut next = [-0.15, height, 0.5];
        lane.life
            .fleet
            .limit_cart_step(&mut lane.w, [-0.35, height, 0.5], &mut next);
        assert!((next[0] - expected).abs() < 0.0001);
    }
    lane.w.set(-1, 117, 0, Block::Stone);
    let mut next = [-0.15, 115.5, 0.5];
    lane.life
        .fleet
        .limit_cart_step(&mut lane.w, [-0.35, 115.5, 0.5], &mut next);
    assert_eq!(next[0], -0.15);
}

#[test]
fn leaving_a_parked_cart_never_queues_a_push() {
    let mut lane = Lane::new();
    lane.board();
    lane.tick([0.; 2], Some(Command::Dismount));
    assert!(lane.actor.mount.is_none());
    let exit = lane.p.feet;
    for _ in 0..8 {
        lane.tick([0.; 2], None);
        assert_eq!(lane.p.feet, exit);
        assert_eq!(lane.x(), 0.);
    }
}

#[test]
fn a_walker_can_start_a_cart_with_a_mob_aboard_after_reload() {
    use rustcraft_survival::life::{Body, Creature};
    let mut lane = Lane::new();
    lane.life
        .entity([0.5, 115., 0.5], Body::Creature(Creature::Cow), 10);
    lane.tick([0.; 2], None);
    let (cart, ride) = lane.life.fleet.occupied_views().next().unwrap();
    assert_eq!(ride.seats.count(), 1);
    for _ in 0..5 {
        lane.tick([0., 1.], None);
        assert_eq!(lane.x(), 0.);
    }
    // The saved seat is valid before the first passenger refresh.
    lane.life = serde_json::from_slice(&serde_json::to_vec(&lane.life).unwrap()).unwrap();
    lane.tick([0., 1.], None);
    assert!((lane.x() - 0.05 * 0.75).abs() < 1e-6);
    assert!((lane.life.fleet.cart_motion(cart.id).unwrap().0 - 0.05 * 0.997).abs() < 1e-6);
    for _ in 0..20 {
        lane.tick([0., 1.], None);
        let (cart, ride) = lane.life.fleet.occupied_views().next().unwrap();
        assert_eq!(ride.seats.count(), 1);
        assert_eq!(Some(lane.life.entities[0].at), cart.seat(0));
        assert!(lane.p.feet[0] <= cart.at[0] - 0.779);
    }
    assert!(lane.x() > 2.);
}

#[test]
fn seat_controls_and_outside_pushes_do_not_overwrite_one_another() {
    // Walkers approach from behind and optionally from the opposite side.
    // A stationary rider cannot bypass an unpowered rail's brake.
    for (rail, opposite, walk, expected) in [
        (Block::Rail, false, 0., 0.05),
        (Block::Rail, false, -1., 0.038),
        (Block::Rail, true, 0., 0.),
        (Block::Rail, true, 1., 0.012),
        (Block::PoweredRail, false, 0., 0.025),
        (Block::PoweredRail, false, 1., 0.05),
        (Block::PoweredRail, true, 1., 0.012),
    ] {
        for reverse in [false, true] {
            let mut lane = Lane::new();
            lane.w.set(0, 115, 0, rail);
            lane.board();
            for i in 0..3 {
                match if reverse { 2 - i } else { i } {
                    0 => lane
                        .life
                        .control_carts(&mut lane.actor, &lane.p, [0., walk]),
                    1 => lane.shove(0.5, 0.2),
                    _ if opposite => lane.shove(0.5, -0.2),
                    _ => {}
                }
            }
            let mut saved: Life =
                serde_json::from_slice(&serde_json::to_vec(&lane.life).unwrap()).unwrap();
            saved.tick_players(&mut lane.w, [(&lane.actor, &lane.p)]);
            assert_eq!(saved.fleet.views().next().unwrap().at[0], 0.5);
            lane.tick([0.; 2], None);
            assert!(
                (lane.x() - expected * 0.75).abs() < 1e-6,
                "{rail:?} opposite={opposite} walk={walk} reverse={reverse} x={}",
                lane.x()
            );
            assert_eq!(lane.p.feet[0], lane.x() + 0.5);
        }
    }
}
