use super::*;
use Block::*;
use rustcraft_voxel::Generator;

const ROOT: Cell = [15, 110, 0];

fn reload(w: &mut World, env: &mut Environment) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *env = serde_json::from_slice(&serde_json::to_vec(env).unwrap()).unwrap();
}

#[test]
fn random_ticks_follow_world_sections_across_a_checkpoint() {
    // Winning section draw and local growth roll for seed 25, x=3, z=9.
    // Y=116 must match the old stream despite the four new sections below.
    for (generator, y, t) in [
        (Generator::Tall, -63, 36141),
        (Generator::Tall, -1, 25363),
        (Generator::Tall, 0, 27570),
        (Generator::Tall, 116, 403),
        (Generator::End, 116, 403),
        (Generator::Tall, 319, 14350),
    ] {
        let mut w = World::with_generator(25, generator);
        let mut env = Environment::default();
        let p = [3, y, 9];
        w.set(3, y - 1, 9, SoulSand);
        w.set(3, y, 9, Air);
        assert!(env.plant(&mut w, 0, p, NetherWart));
        reload(&mut w, &mut env);
        assert_eq!(get(&mut w, p), NetherWart);
        env.tick_plants(&mut w, t, 18000, &[[3.5, y as f32, 8.5]]);
        assert_eq!(env.crop_age(p, NetherWart), 2, "{generator:?} y={y}");
    }
}

#[test]
fn wart_uses_three_local_growth_rolls_independent_of_roof_player_count_and_reload() {
    let p = [3, 116, 9];
    let sample = |roof, players: &[Point], resume| {
        let mut w = World::with_generator(25, Generator::End);
        let mut env = Environment::default();
        w.set(3, 115, 9, SoulSand);
        w.set(3, 117, 9, roof);
        assert!(env.plant(&mut w, 0, p, NetherWart));
        let mut stages = vec![];
        let mut age = 0;
        for t in 1..=4000 {
            env.tick_plants(&mut w, t, 18000, players);
            let next = env.crop_age(p, NetherWart);
            if next != age {
                stages.push((t, next));
                age = next;
            }
            if resume && t == 1000 {
                reload(&mut w, &mut env);
            }
        }
        stages
    };
    let near = [3.5, 116., 8.5];
    let steps = sample(Air, &[near], false);
    assert_eq!(steps.iter().map(|v| v.1).collect::<Vec<_>>(), [2, 4, 7]);
    assert_eq!(sample(Stone, &[near, near], true), steps);
    assert!(sample(Stone, &[[136., 116., 8.]], false).is_empty());
}

#[test]
fn an_old_wart_counter_cannot_duplicate_its_yield_under_a_flood_and_support_loss() {
    for old in 0..=7 {
        let mut w = World::with_generator(25, Generator::End);
        let mut env = Environment::default();
        w.set(15, 109, 0, SoulSand);
        assert!(env.plant(&mut w, 0, ROOT, NetherWart));
        env.crops.insert(ROOT, old);
        reload(&mut w, &mut env);
        assert!(!env.fertilize(&mut w, ROOT));
        assert_eq!(env.crop_age(ROOT, NetherWart), old);
        let t = (1..=300)
            .find(|&t| roll(w.seed(), t, ROOT).is_multiple_of(10))
            .unwrap();
        env.plant_tick(&mut w, t, 0, ROOT);
        let age = env.crop_age(ROOT, NetherWart);
        assert_eq!(age, [2, 2, 4, 4, 7, 7, 7, 7][usize::from(old)]);
        env.set(&mut w, t, [15, 109, 0], Stone);
        if old % 2 == 0 {
            env.set(&mut w, t, ROOT, Water);
        }
        env.update(&mut w, t + 1, ROOT, Default::default());
        env.uproot(&mut w, t + 1, ROOT, NetherWart);
        assert!(env.crops.is_empty());
        assert_eq!(env.detached.len(), 1);
        let (cell, stack) = env.detached[0];
        assert_eq!((cell, stack.id), (ROOT, 372));
        assert!(if age == 7 {
            (2..=4).contains(&stack.count)
        } else {
            stack.count == 1
        });
        assert_eq!(get(&mut w, ROOT), if old % 2 == 0 { Water } else { Air });
        env.set(&mut w, t + 2, ROOT, Air);
        w.set(15, 109, 0, SoulSand);
        assert!(env.plant(&mut w, t + 3, ROOT, NetherWart));
        assert_eq!(env.crop_age(ROOT, NetherWart), 0);
    }
}

