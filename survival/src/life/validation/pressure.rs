use super::*;
use rustcraft_voxel::{
    player::Player,
    vehicles::VehicleKind::{Cart, ChestCart, FurnaceCart},
};

const EAST: Point = [1., 0., 0.];
const PAD: Cell = [15, 116, 0];
const NEAR: Point = [15.5, 116.14, 2.5];

fn place(life: &mut Life, w: &mut World, p: Cell, b: Block) {
    w.set(p[0], p[1] - 1, p[2], Block::Stone);
    w.set(p[0], p[1], p[2], b);
    life.machines.edit(w, p, EAST, [0, -1, 0]);
}

#[test]
fn contact_requires_positive_overlap_on_every_axis() {
    let mut w = World::new(7326);
    for pad in [Block::StonePlate, Block::WoodPlate, Block::DetectorRail] {
        for (name, body, radius, height) in [
            ("player", None, 0.29, 1.8),
            ("sheep", Some(Body::Creature(Creature::Sheep)), 0.29, 1.3),
            ("calf", Some(Body::Young(Creature::Cow)), 0.18, 0.58 * 1.3),
            ("ghast", Some(Body::Creature(Creature::Ghast)), 0.95, 1.9),
            (
                "chicken",
                Some(Body::Creature(Creature::Chicken)),
                0.2,
                0.95,
            ),
            ("pickup", Some(Body::Drop(Stack::one(4))), 0.125, 0.25),
            (
                "egg",
                Some(Body::Thrown {
                    item: 344,
                    velocity: [0.; 3],
                }),
                0.125,
                0.25,
            ),
        ] {
            let eligible = pad == Block::WoodPlate
                || (pad == Block::StonePlate && !matches!(name, "pickup" | "egg"));
            let mut hits = 0;
            let mut trials = 0;
            for x in [-17, 15] {
                let p = [x, 116, x];
                let gauge = [x + 1, 116, x];
                let a = x as f32;
                let lo = a + 1. / 16. - radius;
                let hi = a + 15. / 16. + radius;
                let mut sample = |at: Point, inside| {
                    let mut life = Life::default();
                    place(&mut life, &mut w, p, pad);
                    place(&mut life, &mut w, gauge, Block::RedstoneWire);
                    let feet = if let Some(b) = body {
                        life.entity(at, b, 10);
                        NEAR
                    } else {
                        at
                    };
                    life.step_machines(&mut w, &[feet]);
                    let level = life.machines.signal(p);
                    assert_eq!(
                        level,
                        if eligible && inside { 15 } else { 0 },
                        "{pad:?} {name} {at:?}"
                    );
                    assert_eq!(life.machines.signal(gauge), level);
                    trials += 1;
                    hits += u32::from(level > 0);
                };
                for d in [-1. / 128., 0., 1. / 128.] {
                    for side in [lo + d, hi - d] {
                        sample([side, 116., a + 0.5], d > 0.);
                        sample([a + 0.5, 116., side], d > 0.);
                    }
                    sample([a + 0.5, 116. - height + d, a + 0.5], d > 0.);
                    sample([a + 0.5, 116.25 - d, a + 0.5], d > 0.);
                    sample([lo + d, 116., hi - d], d > 0.);
                }
            }
            record(
                "plate_overlap",
                format!("{pad:?}/{name}"),
                json!({"material":pad.launch_id(), "trials":trials, "active":hits}),
            );
        }
    }
}

#[test]
fn an_active_creative_player_counts_but_retired_actors_do_not() {
    let mut w = World::new(7326);
    let mut life = Life::default();
    life.rules.spawn_monsters = false;
    life.rules.spawn_animals = false;
    let mut actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    let mut player = Player::new(7326);
    player.relocate([14.94, 116., 0.5]);
    place(&mut life, &mut w, PAD, Block::StonePlate);
    life.entity(player.feet, Body::Creature(Creature::Sheep), 0);
    actor.vitals.health = 0;
    life.tick_players(&mut w, [(&actor, &player)]);
    assert_eq!(life.machines.signal(PAD), 0);
    actor.vitals.health = 20;
    actor.journey.ending = crate::encounter::Ending::Reading;
    life.tick_players(&mut w, [(&actor, &player)]);
    assert_eq!(life.machines.signal(PAD), 0);
    actor.journey.ending = Default::default();
    life.tick_players(&mut w, [(&actor, &player)]);
    assert_eq!(life.machines.signal(PAD), 15);
}

#[test]
fn a_pickup_can_take_over_a_wood_plate_on_the_sampling_tick() {
    for pad in [Block::WoodPlate, Block::StonePlate] {
        let mut w = World::new(7326);
        let mut life = Life::default();
        place(&mut life, &mut w, PAD, pad);
        place(&mut life, &mut w, [16, 116, 0], Block::NoteBlock);
        let release = if pad == Block::WoodPlate { 41 } else { 21 };
        let mut notes = vec![];
        for tick in 1..=41 {
            if tick == 20 {
                life.drop_stack([16.03125, 116., 0.5], Stack::one(4));
            }
            if tick == 22 {
                life.entities.clear();
            }
            if matches!(tick, 21 | 22 | 41) {
                life = reload(&life);
            }
            life.time = tick;
            let feet = if tick < 21 { [14.875, 116., 0.5] } else { NEAR };
            life.step_machines(&mut w, &[feet]);
            assert_eq!(life.machines.signal(PAD) > 0, tick < release);
            notes.extend(life.notes.iter().filter(|n| n.tick == tick).map(|n| n.tick));
        }
        assert_eq!(notes, [1]);
        record(
            "plate_handoff",
            format!("{pad:?}/pickup"),
            json!({"notes":notes, "release":release}),
        );
    }
}

