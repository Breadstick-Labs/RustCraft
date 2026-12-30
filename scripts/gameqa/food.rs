//! Food journeys share the seed, command and checkpoint helpers in journeys.rs.
use super::*;

#[test]
fn wild_berries_regrow_after_reload() {
    use rustcraft_survival::{life::FieldAction, orchard::SWEET_BERRIES};
    use rustcraft_voxel::{player::standing_on, seed_from_text};

    // Start beside a natural taiga bush. Only the fertilizer is supplied.
    const BUSH: [i32; 3] = [30, 72, 2];
    let seed = seed_from_text("-5054179830369935155");
    let mut g = Game {
        world: World::new(seed),
        life: Life::default(),
        actor: Explorer::default(),
        player: Player::new(seed),
    };
    g.life.rules.spawn_animals = false;
    g.life.rules.spawn_monsters = false;
    g.life.set_world_time(6000);
    g.actor.vitals.food = 15;
    g.actor.vitals.saturation = 0.;
    let fertilizer = |count| {
        Some(Stack {
            id: 351,
            meta: 15,
            count,
        })
    };
    g.actor.pack.items.belt[1] = fertilizer(3);
    let [x, y, z] = BUSH;
    assert_eq!(g.world.get(x, y, z), Block::SweetBerryBush3);
    assert_eq!(g.world.get(x, y - 1, z), Block::Grass);
    // Choose a clear, level neighboring tile and aim low enough to hit young growth too.
    for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        let Some(feet) = standing_on(&mut g.world, [x + dx, y - 1, z + dz]) else {
            continue;
        };
        if feet[1] != y as f32 || g.world.get(x + dx, y, z + dz).sweet_berry_age().is_some() {
            continue;
        }
        g.player.feet = feet;
        g.player.yaw = (-(dx as f32)).atan2(dz as f32);
        g.player.pitch = -0.96;
        if g.player
            .target(&mut g.world)
            .is_some_and(|h| h.cell.to_array() == BUSH)
        {
            break;
        }
    }
    let loose = |life: &Life| {
        life.entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == SWEET_BERRIES => Some(u32::from(s.count)),
                _ => None,
            })
            .sum::<u32>()
    };
    let picked = g.press(0, Command::Use);
    assert_eq!(picked.changed, Some(BUSH));
    assert_eq!(picked.field_action, Some(FieldAction::PickBerries));
    assert_eq!(g.world.get(x, y, z), Block::SweetBerryBush1);
    assert_eq!(loose(&g.life), 3);
    assert_eq!(
        g.player.target(&mut g.world).map(|h| h.cell.to_array()),
        Some(BUSH)
    );
    assert_eq!(g.press(0, Command::Use).changed, None);
    assert_eq!(loose(&g.life), 3);
    g.wait(8);
    assert_eq!(g.actor.pack.items.belt[0], None);
    g.wait(1);
    g.inventory(&[stack(SWEET_BERRIES, 3), fertilizer(3)]);
    assert_eq!(loose(&g.life), 0);

    assert_eq!(
        g.press(1, Command::Use).field_action,
        Some(FieldAction::Grow)
    );
    assert_eq!(g.world.get(x, y, z), Block::SweetBerryBush2);
    g.reload();
    assert_eq!(g.world.get(x, y, z), Block::SweetBerryBush2);
    g.inventory(&[stack(SWEET_BERRIES, 3), fertilizer(2)]);
    // Bone meal at age two must grow the bush instead of picking it.
    assert_eq!(
        g.press(1, Command::Use).field_action,
        Some(FieldAction::Grow)
    );
    assert_eq!(g.world.get(x, y, z), Block::SweetBerryBush3);
    assert_eq!(loose(&g.life), 0);
    // At maturity the same hand picks the crop without spending the last dose.
    assert_eq!(
        g.press(1, Command::Use).field_action,
        Some(FieldAction::PickBerries)
    );
    assert_eq!(g.world.get(x, y, z), Block::SweetBerryBush1);
    assert_eq!(loose(&g.life), 3);
    g.wait(10);
    assert_eq!(loose(&g.life), 0);
    g.inventory(&[stack(SWEET_BERRIES, 6), fertilizer(1)]);
    g.press(0, Command::Eat);
    g.wait(32);
    assert_eq!(g.notice(), Some(Feedback::Ate(SWEET_BERRIES, 2)));
    assert_eq!((g.actor.vitals.food, g.actor.vitals.saturation), (17, 0.4));
    g.inventory(&[stack(SWEET_BERRIES, 5), fertilizer(1)]);
}