#[test]
fn stems_respond_to_irrigation_light_and_any_matching_adjacent_fruit() {
    for (stem, fruit) in [(PumpkinStem, Pumpkin), (MelonStem, Melon)] {
        let mut w = World::with_generator(25, Generator::End);
        let mut env = Environment::default();
        w.set(15, 109, 0, Farmland);
        assert!(env.plant(&mut w, 0, ROOT, stem));
        assert_eq!(crop_chance(&mut w, &env, ROOT), 13);
        w.set(19, 109, 4, Water);
        assert_eq!(crop_chance(&mut w, &env, ROOT), 7);
        w.set(16, 110, 1, stem);
        assert_eq!(crop_chance(&mut w, &env, ROOT), 13);
        w.set(16, 110, 1, Air);
        w.set(21, 110, 0, Torch);
        assert_eq!(w.light_at(ROOT, 0), 8);
        for t in 1..=100 {
            env.plant_tick(&mut w, t, 0, ROOT);
        }
        assert_eq!(env.crop_age(ROOT, stem), 0);
        w.set(20, 110, 0, Torch);
        assert_eq!(w.light_at(ROOT, 0), 9);
        w.set(16, 109, 0, Stone);
        let mut next = 0;
        for t in 101..=300 {
            env.plant_tick(&mut w, t, 0, ROOT);
            let age = env.crop_age(ROOT, stem);
            assert!(age == next || age == next + 1);
            next = age;
        }
        assert_eq!(next, 7);
        assert_eq!(w.get(16, 110, 0), Air);
        w.set(16, 109, 0, Farmland);
        w.set(15, 110, -1, fruit);
        reload(&mut w, &mut env);
        for t in 301..=500 {
            env.plant_tick(&mut w, t, 0, ROOT);
        }
        assert_eq!(w.get(16, 110, 0), Air);
        w.set(15, 110, -1, Air);
        for t in 501..=900 {
            env.plant_tick(&mut w, t, 0, ROOT);
        }
        assert_eq!(w.get(16, 110, 0), fruit);
        env.update(&mut w, 901, [16, 109, 0], Default::default());
        assert_eq!(w.get(16, 109, 0), Dirt);
        assert_eq!(w.get(15, 109, 0), Farmland);
        assert_eq!(env.crop_age(ROOT, stem), 7);
    }
}

#[test]
fn wet_ground_dries_over_seven_checks_and_only_fallow_dry_ground_reverts() {
    let mut w = World::with_generator(31, Generator::End);
    let mut env = Environment::default();
    let soil = [15, 109, 0];
    w.set(15, 109, 0, Farmland);
    w.set(19, 109, 4, WaterFlow7);
    w.set(16, 110, 0, Glowstone);
    assert!(env.plant(&mut w, 0, ROOT, Wheat));
    w.set(16, 110, 0, Air);
    env.plant_tick(&mut w, 1, 0, soil);
    w.set(19, 109, 4, Air);
    reload(&mut w, &mut env);
    for n in (1..=7).rev() {
        assert_eq!(env.growth[&soil], n);
        assert_eq!(crop_chance(&mut w, &env, ROOT), 7);
        env.plant_tick(&mut w, 9 - u64::from(n), 0, soil);
        assert_eq!(get(&mut w, soil), Farmland);
    }
    assert_eq!(crop_chance(&mut w, &env, ROOT), 13);
    for plant in [Wheat0, Wheat, PumpkinStem, MelonStem] {
        w.set(15, 110, 0, plant);
        env.plant_tick(&mut w, 9, 0, soil);
        assert_eq!(get(&mut w, soil), Farmland);
    }
    w.set(15, 110, 0, Air);
    env.plant_tick(&mut w, 10, 0, soil);
    assert_eq!(get(&mut w, soil), Dirt);
    assert!(env.growth.is_empty());
}

