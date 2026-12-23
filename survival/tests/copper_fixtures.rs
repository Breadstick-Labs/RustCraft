//! Copper fixtures keep finish, opening, hinge, observed power and source separate.
use rustcraft_survival::{Stack, creative, placement};
use rustcraft_voxel::Block;

fn item(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}
fn place(id: u16, meta: u64) -> Block {
    let b = placement::block(item(id, meta)).expect("copper fixture should be placeable");
    assert_eq!((b.launch_id(), b.variant()), (id, meta as u8));
    b
}

#[test]
fn door_and_hatch_items_follow_the_older_palette_without_sharing_a_slot() {
    assert_eq!(creative::PALETTE[228], (371, 0));
    assert_eq!(creative::PALETTE[229], (372, 0));
    let prior = Block::WetWaxedOxidizedCopperGrate;
    assert_eq!(prior.state_id(), 6260);
    for id in [228, 229] {
        for m in 0..8 {
            let b = place(id, m);
            let s = item(id, m);
            assert_eq!(placement::pick(b), Some(s));
            assert!(s.valid());
            assert_eq!(
                creative::PALETTE
                    .iter()
                    .filter(|&&(i, n)| i == id && u64::from(n) == m)
                    .count(),
                1
            );
            let saved = serde_json::to_value(s).unwrap();
            assert_eq!(saved["meta"]["material"], m);
            assert_eq!(serde_json::from_value::<Stack>(saved).unwrap(), s);
            assert_eq!(b.patina(), Block::from_item(219, m).unwrap().patina());
            assert_eq!(b.fixture_side(), Some([0, 0, -1]));
            assert!(
                !b.is_open_door()
                    && !b.is_upper_door()
                    && !b.is_open_trapdoor()
                    && !b.is_upper_hatch()
            );
            assert!(!b.is_waterlogged());
        }
        for wrong in [8, 15, 16, 256, u64::MAX] {
            assert!(placement::block(item(id, wrong)).is_none());
            assert!(!item(id, wrong).valid());
        }
    }
}

#[test]
fn door_half_points_back_to_its_exact_partner_on_both_hinges() {
    let foot = [-16, 96, 15];
    for m in 0..8 {
        let original = place(228, m);
        assert!(original.left_hinge());
        assert!(!original.can_waterlog());
        for left in [true, false] {
            let b = original.with_hinge(left);
            let (p, top) = b.door_partner(foot).unwrap();
            assert_eq!(p, [-16, 97, 15]);
            assert!(top.is_upper_door());
            assert_eq!(top.left_hinge(), left);
            assert_eq!(top.variant(), m as u8);
            assert_eq!(top.door_partner(p), Some((foot, b)));
            assert_eq!(placement::pick(top), Some(item(228, m)));
            assert_eq!(top.with_waterlogged(true), top);
        }
    }
}

#[test]
fn upper_and_lower_hatches_retain_the_same_finish_through_water_changes() {
    for m in 0..8 {
        let original = place(229, m);
        assert!(original.can_waterlog());
        for upper in [false, true] {
            let b = original.upper_hatch(upper);
            assert_eq!(b.is_upper_hatch(), upper);
            assert_eq!(b.door_partner([16, 90, -16]), None);
            let wet = b.with_waterlogged(true);
            assert!(wet.is_waterlogged());
            assert_eq!(wet.with_waterlogged(false), b);
            assert_eq!(wet.hatch_side(), Some([0, 0, -1]));
            assert_eq!(placement::pick(wet), Some(item(229, m)));
        }
    }
}

