//! Access and behavior of deliberately hidden cells and granted building tools.
use rustcraft_survival::{
    ItemSet, Slot, Stack, creative, harvest, labels,
    life::{Aim, Command, Explorer, Life, Spread, Station},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, lighting, machines::Machines, player::Player, shape, water};

const CELL: [i32; 3] = [0, 110, 0];
fn aim(hit: [i32; 3]) -> Aim {
    Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some((hit, CELL)),
        can_place: true,
    }
}

fn light(level: u8) -> Stack {
    Stack {
        meta: u64::from(level) + 1,
        ..Stack::one(4390)
    }
}

#[test]
fn ordinary_inventory_never_mints_a_grant_and_bad_gifts_are_rejected() {
    assert!(creative::search("").all(|(_, s, _)| !(4389..=4393).contains(&s.id)));
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.station = Station::Pack;
    let mut life = Life::default();
    let mut w = World::new(64);
    actor.pack.items.belt[0] = None;
    for id in 4389..=4393 {
        life.act(
            &mut w,
            &mut actor,
            aim(CELL),
            false,
            Some(Command::CreativeSlot(id)),
        );
        assert!(actor.pack.items.belt[0].is_none());
        let s = Stack::one(id);
        let grant = id <= 4391;
        assert_eq!(s.valid(), grant);
        assert_eq!(ItemSet::Current.allows(s), grant);
        assert_eq!(placement::block(s).is_some(), grant);
        for tier in [ItemSet::Chest, ItemSet::Original] {
            assert!(!tier.allows(s));
        }
        for count in [0, 65, u8::MAX] {
            let malformed = Stack { count, ..s };
            assert!(!malformed.valid());
            assert!(placement::block(malformed).is_none());
        }
        for meta in [1, 15, 16, 17, 256, 1 << 32, u64::MAX] {
            let tagged = Stack { meta, ..s };
            let accepted = id == 4390 && meta <= 16;
            assert_eq!(tagged.valid(), accepted, "{tagged:?}");
            assert_eq!(placement::block(tagged).is_some(), accepted);
            assert_eq!(Block::from_item(id, meta).is_some(), accepted);
        }
        for mut spread in [
            Spread::CREATIVE_ONE,
            Spread::CREATIVE_FILL,
            Spread::CREATIVE_EVEN,
        ] {
            assert!(!spread.visit(Slot::Belt(0), s, None));
            assert!(spread.placement(Slot::Belt(0), s, None).is_none());
        }
    }
    assert!(
        Spread::CREATIVE_FILL
            .placement(Slot::Belt(0), Stack::one(1), None)
            .is_some()
    );
    assert!(
        Spread::default()
            .placement(Slot::Belt(0), Stack::one(4389), None)
            .is_some()
    );
}

#[test]
fn gifts_place_in_both_modes_and_only_a_creative_bucket_can_change_a_barrier() {
    let mut w = World::new(64);
    w.set(0, 109, 0, Block::Stone);
    for mode in [Mode::Creative, Mode::Survival] {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        for (gift, material) in [
            (Stack::one(4389), Block::Barrier),
            (Stack::one(4390), Block::Light),
            (light(4), Block::Light4),
            (Stack::one(4391), Block::StructureVoid),
        ] {
            w.set(0, 110, 0, Block::Air);
            actor.pack.items.belt[0] = Some(gift);
            let out = life.act(
                &mut w,
                &mut actor,
                aim([0, 109, 0]),
                false,
                Some(Command::Use),
            );
            assert_eq!(out.changed, Some(CELL), "{mode:?} {gift:?}");
            assert_eq!(w.get(0, 110, 0), material);
            assert_eq!(
                actor.pack.items.belt[0],
                (mode == Mode::Creative).then_some(gift)
            );
            if material.can_waterlog() && mode == Mode::Creative {
                w.set(0, 110, 0, Block::Water);
                life.act(
                    &mut w,
                    &mut actor,
                    aim([0, 109, 0]),
                    false,
                    Some(Command::Use),
                );
                assert_eq!(w.get(0, 110, 0), material.with_waterlogged(true));
            }
        }
        if mode == Mode::Survival {
            w.set(0, 110, 0, Block::Water);
            actor.pack.items.belt[0] = Some(Stack::one(4389));
            life.act(
                &mut w,
                &mut actor,
                aim([0, 109, 0]),
                false,
                Some(Command::Use),
            );
            assert_eq!(w.get(0, 110, 0), Block::Water);
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(4389)));
        }
        for (id, start, end) in [
            (326, Block::Barrier, Block::WetBarrier),
            (325, Block::WetBarrier, Block::Barrier),
        ] {
            w.set(0, 110, 0, start);
            actor.pack.items.belt[0] = Some(Stack::one(id));
            life.act(&mut w, &mut actor, aim(CELL), false, Some(Command::Use));
            assert_eq!(
                w.get(0, 110, 0),
                if mode == Mode::Creative { end } else { start }
            );
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(id)));
        }
    }
}