#[test]
fn saplings_reserve_headroom_before_mutating_the_ground_and_crossing_a_seam() {
    for (sapling, log, radius, clearance) in [
        (Sapling, Log, 1, 5),
        (SpruceSapling, SpruceLog, 2, 6),
        (BirchSapling, BirchLog, 1, 6),
    ] {
        let mut w = World::with_generator(46, Generator::End);
        let mut env = Environment::default();
        let y = HEIGHT as i32 - clearance;
        w.set(15, y - 1, 0, Grass);
        w.set(15, y, 0, sapling);
        assert!(!env.grow_tree(&mut w, 0, [15, y, 0], sapling, Default::default()));
        w.set(15, 109, 0, Mycelium);
        assert!(!env.grow_tree(&mut w, 0, ROOT, sapling, Default::default()));
        w.set(15, 110, 0, sapling);
        w.set(15 + radius, 111, radius, Glass);
        assert!(!env.grow_tree(&mut w, 0, ROOT, sapling, Default::default()));
        assert_eq!(w.get(15, 109, 0), Mycelium);
        assert!(env.take_changes().is_empty());
        w.set(15 + radius, 111, radius, Air);
        assert!(env.grow_tree(&mut w, 0, ROOT, sapling, Default::default()));
        assert_eq!(w.get(15, 109, 0), Dirt);
        assert_eq!(get(&mut w, ROOT), log);
        assert!(env.take_changes().iter().any(|q| q[0] >= 16));
    }
}

#[test]
fn mushrooms_obey_light_soil_and_a_local_density_limit_for_each_kind() {
    let mut env = Environment::default();
    let mut w = World::new(46);
    w.set(15, 109, 0, Stone);
    assert!(!plant_supported(&mut w, ROOT, RedMushroom));
    let mut dark = World::with_generator(46, Generator::End);
    dark.set(15, 109, 0, Slab);
    assert!(!plant_supported(&mut dark, ROOT, BrownMushroom));
    dark.set(15, 109, 0, Stone);
    dark.set(17, 110, 0, Torch);
    assert!(plant_supported(&mut dark, ROOT, BrownMushroom));
    dark.set(16, 110, 0, Torch);
    assert!(!plant_supported(&mut dark, ROOT, BrownMushroom));

    for x in 13..=17 {
        for z in -2..=2 {
            w.set(x, 109, z, Mycelium);
        }
    }
    w.set(15, 110, 0, RedMushroom);
    assert!(plant_supported(&mut w, ROOT, RedMushroom));
    for t in 1..=3000 {
        env.plant_tick(&mut w, t, 0, ROOT);
    }
    assert!(crowded(&mut w, ROOT, RedMushroom));
    assert!(!crowded(&mut w, ROOT, BrownMushroom));
    assert_eq!(env.take_changes().len(), 4);
}

#[test]
fn a_hanging_vine_can_extend_but_loses_each_unbacked_section_once() {
    let mut w = World::with_generator(11, Generator::End);
    let mut env = Environment::default();
    w.set(16, 110, 0, Slab);
    assert!(!plant_supported(&mut w, ROOT, Vines));
    w.set(16, 110, 0, Stone);
    w.set(15, 110, 0, Vines);
    for t in 1..=300 {
        env.plant_tick(&mut w, t, 0, ROOT);
    }
    assert_eq!(w.get(15, 109, 0), Vines);
    let base = [15, 109, 0];
    env.set(&mut w, 301, [16, 110, 0], Air);
    env.update(&mut w, 302, ROOT, Default::default());
    env.update(&mut w, 303, base, Default::default());
    assert_eq!(get(&mut w, ROOT), Air);
    assert_eq!(get(&mut w, base), Air);
    assert!(env.detached.is_empty());
}