use rustcraft_survival::{CraftGrid, Inventory, ItemSet};
use rustcraft_voxel::{
    CopperFixture, World,
    machines::{Cell, DeviceSound, Machines},
    shape,
};
#[test]
fn all_panels_match_their_geometry_and_survive_edits_and_save() {
    let mut w = World::new(507);
    let mut names = std::collections::BTreeSet::new();
    for bits in 0..1024u16 {
        let b = Block::from_state_id(6261 + bits).unwrap();
        let f = b.copper_fixture().unwrap();
        assert!(names.insert(format!("{b:?}")));
        assert_eq!(f.block(), Some(b));
        assert_eq!(
            (f.hatch, f.finish, f.turn, f.upper, f.open),
            (
                bits >= 512,
                (bits % 8) as u8,
                (bits / 32 % 4) as u8,
                bits & 16 != 0,
                bits & 8 != 0
            )
        );
        assert_eq!(
            (f.powered, f.right, f.wet),
            if f.hatch {
                (bits & 128 != 0, false, bits & 256 != 0)
            } else {
                (bits & 256 != 0, bits & 128 != 0, false)
            }
        );
        assert_eq!(b.is_waterlogged(), f.wet);
        assert_eq!(b.is_upper_hatch(), f.upper && f.hatch);
        assert_eq!(b.is_upper_door(), f.upper && !f.hatch);
        let s = item(if f.hatch { 229 } else { 228 }, u64::from(f.finish));
        assert_eq!(placement::pick(b), Some(s));
        assert!(
            ItemSet::Current.allows(s)
                && !ItemSet::GlowSquid.allows(s)
                && !ItemSet::Coral.allows(s)
        );
        assert!(CopperFixture { finish: 8, ..f }.block().is_none());
        assert!(CopperFixture { turn: 4, ..f }.block().is_none());
        assert!(
            CopperFixture {
                right: f.hatch,
                wet: !f.hatch,
                ..f
            }
            .block()
            .is_none()
        );
        for grade in 0..8 {
            let patina = Block::from_item(219, grade).unwrap().patina().unwrap();
            assert_eq!(
                b.with_patina(patina),
                CopperFixture {
                    finish: grade as u8,
                    ..f
                }
                .block()
            );
        }
        let oak = b.copper_as_oak().unwrap();
        assert_eq!(b.fixture_side(), oak.fixture_side());
        for collision in [true, false] {
            let geo = shape::at(b, [Block::Air; 4], collision);
            assert_eq!(
                geo.parts(),
                shape::at(oak, [Block::Air; 4], collision).parts(),
                "{b:?} {oak:?}"
            );
            assert_eq!(geo.parts().len(), 1);
            let panel = geo.parts()[0];
            let mut dims = [0; 3];
            for (axis, dim) in dims.iter_mut().enumerate() {
                *dim = panel.max[axis] - panel.min[axis];
            }
            dims.sort();
            assert_eq!(dims, [3, 16, 16], "{b:?}");
        }
        let n = i32::from(bits);
        w.set(n % 32 - 16, 119, n / 32 - 16, b);
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    for n in 0..1024 {
        assert_eq!(
            loaded.get(n % 32 - 16, 119, n / 32 - 16).state_id(),
            6261 + n as u16
        );
    }
}
#[test]
fn six_ingots_vertically_make_three_doors_and_a_square_makes_one_hatch() {
    for (height, id, count) in [(2, 229, 1), (3, 228, 3)] {
        for x in 0..=1 {
            for y in 0..=3 - height {
                let mut g = CraftGrid::default();
                for dy in 0..height {
                    for dx in 0..2 {
                        g.slots[(y + dy) * 3 + x + dx] = Some(Stack::one(605));
                    }
                }
                let mut out = item(id, 0);
                out.count = count;
                assert_eq!(g.result(true), Some(out));
                assert_eq!(
                    g.result(false),
                    (height == 2 && x == 0 && y == 0).then_some(out)
                );
                for n in 0..9 {
                    if g.slots[n].is_some() {
                        g.slots[n] = Some(Stack::one(265));
                        assert_ne!(g.result(true), Some(out));
                        g.slots[n] = Some(Stack::one(605));
                    }
                }
                assert_eq!(g.collect(true, &mut Inventory::default()), Some(out));
                assert_eq!(g.slots, [None; 9]);
            }
        }
        for i in 0..9 {
            for j in 0..9 {
                if i == j {
                    continue;
                }
                for m in 0..8 {
                    let mut g = CraftGrid::default();
                    g.slots[i] = Some(item(id, m));
                    g.slots[j] = Some(Stack::one(603));
                    assert_eq!(g.result(true), (m < 4).then_some(item(id, m + 4)));
                }
            }
        }
    }
}

fn register(w: &mut World, m: &mut Machines, p: Cell, b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}
fn assert_panel(w: &mut World, p: Cell, pose: CopperFixture) {
    let b = pose.block().unwrap();
    assert_eq!(w.get(p[0], p[1], p[2]), b);
    if let Some((q, top)) = b.door_partner(p) {
        assert_eq!(w.get(q[0], q[1], q[2]), top);
    }
}
fn swing(m: &Machines, t: u64, p: Cell) -> Vec<DeviceSound> {
    m.audible_devices(t, p.map(|x| x as f32 + 0.5))
        .filter(|e| e.at == p && e.tick == t)
        .map(|e| e.sound)
        .collect()
}
#[test]
fn power_only_and_hand_only_transitions_keep_their_own_state_and_sound() {
    let mut w = World::new(18);
    let mut count = 0;
    for bits in 0..1024u16 {
        let block = Block::from_state_id(6261 + bits).unwrap();
        let mut f = block.copper_fixture().unwrap();
        if f.open || f.powered || !f.hatch && f.upper {
            continue;
        }
        let p = [if count % 2 == 0 { -17 } else { 15 }, 119, 0];
        let upper = [p[0], 120, 0];
        let lever = [p[0] + 1, if f.hatch || f.right { 119 } else { 120 }, 0];
        let target = if f.hatch || f.right { p } else { upper };
        let mut m = Machines::default();
        w.set(p[0], 120, 0, Block::Air);
        w.set(lever[0], 119, 0, Block::Air);
        w.set(lever[0], 120, 0, Block::Air);
        register(&mut w, &mut m, p, block);
        register(&mut w, &mut m, lever, Block::Lever);
        assert_panel(&mut w, p, f);
        m.tick(&mut w, 0);
        let event = |open| DeviceSound::CopperHinge {
            hatch: f.hatch,
            open,
        };
        assert!(m.interact(&mut w, target, 1));
        f.open = true;
        assert_panel(&mut w, p, f);
        assert_eq!(swing(&m, 1, p), [event(true)]);
        assert!(m.interact(&mut w, lever, 2));
        m.tick(&mut w, 2);
        f.powered = true;
        assert_panel(&mut w, p, f);
        assert!(swing(&m, 2, p).is_empty());
        assert!(m.interact(&mut w, target, 3));
        f.open = false;
        assert_panel(&mut w, p, f);
        assert_eq!(swing(&m, 3, p), [event(false)]);
        m.neighbor_change(p);
        m.tick(&mut w, 4);
        assert_panel(&mut w, p, f);
        assert_eq!(m.signal(p), 15);
        assert!(m.interact(&mut w, lever, 5));
        m.tick(&mut w, 5);
        f.powered = false;
        assert_panel(&mut w, p, f);
        assert!(swing(&m, 5, p).is_empty());
        assert!(m.interact(&mut w, lever, 6));
        m.tick(&mut w, 6);
        f.powered = true;
        f.open = true;
        assert_panel(&mut w, p, f);
        assert_eq!(swing(&m, 6, p), [event(true)]);
        assert!(m.interact(&mut w, lever, 7));
        m.tick(&mut w, 7);
        f.powered = false;
        f.open = false;
        assert_panel(&mut w, p, f);
        assert_eq!(swing(&m, 7, p), [event(false)]);
        count += 1;
    }
    assert_eq!(count, 192);
}

use rustcraft_survival::{
    life::{Aim, Command, Explorer, FieldAction, Life},
    progress::Mode,
};
use rustcraft_voxel::player::Player;

#[test]
fn wax_and_scrape_require_a_crouch_and_keep_both_halves_in_step() {
    let mut w = World::new(857);
    for change_top in [false, true] {
        for hatch in [false, true] {
            for mode in [Mode::Survival, Mode::Creative] {
                let p = [-16, 116, -1];
                let hit = if change_top && !hatch {
                    [-16, 117, -1]
                } else {
                    p
                };
                let mut actor = Player::new(857);
                actor.relocate([-15.5, 116., 1.5]);
                let aim = Aim {
                    feet: actor.feet,
                    hit: Some((hit, [-16, hit[1], 0])),
                    slot: 0,
                    direction: [0., 0., -1.],
                    can_place: false,
                };
                let mut life = Life::default();
                let mut user = Explorer::default();
                user.mode = mode;
                let mut f = CopperFixture {
                    hatch,
                    finish: 3,
                    turn: 3,
                    upper: hatch && change_top,
                    open: false,
                    right: !hatch,
                    powered: true,
                    wet: hatch,
                };
                let start = f.block().unwrap();
                w.set(-16, 115, -1, Block::Stone);
                w.set(-16, 116, -1, start);
                w.set(
                    -16,
                    117,
                    -1,
                    start.door_partner(p).map_or(Block::Air, |v| v.1),
                );
                for id in [603, 271] {
                    let held = Stack::one(id);
                    user.pack.items.belt[0] = Some(held);
                    let out = life.act_from(
                        &mut w,
                        &mut user,
                        aim,
                        false,
                        Some(Command::Use),
                        Some(&actor),
                    );
                    assert!(out.field_action.is_none());
                    assert_eq!(user.pack.items.belt[0], Some(held));
                    f.open = !f.open;
                    assert_panel(&mut w, p, f);
                }
                actor.sneaking = true;
                let comb = Stack {
                    count: 2,
                    ..Stack::one(603)
                };
                user.pack.items.belt[0] = Some(comb);
                for first in [true, false] {
                    let out = life.act_from(
                        &mut w,
                        &mut user,
                        aim,
                        false,
                        Some(Command::Use),
                        Some(&actor),
                    );
                    assert_eq!(out.field_action, first.then_some(FieldAction::Wax));
                    assert_eq!(out.changed, first.then_some(hit));
                    assert_eq!(
                        user.pack.items.belt[0].unwrap().count,
                        if mode == Mode::Creative { 2 } else { 1 }
                    );
                    f.finish = 7;
                    assert_panel(&mut w, p, f);
                }
                user.pack.items.belt[0] = Some(Stack::one(271));
                for (j, grade) in [3, 2, 1, 0, 0].into_iter().enumerate() {
                    let out = life.act_from(
                        &mut w,
                        &mut user,
                        aim,
                        false,
                        Some(Command::Use),
                        Some(&actor),
                    );
                    let expected = match j {
                        0 => Some(FieldAction::RemoveWax),
                        4 => None,
                        _ => Some(FieldAction::Scrape),
                    };
                    assert_eq!(out.field_action, expected);
                    assert_eq!(out.changed, (j < 4).then_some(hit));
                    f.finish = grade;
                    assert_panel(&mut w, p, f);
                    let wear = if mode == Mode::Creative {
                        0
                    } else {
                        (j + 1).min(4) as u16
                    };
                    assert_eq!(user.pack.items.belt[0].unwrap().damage(), wear);
                }
                if hatch {
                    continue;
                }
                // A damaged pair must never rewrite an unrelated upper cell.
                for foreign in [
                    Block::Air,
                    Block::Stone,
                    Block::CopperDoor,
                    Block::UpperWoodDoor,
                    Block::UpperWaxedCopperDoor,
                ] {
                    w.set(-16, 117, -1, foreign);
                    user.pack.items.belt[0] = Some(comb);
                    let out = life.act_from(
                        &mut w,
                        &mut user,
                        Aim {
                            hit: Some((p, [-16, 116, 0])),
                            ..aim
                        },
                        false,
                        Some(Command::Use),
                        Some(&actor),
                    );
                    assert!(out.changed.is_none() && out.field_action.is_none());
                    assert_eq!(user.pack.items.belt[0], Some(comb));
                    assert_eq!(w.get(-16, 116, -1), f.block().unwrap());
                    assert_eq!(w.get(-16, 117, -1), foreign);
                }
            }
        }
    }
}

#[test]
fn piston_pulls_a_hatch_without_leaving_it_attached_to_the_old_circuit() {
    let mut w = World::new(8);
    for m in 0..8 {
        let mut machine = Machines::default();
        let p = [15, 117, -1];
        let q = [16, 117, -1];
        let control = [13, 117, -1];
        let panel = place(229, m).upper_hatch(true).facing([1., 0., 0.]);
        w.set(16, 117, -1, Block::Air);
        register(&mut w, &mut machine, p, panel);
        register(&mut w, &mut machine, [14, 117, -1], Block::StickyPiston);
        register(&mut w, &mut machine, control, Block::Lever);
        assert!(machine.interact(&mut w, control, 0));
        machine.tick(&mut w, 0);
        assert_eq!(w.get(15, 117, -1), Block::PistonHeadEast);
        assert_eq!(w.get(16, 117, -1), panel);
        assert!(!machine.interact(&mut w, p, 1));
        assert!(machine.interact(&mut w, q, 1));
        assert!(w.get(16, 117, -1).is_open_trapdoor());
        assert!(machine.interact(&mut w, control, 2));
        machine.tick(&mut w, 2);
        assert_eq!(w.get(16, 117, -1), Block::Air);
        assert_eq!(
            w.get(15, 117, -1),
            CopperFixture {
                open: true,
                ..panel.copper_fixture().unwrap()
            }
            .block()
            .unwrap()
        );
    }
}

#[test]
fn a_single_open_hatch_extends_only_the_ladder_on_its_own_wall() {
    use rustcraft_voxel::player::contact;
    let mut w = World::new(669);
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 229) {
        let d = b.hatch_side().unwrap();
        let aligned = Block::Ladder.attached(d).unwrap();
        for below in [
            aligned,
            Block::Ladder.attached(d.map(|n| -n)).unwrap(),
            b,
            Block::Air,
        ] {
            w.set(-1, 114, 15, below);
            w.set(-1, 115, 15, b);
            let observed = contact(&mut w, [-0.5, 115.25, 15.5]);
            assert_eq!(
                observed.climbing,
                b.is_open_trapdoor() && below == aligned,
                "{b:?} {below:?}"
            );
        }
    }
}