#[test]
fn smoker_hoppers_return_the_bucket_and_each_serving_once() {
    const FEED: [i32; 3] = [8, 118, 6];
    const STOVE: [i32; 3] = [8, 117, 6];
    const TRAY: [i32; 3] = [8, 116, 6];
    const COD: u16 = 349;
    const COOKED: u16 = 350;
    let mut g = Game::new(39);
    for (p, b) in [
        (TRAY, Block::Hopper),
        (STOVE, Block::Smoker),
        (FEED, Block::Hopper),
    ] {
        assert!(g.life.change(&mut g.world, p, b));
    }
    g.actor.pack.items.belt[0] = stack(COD, 3);
    g.actor.pack.items.belt[1] = stack(327, 1);

    // A failed attempt to use the fish as fuel must leave both slots alone.
    g.player.pitch = 0.;
    g.press(2, Command::Use);
    assert_eq!(g.actor.station, Station::Furnace(STOVE));
    g.press(2, Command::MoveStack(Slot::Belt(0), Slot::Fuel));
    let stove = g.life.furnace_at(STOVE).unwrap();
    assert_eq!((stove.input, stove.fuel, stove.burn_left), (None, None, 0));
    g.inventory(&[stack(COD, 3), stack(327, 1)]);
    g.press(2, Command::QuickMove(Slot::Belt(1)));
    g.press(2, Command::Close);
    assert_eq!(g.life.furnace_at(STOVE).unwrap().fuel, stack(327, 1));

    g.player.pitch = 0.55;
    g.press(2, Command::Use);
    assert_eq!(g.actor.station, Station::Hopper(FEED));
    g.press(2, Command::QuickMove(Slot::Belt(0)));
    g.inventory(&[]);
    g.press(2, Command::Close); // The first delivery lights the smoker.
    let stove = g.life.furnace_at(STOVE).unwrap();
    assert_eq!(
        (stove.input, stove.fuel, stove.cook_ticks),
        (stack(COD, 1), stack(325, 1), 1)
    );
    g.wait(7);
    g.reload();
    assert_eq!(g.world.get(8, 117, 6), Block::Smoker.furnace_state(true));
    assert_eq!(g.life.hopper(FEED).unwrap()[0], stack(COD, 2));
    assert_eq!(
        g.life.hopper(TRAY).unwrap(),
        &[stack(325, 1), None, None, None, None]
    );
    g.wait(1);
    let stove = g.life.furnace_at(STOVE).unwrap();
    assert_eq!(
        (stove.input, stove.fuel, stove.cook_ticks),
        (stack(COD, 2), None, 9)
    );
    g.wait(90);
    let stove = g.life.furnace_at(STOVE).unwrap();
    assert_eq!(
        (stove.input, stove.cook_ticks, stove.output),
        (stack(COD, 3), 99, None)
    );
    assert_eq!(g.life.hopper(FEED).unwrap(), &[None; 5]);

    // Hoppers run before cooking. The last serving waits at the output
    // across a checkpoint and moves exactly once on the following tick.
    for count in 1..=3 {
        g.wait(1);
        let stove = g.life.furnace_at(STOVE).unwrap();
        assert_eq!((stove.output, stove.cook_ticks), (stack(COOKED, 1), 0));
        if count == 3 {
            g.reload();
            assert_eq!(g.world.get(8, 117, 6), Block::Smoker.furnace_state(true));
            let stove = g.life.furnace_at(STOVE).unwrap();
            assert_eq!(
                (stove.input, stove.output, stove.burn_left),
                (None, stack(COOKED, 1), 9701)
            );
            assert_eq!(g.life.hopper(TRAY).unwrap()[1], stack(COOKED, 2));
        }
        g.wait(1);
        assert_eq!(g.life.furnace_at(STOVE).unwrap().output, None);
        assert_eq!(
            g.life.hopper(TRAY).unwrap(),
            &[stack(325, 1), stack(COOKED, count), None, None, None]
        );
        if count < 3 {
            g.wait(98);
        }
    }

    g.player.pitch = -0.55;
    g.press(2, Command::Use);
    assert_eq!(g.actor.station, Station::Hopper(TRAY));
    for i in [0, 1, 1] {
        g.press(2, Command::QuickMove(Slot::Chest(i)));
    }
    g.press(2, Command::Close);
    assert_eq!(g.life.hopper(TRAY).unwrap(), &[None; 5]);
    g.inventory(&[stack(325, 1), stack(COOKED, 3)]);
    // Three servings earn a whole point, but hopper collection never claims it.
    assert_eq!(g.actor.gear.progress, 0);
    g.press(1, Command::Eat);
    g.wait(32);
    assert_eq!(g.notice(), Some(Feedback::Ate(COOKED, 5)));
    assert_eq!((g.actor.vitals.food, g.actor.vitals.saturation), (20, 6.));
    assert_eq!(g.actor.journal.used[&COOKED], 1);
    g.inventory(&[stack(325, 1), stack(COOKED, 2)]);
}

