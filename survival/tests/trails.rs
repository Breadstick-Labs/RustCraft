//! Bidirectional, supported steps at column boundaries.
use rustcraft_voxel::{
    Block::{self, *},
    World,
    machines::{Cell, Machines},
    player,
    vehicles::{Fleet, VehicleKind},
};
const DIRS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
const RAILS: [Block; 5] = [
    Rail,
    PoweredRail,
    ActiveRail,
    DetectorRail,
    ActiveDetectorRail,
];

fn step([x, z]: [i32; 2], along: i32, across: i32) -> Cell {
    let start = |d| if d < 0 { 0 } else { 15 };
    [
        start(x) + x * along - z * across,
        115 + i32::from(along > 0),
        start(z) + z * along + x * across,
    ]
}

fn place(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y - 1, z, Stone);
    w.set(x, y, z, b);
    w.set(x, y + 1, z, Air);
}

#[test]
fn rail_focus_launch_and_reload_use_the_same_ramp() {
    for dir in DIRS {
        let mut w = World::new(15);
        let low = step(dir, 0, 0);
        let [x, y, z] = low;
        let high = step(dir, 1, 0);
        for rail in RAILS {
            place(&mut w, low, rail);
            place(&mut w, high, Rail);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            for connected in [true, false, true] {
                w.set(
                    high[0],
                    high[1],
                    high[2],
                    if connected { Rail } else { Air },
                );
                let mut fleet = Fleet::default();
                fleet
                    .launch(&mut w, VehicleKind::Cart, low, [1., 0., 0.])
                    .unwrap();
                let at = fleet.views().next().unwrap().at;
                let expected = if connected { 0.5 } else { 0. };
                assert!(
                    (at[1] - (y as f32 + 0.14 + expected)).abs() < 0.001,
                    "{rail:?} {dir:?} {at:?}"
                );
                for t in [0.125, 0.5, 0.875] {
                    let eye = [
                        x as f32 + 0.5 + (t - 0.5) * dir[0] as f32,
                        y as f32 + 2.,
                        z as f32 + 0.5 + (t - 0.5) * dir[1] as f32,
                    ];
                    let d = player::surface_distance(&mut w, low, eye, [0., -1., 0.]).unwrap();
                    let height = if connected { t } else { 0. };
                    assert!(
                        (2. - d - height - 0.125).abs() < 0.001,
                        "{dir:?} {rail:?} {t} {d}"
                    );
                }
                assert_eq!(
                    player::selection_bounds(&mut w, low).unwrap().max[1],
                    if connected { 18 } else { 2 }
                );
            }
        }
    }
}

#[test]
fn furnace_cart_keeps_contact_on_both_sides_of_a_bend_above_a_step() {
    for dir in DIRS {
        let [x, z] = dir;
        for rail in RAILS {
            for reverse in [false, true] {
                let mut w = World::new(52);
                let a = step(dir, -1, 0);
                let b = step(dir, 1, 2);
                for p in [a, step(dir, 1, 0), step(dir, 1, 1), b] {
                    place(&mut w, p, Rail);
                }
                place(&mut w, step(dir, 0, 0), rail);
                let (start, finish, [dx, dz]) = if reverse {
                    (b, a, [z, -x])
                } else {
                    (a, b, dir)
                };
                let look = [dx as f32, 0., dz as f32];
                let mut fleet = Fleet::default();
                let mut m = Machines::default();
                let id = fleet
                    .launch(&mut w, VehicleKind::FurnaceCart, start, look)
                    .unwrap();
                assert!(fleet.fuel(id, look));
                let mut at = fleet.views().next().unwrap().at;
                for tick in 1..=30 {
                    let y = at[1];
                    fleet.tick(&mut w, &mut m, &[at], tick);
                    at = fleet.views().next().unwrap().at;
                    assert!(
                        (at[1] - y).abs() <= 0.201,
                        "jump from {y} to {at:?} {dir:?} {rail:?} reverse {reverse}"
                    );
                    if tick == 5 {
                        fleet =
                            serde_json::from_slice(&serde_json::to_vec(&fleet).unwrap()).unwrap();
                    }
                }
                assert_eq!(
                    at.map(|v| v.floor() as i32),
                    finish,
                    "{dir:?} {rail:?} reverse {reverse}"
                );
            }
        }
    }
}