#[test]
fn persisted_manual_override_resets_only_on_the_next_power_change() {
    let mut w = World::new(201);
    let p = [15, 116, 0];
    let control = [16, 116, 0];
    for id in [228, 229] {
        for m in 0..8 {
            let mut machines = Machines::default();
            let panel = place(id, m).with_waterlogged(id == 229);
            w.set(15, 117, 0, Block::Air);
            register(&mut w, &mut machines, p, panel);
            register(&mut w, &mut machines, control, Block::Lever);
            assert!(machines.interact(&mut w, control, 1));
            machines.tick(&mut w, 1);
            assert!(machines.interact(&mut w, p, 2));
            let mut expected = panel.copper_fixture().unwrap();
            expected.powered = true;
            assert_panel(&mut w, p, expected);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            machines = serde_json::from_slice(&serde_json::to_vec(&machines).unwrap()).unwrap();
            machines.neighbor_change(p);
            machines.tick(&mut w, 3);
            assert_eq!(machines.signal(p), 15);
            assert_panel(&mut w, p, expected);
            assert!(swing(&machines, 3, p).is_empty());
            for tick in [4, 5] {
                assert!(machines.interact(&mut w, control, tick));
                machines.tick(&mut w, tick);
                expected.powered = tick == 5;
                expected.open = tick == 5;
                assert_panel(&mut w, p, expected);
                assert_eq!(swing(&machines, tick, p).len(), usize::from(tick == 5));
            }
        }
    }
}
#[test]
fn dispenser_waxes_exactly_one_pair_and_unsupported_door_drops_once() {
    use rustcraft_survival::life::Body;
    let mut w = World::new(65);
    let trigger = [14, 116, 0];
    let dispenser = [15, 116, 0];
    for side in [0, 1] {
        for finish in 0..4 {
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = false;
            let foot = [16, 116 - side, 0];
            let top = [16, foot[1] + 1, 0];
            for x in 14..16 {
                w.set(x, 115, 0, Block::Stone);
            }
            w.set(16, foot[1] - 1, 0, Block::Stone);
            w.set(16, top[1], 0, Block::Air);
            register(&mut w, &mut l.machines, trigger, Block::StoneButton);
            register(&mut w, &mut l.machines, dispenser, Block::Dispenser);
            register(&mut w, &mut l.machines, foot, place(228, finish));
            assert!(l.machines.load_dispenser(&mut w, dispenser, 603, 0, 64));
            assert!(l.machines.interact(&mut w, trigger, 0));
            for _ in 0..6 {
                l.tick(&mut w, &[[14.5, 116., 4.5]]);
            }
            let waxed = place(228, finish + 4);
            assert_panel(&mut w, foot, waxed.copper_fixture().unwrap());
            assert!(l.machines.stored_stacks().all(|s| s.0 != 603));
            assert!(
                !l.entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Drop(s)if s.id==603))
            );
            assert!(l.change(&mut w, [16, foot[1] - 1, 0], Block::Air));
            for _ in 0..4 {
                l.tick(&mut w, &[[14.5, 116., 4.5]]);
            }
            assert_eq!(w.get(16, foot[1], 0), Block::Air);
            assert_eq!(w.get(16, top[1], 0), Block::Air);
            let drops = l
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == 228 => Some(s),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(drops, [item(228, finish + 4)]);
            assert_eq!(l.machines.signal(foot), 0);
        }
    }
}

