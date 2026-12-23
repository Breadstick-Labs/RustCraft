use rustcraft_survival::{
    Furnace, ItemSet, Stack, creative,
    environment::Environment,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, Block::*, ChunkPos, Generator, World, lighting, shape};

const P: [i32; 3] = [15, 110, 0];
const FLOOR: [i32; 3] = [15, 109, 0];
const ABOVE: [i32; 3] = [15, 111, 0];
const FEET: [f32; 3] = [15.5, 110., 2.5];
fn aim(hit: [i32; 3], next: [i32; 3]) -> Aim {
    Aim {
        feet: FEET,
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some((hit, next)),
        can_place: true,
    }
}
fn use_one(life: &mut Life, w: &mut World, hit: Aim, stack: Stack) -> bool {
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(stack);
    let changed = life
        .act(w, &mut a, hit, false, Some(Command::Use))
        .changed
        .is_some();
    if !changed {
        assert_eq!(a.pack.items.belt[0], Some(stack));
    } else if !matches!(stack.id, 325 | 326 | 359) {
        assert_eq!(a.pack.items.belt[0], None);
    }
    changed
}
fn mine(life: &mut Life, w: &mut World, p: [i32; 3], tool: Option<Stack>) -> Vec<Stack> {
    let mut a = Explorer::default();
    a.pack.items.belt[0] = tool;
    let hit = Aim {
        feet: [p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 2.5],
        ..aim(p, [p[0], p[1], p[2] + 1])
    };
    for _ in 0..30 {
        if life.act(w, &mut a, hit, true, None).changed == Some(p) {
            return life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) => Some(s),
                    _ => None,
                })
                .collect();
        }
    }
    panic!("no harvest at {p:?}");
}
fn meal() -> Stack {
    Stack {
        meta: 15,
        ..Stack::one(351)
    }
}

#[test]
fn seabed_world_only_forms_pick_the_base_and_never_allocate_slots() {
    for (id, key) in [
        (4278, "glow_lichen"),
        (4279, "kelp"),
        (4281, "sea_pickle"),
        (4282, "seagrass"),
    ] {
        let slots: Vec<_> = creative::search("")
            .filter(|(_, s, _)| s.id == id)
            .collect();
        assert_eq!(slots.len(), 1);
        let index = slots[0].0 as usize;
        assert_eq!(creative::key(index), Some(key));
        assert!(ItemSet::Chest.palette(index).is_none());
        assert!(ItemSet::Current.palette(index).is_some());
        assert!(
            !Stack {
                meta: 1,
                ..Stack::one(id)
            }
            .valid()
        );
    }
    for id in [4280, 4283] {
        assert!(!Stack::one(id).valid());
        assert_eq!(Block::from_item(id, 0), None);
    }
    let mut states = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_aquatic_plant()) {
        states += 1;
        let id = match b.launch_id() {
            4280 => 4279,
            4283 => 4282,
            id => id,
        };
        assert_eq!(placement::pick(b), Some(Stack::one(id)), "{b:?}");
        assert_eq!(b.water_material() == Water, b.is_waterlogged());
        assert_eq!(lighting::opacity(b), if b.is_waterlogged() { 3 } else { 0 });
        assert_eq!(shape::at(b, [Air; 4], true).parts().is_empty(), id != 4281);
        if let Some(mask) = b.lichen_faces() {
            assert_eq!(b.emission(), 7);
            assert_eq!(
                shape::at(b, [Air; 4], false).parts().len(),
                mask.count_ones() as usize
            );
            assert_eq!(Block::lichen(mask, b.is_waterlogged()), b);
        }
        if let Some(age) = b.kelp_age() {
            assert_eq!(Block::kelp(age), b);
            assert_eq!(b.ticks_randomly(), age < 25);
        }
    }
    assert_eq!(states, 164);
}

