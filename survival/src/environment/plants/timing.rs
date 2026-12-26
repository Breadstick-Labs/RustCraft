//! Scheduled field draws, including idle ticks and checkpoints at a column seam.
use super::growth::reload;
use super::*;
use Block::*;
use rustcraft_voxel::Generator;

const ROOT: Cell = [15, 110, 0];
const NEAR: [Point; 2] = [[15.5, 110., 3.5], [16.5, 110., 3.5]];

#[test]
fn pods_and_bushes_follow_the_same_field_clock_with_one_or_two_players() {
    // The first two local rolls are 0 and 1 modulo five. The first
    // succeeds, the second must miss even with two nearby players.
    for players in [&NEAR[..1], &NEAR[..]] {
        for plant in [CocoaEast, SweetBerryBush] {
            let mut env = Environment::default();
            let mut w = World::with_generator(74, Generator::End);
            if plant == CocoaEast {
                let [x, y, z] = add(ROOT, plant.support().unwrap());
                w.set(x, y, z, JungleLog);
            } else {
                w.set(15, 109, 0, Dirt);
                w.set(19, 110, 0, Stone);
                w.set(19, 111, 0, Torch);
                assert_eq!(w.light_at(add(ROOT, UP), 0), 10);
            }
            w.set(15, 110, 0, plant);
            let mut current = plant;
            let mut changes = Vec::new();
            for t in 1..=14_221 {
                env.tick_plants(&mut w, t, 18000, players);
                let next = get(&mut w, ROOT);
                if next != current {
                    changes.push((t, next));
                    current = next;
                }
                if players.len() == 2 && t == 800 {
                    reload(&mut w, &mut env);
                }
            }
            if plant == CocoaEast {
                assert_eq!(changes, [(546, Cocoa1East), (1582, Cocoa2East)]);
            } else {
                assert_eq!(
                    changes,
                    [
                        (546, SweetBerryBush1),
                        (1582, SweetBerryBush2),
                        (14_221, SweetBerryBush3)
                    ]
                );
            }
        }
    }
}

#[test]
fn berry_bush_needs_ten_overhead_for_natural_growth_but_meal_works_in_shade() {
    let mut w = World::with_generator(74, Generator::End);
    let mut env = Environment::default();
    w.set(15, 109, 0, Dirt);
    w.set(15, 110, 0, SweetBerryBush);
    w.set(19, 109, 0, Stone);
    w.set(19, 110, 0, Torch);
    assert_eq!(w.light_at(ROOT, 0), 10);
    assert_eq!(w.light_at(add(ROOT, UP), 0), 9);
    for t in 1..=546 {
        env.tick_plants(&mut w, t, 18000, &NEAR);
    }
    assert_eq!(get(&mut w, ROOT), SweetBerryBush);
    w.set(15, 111, 0, Stone);
    assert!(env.fertilize_at(&mut w, 547, ROOT));
    assert_eq!(get(&mut w, ROOT), SweetBerryBush1);
}

#[test]
fn the_first_field_draw_extends_only_the_growing_tip() {
    // Seed 74 draws this cell for the first time at tick 546, with
    // a growth roll of zero modulo 100 and a berry roll of five.
    let vine = Block::cave_vine;
    for players in [&NEAR[..1], &NEAR[..]] {
        for (base, plant, top, result) in [
            (
                Air,
                vine(Some(24), false),
                Stone,
                [vine(Some(25), true), vine(None, false), Stone],
            ),
            (
                Stone,
                Block::kelp(24),
                Water,
                [Stone, KelpPlant, Block::kelp(25)],
            ),
            (
                EndStone,
                ChorusFlower,
                Air,
                [EndStone, ChorusPlant, ChorusFlower],
            ),
        ] {
            let mut w = World::with_generator(74, Generator::End);
            let mut env = Environment::default();
            w.set(15, 109, 0, base);
            w.set(15, 110, 0, plant);
            w.set(15, 111, 0, top);
            for t in 1..546 {
                env.tick_plants(&mut w, t, 18000, players);
                if players.len() == 2 && t == 273 {
                    reload(&mut w, &mut env);
                }
            }
            let column = |w: &mut World| [109, 110, 111].map(|y| w.get(15, y, 0));
            assert_eq!(column(&mut w), [base, plant, top]);
            env.tick_plants(&mut w, 546, 18000, players);
            assert_eq!(column(&mut w), result);
        }
    }
}

