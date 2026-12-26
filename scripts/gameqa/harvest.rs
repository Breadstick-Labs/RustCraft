//! Check harvest drops, village stock, trial food and cooking across saves.
use super::*;

#[test]
fn trial_meal_survives_restart_without_duplicate_payout() {
    use Creature::Breeze;
    let mut g = Game::new(13);
    let cage = Block::TrialBreezeSpawner;
    g.life.rules.spawn_monsters = true;
    assert!(
        g.life
            .change(&mut g.world, [8, 116, 5], cage.trial_pose(false, 1))
    );
    // Remove each breeze as it spawns to isolate the trial payout.
    g.wait(1);
    for _ in 0..2 {
        g.wait(19);
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Breeze)))
        );
        g.wait(1);
        assert!(
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Breeze)))
        );
        g.life
            .entities
            .retain(|e| !matches!(e.body, Body::Creature(Breeze)));
    }
    g.wait(1);
    assert_eq!(g.world.get(8, 116, 5), cage.trial_pose(false, 3));
    g.reload();
    // Ignore unrelated drops outside the cage, including plants displaced by the arena.
    let prizes = |g: &Game| {
        g.life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if (e.at[0] - 8.5).abs() < 1. && (e.at[2] - 5.5).abs() < 1. => {
                    Some(s)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    g.wait(69);
    assert_eq!(prizes(&g), []);
    g.wait(1);
    assert_eq!(prizes(&g), [stack(BAKED_POTATO, 2).unwrap()]);
    assert_eq!(g.world.get(8, 116, 5), cage.trial_pose(false, 5));
    g.reload();
    g.wait(31);
    assert_eq!(prizes(&g), [stack(BAKED_POTATO, 2).unwrap()]);
}

#[test]
fn cleric_keeps_food_trade_after_redstone_sells_out() {
    let mut g = Game::new(15);
    g.life.set_world_time(2500);
    g.player.pitch = -0.22;
    g.world.set(9, 116, 6, Block::BrewingStand);
    let counter = [8.5, 116., 6.5];
    g.life
        .entity(counter, Body::Creature(Creature::Villager), 20);
    let customer = |g: &mut Game, payment| {
        // Hold the shopkeeper at the counter and supply each customer's payment.
        g.life
            .entities
            .iter_mut()
            .find(|e| matches!(e.body, Body::Creature(Creature::Villager)))
            .unwrap()
            .at = counter;
        g.actor.pack.items = Default::default();
        g.actor.pack.items.belt[0] = payment;
        g.press(0, Command::Use);
        g.actor.pack.items.belt[0]
    };
    let emerald = stack(388, 1);
    for _ in 0..12 {
        assert_eq!(customer(&mut g, emerald), stack(331, 2));
    }
    assert_eq!(customer(&mut g, emerald), emerald);
    g.reload();
    // The regular earned a discount on the twelve purchases. A new
    // visitor still pays full price, but both draw from one stock.
    let regular = g.actor.owner;
    g.actor.owner = regular + 1;
    assert_eq!(customer(&mut g, stack(367, 31)), stack(367, 31));
    assert_eq!(customer(&mut g, stack(367, 32)), emerald);
    g.actor.owner = regular;
    assert_eq!(customer(&mut g, stack(367, 30)), stack(367, 30));
    for _ in 1..16 {
        assert_eq!(customer(&mut g, stack(367, 31)), emerald);
    }
    g.reload();
    assert_eq!(customer(&mut g, stack(367, 31)), stack(367, 31));
    assert_eq!(customer(&mut g, emerald), emerald);
    g.actor.owner = regular + 1;
    assert_eq!(customer(&mut g, stack(367, 32)), stack(367, 32));
    assert_eq!(customer(&mut g, emerald), emerald);
}

#[test]
fn fortune_distinguishes_mature_harvests_from_seed_drops() {
    use Block::*;
    let mut pick = Stack::one(278);
    pick.enchant(
        (0..4096)
            .filter_map(|seed| rustcraft_survival::enchant::roll(278, 40, seed))
            .find(|s| s.level(35) == 3)
            .unwrap(),
    );
    assert!(pick.valid());
    // The same Fortune III pick improves the single grass roll but not
    // the two-block plants, even when the upper half is hit.
    for (block, ticks, id, count) in [
        (Melon, 30, 360, 5),
        (NetherWart, 1, 372, 6),
        (DoubleTallGrass, 1, 295, 1),
        (LargeFern, 1, 295, 1),
        (TallGrass, 1, 295, 7),
    ] {
        let mut g = Game::new(16);
        g.actor.pack.items.belt[0] = Some(pick);
        g.player.pitch = -1.02;
        g.world.set(
            8,
            115,
            7,
            if block == NetherWart { SoulSand } else { Grass },
        );
        g.world.set(8, 116, 7, block);
        if matches!(block, DoubleTallGrass | LargeFern) {
            g.world.set(
                8,
                117,
                7,
                if block == LargeFern {
                    LargeFernUpper
                } else {
                    DoubleTallGrassUpper
                },
            );
        }
        for _ in 1..ticks {
            assert_eq!(g.press(0, Command::Attack).changed, None);
        }
        assert!(g.press(0, Command::Attack).changed.is_some());
        assert_eq!(g.world.get(8, 116, 7), Air);
        let drops = g
            .life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if e.at[1] > 115. && matches!(s.id, 295 | 360 | 372) => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(drops, [stack(id, count).unwrap()], "{block:?}");
    }
}

#[test]
fn bamboo_beds_and_berry_soils_survive_reload() {
    use rustcraft_survival::orchard::SWEET_BERRIES;
    for (id, crop) in [
        (203, Block::BambooShoot),
        (SWEET_BERRIES, Block::SweetBerryBush),
    ] {
        for soil in [
            Block::Stone,
            Block::Farmland,
            Block::MossBlock,
            Block::Podzol,
            Block::RootedDirt,
            Block::CoarseDirt,
            Block::PaleMossBlock,
        ] {
            let mut g = Game::new(16);
            g.world.set(8, 115, 7, soil);
            g.actor.pack.items.belt[0] = stack(id, 1);
            g.player.pitch = -1.02;
            let planted = soil != Block::Stone && (id == SWEET_BERRIES || soil != Block::Farmland);
            assert_eq!(
                g.press(0, Command::Use).changed,
                planted.then_some([8, 116, 7]),
                "{soil:?}"
            );
            g.reload();
            assert_eq!(
                g.world.get(8, 116, 7),
                if planted { crop } else { Block::Air }
            );
            assert_eq!(
                g.actor.pack.items.belt[0],
                if planted { None } else { stack(id, 1) }
            );
        }
    }
}

#[test]
fn bowl_fuel_needs_a_pair_to_smoke_one_potato() {
    const STOVE: [i32; 3] = [8, 117, 6];
    for (id, count, cooked) in [
        (282, 1, false),
        (281, 1, false),
        (281, 2, true),
        (290, 1, true),
    ] {
        let mut g = Game::new(39);
        assert!(g.life.change(&mut g.world, STOVE, Block::Smoker));
        g.actor.pack.items.belt[0] = stack(POTATO, 1);
        g.actor.pack.items.belt[1] = stack(id, count);
        g.player.pitch = 0.;
        g.press(2, Command::Use);
        assert_eq!(g.actor.station, Station::Furnace(STOVE));
        g.press(2, Command::QuickMove(Slot::Belt(0)));
        g.press(2, Command::MoveStack(Slot::Belt(1), Slot::Fuel));
        let fuel = g.life.furnace_at(STOVE).unwrap().fuel;
        if id == 282 {
            assert_eq!(fuel, None);
            assert_eq!(g.actor.pack.items.belt[1], stack(id, count));
        } else {
            assert_eq!(fuel, stack(id, count));
        }
        g.press(2, Command::Close);
        g.wait(49);
        assert_eq!(g.life.furnace_at(STOVE).unwrap().output, None);
        g.reload();
        assert_eq!(
            g.world.get(8, 117, 6),
            Block::Smoker.furnace_state(id != 282)
        );
        g.wait(49);
        let stove = g.life.furnace_at(STOVE).unwrap();
        assert_eq!(stove.output, None);
        assert_eq!(stove.cook_ticks, if cooked { 99 } else { 0 });
        g.wait(1);
        let stove = g.life.furnace_at(STOVE).unwrap();
        assert_eq!(stove.input, (!cooked).then_some(Stack::one(POTATO)));
        assert_eq!(stove.output, cooked.then_some(Stack::one(BAKED_POTATO)));
        assert_eq!(stove.fuel, None);
    }
}