#[test]
fn last_water_recaptures_a_patterned_fish_after_reload() {
    use rustcraft_survival::fish::{Fish, Pattern, Tropical};
    const POOL: [i32; 3] = [8, 116, 6];
    let mut g = Game::new(78);
    let fish = Fish::Tropical(Tropical::new(Pattern::Betty, 15, 12).unwrap());
    let bucket = fish.bucket(2).unwrap();
    g.world.set(8, 116, 6, Block::Water);
    g.actor.pack.items.belt[0] = stack(325, 16);
    g.actor.pack.items.belt[1] = Some(bucket);
    g.player.pitch = -0.64;

    assert_eq!(g.press(0, Command::Use).changed, Some(POOL));
    assert_eq!(g.notice(), Some(Feedback::DrewWater));
    assert_eq!(g.world.get(8, 116, 6), Block::Air);
    g.inventory(&[stack(325, 15), Some(bucket), stack(326, 1)]);
    assert_eq!(g.press(0, Command::Use).changed, None);
    assert_eq!(g.world.get(8, 116, 6), Block::Air);
    assert_eq!(g.actor.journal.used[&325], 1);
    g.inventory(&[stack(325, 15), Some(bucket), stack(326, 1)]);

    assert_eq!(g.press(1, Command::Use).changed, Some(POOL));
    assert_eq!(g.notice(), Some(Feedback::PouredWater));
    g.reload();
    assert_eq!(g.world.get(8, 116, 6), Block::Water);
    g.inventory(&[stack(325, 15), stack(325, 1), stack(326, 1)]);
    let swimmers = |life: &Life| {
        assert!(life.valid_fish());
        life.entities
            .iter()
            .filter_map(|e| Some((life.fish_at(e)?, e.health)))
            .collect::<Vec<_>>()
    };
    assert_eq!(swimmers(&g.life), [(fish, 2)]);
    // Target the live body with the separate water bucket. The water stays.
    g.press(2, Command::Use);
    assert_eq!(g.notice(), Some(Feedback::DrewWater));
    assert!(swimmers(&g.life).is_empty());
    g.inventory(&[stack(325, 15), stack(325, 1), Some(bucket)]);
    g.reload();
    assert!(swimmers(&g.life).is_empty());
    assert_eq!(g.world.get(8, 116, 6), Block::Water);
    assert_eq!(g.actor.journal.used[&326], 1);
    assert_eq!(g.actor.journal.used[&bucket.id], 1);
    g.inventory(&[stack(325, 15), stack(325, 1), Some(bucket)]);
}

mod meals {
    use super::{Block, Command, Effect, Feedback, Game, Slot, Stack, Station, stack};
    use rustcraft_survival::{life::meal_ticks, orchard::PUMPKIN_PIE, progress::Goal};

    fn click(g: &mut Game, slot: Slot) {
        g.step(Some(Command::Click(slot, false)));
    }

    fn ingredients(g: &mut Game, placements: &[(u8, u8)]) {
        for &(belt, cell) in placements {
            let input = g.actor.pack.items.belt[usize::from(belt)].unwrap();
            click(g, Slot::Belt(belt));
            click(g, Slot::Grid(cell));
            assert_eq!(g.actor.pack.grid.slots[usize::from(cell)], Some(input));
            assert_eq!(g.actor.pack.cursor, None);
        }
    }

