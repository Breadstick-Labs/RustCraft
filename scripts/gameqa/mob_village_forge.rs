// The cleric's two original counters may both contain stock from an older save.
#[test]
fn village_forge_old_cleric_adds_lapis_without_refilling_redstone() {
    let mut g = village_trade_stall(Block::BrewingStand);
    let mut state = serde_json::to_value(&g.life).unwrap();
    let career = &mut state["careers"]["1"];
    career["traded"] = true.into();
    career["experience"] = 8.into();
    career["produce"] = serde_json::json!([15, 12]);
    g.life = serde_json::from_value(state).unwrap();
    g.reload();
    g.world.get(8, 116, 6);
    assert!(village_sale(&g, 0).unwrap().sold_out);
    g.actor.pack.items.belt[0] = stack(388, 1);
    g.actor.pack.items.belt[2] = stack(367, 32);
    g.actor.pack.items.belt[3] = stack(367, 32);
    g.press(0, Command::Use);
    g.press(2, Command::Use);
    g.inventory(&[stack(388, 2), None, None, stack(367, 32)]);
    g.reload();
    g.world.get(8, 116, 6);
    assert!(village_sale(&g, 8).unwrap().sold_out);
    let lapis = village_sale(&g, 1).unwrap();
    assert_eq!((lapis.goods.id, lapis.goods.meta), (351, 4));
    g.press(3, Command::Use);
    g.press(0, Command::Inventory);
    g.press(0, Command::SwapBelt(Slot::Belt(0), 1));
    g.press(1, Command::Close);
    g.press(1, Command::Use);
    g.inventory(&[Some(lapis.goods), stack(388, 1), None, stack(367, 32)]);
}

fn village_forge_master(post: Block, goods: u16) -> (Game, usize) {
    let mut g = village_trade_stall(post);
    let mut state = serde_json::to_value(&g.life).unwrap();
    state["careers"]["1"]["experience"] = 250.into();
    g.life = serde_json::from_value(state).unwrap();
    g.reload();
    g.world.get(8, 116, 6);
    let slot = (0..9)
        .find(|&s| village_sale(&g, s).is_some_and(|q| q.goods.id == goods))
        .unwrap();
    (g, slot)
}

#[test]
fn village_forge_diamond_equipment_keeps_its_price_and_last_copy() {
    for (post, item, base) in [
        (Block::BlastFurnaceEast, 311, 16),
        (Block::SmithingTable, 278, 13),
    ] {
        let (mut g, slot) = village_forge_master(post, item);
        g.actor.pack.items.belt[..slot].fill(stack(4, 64));
        let sale = village_sale(&g, slot).unwrap();
        assert_ne!(sale.goods.spells().0, 0);
        assert!((base + 5..=base + 19).contains(&sale.cost.count));
        g.actor.pack.items.belt[slot] = stack(388, sale.cost.count - 1);
        g.press(slot, Command::Use);
        assert_eq!(
            g.actor.pack.items.belt[slot],
            stack(388, sale.cost.count - 1)
        );
        g.actor.pack.items.bag[..4].fill(Some(sale.cost));
        for n in 0..4 {
            if n == 2 || n == 3 {
                g.reload();
                g.world.get(8, 116, 6);
            }
            let q = village_sale(&g, slot).unwrap();
            let mut price = sale.cost;
            price.count -= u8::from(n == 3);
            assert_eq!((q.goods, q.cost, q.sold_out), (sale.goods, price, n == 3));
            g.press(slot, Command::Inventory);
            g.press(slot, Command::SwapBelt(Slot::Bag(n), slot as u8));
            g.press(slot, Command::Close);
            g.press(slot, Command::Use);
            assert_eq!(
                g.actor.pack.items.belt[slot],
                Some(if n == 3 { sale.cost } else { sale.goods })
            );
        }
        assert_eq!(
            g.actor
                .pack
                .items
                .bag
                .iter()
                .flatten()
                .filter(|&&s| s == sale.goods)
                .count(),
            3
        );
    }
}

#[test]
fn village_forge_fletcher_needs_five_plain_arrows_for_the_same_coating() {
    let (mut g, slot) = village_forge_master(Block::FletchingTable, 581);
    let sale = village_sale(&g, slot).unwrap();
    assert_eq!(sale.goods.count, 5);
    assert_eq!(sale.ingredient, stack(262, 5));
    g.actor.pack.items.belt[slot] = stack(388, 2);
    g.actor.pack.items.bag[0] = stack(262, 4);
    g.actor.pack.items.bag[1] = Some(sale.goods);
    g.press(slot, Command::Use);
    assert_eq!(g.actor.pack.items.belt[slot], stack(388, 2));
    assert_eq!(g.actor.pack.items.bag[0], stack(262, 4));
    assert_eq!(g.actor.pack.items.bag[1], Some(sale.goods));
    g.actor.pack.items.bag[1] = stack(262, 1);
    g.reload();
    g.world.get(8, 116, 6);
    assert_eq!(village_sale(&g, slot), Some(sale));
    g.press(slot, Command::Use);
    g.inventory(&[Some(sale.goods)]);
}
