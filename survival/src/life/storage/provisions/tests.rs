use super::super::Life;
use super::*;
use rustcraft_voxel::{Block, World, seed_from_text};

#[test]
fn only_new_unopened_stores_receive_provisions_without_displacing_prizes() {
    let p = [-28, -7, 19];
    for (source, expected) in [
        (ChestSource::Dungeon, &[361, 362, BEETROOT_SEEDS, 701][..]),
        (ChestSource::Mine, &[199, BEETROOT_SEEDS, 701]),
        (ChestSource::Landmark(Kind::DesertPyramid), &[701]),
        (ChestSource::Landmark(Kind::RuinedPortal), &[701]),
        (ChestSource::Landmark(Kind::JunglePyramid), &[]),
        (ChestSource::Landmark(Kind::Igloo), &[296, 322]),
        (
            ChestSource::Landmark(Kind::TrialChambers),
            &[199, BAKED_POTATO],
        ),
        (
            ChestSource::Landmark(Kind::BuriedTreasure),
            &[350, crate::fish::COOKED_SALMON],
        ),
        (
            ChestSource::Landmark(Kind::PillagerOutpost),
            &[296, crate::alchemy::CARROT, POTATO],
        ),
    ] {
        let mut found = std::collections::BTreeSet::new();
        for seed in 0..256 {
            let mut old = Life::default();
            old.prepare_chest(seed, Generator::Watersheds, p, Some(source));
            let baseline = *old.chest(p).unwrap();
            let mut current = Life::default();
            current.prepare_chest(seed, Generator::Fields, p, Some(source));
            let chest = *current.chest(p).unwrap();
            if source == ChestSource::Mine && chest.contains(&Some(Stack::one(421))) {
                // A mine has just one draw in the shared prize pool.
                assert!(!chest.contains(&Some(Stack::one(701))));
            }
            if source == ChestSource::Landmark(Kind::Igloo) {
                assert_eq!(chest.iter().flatten().filter(|s| s.id == 322).count(), 1);
            }
            for (original, actual) in baseline.into_iter().zip(chest) {
                if original.is_some() {
                    assert_eq!(original, actual);
                } else if let Some(s) = actual {
                    assert!(s.valid() && expected.contains(&s.id));
                    found.insert(s.id);
                }
            }
            current.environment.chests.insert(p, [None; 27]);
            current.prepare_chest(seed, Generator::Fields, p, Some(source));
            assert_eq!(current.chest(p), Some(&[None; 27]));
            old.prepare_chest(seed, Generator::Fields, p, Some(source));
            assert_eq!(old.chest(p), Some(&baseline));
        }
        assert_eq!(found, expected.iter().copied().collect(), "{source:?}");
    }
}

#[test]
fn full_pool_weights_and_quantities_include_misses_and_repeat_hits() {
    // Stack counts (not the chance of at least one hit) scale with mean
    // rolls. Exercise quantities and total weights independently.
    fn check(mut fill: impl FnMut(&mut Chest, u64), prizes: &[(u16, u8, u8, f64)]) {
        let mut seen = vec![0; prizes.len()];
        for i in 0..16384 {
            let mut c = [None; 27];
            fill(&mut c, mix(i));
            for stack in c.into_iter().flatten() {
                let j = prizes.iter().position(|v| v.0 == stack.id).unwrap();
                let (_, lo, hi, _) = prizes[j];
                assert!(stack.valid() && stack.meta == 0 && (lo..=hi).contains(&stack.count));
                seen[j] += 1u32;
            }
        }
        for (&(id, _, _, mean), n) in prizes.iter().zip(seen) {
            let expected = (16384.0 * mean) as u32;
            assert!(
                n.abs_diff(expected) <= expected / 10,
                "item {id} gave {n}, expected about {expected}"
            );
        }
    }
    check(
        |c, s| add(s, [1, 2, 3], ChestSource::Dungeon, c),
        &[
            (361, 2, 4, 0.2),
            (362, 2, 4, 0.2),
            (BEETROOT_SEEDS, 2, 4, 0.2),
            (701, 1, 1, 4. / 144.),
        ],
    );
    check(
        |c, s| add(s, [1, 2, 3], ChestSource::Mine, c),
        &[
            (199, 3, 6, 45. / 98.),
            (BEETROOT_SEEDS, 2, 4, 30. / 98.),
            (701, 1, 1, 1. / 71.),
        ],
    );
    for (kind, mean) in [
        (Kind::DesertPyramid, 6. / 247.),
        (Kind::RuinedPortal, 6. / 398.),
    ] {
        check(
            |c, s| add(s, [1, 2, 3], ChestSource::Landmark(kind), c),
            &[(701, 1, 1, mean)],
        );
    }
    check(
        |c, s| camp(c, s, Block::Barrel),
        &[(346, 1, 1, 1. / 3.), (296, 1, 4, 6. / 14.)],
    );
    check(|c, s| camp(c, s, Block::Chest), &[(346, 1, 1, 5. / 16.)]);
    check(|c, s| camp(c, s, Block::CopperChest), &[]);
    check(
        |c, s| house(c, s, Biome::Taiga),
        &[
            (POTATO, 1, 7, 55. / 54.),
            (SWEET_BERRIES, 1, 7, 27.5 / 54.),
            (361, 1, 5, 27.5 / 54.),
            (PUMPKIN_PIE, 1, 1, 5.5 / 54.),
        ],
    );
    check(
        |c, s| house(c, s, Biome::IcePlains),
        &[
            (POTATO, 1, 7, 55. / 53.),
            (BEETROOT_SEEDS, 1, 5, 55. / 53.),
            (BEETROOT_SOUP, 1, 1, 5.5 / 53.),
        ],
    );
    check(city, &[(199, 1, 15, 22.5 / 87.), (701, 1, 2, 7.5 / 87.)]);
    check(
        ship,
        &[
            (POTATO, 2, 6, 45.5 / 84.),
            (POISONOUS_POTATO, 2, 6, 45.5 / 84.),
            (CARROT, 4, 8, 45.5 / 84.),
            (296, 8, 21, 45.5 / 84.),
            (86, 1, 3, 13. / 84.),
        ],
    );
}