    #[test]
    fn last_slice_then_honey_with_a_full_pack() {
        use super::Body;

        let mut g = Game::new(39);
        g.world.set(8, 116, 6, Block::cake(1));
        // The remaining slice occupies x=13..15 sixteenths of the block.
        g.player.feet[0] = 8.875;
        g.player.pitch = -0.58;
        g.actor.vitals.food = 18;
        g.actor.pack.items.belt.fill(stack(4, 64));
        g.actor.pack.items.bag.fill(stack(4, 64));
        g.actor.pack.items.belt[0] = stack(620, 2);
        let before = g.actor.pack.items.clone();
        assert_eq!(g.press(0, Command::Use).changed, Some([8, 116, 6]));
        assert_eq!(g.notice(), Some(Feedback::Ate(354, 2)));
        assert_eq!(g.actor.vitals.food, 20);
        assert!(!g.actor.holding_meal());
        g.reload();
        assert_eq!(g.world.get(8, 116, 6), Block::Air);

        let drops = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if e.at[1] >= 115. => Some(s),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        // A drink still works at full hunger. One tick early must keep
        // both bottles sealed, even though a hold is already in progress.
        assert_eq!(meal_ticks(620), 40);
        g.press(0, Command::Eat);
        g.wait(38);
        g.press(0, Command::EndMeal);
        assert_eq!(g.notice(), Some(Feedback::Hold));
        assert_eq!(g.actor.pack.items.belt, before.belt);
        assert_eq!(g.actor.pack.items.bag, before.bag);
        assert!(!g.actor.journal.used.contains_key(&620));
        assert!(drops(&g).is_empty());

        g.press(0, Command::Eat);
        g.wait(39);
        g.press(0, Command::EndMeal);
        assert_eq!(g.notice(), Some(Feedback::FinishedBottle));
        assert_eq!(drops(&g), [Stack::one(374)]);
        g.reload();
        g.wait(41);
        assert_eq!(g.world.get(8, 116, 6), Block::Air);
        assert_eq!(g.actor.vitals.food, 20);
        assert_eq!(g.actor.journal.used[&620], 1);
        let mut expected = before;
        expected.belt[0] = stack(620, 1);
        assert_eq!(g.actor.pack.items.belt, expected.belt);
        assert_eq!(g.actor.pack.items.bag, expected.bag);
        assert_eq!(drops(&g), [Stack::one(374)]);
    }

    #[test]
    fn pocket_pies_through_release_and_restart() {
        let mut g = Game::new(39);
        g.actor.vitals.food = 4;
        g.actor.pack.items.belt[..3].copy_from_slice(&[stack(86, 3), stack(353, 3), stack(344, 3)]);
        g.press(0, Command::Inventory);
        assert_eq!(g.actor.station, Station::Pack);
        ingredients(&mut g, &[(0, 4), (1, 0)]);
        // No egg yet. An early collection must leave both stacks untouched.
        click(&mut g, Slot::CraftResult);
        assert_eq!(g.actor.pack.grid.slots[4], stack(86, 3));
        assert_eq!(g.actor.pack.grid.slots[0], stack(353, 3));
        assert!(!g.actor.journal.made.contains_key(&PUMPKIN_PIE));
        ingredients(&mut g, &[(2, 3)]);
        for count in 1..=3 {
            click(&mut g, Slot::CraftResult);
            assert_eq!(g.actor.pack.items.belt[0], stack(PUMPKIN_PIE, count));
        }
        click(&mut g, Slot::CraftResult);
        g.press(0, Command::Close);
        g.inventory(&[stack(PUMPKIN_PIE, 3)]);
        assert_eq!(g.actor.journal.made[&PUMPKIN_PIE], 3);

        let duration = meal_ticks(PUMPKIN_PIE);
        assert_eq!(duration, 32);
        g.press(0, Command::Eat);
        g.wait(duration - 2);
        g.press(0, Command::EndMeal);
        assert_eq!(g.notice(), Some(Feedback::Hold));
        assert!(!g.actor.holding_meal());
        assert!(!g.actor.journal.has(Goal::Eat));
        assert_eq!((g.actor.vitals.food, g.actor.vitals.saturation), (4, 0.));
        g.inventory(&[stack(PUMPKIN_PIE, 3)]);

        // Holding starts a second serving. A restart just before that bite
        // commits must keep the first receipt in the journal and drop the hold.
        g.press(0, Command::Use);
        g.wait(duration);
        assert_eq!(g.notice(), Some(Feedback::Ate(PUMPKIN_PIE, 8)));
        assert!(g.actor.holding_meal());
        g.wait(duration - 1);
        assert!(g.actor.interaction.eating());
        g.inventory(&[stack(PUMPKIN_PIE, 2)]);
        g.reload();
        g.wait(1);
        assert!(!g.actor.holding_meal());
        assert_eq!(g.actor.journal.used[&PUMPKIN_PIE], 1);
        assert!(g.actor.journal.has(Goal::Eat));
        assert_eq!(g.actor.vitals.food, 12);
        assert!((g.actor.vitals.saturation - 4.8).abs() < 1e-5);
        g.inventory(&[stack(PUMPKIN_PIE, 2)]);

        // Releasing on the completion tick pays for exactly one more pie.
        g.press(0, Command::Eat);
        g.wait(duration - 1);
        g.inventory(&[stack(PUMPKIN_PIE, 2)]);
        g.press(0, Command::EndMeal);
        assert_eq!(g.notice(), Some(Feedback::Ate(PUMPKIN_PIE, 8)));
        g.press(0, Command::Eat);
        assert_eq!(g.notice(), Some(Feedback::Full));
        assert!(!g.actor.holding_meal());
        g.wait(duration);
        g.reload();
        assert_eq!(g.actor.vitals.food, 20);
        assert!((g.actor.vitals.saturation - 9.6).abs() < 1e-5);
        assert_eq!(g.actor.journal.used[&PUMPKIN_PIE], 2);
        assert_eq!(g.actor.journal.diet_count().0, 1);
        assert!(!g.actor.journal.missing_foods().any(|id| id == PUMPKIN_PIE));
        g.inventory(&[stack(PUMPKIN_PIE, 1)]);
    }

