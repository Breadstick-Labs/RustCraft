fn village_second_cleric(g: &mut Game) -> u64 {
    g.world.set(1, 115, 6, Block::Stone);
    g.life
        .entity([1.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
    let id = g.life.entities.last().unwrap().id;
    for (x, z) in [(1, 5), (1, 7), (2, 6)] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.world.set(0, 116, 6, Block::BrewingStand);
    id
}

fn village_price_of_flesh(g: &Game, id: u64, owner: u64) -> (u8, bool) {
    let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
    let q = g
        .life
        .village_view(g.player.feet, owner, &g.life.visible(g.player.feet))
        .market_offer(e, 0, stack(367, 1))
        .unwrap();
    assert_eq!(q.goods, Stack::one(388));
    (q.cost.count, q.sold_out)
}

#[test]
fn village_prices_follow_filled_orders_and_restocks_across_reload() {
    let mut g = village_trade_stall(Block::BrewingStand);
    let buyer = g.actor.owner;
    let other = buyer + 1;
    let second = village_second_cleric(&mut g);
    g.actor.pack.items.belt[..8].fill(stack(367, 64));
    for n in 0..16 {
        let price = if n < 10 { 32 } else { 31 };
        assert_eq!(village_price_of_flesh(&g, 1, buyer), (price, false));
        assert_eq!(village_price_of_flesh(&g, 1, other), (32, false));
        let before = g.actor.pack.items.belt[n / 2].unwrap().count;
        g.press(n / 2, Command::Use);
        let rest = g.actor.pack.items.belt[n / 2]
            .filter(|s| s.id == 367)
            .map_or(0, |s| s.count);
        assert_eq!(before - rest, price);
    }
    g.reload();
    g.world.get(8, 116, 6);
    assert_eq!(village_price_of_flesh(&g, 1, buyer), (31, true));
    g.life.set_world_time(5600);
    g.wait(21);
    assert_eq!(village_price_of_flesh(&g, 1, buyer), (56, false));
    assert_eq!(village_price_of_flesh(&g, 1, other), (57, false));
    assert_eq!(village_price_of_flesh(&g, second, buyer), (32, false));
    g.actor.pack.items.belt[8] = stack(367, 55);
    g.press(8, Command::Use);
    assert_eq!(g.actor.pack.items.belt[8], stack(367, 55));
    g.reload();
    g.world.get(8, 116, 6);
    g.actor.pack.items.belt[8] = stack(367, 57);
    g.press(8, Command::Use);
    assert_eq!(g.actor.pack.items.belt[8], stack(367, 1));
    g.life.set_world_time(24_000 + 3000);
    g.wait(21);
    assert_eq!(village_price_of_flesh(&g, 1, other), (35, false));
}

#[test]
fn village_prices_distinguish_the_victim_from_a_witness_behind_stone() {
    for (fatal, wall) in [(false, false), (true, true), (true, false)] {
        let mut g = village_trade_stall(Block::BrewingStand);
        let buyer = g.actor.owner;
        let id = village_second_cleric(&mut g);
        if wall {
            g.world.set(6, 117, 6, Block::Stone);
        }
        g.wait(21);
        assert_eq!(village_price_of_flesh(&g, id, buyer), (32, false));
        if fatal {
            g.life.entities[0].health = 1;
        }
        g.press(0, Command::Attack);
        g.reload();
        assert_eq!(g.life.entities.iter().any(|e| e.id == 1), !fatal);
        if !fatal {
            assert_eq!(village_price_of_flesh(&g, 1, buyer), (34, false));
            assert_eq!(village_price_of_flesh(&g, 1, buyer + 1), (32, false));
        }
        let expected = if fatal && !wall { 39 } else { 32 };
        assert_eq!(village_price_of_flesh(&g, id, buyer), (expected, false));
        assert_eq!(village_price_of_flesh(&g, id, buyer + 1), (32, false));
    }
}

#[test]
fn village_prices_credit_a_saved_arrow_to_the_archer() {
    for cover in [true, false] {
        let mut g = village_trade_stall(Block::BrewingStand);
        g.player.pitch = 0.;
        g.player.relocate([8.5, 116., 12.5]);
        g.actor.pack.items.belt[0] = Some(Stack::one(261));
        g.actor.gear.offhand = Some(Stack::one(262));
        g.press(0, Command::Use);
        g.wait(14);
        if cover {
            g.world.set(8, 117, 7, Block::Stone);
        }
        g.press(0, Command::ReleaseWeapon);
        g.reload();
        g.wait(3);
        assert!(g.actor.gear.offhand.is_none());
        let resident = g.life.entities.iter().find(|e| e.id == 1).unwrap();
        assert_eq!(resident.health < 20, !cover);
        assert_eq!(
            village_price_of_flesh(&g, 1, g.actor.owner),
            (if cover { 32 } else { 34 }, false)
        );
        assert_eq!(
            village_price_of_flesh(&g, 1, g.actor.owner + 1),
            (32, false)
        );
    }
}