#[test]
fn seabed_water_checks_cannot_spend_an_item_on_dry_or_flowing_ground() {
    let mut w = World::new(12);
    for plant in [Kelp, Seagrass] {
        for water in [
            Air,
            Water,
            FlowingWater,
            FallingWater,
            WaterFlow7,
            BubbleColumn,
        ] {
            for floor in [MagmaBlock, Slab, Stone, Glass] {
                let mut life = Life::default();
                w.set(15, 109, 0, floor);
                w.set(15, 110, 0, water);
                let allowed = (floor == Stone || floor == Glass && plant == Kelp)
                    && (water.is_water_source() || (plant == Kelp && water == FallingWater));
                assert_eq!(
                    use_one(
                        &mut life,
                        &mut w,
                        aim(FLOOR, P),
                        Stack::one(plant.launch_id())
                    ),
                    allowed,
                    "{plant:?} {water:?} {floor:?}"
                );
                let after = w.get(15, 110, 0);
                if allowed {
                    assert!(after.is_waterlogged());
                    assert_eq!(after.launch_id(), plant.launch_id());
                    assert!(!use_one(&mut life, &mut w, aim(P, ABOVE), Stack::one(325)));
                    assert_eq!(w.get(15, 110, 0), after);
                } else {
                    assert_eq!(after, water);
                }
            }
        }
    }
}

#[test]
fn seabed_cutting_a_stalk_preserves_sources_and_cooks_collected_kelp() {
    let mut w = World::new(73);
    let mut life = Life::default();
    w.set(15, 109, 0, Stone);
    for y in 110..=112 {
        w.set(15, y, 0, Water);
    }
    assert!(use_one(&mut life, &mut w, aim(FLOOR, P), Stack::one(4279)));
    let age = w.get(15, 110, 0).kelp_age().unwrap();
    assert!(age < 25);
    assert!(use_one(&mut life, &mut w, aim(P, ABOVE), meal()));
    assert_eq!(w.get(15, 110, 0), KelpPlant);
    assert_eq!(w.get(15, 111, 0), Block::kelp(age + 1));
    assert!(use_one(&mut life, &mut w, aim(P, ABOVE), meal()));
    assert_eq!(w.get(15, 111, 0), KelpPlant);
    assert!(!use_one(&mut life, &mut w, aim(P, ABOVE), meal()));
    let drops = mine(&mut life, &mut w, ABOVE, None);
    assert_eq!(drops, [Stack::one(4279); 2]);
    assert_eq!(w.get(15, 111, 0), Water);
    assert_eq!(w.get(15, 112, 0), Water);
    assert!(w.get(15, 110, 0).kelp_age().unwrap() < 25);
    assert!(use_one(&mut life, &mut w, aim(P, ABOVE), Stack::one(359)));
    assert_eq!(w.get(15, 110, 0), Block::kelp(25));
    let mut actor = Explorer::default();
    let feet = [15.5, 111., 0.5];
    for _ in 0..20 {
        life.tick(&mut w, &[feet]);
        life.tick_actor(&mut w, &mut actor, feet, false);
    }
    let stack = actor
        .pack
        .items
        .belt
        .into_iter()
        .flatten()
        .find(|s| s.id == 4279)
        .unwrap();
    let mut furnace = Furnace {
        input: Some(stack),
        fuel: Some(Stack::one(263)),
        ..Default::default()
    };
    for _ in 0..200 {
        furnace.tick();
    }
    assert_eq!(furnace.output, Some(Stack::one(656)));
    assert!(Furnace::result_for(Stack::one(4280)).is_none());
}

#[test]
fn seabed_tall_grass_has_one_harvest_from_either_half() {
    let mut w = World::new(24);
    for p in [P, ABOVE] {
        for shears in [false, true] {
            let mut life = Life::default();
            w.set(15, 109, 0, Stone);
            w.set(15, 110, 0, Seagrass);
            for b in [Air, Stone, FlowingWater] {
                w.set(15, 111, 0, b);
                assert!(!use_one(&mut life, &mut w, aim(P, ABOVE), meal()));
                assert_eq!(w.get(15, 111, 0), b);
            }
            w.set(15, 111, 0, Water);
            assert!(use_one(&mut life, &mut w, aim(P, ABOVE), meal()));
            assert_eq!(w.get(15, 110, 0), TallSeagrass);
            assert_eq!(w.get(15, 111, 0), TallSeagrassUpper);
            let drops = mine(&mut life, &mut w, p, shears.then(|| Stack::one(359)));
            assert_eq!(
                drops,
                vec![
                    Stack {
                        count: 2,
                        ..Stack::one(4282)
                    };
                    usize::from(shears)
                ]
            );
            for y in 110..=111 {
                assert_eq!(w.get(15, y, 0), Water);
            }
        }
    }
}