    #[test]
    fn golden_apple_protects_against_a_crafted_stew() {
        let mut g = Game::new(64);
        g.actor.vitals.food = 20;
        g.world.set(10, 116, 8, Block::CraftingTable);
        g.actor.pack.items.belt[..6].copy_from_slice(&[
            stack(260, 1),
            stack(266, 8),
            stack(39, 1),
            stack(40, 1),
            stack(281, 1),
            Some(Stack {
                meta: 12,
                ..Stack::one(250)
            }), // Wither rose
        ]);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(8, Command::Use);
        assert_eq!(g.actor.station, Station::Table([10, 116, 8]));
        ingredients(&mut g, &[(0, 4)]);
        click(&mut g, Slot::Belt(1));
        for cell in [0, 1, 2, 3, 5, 6, 7, 8] {
            g.step(Some(Command::Click(Slot::Grid(cell), true)));
        }
        click(&mut g, Slot::CraftResult);
        ingredients(&mut g, &[(2, 0), (3, 1), (4, 3), (5, 4)]);
        click(&mut g, Slot::CraftResult);
        g.press(8, Command::Close);
        g.reload();
        let stew = Stack::stew_with(Effect::Wither, 140).unwrap();
        g.inventory(&[stack(322, 1), Some(stew)]);
        assert_eq!(g.actor.journal.made[&322], 1);
        assert_eq!(g.actor.journal.made[&682], 1);

        // Neither a full food bar nor looking at the table blocks direct Eat.
        g.press(0, Command::Eat);
        g.wait(31);
        assert_eq!(g.actor.gear.absorption(), 0);
        assert!(g.actor.gear.effects.is_empty());
        g.press(0, Command::EndMeal);
        assert_eq!(g.notice(), Some(Feedback::Ate(322, 0)));
        assert_eq!(g.actor.gear.absorption(), 4);
        assert_eq!(g.actor.gear.absorption_ticks(), 2400);
        assert_eq!(g.actor.gear.active(Effect::Regeneration), Some(1));
        g.press(1, Command::Eat);
        g.wait(31);
        assert_eq!(g.actor.gear.active(Effect::Wither), None);
        g.inventory(&[None, Some(stew)]);
        g.wait(1);
        assert_eq!(g.notice(), Some(Feedback::Ate(682, 0)));
        assert!(!g.actor.holding_meal());
        assert_eq!(g.actor.vitals.food, 20);
        assert!((g.actor.vitals.saturation - 16.8).abs() < 1e-5);
        g.inventory(&[None, stack(281, 1)]);

        // Reopen immediately before the first pulse and after the second.
        // Spent protection must stay spent, while all three clocks keep aging.
        for elapsed in 0..=140_u16 {
            if elapsed > 0 {
                g.wait(1);
            }
            if matches!(elapsed, 20 | 61) {
                g.reload();
            }
            let gear = &g.actor.gear;
            let hits = [21, 61, 101].into_iter().filter(|&t| t <= elapsed).count() as u8;
            assert_eq!(gear.absorption(), 4 - hits, "stew tick {elapsed}");
            assert_eq!(gear.absorption_ticks(), 2400 - 33 - elapsed);
            assert_eq!(g.actor.vitals.health, 20, "stew tick {elapsed}");
            let remaining = |effect| {
                gear.effects
                    .iter()
                    .find(|d| d.effect == effect)
                    .map(|d| d.ticks)
            };
            assert_eq!(
                remaining(Effect::Wither),
                (elapsed < 140).then(|| 140 - elapsed)
            );
            assert_eq!(
                remaining(Effect::Regeneration),
                (elapsed < 67).then(|| 67 - elapsed)
            );
        }
        assert_eq!(g.actor.journal.used[&322], 1);
        assert_eq!(g.actor.journal.used[&682], 1);
        assert_eq!(g.actor.journal.diet_count().0, 2);
        g.inventory(&[None, stack(281, 1)]);
    }
}

