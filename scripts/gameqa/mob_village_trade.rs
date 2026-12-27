// Keep the counter within reach over two shifts. The worker trades through
// the window and can stand beside the dedicated job site.
fn village_trade_stall(post: Block) -> Game {
    let mut g = Game::new(39);
    g.life.rules.advance_time = false;
    g.life.set_world_time(3000);
    for (x, z) in [(8, 5), (7, 6), (8, 7)] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.world.set(8, 118, 6, Block::Stone);
    g.world.set(9, 116, 6, post);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
    g.player.pitch = -0.22;
    g.wait(1);
    g
}

fn village_sale(g: &Game, slot: usize) -> Option<rustcraft_survival::life::villagers::MarketOffer> {
    let e = &g.life.entities[0];
    g.life
        .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet))
        .market_offer(e, slot, stack(388, 1))
}

#[test]
fn village_trade_lectern_takes_a_plain_book_and_preserves_its_quote_on_promotion() {
    let mut g = village_trade_stall(Block::Lectern);
    let book = village_sale(&g, 0).unwrap();
    assert_eq!(book.goods.id, 403);
    assert_eq!(book.ingredient, stack(340, 1));
    assert_ne!(book.goods.spells().0, 0);
    assert_eq!(book.cost.id, 388);
    assert!(village_sale(&g, 1).is_none());
    let mut missing = village_trade_stall(Block::Lectern);
    missing.actor.pack.items.belt[0] = Some(book.cost);
    missing.actor.pack.items.belt[1] = Some(book.goods);
    missing.press(0, Command::Use);
    missing.inventory(&[Some(book.cost), Some(book.goods)]);

    g.actor.pack.items.belt[0] = Some(book.cost);
    g.actor.pack.items.belt[1] = Some(book.goods);
    g.actor.pack.items.belt[2] = stack(339, 48);
    g.actor.pack.items.belt[3] = stack(339, 48);
    g.actor.pack.items.belt[4] = stack(339, 24);
    g.actor.pack.items.bag[0] = stack(340, 1);
    for i in [2, 2, 3, 3] {
        g.press(i, Command::Use);
    }
    assert!(village_sale(&g, 1).is_none());
    g.reload();
    g.press(4, Command::Use);
    assert_eq!(village_sale(&g, 1).unwrap().goods.id, 4174);
    let buyer = g.actor.owner;
    g.actor.owner = buyer + 1;
    assert_eq!(village_sale(&g, 0), Some(book));
    g.actor.owner = buyer;
    let mut book = book;
    book.cost.count -= 2;
    assert_eq!(village_sale(&g, 0), Some(book));
    g.press(0, Command::Use);
    g.reload();
    g.inventory(&[stack(388, 7), Some(book.goods), Some(book.goods)]);
}

#[test]
fn village_trade_grindstone_shares_a_sword_limit_across_two_restocks() {
    let mut g = village_trade_stall(Block::Grindstone);
    let blade = village_sale(&g, 0).unwrap();
    assert_eq!((blade.goods.id, blade.stock), (267, 3));
    assert_ne!(blade.goods.spells().0, 0);
    assert!((7..=21).contains(&blade.cost.count));
    g.actor.pack.items.belt[0] = stack(388, blade.cost.count - 1);
    g.press(0, Command::Use);
    g.inventory(&[stack(388, blade.cost.count - 1)]);
    // The same sword gains four emeralds per sold-out restock. The
    // customer also earns a discount for each five points of reputation.
    assert_eq!(blade.cost.count, 7);
    let prices = [7, 7, 7, 10, 10, 9, 13, 13, 12, 15];
    for (slot, cost) in prices.into_iter().enumerate() {
        g.actor.pack.items.bag[slot] = stack(388, cost);
    }
    let mut payment = 0;
    for (shift, time) in [3000, 5500, 26000].into_iter().enumerate() {
        g.life.set_world_time(time);
        g.wait(20);
        for n in 0..3 {
            let mut order = blade;
            order.cost.count = prices[shift * 3 + n];
            assert_eq!(village_sale(&g, 0), Some(order));
            if g.actor.pack.items.belt[0] != Some(order.cost) {
                g.press(0, Command::Inventory);
                g.press(0, Command::SwapBelt(Slot::Bag(payment), 0));
                g.press(0, Command::Close);
                payment += 1;
            }
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], Some(blade.goods));
        }
        g.reload();
        assert!(village_sale(&g, 0).unwrap().sold_out);
        g.press(0, Command::Inventory);
        g.press(0, Command::SwapBelt(Slot::Bag(payment), 0));
        g.press(0, Command::Close);
        payment += 1;
        g.press(0, Command::Use);
        assert_eq!(
            g.actor.pack.items.belt[0],
            stack(388, prices[payment as usize - 1])
        );
        assert_eq!(
            g.actor
                .pack
                .items
                .bag
                .iter()
                .flatten()
                .filter(|&&s| s == blade.goods)
                .count(),
            (shift + 1) * 3
        );
    }
}

#[test]
fn village_trade_expert_buys_only_a_blank_book_and_quill() {
    let mut g = village_trade_stall(Block::Lectern);
    let mut state = serde_json::to_value(&g.life).unwrap();
    state["careers"]["1"]["experience"] = 150.into();
    g.life = serde_json::from_value(state).unwrap();
    g.actor.pack.items.belt[0] = stack(386, 1);
    g.actor.pack.items.belt[1] = stack(386, 1);
    g.press(
        0,
        Command::WriteBook {
            slot: 0,
            expected: 0,
            revision: 0,
            page: 0,
            text: ['Q'; 32],
        },
    );
    let written = g.actor.pack.items.belt[0].unwrap();
    assert_ne!(written.meta, 0);
    g.reload();
    g.world.get(8, 116, 6);
    g.press(0, Command::Use);
    g.inventory(&[Some(written), stack(386, 1)]);
    g.press(1, Command::Use);
    g.inventory(&[Some(written), stack(388, 1)]);
    g.reload();
    g.press(0, Command::Use);
    g.inventory(&[Some(written), stack(388, 1)]);
    let volume = g.life.book_view(&g.actor, &g.player).held.unwrap();
    assert_eq!(volume.ticket, written.meta);
    assert_eq!(volume.pages, ["Q".repeat(32)]);
}