#[test]
fn a_dormant_cart_never_replays_the_rising_edge_or_loads_a_column_to_hold_it() {
    for kind in [Cart, ChestCart, FurnaceCart] {
        for (side, far) in [
            ("east", [143.5, 116.14, 0.5]),
            ("west", [-112.5, 116.14, 0.5]),
            ("diagonal", [111.5, 116.14, -95.5]),
        ] {
            for cache in ["warm", "evict", "reload"] {
                let mut w = World::new(7326);
                let mut life = Life::default();
                place(&mut life, &mut w, PAD, Block::DetectorRail);
                place(&mut life, &mut w, [14, 116, 0], Block::NoteBlock);
                let output = [16, 116, 0];
                place(&mut life, &mut w, output, Block::Dispenser);
                for _ in 0..3 {
                    assert!(life.machines.load_dispenser(&mut w, output, 4, 0, 64));
                }
                let id = life.fleet.launch(&mut w, kind, PAD, EAST).unwrap();
                let mut notes = vec![];
                let mut released = None;
                for tick in 1..=61 {
                    if tick == 19 && cache != "warm" {
                        for col in w.loaded_positions().collect::<Vec<_>>() {
                            w.unload(col);
                        }
                        if cache == "reload" {
                            life = reload(&life);
                        }
                    }
                    if tick == 44 {
                        assert!(!life.fleet.break_vehicle(id).is_empty());
                    }
                    life.time = tick;
                    let away = (2..=42).contains(&tick);
                    let feet = if away { far } else { NEAR };
                    life.step_machines(&mut w, &[feet, [15.5, 116.14, 129.5]]);
                    if (19..=42).contains(&tick) && cache != "warm" {
                        assert_eq!(w.loaded_count(), 0);
                    }
                    if life.machines.signal(PAD) == 0 {
                        released.get_or_insert(tick);
                    }
                    notes.extend(life.notes.iter().filter(|n| n.tick == tick).map(|n| n.tick));
                    assert_eq!(life.entities.len(), usize::from(tick >= 5));
                }
                assert_eq!(notes, [1]);
                assert_eq!(released, Some(61));
                assert_eq!(drops(&life), [4]);
                record(
                    "detector_park",
                    format!("{kind:?}/{side}/{cache}"),
                    json!({"notes":notes, "drops":drops(&life), "release":released}),
                );
            }
        }
    }
}

#[test]
fn crossing_a_seam_trips_the_detector_on_the_first_overlapping_step() {
    for kind in [Cart, ChestCart, FurnaceCart] {
        for (side, dx, dz) in [
            ("east", 1, 0),
            ("west", -1, 0),
            ("south", 0, 1),
            ("north", 0, -1),
        ] {
            let mut w = World::new(7326);
            let mut life = Life::default();
            let look = [dx as f32, 0., dz as f32];
            let start = if dx + dz < 0 { 16 } else { 15 };
            let at = |i, j| [dx * (start + i) - dz * j, 116, dz * (start + i) + dx * j];
            let detector = at(1, 0);
            place(&mut life, &mut w, at(0, 0), Block::PoweredRail);
            place(&mut life, &mut w, at(0, 1), Block::Lever);
            place(&mut life, &mut w, detector, Block::DetectorRail);
            place(&mut life, &mut w, at(1, -1), Block::WoodPlate);
            for i in 2..=8 {
                place(&mut life, &mut w, at(i, 0), Block::Rail);
            }
            assert!(life.machines.interact(&mut w, at(0, 1), 0));
            life.step_machines(&mut w, &[]);
            let id = life.fleet.launch(&mut w, kind, at(0, 0), look).unwrap();
            if kind == ChestCart {
                for _ in 0..27 {
                    assert!(life.fleet.store(id, 4, 0, 1));
                }
            }
            let mut rises = vec![];
            let mut center = None;
            let mut release = None;
            for tick in 1..=25 {
                life.time = tick;
                let was = life.machines.signal(detector);
                life.step_machines(&mut w, &[NEAR]);
                let pose = life.fleet.views().next().unwrap().at;
                if cell(pose) == detector {
                    center.get_or_insert(tick);
                }
                assert_eq!(life.machines.signal(at(1, -1)), 0);
                let now = life.machines.signal(detector);
                if was == 0 && now == 15 {
                    rises.push(tick);
                    life = reload(&life);
                }
                if was == 15 && now == 0 {
                    release.get_or_insert(tick);
                }
            }
            // The cart moved 0.18 blocks after two steps, 0.36 after three
            // and 0.60 after four. The first overlap starts beyond 0.21.
            assert_eq!(rises, [3]);
            assert_eq!(center, Some(4));
            assert_eq!(release, Some(23));
            record(
                "detector_cross",
                format!("{kind:?}/{side}"),
                json!({"rise":rises[0], "center":center, "release":release}),
            );
        }
    }
}
