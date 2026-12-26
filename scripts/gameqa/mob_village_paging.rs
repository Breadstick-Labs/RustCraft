fn village_paging_master() -> Game {
    let id = 19u64;
    let mut g = Game::new(39);
    g.life.rules.advance_time = false;
    g.life.set_world_time(3000);
    for (x, z) in [(8, 5), (7, 6), (8, 7)] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.world.set(8, 118, 6, Block::Stone);
    g.world.set(9, 116, 6, Block::BlastFurnaceEast);
    let mut state = serde_json::to_value(&g.life).unwrap();
    state["next_id"] = (id - 1).into();
    g.life = serde_json::from_value(state).unwrap();
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
    g.player.pitch = -0.22;
    g.wait(1);
    assert_eq!(g.life.entities[0].id, id);
    let mut state = serde_json::to_value(&g.life).unwrap();
    state["careers"][id.to_string()]["experience"] = 250.into();
    g.life = serde_json::from_value(state).unwrap();
    g.reload();
    g.world.get(8, 116, 6);
    g
}

// Supply the actual stance to the same action path as local and hosted play.
fn village_paging_use(g: &mut Game, slot: usize, sneak: bool, command: Command) {
    g.player.slot = slot;
    g.player.sneaking = sneak;
    let p = &g.player;
    g.actor.select_hand(slot);
    g.life.tick_players(&mut g.world, [(&g.actor, p)]);
    g.life.tick_actor(&mut g.world, &mut g.actor, p.feet, false);
    let target = placement::target(&mut g.world, p, g.actor.pack.items.belt[slot]);
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot,
        hit: target.map(|t| t.hit),
        can_place: target.is_some_and(|t| t.clear_of(p)),
    };
    g.life.act_from(
        &mut g.world,
        &mut g.actor,
        aim,
        false,
        Some(command),
        Some(p),
    );
}

#[test]
fn village_paging_tenth_piece_uses_its_own_price_and_stock() {
    let mut g = village_paging_master();
    let helmet = village_sale(&g, 8).unwrap();
    assert_eq!((helmet.goods.id, helmet.cost.count), (310, 13));
    assert!(village_sale(&g, 9).is_none());
    // Even a purse that can afford the ninth offer cannot buy it by mistake.
    g.actor.pack.items.belt[8] = stack(388, 29);
    village_paging_use(&mut g, 8, true, Command::Use);
    assert_eq!(g.actor.pack.items.belt[8], stack(388, 29));
    let mut first = None;
    for _ in 0..3 {
        g.actor.pack.items.belt[8] = stack(388, 30);
        village_paging_use(&mut g, 8, true, Command::Use);
        let piece = g.actor.pack.items.belt[0].unwrap();
        assert_eq!(piece.id, 311);
        assert_ne!(piece.spells().0, 0);
        assert_eq!(piece, *first.get_or_insert(piece));
        g.inventory(&[Some(piece)]);
        g.actor.pack.items = Default::default();
        g.reload();
        g.world.get(8, 116, 6);
    }
    g.actor.pack.items.belt[8] = stack(388, 30);
    village_paging_use(&mut g, 8, true, Command::Use);
    village_paging_use(&mut g, 8, false, Command::RepeatUse);
    assert_eq!(g.actor.pack.items.belt[8], stack(388, 30));
    let buyer = g.actor.owner;
    g.actor.owner = buyer + 1;
    assert_eq!(village_sale(&g, 8), Some(helmet));
    g.actor.owner = buyer;
    let mut helmet = helmet;
    helmet.cost.count = 12;
    assert_eq!(village_sale(&g, 8), Some(helmet));
    g.actor.pack.items.belt[8] = Some(helmet.cost);
    village_paging_use(&mut g, 8, false, Command::Use);
    g.inventory(&[Some(helmet.goods)]);
}

#[test]
fn village_paging_changing_slots_keeps_all_nine_ordinary_purchases() {
    let mut g = village_paging_master();
    for (slot, item) in [306, 307, 4288, 305, 302, 700, 312, 313, 310]
        .into_iter()
        .enumerate()
        .rev()
    {
        let quote = village_sale(&g, slot).unwrap();
        assert_eq!(quote.goods.id, item);
        g.actor.pack.items.belt[slot] = Some(quote.cost);
        village_paging_use(&mut g, slot, slot != 8, Command::Use);
        g.inventory(&[Some(quote.goods)]);
        g.actor.pack.items = Default::default();
    }
}
