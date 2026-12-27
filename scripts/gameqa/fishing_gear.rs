//! A fishing book and a spear can share an anvil window, never their ranks.
use super::*;
use rustcraft_survival::stonecutting::Target;

#[test]
fn lunge_and_fishing_ranks_survive_anvil_restart() {
    // Pin the saved item layout independently of the enchantment encoder.
    let rod = Stack {
        meta: 23 | (6 << 6) | (5 << 10), // Luck II, Lure I
        ..Stack::one(346)
    };
    let book = Stack {
        meta: 0x1da, // Luck II, Lure II, Frost Walker I and Soul Speed III
        ..Stack::one(403)
    };
    let spear = Stack {
        meta: 11 | (1 << 19), // Lunge I
        ..Stack::one(536)
    };
    let supplies = [Some(rod), Some(book), Some(spear)];
    let mut g = Game::new(39);
    g.world.set(10, 116, 8, Block::Anvil);
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    g.actor.pack.items.belt[..3].copy_from_slice(&supplies);
    g.actor.gear.levels = 20;

    let quote = |g: &mut Game| {
        g.press(3, Command::Use);
        g.press(3, Command::QuickMove(Slot::Belt(0)));
        g.press(3, Command::QuickMove(Slot::Belt(1)));
        let offer = g.actor.workshop().unwrap();
        assert!(offer.affordable);
        assert_eq!(offer.levels, 10); // Luck II + II becomes III, Lure I + II becomes II.
        offer
    };
    let original = quote(&mut g);
    // Checkpoint with both inputs on the anvil. A restored window has no
    // live session, so the first tick must return both before processing Take.
    g.reload();
    g.press(3, original.command(Target::Inventory));
    assert_eq!(g.actor.station, Station::Closed);
    assert_eq!(g.actor.gear.levels, 20);
    assert!(g.actor.journal.made.is_empty());
    g.inventory(&supplies);

    let fresh = quote(&mut g);
    assert_eq!(fresh, original);
    let take = fresh.command(Target::Inventory);
    // Try the spear in each slot. Neither a fishing book on a spear nor
    // a Lunge spear donated to the rod may redeem the previous quote.
    for (cell, displaced, pair) in [(0, rod, [spear, book]), (1, book, [rod, spear])] {
        let swap = Command::SwapBelt(Slot::Grid(cell), 2);
        g.press(3, swap);
        assert!(g.actor.workshop().is_none());
        g.press(3, take);
        assert_eq!(&g.actor.pack.grid.slots[..2], &pair.map(Some));
        assert_eq!(
            &g.actor.pack.items.belt[..3],
            &[None, None, Some(displaced)]
        );
        assert_eq!(g.actor.gear.levels, 20);
        assert!(g.actor.journal.made.is_empty());
        g.press(3, swap);
        assert_eq!(g.actor.workshop(), Some(fresh));
    }
    g.press(3, take);
    g.press(3, take);
    g.press(3, Command::Close);
    let paid = Stack {
        meta: 23 | (11 << 6) | (5 << 10) | (15 << 13), // One prior anvil use.
        ..rod
    };
    let check = |g: &Game| {
        g.inventory(&[Some(paid), None, Some(spear)]);
        assert_eq!(g.actor.gear.levels, 10);
        assert_eq!(g.actor.journal.made[&346], 1);
        let held = |i: usize| g.actor.pack.items.belt[i].unwrap();
        let ranks = |s: Stack| s.spells().names().collect::<Vec<_>>();
        assert_eq!(ranks(held(0)), [("Luck of the Sea", 3), ("Lure", 2)]);
        assert_eq!(ranks(held(2)), [("Lunge", 1)]);
        assert_eq!((held(0).damage(), held(2).damage()), (23, 11));
    };
    check(&g);
    g.reload();
    check(&g);
}
