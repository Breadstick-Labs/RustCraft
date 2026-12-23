//! The portable finish, power indicator and latched light have separate lifetimes.
use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative,
    environment::{Environment, Weather},
    harvest, item,
    life::{Aim, Body, Command, Explorer, FieldAction, Life},
    placement,
};
use rustcraft_voxel::{
    Block, CopperBulb, CopperSound, World, lighting,
    machines::{Cell, DeviceSound, Instrument, Machines},
    maps::{Atlas, ink},
    shape,
};

fn stack(finish: u8) -> Stack {
    Stack::one(4163 + u16::from(finish))
}

fn pose(finish: u8, lit: bool, powered: bool) -> Block {
    CopperBulb {
        finish,
        lit,
        powered,
    }
    .block()
    .unwrap()
}

#[test]
fn portable_bulbs_have_one_key_each_and_four_distinct_terrain_states() {
    let mut seen = std::collections::BTreeSet::new();
    let mut world = World::new(113);
    let (mut atlas, mut map) = (Atlas::default(), 0);
    for f in 0..8 {
        let s = stack(f);
        let stage = (f % 4) as usize;
        let prefix = ["", "exposed_", "weathered_", "oxidized_"][stage];
        let wax = if f < 4 { "" } else { "waxed_" };
        let key = format!("{wax}{prefix}copper_bulb");
        let def = item(s.id).unwrap();
        assert_eq!(def.block_key, Some(key.as_str()));
        assert_eq!(def.item_key, def.block_key);
        let mut slots = creative::PALETTE
            .iter()
            .enumerate()
            .filter(|&(_, pair)| *pair == (s.id, 0));
        let slot = slots.next().unwrap().0;
        assert!(slots.next().is_none());
        assert_eq!(creative::key(slot), Some(key.as_str()));
        assert_eq!(
            ItemSet::Current.palette(slot),
            Some(Stack { count: 64, ..s })
        );
        assert_eq!(ItemSet::Chest.palette(slot), None);
        assert_eq!(placement::block(s), Some(pose(f, false, false)));
        assert_eq!(
            serde_json::from_value::<Stack>(serde_json::to_value(s).unwrap()).unwrap(),
            s
        );
        for meta in [1, 2, 3, u64::MAX] {
            let bad = Stack { meta, ..s };
            assert!(!bad.valid());
            assert_eq!(placement::block(bad), None);
        }
        for lit in [false, true] {
            for powered in [false, true] {
                let b = pose(f, lit, powered);
                let bulb = b.copper_bulb().unwrap();
                assert_eq!(
                    bulb,
                    CopperBulb {
                        finish: f,
                        lit,
                        powered
                    }
                );
                assert!(seen.insert(b.state_id()));
                assert_eq!(Block::from_state_id(b.state_id()), Some(b));
                assert_eq!(placement::pick(b), Some(s));
                assert_eq!(b.emission(), if lit { [15, 12, 8, 4][stage] } else { 0 });
                assert_eq!(bulb.comparator_output(), if lit { 15 } else { 0 });
                assert!(shape::at(b, [Block::Air; 4], true).full());
                assert_eq!(lighting::opacity(b), 15);
                assert_eq!(Instrument::above(b), Instrument::Harp);
                let c = b.copper().unwrap();
                assert_eq!(
                    (c.hardness, c.resistance, c.pick_level, c.sound),
                    (300, 6, 2, CopperSound::Bulb)
                );
                assert_eq!(
                    b.patina(),
                    Block::from_item(219, u64::from(f)).unwrap().patina()
                );
                assert_eq!(b.ticks_randomly(), f < 3);
                let mut m = Machines::default();
                m.landing(1, P, b);
                let sound = m.audible_devices(1, FEET).next().unwrap().sound;
                assert_eq!(sound, DeviceSound::CopperFall(CopperSound::Bulb));
                assert!(sound.requires_block_palette() && sound.legacy().is_none());
                world.set(4, 118, 4, b);
                let view = atlas.survey(&world, &mut map, [4, 4]);
                let palette = [
                    [216, 127, 51],
                    [135, 107, 98],
                    [58, 142, 140],
                    [22, 126, 134],
                ];
                assert_eq!(ink(view[view.len() / 2]), Some(palette[stage]));
            }
        }
    }
    assert_eq!(seen.len(), 32);
    assert_eq!(
        CopperBulb {
            finish: 8,
            lit: false,
            powered: false
        }
        .block(),
        None
    );
}