#[test]
fn orphaned_copper_panels_clear_without_erasing_replacements_or_dropping_twice() {
    use rustcraft_survival::life::Body;
    let mut w = World::new(65);
    let foot = [-16, 116, 15];
    let head = [-16, 117, 15];
    w.set(-16, 115, 15, Block::Stone);
    for finish in 0..8 {
        let lower = place(228, finish);
        let upper = lower.door_partner(foot).unwrap().1;
        let foreign = place(228, finish ^ 4).door_partner(foot).unwrap().1;
        for (target, replacement, expected) in [
            (head, Block::Air, [Block::Air, Block::Air]),
            (head, Block::Stone, [Block::Air, Block::Stone]),
            (foot, Block::Stone, [Block::Stone, Block::Air]),
            (head, foreign, [Block::Air, Block::Air]),
            (head, upper.with_hinge(false), [Block::Air, Block::Air]),
        ] {
            let mut life = Life::default();
            w.set(-16, 117, 15, Block::Air);
            register(&mut w, &mut life.machines, foot, lower);
            assert_eq!(w.get(-16, 117, 15), upper);
            assert!(life.change(&mut w, target, replacement));
            for _ in 0..3 {
                life.tick(&mut w, &[[-15.5, 116., 18.5]]);
                life.take_changes();
            }
            assert_eq!(
                [w.get(-16, 116, 15), w.get(-16, 117, 15)],
                expected,
                "{lower:?} replaced {target:?} with {replacement:?}"
            );
            assert!(
                !life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s.id == 228))
            );
        }
    }
}