#[test]
fn seabed_pickles_stack_emit_drain_and_only_spread_on_live_coral() {
    let mut w = World::new(59);
    let mut life = Life::default();
    w.set(15, 109, 0, Stone);
    w.set(15, 110, 0, Water);
    for count in 1..=4 {
        let hit = if count == 1 {
            aim(FLOOR, P)
        } else {
            aim(P, ABOVE)
        };
        assert!(use_one(&mut life, &mut w, hit, Stack::one(4281)));
        let b = w.get(15, 110, 0);
        assert_eq!(b, Block::sea_pickle(count, true));
        assert_eq!(b.emission(), 3 + count * 3);
    }
    assert!(!use_one(&mut life, &mut w, aim(P, ABOVE), Stack::one(4281)));
    assert!(use_one(&mut life, &mut w, aim(P, ABOVE), Stack::one(325)));
    assert_eq!(w.get(15, 110, 0).emission(), 0);
    assert!(use_one(&mut life, &mut w, aim(P, ABOVE), Stack::one(326)));
    assert_eq!(
        mine(&mut life, &mut w, P, None),
        [Stack {
            count: 4,
            ..Stack::one(4281)
        }]
    );
    assert_eq!(
        Furnace::result_for(Stack::one(4281)),
        Some(Stack {
            meta: 10,
            ..Stack::one(351)
        })
    );
    let mut env = Environment::default();
    for base in [Stone, DeadTubeCoralBlock, TubeCoralBlock] {
        w.set(15, 109, 0, base);
        w.set(15, 110, 0, WetSeaPickle);
        assert_eq!(env.fertilize(&mut w, P), base == TubeCoralBlock);
    }
    assert_eq!(w.get(15, 110, 0), WetSeaPickle4);
    assert!(env.set(&mut w, 0, FLOOR, Air));
    env.tick(&mut w, 1, &[FEET]);
    assert_eq!(w.get(15, 110, 0), Water);
}

#[test]
fn seabed_lichen_spreads_only_to_supported_faces_and_shears_all() {
    let mut w = World::new(33);
    for wet in [false, true] {
        let mut life = Life::default();
        for [dx, dy, dz] in Block::LICHEN_FACES {
            w.set(15 + dx, 110 + dy, dz, Stone);
        }
        w.set(15, 110, 0, if wet { Water } else { Air });
        assert!(use_one(&mut life, &mut w, aim(FLOOR, P), Stack::one(4278)));
        assert!(!use_one(&mut life, &mut w, aim(FLOOR, P), Stack::one(4278)));
        assert!(use_one(
            &mut life,
            &mut w,
            aim([16, 110, 0], P),
            Stack::one(4278)
        ));
        assert_eq!(w.get(15, 110, 0), Block::lichen(33, wet));
        for _ in 2..6 {
            assert!(use_one(&mut life, &mut w, aim(P, ABOVE), meal()));
        }
        assert!(!use_one(&mut life, &mut w, aim(P, ABOVE), meal()));
        assert_eq!(w.get(15, 110, 0), Block::lichen(63, wet));
        assert!(life.change(&mut w, FLOOR, Air));
        life.tick(&mut w, &[FEET]);
        assert_eq!(w.get(15, 110, 0), Block::lichen(62, wet));
        assert_eq!(
            mine(&mut life, &mut w, P, Some(Stack::one(359))),
            [Stack {
                count: 5,
                ..Stack::one(4278)
            }]
        );
        assert_eq!(w.get(15, 110, 0), if wet { Water } else { Air });
    }
}