#[test]
fn three_matching_blocks_a_blaze_rod_and_dust_make_four_matching_bulbs() {
    for f in 0..8 {
        let mut grid = CraftGrid::default();
        for i in [1, 3, 5] {
            grid.slots[i] = Some(Stack {
                meta: u64::from(f),
                ..Stack::one(219)
            });
        }
        grid.slots[4] = Some(Stack::one(369));
        grid.slots[7] = Some(Stack::one(331));
        assert_eq!(grid.result(false), None);
        for wrong in [1, 4] {
            let mut mixed = grid.clone();
            mixed.slots[5].as_mut().unwrap().meta ^= wrong;
            assert_eq!(mixed.result(true), None);
        }
        let mut inventory = Inventory::default();
        let out = Stack {
            count: 4,
            ..stack(f)
        };
        assert_eq!(grid.collect(true, &mut inventory), Some(out));
        assert_eq!(inventory.belt[0], Some(out));
        assert_eq!(grid.slots, [None; 9]);
        grid.slots[0] = Some(stack(f));
        grid.slots[1] = Some(Stack::one(603));
        assert_eq!(grid.result(false), (f < 4).then(|| stack(f + 4)));
    }
}

const P: Cell = [16, 120, 0];
const LEVER: Cell = [15, 120, 0];
const FEET: [f32; 3] = [16.5, 119., 2.5];

#[test]
fn two_pulses_across_a_seam_survive_a_reload_at_every_edge_without_conducting() {
    for f in 0..8 {
        let mut w = World::new(18);
        let mut m = Machines::default();
        for (p, b) in [
            (LEVER, Block::Lever),
            (P, pose(f, false, false)),
            ([17, 120, 0], Block::Tideglass),
        ] {
            w.set(p[0], p[1], p[2], b);
            m.edit(&mut w, p, [1., 0., 0.], [1, 0, 0]);
        }
        for (tick, lit, powered) in [
            (1, true, true),
            (3, true, false),
            (5, false, true),
            (7, false, false),
        ] {
            assert!(m.interact(&mut w, LEVER, tick));
            m.tick(&mut w, tick);
            let expected = pose(f, lit, powered);
            assert_eq!(w.get(16, 120, 0), expected);
            assert!(m.take_changes().any(|p| p == P));
            assert_eq!(m.signal([17, 120, 0]), 0);
            assert_eq!(
                w.light_at([16, 121, 0], 0),
                expected.emission().saturating_sub(1)
            );
            let sounds: Vec<_> = m
                .audible_devices(tick, FEET)
                .filter(|e| e.at == P && e.tick == tick)
                .collect();
            assert_eq!(sounds.len(), usize::from(powered));
            if powered {
                let event = sounds[0];
                assert_eq!(event.sound, DeviceSound::CopperBulb(lit));
                assert_eq!(event.radius(), 6.);
                assert_eq!(event.sound.pitch(0), if lit { 1. } else { 0.75 });
                assert!(event.sound.requires_block_palette() && event.sound.legacy().is_none());
            }
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
            assert_eq!(w.get(16, 120, 0), expected);
            m.neighbor_change(P);
            m.tick(&mut w, tick + 1);
            assert_eq!(w.get(16, 120, 0), expected);
            assert!(
                !m.audible_devices(tick + 1, FEET)
                    .any(|e| e.at == P && e.tick > tick)
            );
        }
    }
}

fn aim(hit: Cell, adjacent: Cell) -> Aim {
    Aim {
        feet: FEET,
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    }
}