fn edit(w: &mut World, m: &mut Machines, p: Cell, b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [0., 0., 1.], [0, -1, 0]);
}

#[test]
fn traction_and_dust_follow_a_supported_step_and_stop_under_a_cap() {
    for dir in DIRS {
        for b in [PoweredRail, RedstoneWire] {
            for down in [false, true] {
                let mut w = World::new(141);
                let mut m = Machines::default();
                let low = step(dir, 0, 0);
                let high = step(dir, 1, 0);
                let (source, receiver, switch) = if down {
                    (high, low, step(dir, 2, 0))
                } else {
                    (low, high, step(dir, -1, 0))
                };
                for p in [low, high, switch] {
                    place(&mut w, p, if p == switch { Lever } else { b });
                    m.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
                }
                assert!(m.interact(&mut w, switch, 0));
                let cap = [low[0], low[1] + 1, low[2]];
                let floor = [high[0], high[1] - 1, high[2]];
                let mut t = 0;
                for (p, material, powered) in [
                    (cap, Air, true),
                    (cap, Stone, false),
                    (cap, Glass, b == RedstoneWire),
                    (cap, BlueStainedGlass, b == RedstoneWire),
                    (cap, Glowstone, b == RedstoneWire),
                    (cap, Air, true),
                    (floor, Glass, b == PoweredRail || !down),
                    (floor, RedStainedGlass, b == PoweredRail || !down),
                    (floor, Glowstone, b == PoweredRail || !down),
                    (floor, Stone, true),
                    (receiver, Air, false),
                    (receiver, b, true),
                ] {
                    edit(&mut w, &mut m, p, material);
                    for _ in 0..24 {
                        t += 1;
                        m.tick(&mut w, t);
                    }
                    assert_eq!(m.signal(source), 15);
                    assert_eq!(
                        m.signal(receiver),
                        if powered { 14 } else { 0 },
                        "{b:?} {dir:?} down {down} changed {p:?} to {material:?}"
                    );
                    if t == 48 {
                        m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
                    }
                }
                assert!(m.interact(&mut w, switch, t + 1));
                for n in 1..=24 {
                    m.tick(&mut w, t + n);
                }
                assert_eq!((m.signal(low), m.signal(high)), (0, 0));
            }
        }
    }
}

#[test]
fn detector_catches_a_cart_at_the_top_of_a_ramp() {
    for dir in DIRS {
        let mut w = World::new(27);
        let mut m = Machines::default();
        let p @ [x, y, z] = step(dir, 0, 0);
        place(&mut w, p, DetectorRail);
        m.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
        place(&mut w, step(dir, 1, 0), Rail);
        let at = [
            x as f32 + 0.5 + 0.4 * dir[0] as f32,
            y as f32 + 1.04,
            z as f32 + 0.5 + 0.4 * dir[1] as f32,
        ];
        m.press(&w, at, rustcraft_voxel::machines::PressureBody::Cart, 1);
        m.tick(&mut w, 1);
        assert_eq!(m.signal(p), 15, "{dir:?}");
    }
}