#[test]
fn houses_exclude_the_mason_and_use_the_generated_style() {
    let seed = seed_from_text("-8068238411832648494");
    let village = sites_in(Generator::Fields, seed, ChunkPos::at(-328, -152))
        .into_iter()
        .find(|s| s.kind == Kind::SavannaVillage)
        .unwrap();
    let workshop = [-345, 68, -162];
    assert!(
        village
            .original_container(seed, workshop)
            .unwrap()
            .is_chest()
    );
    assert_eq!(village.house_biome(seed, workshop), None);
    assert_eq!(
        village.house_biome(seed, [-311, 68, -163]),
        Some(Biome::Savanna)
    );
    assert_eq!(village.house_biome(seed, village.origin), None);
    let seed = seed_from_text("-5325822244320539601");
    let village = sites_in(Generator::Fields, seed, ChunkPos::at(40, -376))
        .into_iter()
        .find(|s| s.kind == Kind::AbandonedVillage)
        .unwrap();
    let biome = World::with_generator(seed, Generator::Fields)
        .surface(40, -376)
        .biome;
    for p in [[55, 72, -387], [23, 72, -365], [55, 72, -367]] {
        assert_eq!(village.house_biome(seed, p), Some(biome));
    }
}

#[test]
fn a_generated_camp_rod_survives_a_checkpoint_and_cannot_be_rerolled() {
    let seed = seed_from_text("-7407465778742464271");
    let mut w = World::with_generator(seed, Generator::Fields);
    let mut life = Life::default();
    let p @ [x, y, z] = [390, 92, 94];
    assert_eq!(
        w.chest_source(p),
        Some(ChestSource::Landmark(Kind::AbandonedCamp))
    );
    assert!(life.open_storage(&mut w, p));
    let original = *life.chest(p).unwrap();
    assert!(original.contains(&Some(Stack::one(346))));
    for slots in [original, [None; 27]] {
        life.environment.chests.insert(p, slots);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert!(life.open_storage(&mut w, p));
        assert_eq!(*life.chest(p).unwrap(), slots);
    }
    w.set(x, y, z, Block::Air);
    w.set(x, y, z, Block::Chest);
    let mut life = Life::default();
    assert_eq!(w.chest_source(p), None);
    assert!(life.open_storage(&mut w, p));
    assert_eq!(*life.chest(p).unwrap(), [None; 27]);
}