#[test]
fn solid_growth_waits_for_a_vacant_body_volume_across_reload() {
    for (plant, soil, result, t, visitor) in [
        (Sapling, Dirt, Log, 3564, [16.15, 110., 0.5]),
        (BirchSapling, Dirt, BirchLog, 3564, [15.5, 110., 0.5]),
        (SpruceSapling, Dirt, SpruceLog, 3564, [16.5, 115., 0.5]),
        (PumpkinStem, Farmland, Pumpkin, 22015, [16.5, 110., 0.5]),
        (MelonStem, Farmland, Melon, 22015, [16.5, 110., 0.5]),
        (Cactus, Sand, Cactus, 14044, [15.5, 111., 0.5]),
    ] {
        let mut w = World::new(25);
        let mut env = Environment::default();
        w.set(15, 109, 0, soil);
        let dest = if matches!(plant, PumpkinStem | MelonStem) {
            w.set(16, 109, 0, Dirt);
            assert!(env.plant(&mut w, 0, ROOT, plant));
            assert!(env.fertilize(&mut w, ROOT));
            [16, 110, 0]
        } else {
            w.set(15, 110, 0, plant);
            env.growth
                .insert(ROOT, if plant == Cactus { 15 } else { 1 });
            if plant == Cactus { [15, 111, 0] } else { ROOT }
        };
        env.take_changes();
        env.tick_plants(&mut w, t, 6000, &[visitor]);
        assert_eq!(get(&mut w, ROOT), plant);
        assert_eq!(get(&mut w, [15, 109, 0]), soil);
        assert!(env.take_changes().is_empty(), "{plant:?}");
        reload(&mut w, &mut env);
        w.column(ChunkPos::at(15, 0));
        // Replay the same random draw after the obstruction leaves.
        env.tick_plants(&mut w, t, 6000, &[[19.5, 110., 0.5]]);
        assert_eq!(get(&mut w, dest), result, "{plant:?}");
    }
}

#[test]
fn a_clear_inset_cactus_edge_and_a_non_solid_cane_tip_still_grow() {
    for (plant, x) in [(Cactus, 16.23), (SugarCane, 15.5)] {
        let mut w = World::new(25);
        let mut env = Environment::default();
        w.set(15, 109, 0, Sand);
        w.set(14, 109, 0, Water);
        w.set(15, 110, 0, plant);
        env.growth.insert(ROOT, 15);
        env.tick_plants(&mut w, 14044, 6000, &[[x, 111., 0.5]]);
        assert_eq!(get(&mut w, [15, 111, 0]), plant);
    }
}

#[test]
fn the_top_sixteenth_of_a_dry_plot_waits_for_the_player_to_step_off() {
    let mut w = World::new(25);
    let mut env = Environment::default();
    w.set(15, 110, 0, Farmland);
    env.tick_plants(&mut w, 3564, 6000, &[[16.15, 110.9375, 0.5]]);
    assert_eq!(get(&mut w, ROOT), Farmland);
    env.tick_plants(&mut w, 3564, 6000, &[[16.30, 110.9375, 0.5]]);
    assert_eq!(get(&mut w, ROOT), Dirt);
}