#[test]
fn sprint_changes_recovery_after_reload() {
    for (sprint, wall, meters) in [
        (false, false, 2.1585),
        (true, true, 0.),
        (true, false, 2.80605),
    ] {
        let mut g = Game::new(39);
        g.actor.vitals.health = 18;
        g.actor.vitals.food = 20;
        g.actor.vitals.saturation = 4.;
        g.player.relocate([8.5, 116., 8.29]);
        if wall {
            g.world.set(8, 116, 7, Block::Stone);
            g.world.set(8, 117, 7, Block::Stone);
        }
        let start = g.player.feet[2];

        // Three controller substeps per survival tick, with the forward
        // button held even when the wall prevents any displacement.
        for _ in 0..10 {
            assert_eq!(g.actor.vitals.exact_health(), 18.);
            for _ in 0..3 {
                let step = g.actor.move_player(
                    &mut g.world,
                    &mut g.player,
                    [0., 1.],
                    false,
                    false,
                    sprint,
                );
                assert_eq!(step.sprint, sprint);
                step.apply(&mut g.actor);
            }
            g.life.tick_players(&mut g.world, [(&g.actor, &g.player)]);
            g.life
                .tick_avatar(&mut g.world, &mut g.actor, &mut g.player, true);
        }
        let traveled = start - g.player.feet[2];
        assert!((traveled - meters).abs() < 0.001, "traveled {traveled} m");

        // The first heal costs exactly four. Only real sprint travel
        // pushes the balance over the threshold for the next tick.
        let first = 18. + 4. / 6.;
        let cost = if sprint { meters * 0.1 } else { 0. };
        assert!((g.actor.vitals.exact_health() - first).abs() < 1e-5);
        assert_eq!(g.actor.vitals.saturation, 4.);
        g.reload();
        let saved = serde_json::to_value(&g.actor.vitals).unwrap();
        let balance = saved["exhaustion"].as_f64().unwrap() as f32;
        assert!((balance - (4. + cost)).abs() < 1e-5, "balance {balance}");
        g.wait(1);
        let saturation = if cost > 0. { 3. } else { 4. };
        assert_eq!(g.actor.vitals.saturation, saturation);
        g.wait(8);
        assert!((g.actor.vitals.exact_health() - first).abs() < 1e-5);
        g.wait(1);
        let second = first + saturation / 6.;
        assert!((g.actor.vitals.exact_health() - second).abs() < 1e-5);
        assert_eq!(g.actor.vitals.food, 20);
    }
}

