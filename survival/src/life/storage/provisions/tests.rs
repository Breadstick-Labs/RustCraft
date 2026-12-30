use super::super::Life;
use super::*;
use rustcraft_voxel::{Block, World, seed_from_text};

mod landmarks;
mod rooms;
mod settlements;
mod shoreline;

// Retain the location and full count of the former blue mineral.
fn fields_prize(s: Stack) -> Stack {
    if (s.id, s.meta) == (351, 4) {
        Stack {
            count: s.count,
            ..Stack::one(775)
        }
    } else {
        s
    }
}

#[test]
fn only_new_unopened_stores_receive_provisions_without_displacing_prizes() {
    let p = [-28, -7, 19];
    for (source, expected) in [
        (
            ChestSource::Dungeon,
            &[
                287,
                296,
                297,
                322,
                325,
                352,
                361,
                362,
                367,
                403,
                BEETROOT_SEEDS,
                701,
                2257,
                2275,
            ][..],
        ),
        (
            ChestSource::Mine,
            &[199, 297, 361, 362, 403, BEETROOT_SEEDS, 322, 701, 2271],
        ),
        (
            ChestSource::Landmark(Kind::DesertPyramid),
            &[287, 322, 352, 367, 375, 403, 701, 746],
        ),
        (
            ChestSource::Landmark(Kind::RuinedPortal),
            &[322, 382, 584, 701],
        ),
        (
            ChestSource::Landmark(Kind::JunglePyramid),
            &[352, 367, 403, 760],
        ),
        (
            ChestSource::Landmark(Kind::Igloo),
            &[260, 296, 322, 367, 2274],
        ),
        (
            ChestSource::Landmark(Kind::TrialChambers),
            &[199, 262, BAKED_POTATO, 335, 351, 373],
        ),
        (
            ChestSource::Landmark(Kind::BuriedTreasure),
            &[350, crate::fish::COOKED_SALMON, 373],
        ),
        (
            ChestSource::Landmark(Kind::PillagerOutpost),
            &[287, 296, crate::alchemy::CARROT, POTATO, 403, 752, 841],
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
            if source == ChestSource::Mine {
                // A mine has just one draw for a book, a name tag or either apple.
                assert!(
                    chest
                        .iter()
                        .flatten()
                        .filter(|s| matches!(s.id, 322 | 403 | 421 | 701))
                        .count()
                        <= 1
                );
            }
            if source == ChestSource::Landmark(Kind::Igloo) {
                assert_eq!(chest.iter().flatten().filter(|s| s.id == 322).count(), 1);
            }
            for (original, actual) in baseline.into_iter().zip(chest) {
                let replaced = original.is_some_and(|s| match source {
                    ChestSource::Mine => matches!(s.id, 297 | 361 | 362),
                    ChestSource::Landmark(Kind::PillagerOutpost | Kind::Igloo) => {
                        matches!(s.id, 260 | 287 | 297)
                    }
                    ChestSource::Landmark(Kind::BuriedTreasure) => s.id == 297,
                    ChestSource::Landmark(
                        Kind::DesertPyramid | Kind::JunglePyramid | Kind::TrialChambers,
                    ) => s.id == 287,
                    ChestSource::Dungeon => matches!(s.id, 287 | 296 | 297 | 325),
                    _ => false,
                });
                if original.is_some() && !replaced {
                    assert_eq!(original.map(fields_prize), actual);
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
fn trial_supply_keeps_food_slots_and_splits_drinkable_pairs() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};
    let source = ChestSource::Landmark(Kind::TrialChambers);
    let p = [1, 2, 3];
    // Both draws hit the potion ticket before the older food ticket.
    for (seed, food, count, kind) in [
        (1332, BAKED_POTATO, 4, Potion::Regeneration),
        (2428, 199, 10, Potion::Strength),
    ] {
        let mut life = Life::default();
        let mut expected = super::super::initial_contents(seed, p, source);
        let bottle = Formula::find(kind, Grade::Base)
            .unwrap()
            .stack(Delivery::Drink);
        for s in [
            Stack {
                count,
                ..Stack::one(food)
            },
            bottle,
            bottle,
            Stack {
                count: 5,
                ..crate::life::BONE_MEAL
            },
        ] {
            assert!(s.valid());
            *expected.iter_mut().find(|s| s.is_none()).unwrap() = Some(s);
        }
        // The old string occupied slot one before the food was placed.
        assert_eq!(
            expected[1].take(),
            Some(Stack {
                count: 2,
                ..Stack::one(287)
            })
        );
        life.prepare_chest(seed, Generator::Fields, p, Some(source));
        assert_eq!(life.chest(p), Some(&expected));
    }
}

#[test]
fn trial_milk_can_be_drunk_once_and_stays_looted() {
    let seed = seed_from_text("-7407465778742464271");
    let mut w = World::with_generator(seed, Generator::Fields);
    let p = [204, -18, 274];
    assert_eq!(
        w.chest_source(p),
        Some(ChestSource::Landmark(Kind::TrialChambers))
    );
    let mut life = Life::default();
    assert!(life.open_storage(&mut w, p));
    let mut expected = *life.chest(p).unwrap();
    let i = expected
        .iter()
        .position(|s| *s == Some(Stack::one(335)))
        .unwrap();
    expected[i] = None;
    assert!(!expected.contains(&Some(Stack::one(335))));
    let mut actor = crate::life::Explorer::default();
    let full = Some(Stack {
        count: 64,
        ..Stack::one(265)
    });
    actor.pack.items.belt.fill(full);
    actor.pack.items.bag.fill(full);
    actor.pack.items.belt[0] = life.storage_slot(p, i as u8).unwrap().take();
    actor.consume_meal(0, 335, seed);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
    assert!(life.entities.is_empty());
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert!(life.open_storage(&mut w, p));
    assert_eq!(life.chest(p), Some(&expected));
}

#[test]
fn portal_keeps_the_enchanted_slot_when_all_food_tickets_hit() {
    // The carrot, melon and ordinary apple tickets precede the enchanted
    // apple in this stream. Existing loot must still take the same slots.
    let seed = 16109;
    let p = [-28, -7, 19];
    let source = Some(ChestSource::Landmark(Kind::RuinedPortal));
    let mut old = Life::default();
    old.prepare_chest(seed, Generator::Watersheds, p, source);
    let mut expected = *old.chest(p).unwrap();
    for (id, count) in [(701, 1), (584, 12), (382, 5), (322, 1)] {
        *expected.iter_mut().find(|s| s.is_none()).unwrap() = Some(Stack {
            count,
            ..Stack::one(id)
        });
    }
    let mut life = Life::default();
    life.prepare_chest(seed, Generator::Fields, p, source);
    assert_eq!(life.chest(p), Some(&expected));
}

#[test]
fn ruined_portals_supply_both_brewing_ingredients() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion, brew};
    let bottle = |kind| {
        Formula::find(kind, Grade::Base)
            .unwrap()
            .stack(Delivery::Drink)
    };
    for (seed, p, id, count, result) in [
        (
            "-7902329861797224913",
            [376, 79, -268],
            382,
            6,
            Potion::Healing,
        ),
        (
            "-7129400907814519375",
            [-300, 17, -342],
            584,
            5,
            Potion::NightVision,
        ),
    ] {
        let mut w = World::with_generator(seed_from_text(seed), Generator::Fields);
        assert_eq!(
            w.chest_source(p),
            Some(ChestSource::Landmark(Kind::RuinedPortal))
        );
        let mut life = Life::default();
        assert!(life.open_storage(&mut w, p));
        let chest = life.chest(p).unwrap();
        let ingredient = chest.iter().flatten().find(|s| s.id == id).unwrap();
        assert_eq!(ingredient.count, count);
        if id == 584 {
            assert!(chest.contains(&Some(Stack::one(322))));
        }
        assert_eq!(
            brew(bottle(Potion::Awkward), ingredient.id),
            Some(bottle(result))
        );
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
                assert!(stack.valid() && (lo..=hi).contains(&stack.count));
                // Only city potions have nonzero metadata in these pools.
                assert_eq!(stack.meta, if stack.id == 373 { 8225 } else { 0 });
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
    let room = |supply: f64, rare: f64| {
        [
            (287, 1, 8, 0.75),
            (352, 1, 8, 0.75),
            (367, 1, 8, 0.75),
            (296, 1, 4, 50. / supply),
            (297, 1, 1, 50. / supply),
            (325, 1, 1, 25. / supply),
            (361, 2, 4, 25. / supply),
            (362, 2, 4, 25. / supply),
            (BEETROOT_SEEDS, 2, 4, 25. / supply),
            (322, 1, 1, 30. / rare),
            (701, 1, 1, 4. / rare),
        ]
    };
    check(
        |c, s| add(s, [1, 2, 3], ChestSource::Dungeon, c),
        &room(125., 144.),
    );
    check(
        |c, s| room_loot(c, s, mix(s ^ 0x66_6f6f_6401), true),
        &room(175., 107.),
    );
    check(
        |c, s| add(s, [1, 2, 3], ChestSource::Mine, c),
        &[
            (297, 1, 3, 45. / 98.),
            (199, 3, 6, 45. / 98.),
            (362, 2, 4, 30. / 98.),
            (361, 2, 4, 30. / 98.),
            (BEETROOT_SEEDS, 2, 4, 30. / 98.),
            (322, 1, 1, 20. / 71.),
            (701, 1, 1, 1. / 71.),
        ],
    );
    check(
        |c, s| add(s, [1, 2, 3], ChestSource::Landmark(Kind::DesertPyramid), c),
        &[
            (287, 1, 8, 0.8),
            (322, 1, 1, 60. / 247.),
            (352, 1, 8, 75. / 247. + 0.8),
            (367, 1, 8, 75. / 247. + 0.8),
            (375, 1, 3, 75. / 247.),
            (701, 1, 1, 6. / 247.),
        ],
    );
    check(
        |c, s| add(s, [1, 2, 3], ChestSource::Landmark(Kind::JunglePyramid), c),
        &[(352, 4, 6, 80. / 89.), (367, 3, 7, 64. / 89.)],
    );
    check(
        |c, s| {
            add(
                s,
                [1, 2, 3],
                ChestSource::Landmark(Kind::PillagerOutpost),
                c,
            )
        },
        &[
            (296, 3, 5, 17.5 / 17.),
            (POTATO, 2, 5, 12.5 / 17.),
            (CARROT, 3, 5, 12.5 / 17.),
            (287, 1, 6, 10. / 22.),
        ],
    );
    check(
        |c, s| add(s, [1, 2, 3], ChestSource::Landmark(Kind::RuinedPortal), c),
        &[
            (322, 1, 1, 90. / 398.),
            (382, 4, 12, 30. / 398.),
            (584, 4, 12, 30. / 398.),
            (701, 1, 1, 6. / 398.),
        ],
    );
    check(
        |c, s| camp(c, s, Block::Barrel),
        &[
            (346, 1, 1, 1. / 3.),
            (296, 1, 4, 6. / 14.),
            (352, 2, 4, 6. / 14.),
            (281, 1, 2, 6. / 14.),
            (297, 1, 3, 6. / 14.),
            (30, 1, 1, 6. / 14.),
            (374, 1, 3, 6. / 14.),
            (287, 1, 2, 6. / 14.),
        ],
    );
    check(
        |c, s| camp(c, s, Block::Chest),
        &[
            (346, 1, 1, 5. / 16.),
            (352, 2, 4, 5. / 16.),
            (30, 1, 1, 5. / 16.),
            (374, 1, 4, 5. / 16.),
            (325, 1, 1, 2. / 10.),
        ],
    );
    // Concealed chest drinks have distinct metadata, checked in settlements.
    check(
        |c, s| house(c, s, Biome::Plains),
        &[
            (POTATO, 1, 7, 55. / 43.),
            (297, 1, 4, 55. / 43.),
            (260, 1, 5, 55. / 43.),
        ],
    );
    check(
        |c, s| house(c, s, Biome::Desert),
        &[(296, 1, 7, 55. / 36.), (297, 1, 4, 55. / 36.)],
    );
    check(
        |c, s| house(c, s, Biome::Savanna),
        &[
            (295, 1, 5, 55. / 46.),
            (297, 1, 4, 55. / 46.),
            (325, 1, 1, 5.5 / 46.),
        ],
    );
    check(
        |c, s| house(c, s, Biome::Taiga),
        &[
            (POTATO, 1, 7, 55. / 54.),
            (297, 1, 4, 55. / 54.),
            (SWEET_BERRIES, 1, 7, 27.5 / 54.),
            (361, 1, 5, 27.5 / 54.),
            (PUMPKIN_PIE, 1, 1, 5.5 / 54.),
        ],
    );
    check(
        |c, s| house(c, s, Biome::IcePlains),
        &[
            (POTATO, 1, 7, 55. / 53.),
            (297, 1, 4, 55. / 53.),
            (BEETROOT_SEEDS, 1, 5, 55. / 53.),
            (BEETROOT_SOUP, 1, 1, 5.5 / 53.),
        ],
    );
    check(
        city,
        &[
            (199, 1, 15, 22.5 / 87.),
            (701, 1, 2, 7.5 / 87.),
            (352, 1, 15, 37.5 / 87.),
            (373, 1, 1, 75. / 87.),
            // A mean of 7.5 rolls for the regular pool. Ward and
            // Silence use a separate single draw after the existing loot.
            (2256, 1, 1, 15. / 87.),
            (2257, 1, 1, 15. / 87.),
            (2275, 1, 1, 7.5 / 87.),
            (841, 1, 3, 22.5 / 87.),
            (818, 1, 3, 30. / 87.),
            (817, 1, 3, 30. / 87.),
            (754, 1, 1, 1. / 80.),
            (758, 1, 1, 4. / 80.),
        ],
    );
    check(
        ship,
        &[
            (POTATO, 2, 6, 45.5 / 84.),
            (POISONOUS_POTATO, 2, 6, 45.5 / 84.),
            (CARROT, 4, 8, 45.5 / 84.),
            (296, 8, 21, 45.5 / 84.),
            (86, 1, 3, 13. / 84.),
            (367, 5, 24, 32.5 / 84.),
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
fn replaying_supply_and_sculk_rolls_preserves_unrelated_slots() {
    use Kind::*;
    for (text, kind, p, extra) in [
        (
            "-5702636963522355570",
            Shipwreck,
            [-366, 63, -184],
            vec![POTATO, POTATO],
        ),
        (
            "-5702636963522355570",
            Shipwreck,
            [-357, 63, -183],
            vec![823],
        ),
        // All three chests roll a flesh ticket. Only the supply chest
        // can pay it, after the earlier potato and stew slots.
        (
            "-7807763416794670390",
            Shipwreck,
            [424, 63, 18],
            vec![POTATO, POISONOUS_POTATO, 367],
        ),
        (
            "-7807763416794670390",
            Shipwreck,
            [423, 63, 27],
            vec![823, 745],
        ),
        ("-7807763416794670390", Shipwreck, [422, 60, 34], vec![745]),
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
            vec![701, 841, 754, 403],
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
            vec![199, 352, 199, 841],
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
            if kind == Shipwreck && a.is_some_and(|s| s.id == 297) {
                assert_eq!(b, None);
            } else if a.is_some_and(|s| kind != AncientCity || s.id != 287) {
                assert_eq!(a.map(fields_prize), b);
            } else if let Some(stack) = b {
                items.push(stack.id);
            }
        }
        assert_eq!(items, extra);
        if p == [-340, -25, 109] {
            // The two old stacks occupy slots three and four. The side
            // chamber book follows the apple, experience and trim rewards.
            assert_eq!(new[5], Stack::checked(403, 1041, 1));
            assert_eq!(new[5].unwrap().spells().level(2), 1);
        }
        if p == [-323, -26, 90] {
            assert!(
                new.iter()
                    .flatten()
                    .filter(|s| s.id == 701)
                    .all(|s| s.count == 2)
            );
        }
        if p == [424, 63, 18] {
            assert!(old.iter().flatten().any(|s| s.id == 682));
            assert!(new.contains(&Some(Stack {
                count: 16,
                ..Stack::one(367)
            })));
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

    // The first five rod tickets change from hit to miss or vice versa
    // if the two small buildings use the same pool as a single large one.
    for (seed, p, kind, prize, supplies) in [
        (
            "-4705501540433903690",
            [79, 47, 87],
            ColdOceanRuins,
            Some((LURE, 1)),
            &[(296, 3), (296, 3)][..],
        ),
        (
            "-8809209574234707042",
            [71, 39, 51],
            WarmOceanRuins,
            Some((34, 1)),
            &[(296, 3)],
        ),
        (
            "-5536087496935070105",
            [132, 47, -178],
            ColdOceanRuins,
            Some((34, 2)),
            &[],
        ),
        (
            "-8900736866070830078",
            [88, 50, 341],
            WarmOceanRuins,
            Some((LUCK_OF_THE_SEA, 2)),
            &[(296, 2)],
        ),
        (
            "-7791491794030490838",
            [38, 50, -210],
            ColdOceanRuins,
            None,
            &[(823, 1), (296, 2)],
        ),
        (
            "-6278528594389399810",
            [-162, 32, -452],
            ColdOceanRuins,
            None,
            &[(322, 1), (296, 2)],
        ),
        (
            "-8900736866070830078",
            [29, 39, -490],
            ColdOceanRuins,
            Some((LUCK_OF_THE_SEA, 2)),
            &[(367, 1), (296, 3), (367, 1)],
        ),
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
        let mut expected = baseline.map(|slot| slot.map(fields_prize));
        if let Some((spell, level)) = prize {
            let rod = original
                .iter()
                .flatten()
                .find(|s| s.id == 346)
                .copied()
                .expect("missing ruin rod");
            assert!(rod.valid());
            assert_eq!((rod.count, rod.damage()), (1, 0));
            assert_eq!(rod.spells().names().count(), 1);
            assert_eq!(rod.spells().level(spell), level);
            *expected.iter_mut().find(|s| s.is_none()).unwrap() = Some(rod);
        }
        for &(id, count) in supplies {
            *expected.iter_mut().find(|s| s.is_none()).unwrap() = Some(Stack {
                count,
                ..Stack::one(id)
            });
        }
        for slot in &mut expected {
            if slot.is_some_and(|s| s.id == 297) {
                *slot = None;
            }
        }
        assert_eq!(original, expected);
        for slots in [original, baseline] {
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
        let mut maps = 0;
        for roll in 0..276 {
            let mut slots = [Some(Stack::one(265)); 27];
            slots[26] = None;
            ruin(&mut slots, roll, large);
            if large && roll.is_multiple_of(23) {
                assert_eq!(slots[26], Some(Stack::one(322)));
            } else if (large && roll % 23 >= 13) || (!large && roll % 12 >= 7) {
                assert_eq!(slots[26], Some(Stack::one(823)));
                maps += 1;
            } else if let Some(rod) = slots[26] {
                assert!(rod.valid());
                assert_eq!((rod.id, rod.count, rod.damage()), (346, 1, 0));
                assert_eq!(rod.spells().names().count(), 1);
                spells.insert(rod.spells().names().next().unwrap());
                hits += 1;
            }
            assert_eq!(&slots[..26], &[Some(Stack::one(265)); 26]);
        }
        assert_eq!(hits, 5 * rolls);
        assert_eq!(maps, if large { 10 * rolls } else { 5 * rolls });
        assert_eq!(spells.len(), 9);
    }
}

#[test]
fn regional_end_city_seeds_only_fill_unopened_generated_chests() {
    let seed = 3905553;
    let mut w = World::with_generator(seed, Generator::RegionalEnd);
    let source = ChestSource::Landmark(Kind::EndCity);
    for (p @ [x, y, z], seeds) in [([-929, 76, -1177], 2), ([-929, 76, -1179], 0)] {
        assert_eq!(w.chest_source(p), Some(source));
        let old = super::super::initial_contents(seed, p, source);
        let mut expected = old;
        if seeds > 0 {
            *expected.iter_mut().find(|s| s.is_none()).unwrap() = Some(Stack {
                count: seeds,
                ..Stack::one(BEETROOT_SEEDS)
            });
        }
        let mut life = Life::default();
        life.prepare_storage(&mut w, p);
        assert_eq!(life.chest(p), Some(&expected));
        for slots in [expected, old, [None; 27]] {
            life.environment.chests.insert(p, slots);
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.prepare_storage(&mut w, p);
            assert_eq!(life.chest(p), Some(&slots));
        }
        for generator in [Generator::FurnishedEnd, Generator::RegionalEndWilderness] {
            let mut legacy = Life::default();
            legacy.prepare_chest(seed, generator, p, Some(source));
            assert_eq!(legacy.chest(p), Some(&old));
        }
        w.set(x, y, z, Block::Air);
        w.set(x, y, z, Block::Chest);
        assert_eq!(w.chest_source(p), None);
        let mut replacement = Life::default();
        replacement.prepare_storage(&mut w, p);
        assert_eq!(replacement.chest(p), Some(&[None; 27]));
    }
}

#[test]
fn regional_end_city_seeds_use_two_to_six_full_pool_draws() {
    let p = [1, 2, 3];
    let source = ChestSource::Landmark(Kind::EndCity);
    let mut life = Life::default();
    let mut stacks = 0;
    let mut most = 0;
    let mut counts = std::collections::BTreeSet::new();
    for seed in 0..2048 {
        life.environment.chests.remove(&p);
        life.prepare_chest(seed, Generator::RegionalEnd, p, Some(source));
        let mut n = 0;
        let old = super::super::initial_contents(seed, p, source);
        for (before, after) in old.into_iter().zip(*life.chest(p).unwrap()) {
            if before.is_some() {
                assert_eq!(before, after);
            } else if let Some(stack) = after {
                assert!(stack.valid());
                if stack.id == crate::trim::SPIRE {
                    assert_eq!(stack, Stack::one(crate::trim::SPIRE));
                    continue;
                }
                assert_eq!((stack.id, stack.meta), (BEETROOT_SEEDS, 0));
                counts.insert(stack.count);
                n += 1;
            }
        }
        most = most.max(n);
        stacks += n;
    }
    assert_eq!(counts, (1..=10).collect());
    assert!((2..=6).contains(&most));
    // Mean four rolls, weight 5 of 89, within ten percent.
    let expected = 2048 * 4 * 5 / 89;
    assert!((expected - expected / 10..=expected + expected / 10).contains(&stacks));
}

#[test]
fn mine_bread_and_seeds_use_only_the_shared_supply_pool_for_new_stores() {
    let source = ChestSource::Mine;
    let p = [-173, 18, -229];
    let seed = -7407465778742464271i64 as u64;
    let mut l = Life::default();
    l.prepare_chest(seed, Generator::Watersheds, p, Some(source));
    let old = *l.chest(p).unwrap();
    assert!(old.iter().flatten().any(|s| s.id == 361 && s.count == 1));
    l.prepare_chest(seed, Generator::Fields, p, Some(source));
    assert_eq!(l.chest(p), Some(&old));
    for (seed, p) in std::iter::once((-6563081899685826520i64 as u64, [-440, -33, -68]))
        .chain(std::iter::once(seed).chain(0..512).map(|s| (s, p)))
    {
        let mut l = Life::default();
        l.prepare_chest(seed, Generator::Fields, p, Some(source));
        let slots = l.chest(p).unwrap();
        let mut supplies = slots
            .iter()
            .flatten()
            .filter(|s| matches!(s.id, 199 | 297 | 361 | 362 | BEETROOT_SEEDS));
        assert!(supplies.clone().count() <= 4, "{seed} {p:?} {slots:?}");
        assert!(
            supplies.all(|s| match s.id {
                199 => (3..=6).contains(&s.count),
                297 => (1..=3).contains(&s.count),
                _ => (2..=4).contains(&s.count),
            }),
            "{seed}"
        );
    }
}