#[test]
fn held_light_cycles_and_copies_all_levels_without_minting_items() {
    let mut w = World::new(64);
    let mut actor = Explorer::default();
    let mut life = Life::default();
    for wet in [false, true] {
        w.set(0, 110, 0, Block::light(15, wet));
        actor.pack.items.belt[0] = Some(Stack {
            count: 3,
            ..Stack::one(4390)
        });
        actor.mode = Mode::Survival;
        life.act(&mut w, &mut actor, aim(CELL), false, Some(Command::Use));
        assert_eq!(w.get(0, 110, 0), Block::light(15, wet));
        actor.mode = Mode::Creative;
        for level in 0..=15 {
            life.act(&mut w, &mut actor, aim(CELL), false, Some(Command::Use));
            life.act(
                &mut w,
                &mut actor,
                aim(CELL),
                false,
                Some(Command::RepeatUse),
            );
            let b = w.get(0, 110, 0);
            assert_eq!(b, Block::light(level, wet));
            assert_eq!(b.light_level(), Some(level));
            assert_eq!(b.emission(), level);
            assert_eq!(b.is_waterlogged(), wet);
            assert_eq!(b.with_waterlogged(!wet), Block::light(level, !wet));
            life.act(
                &mut w,
                &mut actor,
                aim(CELL),
                false,
                Some(Command::PickBlock),
            );
            let picked = Stack {
                count: 3,
                ..light(level)
            };
            assert_eq!(actor.pack.items.belt[0], Some(picked));
            assert_eq!(placement::block(picked), Some(Block::light(level, false)));
            assert_eq!(labels::name(Some(light(level))), format!("Light {level}"));
        }
        for bad in [
            Stack::one(1),
            light(16),
            Stack {
                count: 0,
                ..light(12)
            },
        ] {
            actor.pack.items.belt[0] = Some(bad);
            life.act(
                &mut w,
                &mut actor,
                aim(CELL),
                false,
                Some(Command::PickBlock),
            );
            life.act(&mut w, &mut actor, aim(CELL), true, None);
            assert_eq!(actor.pack.items.belt[0], Some(bad));
            assert_eq!(w.get(0, 110, 0), Block::light(15, wet));
        }
    }
}

#[test]
fn marker_selection_and_invisible_geometry_are_distinct() {
    let mut w = World::new(64);
    let mut player = Player::new(64);
    player.feet = [0.5, 110., 3.5];
    player.yaw = 0.;
    player.pitch = 0.;
    w.set(0, 111, 0, Block::Stone);
    for b in [
        Block::Light,
        Block::WetLight0,
        Block::StructureVoid,
        Block::Barrier,
        Block::WetBarrier,
        Block::CaveAir,
        Block::VoidAir,
    ] {
        w.set(0, 111, 1, b);
        let barrier = b.launch_id() == 4389;
        for id in [0, 1, 4389, 4390, 4391, 4392, 4393] {
            assert_eq!(b.operator_indicator(id), !b.is_air() && b.launch_id() == id);
        }
        assert_eq!(shape::at(b, [Block::Air; 4], true).full(), barrier);
        assert_eq!(shape::full_face(b, [0, -1, 0]), barrier);
        assert_eq!(placement::replaceable(b), !barrier);
        for held in [None, Some(light(0)), Some(light(16))] {
            let hit = placement::target(&mut w, &player, held).unwrap().hit.0;
            let selected = barrier
                || b == Block::StructureVoid
                || b.light_level().is_some() && held == Some(light(0));
            assert_eq!(hit, [0, 111, i32::from(selected)], "{b:?} {held:?}");
        }
    }
    let bounds = shape::at(Block::StructureVoid, [Block::Air; 4], false)
        .bounds()
        .unwrap();
    assert_eq!((bounds.min, bounds.max), ([5; 3], [11; 3]));
    w.set(0, 111, 1, Block::StructureVoid);
    player.feet[0] = 0.1;
    assert_eq!(
        placement::target(&mut w, &player, None).unwrap().hit.0,
        [0, 111, 0]
    );
}