#[test]
fn seabed_sponge_drains_fittings_and_removes_obligate_plants() {
    let mut w = World::new(73);
    let mut env = Environment::default();
    for (x, b) in [
        WetSeaPickle4,
        Block::lichen(17, true),
        Kelp,
        Seagrass,
        TallSeagrass,
    ]
    .into_iter()
    .enumerate()
    {
        w.set(15 + x as i32, 110, 0, b);
    }
    w.set(19, 111, 0, TallSeagrassUpper);
    assert!(env.set(&mut w, 0, [14, 110, 0], Sponge));
    assert_eq!(w.get(14, 110, 0), WetSponge);
    assert_eq!(w.get(15, 110, 0), SeaPickle4);
    assert_eq!(w.get(16, 110, 0), Block::lichen(17, false));
    for x in 17..=19 {
        assert_eq!(w.get(x, 110, 0), Air);
    }
    assert_eq!(w.get(19, 111, 0), Air);
}

#[test]
fn seabed_a_cut_away_plant_restores_the_bubble_column() {
    let mut w = World::new(80);
    let mut env = Environment::default();
    w.set(15, 109, 0, SoulSand);
    for y in 110..=111 {
        for (x, z) in [(14, 0), (16, 0), (15, 1), (15, -1)] {
            w.set(x, y, z, Stone);
        }
        w.set(15, y, 0, BubbleColumn);
    }
    assert!(env.set(&mut w, 0, P, Block::kelp(25)));
    for t in 1..=20 {
        env.tick(&mut w, t, &[FEET]);
    }
    assert_eq!(w.get(15, 110, 0), Block::kelp(25));
    assert_eq!(w.get(15, 111, 0), Water);
    assert!(env.set(&mut w, 20, P, Water));
    for t in 21..=40 {
        env.tick(&mut w, t, &[FEET]);
    }
    for y in 110..=111 {
        assert_eq!(w.get(15, y, 0), BubbleColumn);
    }
}

#[test]
fn seabed_older_palette_cannot_place_or_fertilize_a_new_plant() {
    let mut w = World::new(43);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.item_set = ItemSet::Chest;
    w.set(15, 109, 0, Stone);
    w.set(15, 110, 0, Water);
    w.set(15, 111, 0, Water);
    for stack in [
        Stack::one(4278),
        Stack::one(4279),
        Stack::one(4281),
        Stack::one(4282),
        meal(),
    ] {
        actor.pack.items.belt[0] = Some(stack);
        assert!(
            life.act(&mut w, &mut actor, aim(FLOOR, P), false, Some(Command::Use))
                .changed
                .is_none()
        );
        assert_eq!(actor.pack.items.belt[0], Some(stack));
        assert_eq!(w.get(15, 110, 0), Water);
    }
    assert!(use_one(&mut life, &mut w, aim(FLOOR, P), meal()));
    assert_eq!(w.get(15, 110, 0), Seagrass);
}

#[test]
fn seabed_pickles_need_an_upper_support_and_space_for_the_larger_cluster() {
    let mut w = World::new(46);
    let mut life = Life::default();
    w.set(15, 109, 0, Slab);
    assert!(!use_one(&mut life, &mut w, aim(FLOOR, P), Stack::one(4281)));
    w.set(15, 109, 0, Fence);
    assert!(use_one(&mut life, &mut w, aim(FLOOR, P), Stack::one(4281)));
    let mut obstructed = aim(P, ABOVE);
    obstructed.feet = [15.5, 110., 1.03];
    assert!(!use_one(&mut life, &mut w, obstructed, Stack::one(4281)));
    assert_eq!(w.get(15, 110, 0), SeaPickle);
}