#[test]
fn swamp_oaks_hang_from_leaves_without_replacing_ground_cover() {
    let site = [0, 65, -5];
    // The known swamp edge and canopy rolls belong to these two maps.
    for generator in [Generator::Trials, Generator::CopperVeinsWilderness] {
        for kind in 0..3 {
            let mut w = World::with_generator(433, generator);
            let mut env = Environment::default();
            assert_eq!(w.surface(0, -5).biome, Biome::Swamp);
            assert_eq!(w.get(0, 64, -5), Grass);
            let tree = Block::from_item(6, kind).unwrap();
            w.set(0, 65, -5, tree);
            w.set(2, 65, -5, Flower);
            let t = (0..100)
                .find(|&t| roll(w.seed(), t, site) % 2 == 1)
                .unwrap();
            assert!(env.grow_tree(&mut w, t, site, tree, Default::default()));
            reload(&mut w, &mut env);
            assert_eq!(w.get(2, 65, -5), Flower);
            for y in 65..=66 {
                assert_eq!(w.get(-2, y, -5) == Vines, kind == 0);
                if kind == 0 {
                    assert!(plant_supported(&mut w, [-2, y, -5], Vines));
                }
            }
            if kind == 0 {
                assert_eq!(w.get(-2, 67, -5), Leaves);
                assert_eq!(w.get(2, 66, -5), Vines);
                env.set(&mut w, t + 1, [-2, 67, -5], Air);
                assert!(!plant_supported(&mut w, [-2, 66, -5], Vines));
            }
        }
    }
    let mut w = World::new(433);
    assert_ne!(w.surface(0, 0).biome, Biome::Swamp);
    w.set(0, 110, 0, Sapling);
    w.set(0, 109, 0, Dirt);
    let mut env = Environment::default();
    assert!(env.grow_tree(&mut w, 0, [0, 110, 0], Sapling, Default::default()));
    assert_eq!(w.get(2, 110, 0), Air);
}

#[test]
fn jungle_saplings_are_rarer_and_autumn_colors_replant_one_kind() {
    for rank in 0..=3 {
        let mut seed_count = [0; 12];
        let mut apples = [0; 12];
        for meta in 0..12 {
            let tree = Block::from_item(18, meta).unwrap();
            for t in 0..10_000 {
                for s in harvest_leaves(77, t, ROOT, tree, rank) {
                    assert!(s.valid());
                    match s.id {
                        6 => {
                            assert_eq!(s.meta, meta.min(9));
                            seed_count[meta as usize] += 1;
                        }
                        260 => apples[meta as usize] += 1,
                        280 => assert!(s.count <= 2),
                        _ => panic!("unexpected leaf drop {s:?}"),
                    }
                }
            }
        }
        assert!(seed_count[3] > 0 && seed_count[3] < seed_count[0]);
        assert_eq!(seed_count[6], 0);
        assert_eq!(&seed_count[9..], &[seed_count[0]; 3]);
        assert!(apples[0] > 0 && apples[0] == apples[5]);
        assert!(
            apples
                .iter()
                .enumerate()
                .all(|(i, n)| matches!(i, 0 | 5) || *n == 0)
        );
    }
}

fn plant_square(w: &mut World, b: Block) -> [Cell; 4] {
    let roots = [ROOT, [15, 110, 1], [16, 110, 0], [16, 110, 1]];
    for [x, y, z] in roots {
        w.set(x, y - 1, z, Grass);
        w.set(x, y, z, b);
    }
    roots
}

#[test]
fn giant_trees_reserve_the_whole_square_before_changing_any_sapling() {
    for (sapling, log, clearance) in [
        (DarkOakSapling, DarkOakLog, 7),
        (PaleOakSapling, PaleOakLog, 7),
        (SpruceSapling, SpruceLog, 14),
        (JungleSapling, JungleLog, 11),
    ] {
        let mut w = World::with_generator(53, Generator::End);
        let mut env = Environment::default();
        w.set(15, 109, 0, Grass);
        w.set(15, 110, 0, sapling);
        if clearance == 7 {
            assert!(!env.grow_tree(&mut w, 0, ROOT, sapling, Default::default()));
        }
        let roots = plant_square(&mut w, sapling);
        w.set(14, 110 + clearance, -1, Glass);
        for p in roots {
            assert!(!env.grow_tree(&mut w, 2, p, sapling, Default::default()));
        }
        w.set(14, 110 + clearance, -1, Air);
        w.set(16, 109, 0, Stone);
        assert!(!env.grow_tree(&mut w, 3, roots[3], sapling, Default::default()));
        w.set(16, 109, 0, Grass);
        if clearance > 7 {
            w.set(14, 110, -1, Torch);
            assert!(!env.grow_tree(&mut w, 5, roots[1], sapling, Default::default()));
            w.set(14, 110, -1, Air);
        }
        let visitor = FarmOccupants {
            user: Some([16.5, 112., 1.5]),
            ..Default::default()
        };
        assert!(!env.grow_tree(&mut w, 4, ROOT, sapling, visitor));
        assert!(env.take_changes().is_empty());
        for p in roots {
            assert_eq!(get(&mut w, p), sapling);
            assert_eq!(get(&mut w, add(p, DOWN)), Grass);
        }
        assert!(env.grow_tree(&mut w, 5, roots[3], sapling, Default::default()));
        reload(&mut w, &mut env);
        for p in roots {
            assert_eq!(get(&mut w, p), log);
            let soil = if sapling == SpruceSapling {
                Podzol
            } else {
                Dirt
            };
            assert_eq!(get(&mut w, add(p, DOWN)), soil);
            assert_eq!(get(&mut w, add(p, [0, clearance - 3, 0])), log);
        }
    }
}