#[test]
fn blast_harvest_and_water_do_not_leak_granted_blocks() {
    let mut w = World::new(64);
    for b in [
        Block::Barrier,
        Block::WetBarrier,
        Block::Light0,
        Block::WetLight,
        Block::StructureVoid,
    ] {
        let id = b.launch_id();
        assert!(harvest(id, 278, false, true).is_none_or(|h| h.drop.is_none()));
        assert!(placement::pick(b).is_none());
        w.set(0, 110, 0, b);
        if b == Block::WetBarrier {
            assert!(!water::side_open(&mut w, CELL, [1, 0, 0]));
            assert!(!b.downward_fluid().is_water());
        }
        let blast = Machines::default().detonate(&mut w, CELL, 4, 1);
        assert_eq!(blast.broken.contains_key(&CELL), b == Block::StructureVoid);
        assert_eq!(
            w.get(0, 110, 0),
            if b == Block::StructureVoid {
                Block::Air
            } else {
                b
            }
        );
    }
}

#[test]
fn light_propagation_and_cache_invalidation_cross_a_column_boundary() {
    let mut w = World::new(64);
    for b in [
        Block::Air,
        Block::CaveAir,
        Block::VoidAir,
        Block::Barrier,
        Block::Light,
        Block::StructureVoid,
    ] {
        assert_eq!(lighting::opacity(b), 0);
    }
    for level in [15, 4, 0, 6] {
        w.set(15, 110, 0, Block::light(level, false));
        assert_eq!(w.light_at([15, 110, 0], 0), level);
        assert_eq!(w.light_at([16, 110, 0], 0), level.saturating_sub(1));
    }
}

#[test]
fn void_reads_never_generate_and_explicit_air_variants_survive_reload() {
    let mut w = World::new(64);
    for y in [w.min_y() - 1, w.max_y(), i32::MIN, i32::MAX] {
        assert_eq!(w.block_state([0, y, 0]), Block::VoidAir);
        assert_eq!(w.loaded_cell([0, y, 0]), None);
        assert_eq!(w.get(0, y, 0), Block::Air);
        assert!(!w.set(0, y, 0, Block::CaveAir));
    }
    assert_eq!(w.loaded_state(CELL), Block::VoidAir);
    assert_eq!(w.loaded_cell(CELL), None);
    assert_eq!(w.loaded_block(CELL), None);
    assert_eq!(w.loaded_count(), 0);
    for (x, b) in [(0, Block::CaveAir), (1, Block::VoidAir)] {
        assert!(w.set(x, 110, 0, b));
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    for (x, b) in [(0, Block::CaveAir), (1, Block::VoidAir)] {
        assert_eq!(w.edited_block([x, 110, 0]), Some(b));
        assert_eq!(w.block_state([x, 110, 0]), b);
        assert_eq!(w.loaded_state([x, 110, 0]), b);
        assert_eq!(w.loaded_cell([x, 110, 0]), Some(b));
        assert_eq!(w.loaded_block([x, 110, 0]), Some(Block::Air));
        assert_eq!(w.get(x, 110, 0), Block::Air);
    }
}

#[test]
fn creative_dispenser_load_transfers_the_grant_exactly_once() {
    let mut w = World::new(64);
    let mut actor = Explorer::default();
    let mut life = Life::default();
    actor.mode = Mode::Creative;
    w.set(0, 110, 0, Block::Dispenser);
    for gift in [Stack::one(4389), light(8), Stack::one(4391)] {
        actor.pack.items.belt[0] = Some(gift);
        life.act(&mut w, &mut actor, aim(CELL), false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], None);
    }
    assert_eq!(
        life.machines.dispenser_stacks(CELL).collect::<Vec<_>>(),
        [(4389, 0, 1), (4390, 9, 1), (4391, 0, 1)]
    );
}

#[test]
fn clear_barriers_support_dust_and_relay_power_like_stone() {
    let mut w = World::new(64);
    let mut circuits = Machines::default();
    let wire = [-1, 110, 0];
    w.set(-2, 110, 0, Block::RedstoneBlock);
    w.set(-1, 109, 0, Block::Stone);
    w.set(-1, 110, 0, Block::RedstoneWire);
    circuits.edit(&mut w, wire, [1., 0., 0.], [0, -1, 0]);
    circuits.tick(&mut w, 1);
    assert_eq!(circuits.signal(wire), 15);
    for (block, signal) in [
        (Block::Stone, 15),
        (Block::Glass, 0),
        (Block::Barrier, 15),
        (Block::WetBarrier, 15),
    ] {
        w.set(0, 110, 0, block);
        assert!(shape::supports_trail(block, Block::RedstoneWire));
        assert_eq!(circuits.adjacent(&mut w, [1, 110, 0]), signal, "{block:?}");
    }
}