#[test]
fn seabed_every_pose_round_trips_across_a_column_boundary() {
    let mut w = World::new(99);
    let cells: Vec<_> = Block::ALL
        .iter()
        .copied()
        .filter(|b| b.is_aquatic_plant())
        .enumerate()
        .map(|(i, b)| {
            (
                14 + (i % 4) as i32,
                107 + (i / 32) as i32,
                (i / 4 % 8) as i32,
                b,
            )
        })
        .collect();
    for &(x, y, z, b) in &cells {
        w.set(x, y, z, b);
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    assert_eq!(loaded.loaded_count(), 0);
    for (x, y, z, b) in cells {
        assert_eq!(loaded.get(x, y, z), b);
    }
}

#[test]
fn seabed_support_loss_dismantles_the_whole_plant_after_reload() {
    for (base, tip, drops) in [
        (KelpPlant, Block::kelp(25), 2),
        (TallSeagrass, TallSeagrassUpper, 0),
    ] {
        let mut w = World::new(65);
        let mut life = Life::default();
        w.set(15, 109, 0, Stone);
        w.set(15, 110, 0, base);
        w.set(15, 111, 0, tip);
        assert!(life.change(&mut w, FLOOR, Air));
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut loaded = World::from_bytes(&bytes).unwrap();
        let mut resumed: Life =
            serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        resumed.tick(&mut loaded, &[FEET]);
        for y in 110..=111 {
            assert_eq!(loaded.get(15, y, 0), Water);
        }
        let count: u16 = resumed
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(stack) => {
                    assert_eq!(stack.id, 4279);
                    Some(u16::from(stack.count))
                }
                _ => None,
            })
            .sum();
        assert_eq!(count, drops);
    }
}

#[test]
fn seabed_trials_stand_crosses_a_seam_and_harvest_survives_regeneration() {
    let mut w = World::with_generator(64, Generator::Trials);
    for (x, tip) in [(367, Kelp6), (368, Kelp8)] {
        assert_eq!(w.get(x, 58, 11), Sand);
        assert_eq!(w.get(x, 59, 11), KelpPlant);
        assert_eq!(w.get(x, 60, 11), KelpPlant);
        assert_eq!(w.get(x, 61, 11), tip);
        assert_eq!(w.get(x, 62, 11), Water);
    }
    let mut life = Life::default();
    assert_eq!(
        mine(&mut life, &mut w, [367, 59, 11], None),
        [Stack::one(4279); 3]
    );

    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    // Load in reverse order. The other half of the stand is still natural.
    assert_eq!(loaded.get(368, 61, 11), Kelp8);
    for y in 59..=62 {
        assert_eq!(loaded.get(367, y, 11), Water);
    }
    for g in [
        Generator::CopperVeins,
        Generator::CopperVeinsWilderness,
        Generator::Tall,
    ] {
        let mut old = World::with_generator(64, g);
        for y in 59..=62 {
            assert_eq!(old.get(367, y, 11), Water);
        }
    }
}

#[test]
fn seabed_trials_shears_recover_dry_and_submerged_cave_lichen() {
    for (p, expected, bare) in [
        ([15, -25, -128], GlowLichen2, Air),
        ([-110, 34, 141], WetGlowLichen8, Water),
    ] {
        let [x, y, z] = p;
        let mut w = World::with_generator(64, Generator::Trials);
        let pos = ChunkPos::at(x, z);
        assert_eq!(w.get(x, y, z), expected);
        w.unload(pos);
        assert_eq!(w.get(x, y, z), expected);
        let face = expected.lichen_faces().unwrap().trailing_zeros() as usize;
        let [dx, dy, dz] = Block::LICHEN_FACES[face];
        assert!(w.get(x + dx, y + dy, z + dz).is_solid());
        assert_eq!(
            mine(&mut Life::default(), &mut w, p, Some(Stack::one(359))),
            [Stack::one(4278)]
        );
        w.unload(pos);
        assert_eq!(w.get(x, y, z), bare);
        for g in [
            Generator::CopperVeins,
            Generator::CopperVeinsWilderness,
            Generator::Tall,
        ] {
            let mut old = World::with_generator(64, g);
            assert_eq!(old.get(x, y, z), bare);
        }
    }
}
