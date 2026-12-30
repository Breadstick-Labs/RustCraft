#[test]
fn village_guild_cartographer_sells_an_empty_map() {
    let mut g = village_trade_stall(Block::CartographyTable);
    g.actor.pack.items.belt[0] = stack(388, 6);
    g.press(0, Command::Use);
    g.inventory(&[stack(388, 6)]);
    g.reload();
    let blank = village_sale(&g, 0).unwrap();
    assert_eq!(Some(blank.goods), stack(358, 1));
    assert_eq!(Some(blank.cost), stack(388, 7));
    g.actor.pack.items.belt[0] = Some(blank.cost);
    g.press(0, Command::Use);
    g.reload();
    g.inventory(&[stack(358, 1)]);
    assert!(village_sale(&g, 1).is_none());
    g.wait(1);
    let sheet = g.actor.pack.items.belt[0].unwrap();
    assert_eq!(sheet.id, 358);
    assert!(sheet.map_dimension().is_some());
    g.reload();
    g.inventory(&[Some(sheet)]);
}

#[test]
fn village_guild_mason_reopens_clay_without_blocking_bricks() {
    let mut g = village_trade_stall(Block::StonecutterEast);
    for n in 0..16 {
        if n == 4 || n == 15 {
            g.reload();
        }
        g.actor.pack.items.belt[0] = stack(337, if n < 10 { 10 } else { 9 });
        g.press(0, Command::Use);
        g.inventory(&[stack(388, 1)]);
        assert_eq!(
            village_sale(&g, 1).map(|offer| offer.goods.id),
            (n >= 4).then_some(128)
        );
    }
    g.reload();
    g.actor.pack.items.belt[0] = stack(337, 10);
    g.press(0, Command::Use);
    g.inventory(&[stack(337, 10)]);
    g.actor.pack.items.belt[0] = stack(388, 1);
    g.press(0, Command::Use);
    g.inventory(&[stack(336, 10)]);
    g.life.set_world_time(5500);
    g.wait(20);
    g.actor.pack.items.belt[0] = stack(337, 16);
    g.press(0, Command::Use);
    g.inventory(&[stack(337, 16)]);
    g.actor.pack.items.belt[0] = stack(337, 17);
    g.press(0, Command::Use);
    g.inventory(&[stack(388, 1)]);
}

#[test]
fn village_guild_loom_takes_only_requested_colours() {
    let mut g = village_trade_stall(Block::LoomWest);
    let wool = |meta| {
        Some(Stack {
            meta,
            ..stack(35, 18).unwrap()
        })
    };
    g.actor.pack.items.belt[0] = wool(14);
    g.press(0, Command::Use);
    g.inventory(&[wool(14)]);
    for meta in [15, 0] {
        g.reload();
        g.actor.pack.items.belt[0] = wool(meta);
        g.press(0, Command::Use);
        g.inventory(&[stack(388, 1)]);
    }
}

#[test]
fn village_guild_cauldron_requires_the_quoted_price() {
    let mut g = village_trade_stall(Block::Cauldron);
    let gear = village_sale(&g, 0).unwrap();
    assert!(matches!(
        (gear.goods.id, gear.cost.count),
        (300, 3) | (299, 7)
    ));
    g.actor.pack.items.belt[0] = stack(388, gear.cost.count - 1);
    g.press(0, Command::Use);
    g.inventory(&[stack(388, gear.cost.count - 1)]);
    g.reload();
    g.actor.pack.items.belt[0] = Some(gear.cost);
    g.press(0, Command::Use);
    g.inventory(&[Some(gear.goods)]);
}

#[test]
fn village_guild_generated_saws_trade_without_replacing_the_post() {
    use rustcraft_voxel::Generator::{Trials, Watersheds};
    for (generator, [x, y, z]) in [(Trials, [1235, 71, 877]), (Watersheds, [1683, 67, 2797])] {
        let mut g = Game::new(3_905_553);
        g.life.rules.advance_time = false;
        g.life.set_world_time(2500);
        g.world = World::with_generator(3_905_553, generator);
        let post = g.world.get(x, y, z);
        assert_eq!(post.launch_id(), Block::Stonecutter.launch_id());
        let feet = [x as f32 - 0.5, y as f32, z as f32 + 0.5];
        g.life.entity(feet, Body::Creature(Creature::Villager), 20);
        g.player.relocate([feet[0], feet[1], feet[2] + 1.]);
        g.player.pitch = -0.22;
        g.wait(1);
        let bricks = village_sale(&g, 0).unwrap();
        assert_eq!(Some(bricks.goods), stack(336, 10));
        g.actor.pack.items.belt[0] = stack(337, 9);
        g.press(0, Command::Use);
        g.inventory(&[stack(337, 9)]);
        g.reload();
        g.actor.pack.items.belt[0] = stack(388, 1);
        g.press(0, Command::Use);
        g.inventory(&[Some(bricks.goods)]);
        assert_eq!(g.world.get(x, y, z), post);
    }
}

#[test]
fn village_guild_cauldron_keeps_its_currency_across_reloads() {
    use rustcraft_survival::progress::Goal;
    use rustcraft_voxel::Generator::{EmeraldHighlands, Uplands};

    // The same leatherworker sells a tunic for emeralds in a newer world
    // and leggings for gold nuggets under the older trading rules.
    for (generator, money, other, price, gear) in [
        (EmeraldHighlands, 388, 371, 7, 299),
        (Uplands, 371, 388, 3, 300),
    ] {
        let mut g = Game::new(64);
        g.world = World::with_generator(64, generator);
        g.life.rules.advance_time = false;
        g.life.set_world_time(3000);
        for x in 7..=9 {
            for z in 5..=9 {
                g.world.set(x, 115, z, Block::Stone);
                for y in 116..=118 {
                    g.world.set(x, y, z, Block::Air);
                }
            }
        }
        for (x, z) in [(8, 5), (7, 6), (8, 7)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 118, 6, Block::Stone);
        g.world.set(9, 116, 6, Block::Cauldron);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
        g.player.pitch = -0.22;
        g.wait(1);
        let market = g
            .life
            .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet))
            .market_offer(&g.life.entities[0], 0, stack(money, price));
        let goods = if generator == EmeraldHighlands {
            let offer = market.unwrap();
            assert_eq!(Some(offer.cost), stack(money, price));
            assert!(offer.goods.leather_tint().is_some());
            offer.goods
        } else {
            assert!(market.is_none());
            let offer = g.life.entities[0]
                .villager()
                .unwrap()
                .profession
                .offer()
                .unwrap();
            assert_eq!(offer.price, price);
            assert_eq!(offer.sells, Stack::one(gear));
            offer.sells
        };
        assert_eq!((goods.id, goods.count), (gear, 1));
        let mut traded = false;
        for (hand, result) in [
            (stack(other, price), stack(other, price)),
            (stack(334, 5), stack(334, 5)),
            (stack(334, 6), stack(money, 1)),
            (stack(money, price - 1), stack(money, price - 1)),
            (stack(money, price), Some(goods)),
        ] {
            g.actor.pack.items.belt[0] = hand;
            assert_eq!(g.actor.journal.has(Goal::Trade), traded);
            g.press(0, Command::Use);
            g.inventory(&[result]);
            traded |= hand != result;
            assert_eq!(g.actor.journal.has(Goal::Trade), traded);
            assert!(!g.actor.journal.has(Goal::HighTrade));
            g.reload();
            assert_eq!(g.world.generator(), generator);
            assert_eq!(g.actor.journal.has(Goal::Trade), traded);
            g.inventory(&[result]);
        }
    }
}