#[test]
fn mushroom_spread_and_cane_age_survive_a_mid_cycle_restart() {
    for players in [&NEAR[..1], &NEAR[..]] {
        for (plant, ground) in [
            (BrownMushroom, Mycelium),
            (RedMushroom, Mycelium),
            (SugarCane, Sand),
            (SugarCane, Mud),
        ] {
            let mut env = Environment::default();
            let (mut w, target, tick) = if plant == SugarCane {
                let mut w = World::with_generator(2, Generator::End);
                w.set(15, 109, 0, ground);
                w.set(16, 109, 0, Water);
                (w, add(ROOT, UP), 12_224) // sixteenth draw
            } else {
                let mut w = World::with_generator(36, Generator::End);
                for x in 10..=20 {
                    for z in -5..=5 {
                        w.set(x, 109, z, ground);
                    }
                }
                (w, [17, 110, 0], 2388) // first draw, successful walk east
            };
            w.set(15, 110, 0, plant);
            for t in 1..tick {
                env.tick_plants(&mut w, t, 18000, players);
                if players.len() == 2 && t == tick / 2 {
                    reload(&mut w, &mut env);
                }
            }
            assert_eq!(get(&mut w, target), Air);
            if plant == SugarCane {
                assert_eq!(env.growth[&ROOT], 15);
            }
            env.tick_plants(&mut w, tick, 18000, players);
            assert_eq!(get(&mut w, ROOT), plant);
            assert_eq!(get(&mut w, target), plant);
        }
    }
}

#[test]
fn pollen_finishes_each_eligible_crop_once_and_preserves_vine_age() {
    let mut w = World::with_generator(74, Generator::End);
    let mut env = Environment::default();
    w.set(15, 109, 0, Farmland);
    let vine = Block::cave_vine;
    for (young, ripe) in [
        (Block::wheat(6), Wheat),
        (Carrots6, Carrots7),
        (Potatoes6, Potatoes7),
        (Beetroots2, Beetroots3),
        (PumpkinStem.stem_at(6), PumpkinStem),
        (MelonStem.stem_at(6), MelonStem),
        (SweetBerryBush2, SweetBerryBush3),
        (TorchflowerCrop1, Torchflower),
        (vine(None, false), vine(None, true)),
        (vine(Some(16), false), vine(Some(16), true)),
    ] {
        w.set(15, 110, 0, young);
        assert!(env.pollinate(&mut w, 1, ROOT), "{young:?}");
        assert_eq!(get(&mut w, ROOT), ripe);
        assert!(!env.pollinate(&mut w, 2, ROOT));
    }
    for plant in [
        CocoaEast,
        SugarCane,
        ChorusFlower,
        BrownMushroom,
        Kelp,
        NetherWart,
    ] {
        w.set(15, 110, 0, plant);
        assert!(!env.pollinate(&mut w, 3, ROOT));
        assert_eq!(get(&mut w, ROOT), plant);
    }
}

#[test]
fn repeated_draws_of_one_cell_have_separate_growth_chances() {
    // The section sampler hits each of these positions twice in its tick.
    // Cover a first-only success, a second-only success, both and neither.
    for players in [&NEAR[..1], &NEAR[..]] {
        for (t, [x, y, z], age) in [
            (2374, [14, 110, 13], 1),
            (10041, [12, 106, 0], 1),
            (14101, [14, 100, 11], 2),
            (2976, [12, 101, 10], 0),
        ] {
            for plant in [SweetBerryBush, CocoaEast] {
                let mut w = World::with_generator(151402, Generator::End);
                let mut env = Environment::default();
                let expected = if plant == SweetBerryBush {
                    w.set(x, y - 1, z, Dirt);
                    w.set(x, y + 2, z, Glowstone);
                    Block::sweet_berry_bush(age)
                } else {
                    let [a, b, c] = add([x, y, z], plant.support().unwrap());
                    w.set(a, b, c, JungleLog);
                    Block::cocoa(1, age)
                };
                w.set(x, y, z, plant);
                env.tick_plants(&mut w, t, 18000, players);
                assert_eq!(w.get(x, y, z), expected, "{plant:?}, tick {t}");
            }
        }
    }
}

#[test]
fn duplicate_field_draws_do_not_replay_a_winning_or_losing_roll() {
    for (t, [x, y, z], age) in [
        (54298, [13, 105, 11], 1),
        (7796, [12, 99, 12], 1),
        (53693, [0, 105, 13], 2),
        (2374, [14, 110, 13], 0),
    ] {
        for (plant, expected) in [
            (Wheat0, Block::wheat(age)),
            (PumpkinStem.stem_at(0), PumpkinStem.stem_at(age)),
            (MelonStem.stem_at(0), MelonStem.stem_at(age)),
        ] {
            let mut w = World::with_generator(151402, Generator::End);
            let mut env = Environment::default();
            w.set(x, y - 1, z, Farmland);
            w.set(x, y, z, plant);
            w.set(x, y + 1, z, Glowstone);
            // Only the dry center is tilled, so each draw has one chance in 13.
            assert_eq!(crop_chance(&mut w, &env, [x, y, z]), 13);
            env.tick_plants(&mut w, t, 18000, &NEAR);
            assert_eq!(w.get(x, y, z), expected, "{plant:?}, tick {t}");
        }
    }
}