#[test]
fn wax_scrape_and_weather_change_only_the_finish() {
    let mut w = World::new(57);
    let mut struck = World::new(7);
    for f in 0..8 {
        for lit in [false, true] {
            for powered in [false, true] {
                let b = pose(f, lit, powered);
                w.set(15, 114, -1, b);
                Environment::default().tick(&mut w, 4502, &[[15.5, 114., -0.5]]);
                assert_eq!(
                    w.get(15, 114, -1),
                    pose(if f < 3 { f + 1 } else { f }, lit, powered)
                );
                struck.set(0, 120, 0, b);
                struck.set(0, 121, 0, Block::Air);
                let mut storm = Environment::default();
                storm.tick(&mut struck, 0, &[]);
                storm.weather = Weather::Thunder;
                storm.tick(&mut struck, 7, &[[32.5, 121., 32.5]]);
                assert_eq!(storm.lightning.unwrap().at, [0, 121, 0]);
                assert_eq!(
                    struck.get(0, 120, 0),
                    pose(if f < 4 { 0 } else { f }, lit, powered)
                );
                for (tool, action, next) in [
                    (603, FieldAction::Wax, f | 4),
                    if f >= 4 {
                        (258, FieldAction::RemoveWax, f - 4)
                    } else {
                        (258, FieldAction::Scrape, f.saturating_sub(1))
                    },
                ] {
                    w.set(16, 120, 0, b);
                    let mut a = Explorer::default();
                    let mut life = Life::default();
                    a.pack.items.belt[0] = Some(Stack::one(tool));
                    for set in [ItemSet::Chest, ItemSet::Current] {
                        a.item_set = set;
                        let out =
                            life.act(&mut w, &mut a, aim(P, LEVER), false, Some(Command::Use));
                        let changed = set == ItemSet::Current && f != next;
                        assert_eq!(out.field_action, changed.then_some(action));
                        assert_eq!(
                            w.get(16, 120, 0),
                            if changed { pose(next, lit, powered) } else { b }
                        );
                        if tool == 603 {
                            assert_eq!(a.pack.items.belt[0], (!changed).then_some(Stack::one(603)));
                        } else {
                            assert_eq!(a.pack.items.belt[0].unwrap().damage(), u16::from(changed));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn stone_pick_recovers_only_the_finish_of_a_powered_lamp() {
    let mut w = World::new(18);
    for f in 0..8 {
        let s = stack(f);
        for (tool, ticks, drops) in [
            (0, 300, false),
            (270, 150, false),
            (285, 26, false),
            (274, 23, true),
            (257, 15, true),
            (278, 12, true),
        ] {
            let h = harvest(s.id, tool, false, true).unwrap();
            assert_eq!((h.ticks, h.drop), (ticks, drops.then_some(s)), "{tool}");
        }
        let mut life = Life::default();
        let mut a = Explorer::default();
        w.set(16, 119, 0, Block::Stone);
        w.set(16, 120, 0, Block::Air);
        a.pack.items.belt[0] = Some(s);
        let place = aim([16, 119, 0], P);
        a.item_set = ItemSet::Chest;
        assert_eq!(
            life.act(&mut w, &mut a, place, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(a.pack.items.belt[0], Some(s));
        a.item_set = ItemSet::Current;
        let mut blocked = place;
        blocked.feet = [16.5, 120., 0.5];
        assert_eq!(
            life.act(&mut w, &mut a, blocked, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(a.pack.items.belt[0], Some(s));
        assert_eq!(
            life.act(&mut w, &mut a, place, false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(w.get(16, 120, 0), pose(f, false, false));
        w.set(15, 120, 0, Block::Lever);
        life.machines.edit(&mut w, LEVER, [1., 0., 0.], [1, 0, 0]);
        assert!(life.machines.interact(&mut w, LEVER, 1));
        life.machines.tick(&mut w, 1);
        assert_eq!(w.get(16, 120, 0), pose(f, true, true));
        a.pack.items.belt[0] = Some(Stack::one(274));
        a.item_set = ItemSet::Chest;
        for _ in 0..23 {
            assert_eq!(
                life.act(&mut w, &mut a, aim(P, LEVER), true, None).changed,
                None
            );
        }
        assert_eq!(w.get(16, 120, 0), pose(f, true, true));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(274)));
        a.item_set = ItemSet::Current;
        for tick in 1..=23 {
            assert_eq!(
                life.act(&mut w, &mut a, aim(P, LEVER), true, None).changed,
                (tick == 23).then_some(P)
            );
        }
        assert_eq!(w.get(16, 120, 0), Block::Air);
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect();
        // The attached lever loses its support and drops too.
        assert_eq!(drops.len(), 2);
        assert!(drops.contains(&Stack::one(69)) && drops.contains(&s));
    }
}

#[test]
fn a_new_control_adopts_a_lit_bulb_already_in_the_terrain() {
    let mut w = World::new(38);
    for f in 4..8 {
        let mut life = Life::default();
        w.set(16, 120, 0, pose(f, true, false));
        w.set(15, 120, 0, Block::Lever);
        life.machines.edit(&mut w, LEVER, [1., 0., 0.], [1, 0, 0]);
        assert!(life.machines.interact(&mut w, LEVER, 1));
        life.machines.tick(&mut w, 1);
        assert_eq!(w.get(16, 120, 0), pose(f, false, true));
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(258));
        let out = life.act(&mut w, &mut a, aim(P, LEVER), false, Some(Command::Use));
        assert_eq!(out.field_action, Some(FieldAction::RemoveWax));
        life.machines.neighbor_change(P);
        life.machines.tick(&mut w, 2);
        assert_eq!(w.get(16, 120, 0), pose(f - 4, false, true));
        assert!(life.machines.interact(&mut w, LEVER, 3));
        life.machines.tick(&mut w, 3);
        assert_eq!(w.get(16, 120, 0), pose(f - 4, false, false));
        assert!(life.machines.interact(&mut w, LEVER, 4));
        life.machines.tick(&mut w, 4);
        assert_eq!(w.get(16, 120, 0), pose(f - 4, true, true));
    }
}

#[test]
fn placement_under_power_toggles_once_through_overlapping_inputs() {
    let mut w = World::new(33);
    let mut m = Machines::default();
    let other = [17, 120, 0];
    for p in [LEVER, other] {
        w.set(p[0], 119, 0, Block::Stone);
        w.set(p[0], 120, 0, Block::Lever);
        m.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(m.interact(&mut w, LEVER, 1));
    m.tick(&mut w, 1);
    w.set(16, 120, 0, Block::CopperBulb);
    m.edit(&mut w, P, [1., 0., 0.], [0, -1, 0]);
    m.tick(&mut w, 2);
    assert_eq!(w.get(16, 120, 0), Block::LitPoweredCopperBulb);
    for (tick, p) in [(3, other), (4, LEVER), (5, other)] {
        assert!(m.interact(&mut w, p, tick));
        m.tick(&mut w, tick);
        assert_eq!(w.get(16, 120, 0), pose(0, true, tick < 5));
    }
}