#[test]
fn rod_wear_and_ranks_across_hotbar_transfers() {
    let mut g = Game::new(13863);
    let rod = |meta| Stack {
        meta,
        ..Stack::one(346)
    };
    // A launch save could still have one use left at the old wear limit.
    // Reproduce the old numeric writer. The current writer explicitly
    // tags equipment, so current spent tools must fail instead of reviving.
    let mut launch = serde_json::to_value(&g.actor).unwrap();
    launch["pack"]["items"]["belt"][0] = serde_json::json!({"id":346,"meta":64,"count":1});
    g.actor = serde_json::from_value(launch).unwrap();
    g.reload();
    assert!(serde_json::from_value::<Stack>(serde_json::to_value(rod(64)).unwrap()).is_err());
    let last = Some(rod(63));
    g.inventory(&[last]);
    g.press(0, Command::Inventory);
    assert_eq!(g.actor.station, Station::Pack);

    // The marker needs at least one fishing rank. Never swap an invalid
    // rod for the player's last usable one, or accept it as a pickup.
    let marker = 5 << 10;
    for meta in [marker, marker | 63, 65, 8191] {
        let bad = rod(meta);
        g.actor.pack.cursor = Some(bad);
        g.step(Some(Command::Click(Slot::Belt(0), false)));
        assert_eq!(g.actor.pack.cursor, Some(bad));
        assert_eq!(g.actor.pack.items.belt[0], last);
        assert_eq!(g.actor.pack.items.insert(bad), Some(bad));
        let json = serde_json::to_vec(&g.actor).unwrap();
        assert!(serde_json::from_slice::<Explorer>(&json).is_err());
    }
    let enchanted = Some(rod(marker | (1 << 6) | 63));
    g.actor.pack.cursor = enchanted;
    g.step(Some(Command::Click(Slot::Belt(0), false)));
    assert_eq!(g.actor.pack.cursor, last);
    g.step(Some(Command::Click(Slot::Belt(1), false)));
    // Two rods are an invalid transfer from one slot. Only an explicit
    // grant may distribute that batch over two physical slots.
    let batch = Stack { count: 2, ..rod(0) };
    assert_eq!(g.actor.pack.items.insert(batch), Some(batch));
    g.inventory(&[enchanted, last]);
    assert_eq!(g.actor.pack.items.insert_bulk(batch), None);
    g.reload();
    g.inventory(&[enchanted, last, Some(rod(0)), Some(rod(0))]);
}

#[test]
fn casting_to_smoked_salmon() {
    use rustcraft_survival::fish::{COOKED_SALMON, RAW_SALMON};

    use rustcraft_survival::progress::Goal;
    const ROD: u16 = 346;
    const SMOKER: [i32; 3] = [10, 116, 8];
    let mut g = Game::new(13863);
    // A shallow pond permits fish but excludes open-water treasure.
    for x in 7..=9 {
        for z in 5..=7 {
            g.world.set(x, 114, z, Block::Stone);
            g.world.set(x, 115, z, Block::Water);
        }
    }
    g.world.set(10, 116, 8, Block::Smoker);
    g.actor.vitals.food = 14;
    let coal = stack(263, 1);
    g.actor.pack.items.belt[0] = stack(ROD, 1);
    g.actor.pack.items.belt[2] = coal;
    g.player.pitch = -0.64;

    g.press(0, Command::Use);
    let line = g.life.furnishings.lines[&g.actor.owner];
    assert_eq!(line.float.map(|n| n.floor() as i32), [8, 115, 6]);
    assert_eq!((line.cast, line.nibble), (1, 148));
    // Press advances one tick. Reel a tick too soon, then cast again.
    g.wait(145);
    g.press(0, Command::Use);
    assert_eq!(g.life.time, line.nibble - 1);
    assert!(g.life.furnishings.lines.is_empty());
    g.inventory(&[stack(ROD, 1), None, coal]);
    g.press(0, Command::Use);
    assert_eq!(g.actor.gear.progress, 0);
    let line = g.life.furnishings.lines[&g.actor.owner];
    assert_eq!((line.cast, line.nibble), (148, 300));
    g.wait(151);
    g.reload();
    let restored = g.life.furnishings.lines[&g.actor.owner];
    assert_eq!((restored.cast, restored.nibble), (148, 300));
    assert_eq!(restored.float, line.float);
    assert!(restored.in_water(&mut g.world));
    assert!(!restored.biting(g.life.time));
    assert!(!g.actor.journal.has(Goal::CatchFish));
    g.press(0, Command::Use);
    assert!(g.actor.journal.has(Goal::CatchFish));
    assert!(!g.actor.journal.has(Goal::Fish));
    assert_eq!(g.life.time, 300);
    assert!(restored.biting(g.life.time));
    assert!(g.life.furnishings.lines.is_empty());
    let worn = Some(Stack {
        meta: 1,
        ..Stack::one(ROD)
    });
    assert_eq!(g.actor.pack.items.belt[0], worn);
    let salmon = stack(RAW_SALMON, 1);
    assert!(
        g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if Some(s) == salmon))
    );
    g.wait(9);
    assert_eq!(g.actor.pack.items.belt[1], None);
    g.wait(1);
    g.inventory(&[worn, salmon, coal]);
    g.reload();
    assert!(g.life.furnishings.lines.is_empty());
    assert_eq!(g.actor.gear.progress, 1);
    g.inventory(&[worn, salmon, coal]);

    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    g.press(3, Command::Use);
    assert_eq!(g.actor.station, Station::Furnace(SMOKER));
    g.press(3, Command::QuickMove(Slot::Belt(1)));
    g.press(3, Command::QuickMove(Slot::Belt(2)));
    g.press(3, Command::Close);
    g.wait(98);
    let f = g.life.furnace_at(SMOKER).unwrap();
    assert_eq!((f.input, f.cook_ticks, f.output), (salmon, 99, None));
    g.wait(1);
    let cooked = stack(COOKED_SALMON, 1);
    let f = g.life.furnace_at(SMOKER).unwrap();
    assert_eq!((f.input, f.fuel, f.output), (None, None, cooked));
    g.press(3, Command::Use);
    assert!(!g.actor.journal.has(Goal::Fish));
    g.press(3, Command::QuickMove(Slot::SmeltResult));
    assert!(g.actor.journal.has(Goal::Fish));
    g.press(3, Command::Close);
    g.inventory(&[worn, cooked]);
    g.press(1, Command::Eat);
    g.wait(31);
    assert!(!g.actor.journal.has(Goal::Eat));
    g.wait(1);
    assert!(g.actor.journal.has(Goal::Eat));
    assert_eq!(g.actor.journal.count(Goal::Diet), 1);
    assert_eq!(g.notice(), Some(Feedback::Ate(COOKED_SALMON, 6)));
    assert_eq!((g.actor.vitals.food, g.actor.vitals.saturation), (20, 9.6));
    g.inventory(&[worn]);
}