#[test]
fn jungle_acacia_cherry_and_autumn_crowns_survive_leaf_decay() {
    let mut found = BTreeSet::new();
    for (tree, r, h) in [
        (JungleSapling, 1, 5),
        (AcaciaSapling, 2, 6),
        (CherrySapling, 2, 8),
        (PoplarSapling, 1, 7),
    ] {
        for t in 0..if tree == PoplarSapling { 18 } else { 2 } {
            let mut w = World::with_generator(90, Generator::End);
            let mut env = Environment::default();
            w.set(15, 109, 0, Dirt);
            w.set(15, 110, 0, tree);
            w.set(15 - r, 110 + h, -r, Glass);
            assert!(
                !env.grow_tree(&mut w, t, ROOT, tree, Default::default()),
                "{tree:?}"
            );
            w.set(15 - r, 110 + h, -r, Air);
            assert!(env.grow_tree(&mut w, t, ROOT, tree, Default::default()));
            let mut colors = BTreeSet::new();
            for q in env.take_changes() {
                let b = get(&mut w, q);
                if b.natural_leaves() {
                    assert!(supported_leaf(&mut w, q), "{b:?} at {q:?}");
                    colors.insert(b.variant());
                }
            }
            assert_eq!(colors.len(), 1);
            let shade = *colors.first().unwrap();
            if tree == PoplarSapling {
                found.insert(shade);
            } else {
                assert_eq!(shade, tree.variant());
            }
        }
    }
    assert_eq!(found, BTreeSet::from([9, 10, 11]));
}

#[test]
fn mangroves_need_a_root_landing_and_hanging_sprouts_mature_before_harvest() {
    let mut w = World::with_generator(54, Generator::End);
    let mut env = Environment::default();
    w.set(15, 109, 0, Clay);
    w.set(15, 110, 0, MangrovePropagule);
    assert!(!env.grow_tree(&mut w, 42, ROOT, MangrovePropagule, Default::default()));
    assert!(env.take_changes().is_empty());
    assert!(MangrovePropagule.can_waterlog());
    w.set(16, 109, 0, Dirt);
    assert!(env.grow_tree(&mut w, 42, ROOT, MangrovePropagule, Default::default()));
    assert_eq!(get(&mut w, ROOT), MangroveLog);
    for age in 0..=4 {
        let p = [24, 110, age * 3];
        w.set(24, 111, age * 3, PlacedMangroveLeaves);
        assert!(env.fertilize(&mut w, add(p, UP)));
        for _ in 0..age {
            assert!(env.fertilize(&mut w, p));
        }
        reload(&mut w, &mut env);
        let sprout = get(&mut w, p);
        assert_eq!((sprout.launch_id(), sprout.variant()), (6, 6));
        assert!(!env.grow_tree(&mut w, 1, p, sprout, Default::default()));
        w.set(p[0], 111, p[2], Air);
        assert!(!plant_supported(&mut w, p, sprout));
        env.uproot(&mut w, 42, p, sprout);
        assert_eq!(get(&mut w, p), Air);
        assert_eq!(env.detached.len(), usize::from(age == 4));
    }
    assert_eq!(
        env.detached[0].1,
        Stack {
            id: 6,
            meta: 6,
            count: 1
        }
    );
}

