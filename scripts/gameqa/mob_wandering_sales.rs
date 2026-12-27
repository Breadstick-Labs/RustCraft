// Start a real visit, then advance only its expiry clocks so the last
// escort and trader ticks can be checked without waiting forty minutes.
#[test]
fn wandering_sales_hold_the_last_ticks() {
    use rustcraft_voxel::{ChunkPos, Column};
    let mut g = Game::new(7);
    g.player.relocate([0.5, 116., 0.5]);
    for x in -2..=1 {
        for z in -1..=0 {
            g.world
                .install(ChunkPos { x, z }, Column::empty_for(g.world.generator()));
        }
    }
    for x in -24..=24 {
        for z in -10..=10 {
            g.world.set(x, 115, z, Block::Stone);
        }
    }
    g.life.time = 11_807_999;
    g.life.rules.spawn_animals = true;
    g.wait(1);
    g.life.rules.spawn_animals = false;
    let (id, [x, y, z]) = g
        .life
        .entities
        .iter()
        .find_map(|e| {
            matches!(e.body, Body::Creature(Creature::WanderingTrader)).then_some((e.id, e.at))
        })
        .unwrap();
    let mut state = serde_json::to_value(&g.life).unwrap();
    let party = state["families"]["visitors"].as_object_mut().unwrap();
    assert_eq!(party.len(), 3);
    for (actor, clock) in party {
        assert_eq!(
            clock.as_u64(),
            Some(if actor == &id.to_string() {
                47999
            } else {
                47998
            })
        );
        *clock = (clock.as_u64().unwrap() - 47996).into();
    }
    g.life = serde_json::from_value(state).unwrap();
    g.player.relocate([x, y, z + 2.]);
    g.player.pitch = -0.22;
    g.press(0, Command::Use);
    let check = |g: &Game, viewer, status, escorts| {
        let visible = g.life.visible(g.player.feet);
        assert_eq!(
            g.life
                .lead_views(&visible, &g.actor, g.player.feet, [])
                .len(),
            escorts
        );
        let board = g.life.village_view(g.player.feet, viewer, &visible);
        assert_eq!(board.traders[0].id, id);
        assert_eq!(board.traders[0].browsing, status);
        assert_eq!(board.traders[0].sold_out, 0);
    };
    for slot in 0..9 {
        g.player.slot = slot;
        g.wait(5);
        check(&g, g.actor.owner, Some(true), 2);
        check(&g, g.actor.owner + 1, Some(false), 2);
    }
    g.inventory(&[]);
    g.press(8, Command::Use);
    check(&g, g.actor.owner, None, 2);
    g.wait(1);
    check(&g, g.actor.owner, None, 0);
    g.wait(1);
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| e.id == id || matches!(e.body, Body::Creature(Creature::TraderLlama)))
    );
    g.inventory(&[]);
}

#[test]
fn wandering_sales_save_only_the_stock() {
    let mut g = Game::new(7);
    for [x, z] in [[7, 6], [9, 6], [8, 5], [8, 7]] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.world.set(8, 118, 6, Block::Stone);
    g.life.entity(
        [8.5, 116., 6.5],
        Body::Creature(Creature::WanderingTrader),
        20,
    );
    g.player.pitch = -0.22;
    let board = |g: &Game| {
        g.life
            .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet))
    };
    let (slot, offer) = (4..=8)
        .map(|s| (s, board(&g).trader_offer(&g.life.entities[0], s).unwrap()))
        .min_by_key(|(_, o)| o.stock)
        .unwrap();
    assert_eq!(offer.cost.id, 388);
    g.actor.pack.items.belt[2] = Some(Stack::one(264));
    g.actor.pack.items.belt[slot] = stack(388, 64);
    g.press(0, Command::Use);
    g.press(2, Command::Use);
    assert_eq!(g.actor.pack.items.belt[2], Some(Stack::one(264)));
    assert_eq!(board(&g).traders[0].browsing, Some(true));
    for n in 1..=offer.stock {
        g.press(slot, Command::Use);
        assert_eq!(
            g.actor.pack.items.belt[slot],
            stack(388, 64 - offer.cost.count * n)
        );
        let count: u16 = g
            .actor
            .pack
            .items
            .belt
            .iter()
            .chain(&g.actor.pack.items.bag)
            .flatten()
            .filter(|s| s.id == offer.goods.id && s.meta == offer.goods.meta)
            .map(|s| u16::from(s.count))
            .sum();
        assert_eq!(count, u16::from(n) * u16::from(offer.goods.count));
        assert_eq!(board(&g).traders[0].browsing, Some(true));
    }
    g.reload();
    g.world.get(8, 116, 6);
    assert_eq!(board(&g).traders[0].browsing, None);
    assert!(
        board(&g)
            .trader_offer(&g.life.entities[0], slot)
            .unwrap()
            .sold_out
    );
    let before = g.actor.pack.items.clone();
    g.press(slot, Command::Use);
    assert_eq!(g.actor.pack.items, before);
    assert_eq!(board(&g).traders[0].browsing, None);
}