#[test]
fn copper_hoe_to_attached_gourds() {
    const PLOT: [i32; 3] = [8, 116, 7];
    let meal = |count| {
        Some(Stack {
            id: 351,
            meta: 15,
            count,
        })
    };
    let worn = Some(Stack {
        meta: 1,
        ..Stack::one(722)
    });
    for (seeds, stem, fruit, east) in [
        (
            361,
            Block::PumpkinStem,
            Block::Pumpkin,
            Block::AttachedPumpkinStemEast,
        ),
        (
            362,
            Block::MelonStem,
            Block::Melon,
            Block::AttachedMelonStemEast,
        ),
    ] {
        // Seed 719 gives this plot a natural fruit attempt to the east on tick 13.
        let mut g = Game::new(719);
        g.world.set(8, 115, 7, Block::Dirt);
        g.world.set(9, 115, 7, Block::Dirt);
        g.world.set(7, 115, 7, Block::Glowstone);
        g.actor.pack.items.belt[0] = stack(722, 1);
        g.actor.pack.items.belt[1] = stack(seeds, 2);
        g.actor.pack.items.belt[2] = meal(3);
        g.player.pitch = -1.02;

        // The same seed and aim should work only after tilling.
        assert_eq!(g.press(1, Command::Use).changed, None);
        assert_eq!(g.world.get(8, 116, 7), Block::Air);
        g.inventory(&[stack(722, 1), stack(seeds, 2), meal(3)]);
        assert_eq!(g.press(0, Command::Use).changed, Some([8, 115, 7]));
        assert_eq!(g.world.get(8, 115, 7), Block::Farmland);
        assert_eq!(g.press(1, Command::Use).changed, Some(PLOT));
        assert_eq!(g.world.get(8, 116, 7), stem.stem_at(0));
        g.inventory(&[worn, stack(seeds, 1), meal(3)]);

        assert_eq!(g.press(2, Command::Use).changed, Some(PLOT));
        assert_eq!(g.world.get(8, 116, 7), stem.stem_at(4));
        g.reload();
        assert_eq!(g.world.get(8, 116, 7), stem.stem_at(4));
        g.inventory(&[worn, stack(seeds, 1), meal(2)]);
        assert_eq!(g.press(2, Command::Use).changed, Some(PLOT));
        assert_eq!(g.world.get(8, 116, 7), stem);
        assert_eq!(g.press(2, Command::Use).changed, None);
        g.wait(6);
        assert_eq!(g.world.get(9, 116, 7), Block::Air);
        assert_eq!(g.world.get(8, 116, 7), stem);
        g.wait(1);
        assert_eq!(g.world.get(9, 116, 7), fruit);
        assert_eq!(g.world.get(8, 116, 7), east);
        g.inventory(&[worn, stack(seeds, 1), meal(1)]);
    }
}