#[test]
fn gourds_attach_across_seams_and_recover_at_full_age_only_after_the_last_fruit() {
    for (stem, fruit, wrong) in [(PumpkinStem, Pumpkin, Melon), (MelonStem, Melon, Pumpkin)] {
        for (turn, d) in [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]]
            .into_iter()
            .enumerate()
        {
            let mut w = World::with_generator(25, Generator::End);
            let mut env = Environment::default();
            let dest = add(ROOT, d);
            let other = add(ROOT, d.map(|v| -v));
            w.set(15, 109, 0, Farmland);
            assert!(env.plant(&mut w, 0, ROOT, stem));
            env.set(&mut w, 1, dest, fruit);
            assert_eq!(get(&mut w, ROOT), stem);
            env.set(&mut w, 2, dest, wrong);
            assert!(env.fertilize(&mut w, ROOT));
            assert_eq!(get(&mut w, ROOT), stem);
            env.take_changes();
            env.set(&mut w, 3, dest, fruit);
            let attached = stem.attached_stem(turn as u8);
            assert_eq!(get(&mut w, ROOT), attached);
            let changes = env.take_changes();
            assert!(changes.contains(&ROOT) && changes.contains(&dest));
            reload(&mut w, &mut env);
            assert_eq!(get(&mut w, ROOT), attached);
            assert!(!env.fertilize(&mut w, ROOT));
            assert!(!env.pollinate(&mut w, 4, ROOT));
            env.plant_tick(&mut w, 4, 6000, [15, 109, 0]);
            assert_eq!(get(&mut w, [15, 109, 0]), Farmland);
            env.set(&mut w, 5, other, fruit);
            assert_eq!(get(&mut w, ROOT), stem.attached_stem(turn as u8 % 2));
            env.set(&mut w, 6, dest, Air);
            assert_eq!(get(&mut w, ROOT), stem.attached_stem((turn + 2) as u8));
            env.set(&mut w, 7, other, Air);
            assert_eq!(get(&mut w, ROOT), stem);
            assert_eq!(env.crop_age(ROOT, stem), 7);
            for soil in [Mud, MuddyMangroveRootsX] {
                w.set(16, 109, 0, soil);
                env.grow_fruit(&mut w, 8, ROOT, stem, 0, Default::default());
                assert_eq!(get(&mut w, [16, 110, 0]), fruit);
                assert_eq!(get(&mut w, ROOT), stem.attached_stem(1));
                env.set(&mut w, 9, [16, 110, 0], Air);
            }
            env.set(&mut w, 10, dest, fruit);
            env.set(&mut w, 11, [15, 109, 0], Stone);
            env.update(&mut w, 12, ROOT, Default::default());
            assert_eq!(get(&mut w, ROOT), Air);
            assert_eq!(get(&mut w, dest), fruit);
            assert!(env.crops.is_empty());
        }
    }
}

#[test]
fn gourds_competing_fruit_choose_east_west_north_south_at_maturity() {
    for (stem, fruit) in [(PumpkinStem, Pumpkin), (MelonStem, Melon)] {
        let mut w = World::with_generator(25, Generator::End);
        let mut env = Environment::default();
        w.set(15, 109, 0, Farmland);
        assert!(env.plant(&mut w, 0, ROOT, stem));
        for d in SIDES {
            env.set(&mut w, 1, add(ROOT, d), fruit);
        }
        assert_eq!(get(&mut w, ROOT), stem);
        assert!(env.fertilize(&mut w, ROOT));
        for (turn, d) in [
            (1, [1, 0, 0]),
            (3, [-1, 0, 0]),
            (0, [0, 0, -1]),
            (2, [0, 0, 1]),
        ] {
            assert_eq!(get(&mut w, ROOT), stem.attached_stem(turn));
            env.set(&mut w, 2, add(ROOT, d), Air);
        }
        assert_eq!(get(&mut w, ROOT), stem);
    }
}