#[test]
fn two_sword_cut_camp_webs_and_three_sticks_make_a_rod() {
    let mut w = World::with_generator(seed_from_text("-5702636963522355570"), Generator::Fields);
    let mut grid = crate::CraftGrid::default();
    for i in [0, 3] {
        grid.slots[i] = Some(Stack::one(5));
    }
    let sticks = grid.result(false).unwrap();
    assert_eq!(
        sticks,
        Stack {
            count: 4,
            ..Stack::one(280)
        }
    );
    grid.slots = [None; 9];
    for i in [2, 4, 6] {
        grid.slots[i] = Some(Stack { count: 1, ..sticks });
    }
    for (i, [x, y, z]) in [(5, [157, 88, 307]), (8, [157, 86, 308])] {
        let web = w.get(x, y, z);
        assert_eq!(web, Block::Cobweb);
        let harvest = |held| {
            crate::mining::harvest_state(web, held, false, true)
                .unwrap()
                .drop
        };
        assert_eq!(harvest(0), None);
        assert_eq!(harvest(359), Some(Stack::one(30)));
        grid.slots[i] = harvest(268);
        assert_eq!(grid.slots[i], Some(Stack::one(287)));
    }
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.result(true), Some(Stack::one(346)));
}

#[test]
fn replaying_supply_and_sculk_rolls_preserves_all_existing_slots() {
    use Kind::*;
    for (text, kind, p, extra) in [
        (
            "-5702636963522355570",
            Shipwreck,
            [-366, 63, -184],
            vec![POTATO, POTATO],
        ),
        ("-5702636963522355570", Shipwreck, [-357, 63, -183], vec![]),
        // A center chest would win the side chamber roll twice.
        (
            "-6418105097132774676",
            AncientCity,
            [-328, -19, 120],
            vec![322],
        ),
        (
            "-6418105097132774676",
            AncientCity,
            [-340, -25, 109],
            vec![701],
        ),
        (
            "-9219852540383293424",
            AncientCity,
            [-323, -26, 90],
            vec![199, 701, 701],
        ),
        (
            "-9219852540383293424",
            AncientCity,
            [76, -25, -3],
            vec![199, 199],
        ),
    ] {
        let seed = seed_from_text(text);
        let contents = |g| {
            let mut w = World::with_generator(seed, g);
            let mut life = Life::default();
            assert_eq!(w.chest_source(p), Some(ChestSource::Landmark(kind)));
            assert!(life.open_storage(&mut w, p));
            *life.chest(p).unwrap()
        };
        let old = contents(Generator::Watersheds);
        let new = contents(Generator::Fields);
        let mut items = vec![];
        for (a, b) in old.into_iter().zip(new) {
            if a.is_some() {
                assert_eq!(a, b);
            } else if let Some(stack) = b {
                items.push(stack.id);
            }
        }
        assert_eq!(items, extra);
        if p == [-323, -26, 90] {
            assert!(
                new.iter()
                    .flatten()
                    .filter(|s| s.id == 701)
                    .all(|s| s.count == 2)
            );
        }
        if p[0] == -366 {
            assert!(new.iter().flatten().any(|s| s.id == 682 && s.meta == 12));
        }
    }
}

#[test]
fn enchanted_dungeon_apple_can_finish_the_diet_once_and_stays_looted() {
    let seed = seed_from_text("-7745323188164827483");
    let mut w = World::with_generator(seed, Generator::Fields);
    let p = [116, 75, -411];
    assert_eq!(w.chest_source(p), Some(ChestSource::Dungeon));
    let mut life = Life::default();
    assert!(life.open_storage(&mut w, p));
    let slots = *life.chest(p).unwrap();
    let i = slots
        .iter()
        .position(|s| s == &Some(Stack::one(701)))
        .expect("enchanted apple in unopened dungeon");
    let mut actor = crate::life::Explorer::default();
    // Stand in for a player who has already eaten every other food.
    for id in actor.journal.missing_foods().collect::<Vec<_>>() {
        if id != 701 {
            assert!(!actor.journal.consumed(id));
        }
    }
    assert_eq!(actor.journal.diet_count(), (39, 40));
    actor.pack.items.belt[0] = life.storage_slot(p, i as u8).unwrap().take();
    actor.consume_meal(0, 701, seed);
    assert_eq!(actor.pack.items.belt[0], None);
    assert_eq!(actor.journal.diet_count(), (40, 40));
    assert!(!actor.journal.consumed(701));
    let mut spent = slots;
    spent[i] = None;
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert!(life.open_storage(&mut w, p));
    assert_eq!(life.chest(p), Some(&spent));
}