#[test]
fn parked_cart_holds_an_evicted_mine_ramp_until_release_or_a_terrain_edit() {
    // Dig into an existing east-west mineshaft. The upper rail and its
    // plank riser across the column seam have no entries in the save.
    let mut w = World::with_generator(7, rustcraft_voxel::Generator::Quarry);
    let low @ [x, y, z] = [4719, 38, 4735];
    let high = [x + 1, y + 1, z];
    let riser = [x + 1, y, z];
    assert_eq!(w.get(x + 1, y + 1, z), Rail);
    assert_eq!(w.get(x + 1, y, z), Planks);
    for dx in [-1, 0] {
        w.set(x + dx, y + 1, z, Air);
    }
    w.set(x, y - 1, z, Stone);
    let mut m = Machines::default();
    edit(&mut w, &mut m, low, DetectorRail);
    let mut fleet = Fleet::default();
    let east = [1., 0., 0.];
    let id = fleet
        .launch(&mut w, VehicleKind::FurnaceCart, low, east)
        .unwrap();
    assert!(fleet.fuel(id, east));
    let player = low.map(|v| v as f32);
    fleet.tick(&mut w, &mut m, &[player], 1);
    m.tick(&mut w, 1);
    assert_eq!(m.signal(low), 15);
    let at = fleet.views().next().unwrap().at;
    assert!(at[1] > y as f32 + 0.8);
    let state = serde_json::to_vec(&(m, fleet)).unwrap();
    let mut terrain = Vec::new();
    w.snapshot().write_to(&mut terrain).unwrap();

    for change in [
        None,
        Some((high, Air)),
        Some((riser, Air)),
        Some(([x, y + 1, z], Stone)),
    ] {
        let (mut m, mut fleet): (Machines, Fleet) = serde_json::from_slice(&state).unwrap();
        let mut w = World::from_bytes(&terrain).unwrap();
        assert_eq!(w.edited_block(high), None);
        assert_eq!(w.edited_block(riser), None);
        if let Some(([u, v, r], block)) = change {
            w.set(u, v, r, block);
            w.unload(rustcraft_voxel::ChunkPos::at(u, r));
        }
        let release = if change.is_some() { 21 } else { 41 };
        for tick in 2..=41 {
            if tick == 22 {
                assert!(!fleet.break_vehicle(id).is_empty());
            }
            fleet.tick(&mut w, &mut m, &[], tick);
            m.tick(&mut w, tick);
            assert_eq!(m.signal(low) != 0, tick < release, "{change:?} at {tick}");
            if tick < release {
                assert_eq!(w.loaded_count(), 0);
            }
        }
    }
}