#[test]
fn city_center_prefers_slot_thirteen_and_cannot_restock_an_empty_store() {
    for (text, p, slot) in [
        ("-6418105097132774676", [-328, -19, 120], 13),
        ("-4705501540433903690", [-232, -19, 72], 0),
    ] {
        let seed = seed_from_text(text);
        let mut w = World::with_generator(seed, Generator::Fields);
        let source = w.chest_source(p);
        assert_eq!(source, Some(ChestSource::Landmark(Kind::AncientCity)));
        let mut legacy = Life::default();
        legacy.prepare_chest(seed, Generator::Watersheds, p, source);
        let old = *legacy.chest(p).unwrap();
        legacy.prepare_chest(seed, Generator::Fields, p, source);
        assert_eq!(legacy.chest(p), Some(&old));
        let mut expected = old;
        if slot != 13 {
            assert_eq!(old[13].unwrap().id, 331);
        }
        assert!(expected[slot].replace(Stack::one(322)).is_none());
        let mut current = Life::default();
        assert!(current.open_storage(&mut w, p));
        assert_eq!(current.chest(p), Some(&expected));
        current.environment.chests.insert(p, [None; 27]);
        let saved = serde_json::to_vec(&current).unwrap();
        let mut restored: Life = serde_json::from_slice(&saved).unwrap();
        assert!(restored.open_storage(&mut w, p));
        assert_eq!(restored.chest(p), Some(&[None; 27]));
    }
}

#[test]
fn ocean_ruin_rods_follow_the_stamped_size_and_only_the_first_open() {
    use crate::enchant::{LUCK_OF_THE_SEA, LURE};
    use Kind::{ColdOceanRuins, WarmOceanRuins};

    // Each fixture's ticket would change from hit to miss or vice versa
    // if the two small buildings used the same pool as a single large one.
    for (seed, p, kind, prize) in [
        (
            "-4705501540433903690",
            [79, 47, 87],
            ColdOceanRuins,
            Some((LURE, 1)),
        ),
        (
            "-8809209574234707042",
            [71, 39, 51],
            WarmOceanRuins,
            Some((34, 1)),
        ),
        (
            "-5536087496935070105",
            [132, 47, -178],
            ColdOceanRuins,
            Some((34, 2)),
        ),
        (
            "-8900736866070830078",
            [88, 50, 341],
            WarmOceanRuins,
            Some((LUCK_OF_THE_SEA, 2)),
        ),
        ("-7791491794030490838", [38, 50, -210], ColdOceanRuins, None),
    ] {
        let seed = seed_from_text(seed);
        let mut w = World::with_generator(seed, Generator::Fields);
        let source = Some(ChestSource::Landmark(kind));
        assert_eq!(w.chest_source(p), source);
        let mut old = Life::default();
        old.prepare_chest(seed, Generator::Watersheds, p, source);
        let baseline = *old.chest(p).unwrap();
        let mut life = Life::default();
        if kind == WarmOceanRuins {
            // Both warm chests start buried. A blocked lid cannot roll stock.
            assert!(!life.open_storage(&mut w, p));
            assert!(life.chest(p).is_none());
            let [x, y, z] = p;
            w.set(x, y + 1, z, Block::Air);
        }
        assert!(life.open_storage(&mut w, p));
        let original = *life.chest(p).unwrap();
        let mut taken = original;
        if let Some((spell, level)) = prize {
            let rod = taken
                .iter_mut()
                .find(|slot| slot.is_some_and(|s| s.id == 346))
                .and_then(Option::take)
                .expect("missing ruin rod");
            assert!(rod.valid());
            assert_eq!((rod.count, rod.damage()), (1, 0));
            assert_eq!(rod.spells().names().count(), 1);
            assert_eq!(rod.spells().level(spell), level);
        }
        assert_eq!(taken, baseline);
        for slots in [original, taken] {
            life.environment.chests.insert(p, slots);
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            assert!(life.open_storage(&mut w, p));
            assert_eq!(life.chest(p), Some(&slots));
        }
    }
}

#[test]
fn ocean_ruin_rods_use_five_tickets_per_pool_and_one_supported_enchantment() {
    // 276 covers both the 12-ticket and 23-ticket tables an integral number of times.
    for (large, rolls) in [(false, 23), (true, 12)] {
        let mut spells = std::collections::BTreeSet::new();
        let mut hits = 0;
        for roll in 0..276 {
            let mut slots = [Some(Stack::one(265)); 27];
            slots[26] = None;
            ruin(&mut slots, roll, large);
            if let Some(rod) = slots[26] {
                assert!(rod.valid());
                assert_eq!((rod.id, rod.count, rod.damage()), (346, 1, 0));
                assert_eq!(rod.spells().names().count(), 1);
                spells.insert(rod.spells().names().next().unwrap());
                hits += 1;
            }
            assert_eq!(&slots[..26], &[Some(Stack::one(265)); 26]);
        }
        assert_eq!(hits, 5 * rolls);
        assert_eq!(spells.len(), 9);
    }
}