#[test]
fn real_placement_requires_support_and_detaches_only_the_lost_end() {
    use rustcraft_survival::{
        Stack,
        life::{Aim, Body, Command, Explorer, Life},
    };
    for dir in DIRS {
        for (b, id) in [
            (Rail, 66),
            (PoweredRail, 27),
            (DetectorRail, 28),
            (RedstoneWire, 331),
        ] {
            for high_first in [false, true] {
                let mut w = World::new(35);
                let mut life = Life::default();
                let mut player = Explorer::default();
                let low = step(dir, 0, 0);
                let high = step(dir, 1, 0);
                let mut set = |w: &mut World, life: &mut Life, p: Cell, base: Block| {
                    let floor = [p[0], p[1] - 1, p[2]];
                    w.set(p[0], p[1], p[2], Air);
                    w.set(p[0], p[1] - 1, p[2], base);
                    player.pack.items.belt[0] = Some(Stack::one(id));
                    let aim = Aim {
                        feet: [low[0] as f32 + 2.5, 115., low[2] as f32 + 2.5],
                        slot: 0,
                        direction: [0., -1., 0.],
                        hit: Some((floor, p)),
                        can_place: true,
                    };
                    let changed = life
                        .act(w, &mut player, aim, false, Some(Command::Use))
                        .changed;
                    assert_eq!(changed.is_some(), player.pack.items.belt[0].is_none());
                    changed
                };
                assert_eq!(set(&mut w, &mut life, high, Slab), None);
                let order = if high_first { [high, low] } else { [low, high] };
                for p in order {
                    assert_eq!(set(&mut w, &mut life, p, Stone), Some(p));
                    assert_eq!(w.get(p[0], p[1], p[2]).launch_id(), b.launch_id());
                }
                assert!(player::selection_bounds(&mut w, low).unwrap().max[1] >= 16);
                assert!(life.change(&mut w, [high[0], high[1] - 1, high[2]], Air));
                for _ in 0..3 {
                    // Environment work is scheduled around active players.
                    life.tick(&mut w, &[[low[0] as f32 + 2.5, 115., low[2] as f32 + 2.5]]);
                }
                assert_eq!(w.get(high[0], high[1], high[2]), Air);
                let left = w.get(low[0], low[1], low[2]);
                assert_eq!(left.launch_id(), b.launch_id());
                if b != RedstoneWire {
                    let path = rustcraft_voxel::vehicles::RailPath::in_world(&mut w, low).unwrap();
                    assert_eq!(path.rise(), None);
                    assert_eq!(path.along_x(), dir[0] != 0);
                    assert!(!left.rail_powered() && !left.is_waterlogged());
                }
                assert!(player::selection_bounds(&mut w, low).unwrap().max[1] < 16);
                let drops: Vec<_> = life
                    .entities
                    .iter()
                    .filter_map(|e| {
                        if let Body::Drop(s) = e.body {
                            Some(s)
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(drops, [Stack::one(id)]);
                assert_eq!(set(&mut w, &mut life, high, Stone), Some(high));
                assert!(player::selection_bounds(&mut w, low).unwrap().max[1] >= 16);
            }
        }
    }
}

#[test]
fn looking_uphill_selects_the_rail_top_and_the_climbing_strand() {
    for dir @ [dx, dz] in DIRS {
        let mut w = World::new(32);
        let low @ [x, y, z] = step(dir, 0, 0);
        let mut player = player::Player::new(32);
        player.feet = [(x - dx) as f32 + 0.5, (y - 1) as f32, (z - dz) as f32 + 0.5];
        player.yaw = (dx as f32).atan2(-dz as f32);
        for b in [Rail, RedstoneWire] {
            place(&mut w, low, b);
            place(&mut w, step(dir, 1, 0), b);
            for pitch in [0., 0.1] {
                player.pitch = pitch;
                let hit = player.target(&mut w).unwrap();
                assert_eq!(hit.cell.to_array(), low);
                // A ray aimed slightly up is still entering the *top*
                // of a steeper slope. A vertical strand faces the camera.
                let expected = if b == Rail {
                    [x, y + 1, z]
                } else {
                    [x - dx, y, z - dz]
                };
                assert_eq!(hit.previous.to_array(), expected, "{b:?} {dir:?} {pitch}");
            }
        }
    }
}

#[test]
fn competing_slopes_choose_one_high_edge_and_respect_straight_only_tracks() {
    use rustcraft_voxel::vehicles::RailPath;
    let low = [0, 115, 0];
    let order = [[-1, 0], [1, 0], [0, 1], [0, -1]];
    for b in RAILS {
        let mut w = World::new(18);
        place(&mut w, low, b);
        for [dx, dz] in order.into_iter().rev() {
            place(&mut w, [dx, 116, dz], Rail);
        }
        for dir @ [dx, dz] in order {
            let path = RailPath::in_world(&mut w, low).unwrap();
            assert_eq!(path.rise(), Some(dir), "{b:?}");
            assert!(path.bend.is_none());
            w.set(dx, 116, dz, Air);
        }
        // A powered or detector rail at the top will choose its east-west
        // line over the north approach. Only a normal rail can bend here.
        place(&mut w, [0, 116, 1], b);
        place(&mut w, [1, 116, 1], Rail);
        let high = RailPath::in_world(&mut w, [0, 116, 1]).unwrap();
        assert_eq!(high.bend.is_some(), b == Rail);
        assert_eq!(high.along_x(), b != Rail);
        let path = RailPath::in_world(&mut w, low).unwrap();
        assert_eq!(path.rise(), (b == Rail).then_some([0, 1]));
    }
}
