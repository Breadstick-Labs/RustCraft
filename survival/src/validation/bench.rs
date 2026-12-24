//! Shared, player-visible transactions on a table or furnace cart.
use super::record;
use crate::{
    Slot, Stack, enchant,
    life::{Aim, Command, Explorer, Life, Station},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, vehicles::VehicleKind};
use serde_json::json;

mod carts;

const TABLE: [i32; 3] = [8, 116, 8];
const AIM: Aim = Aim {
    feet: [8.5, 116., 9.5],
    direction: [0., -0.6, -0.8],
    slot: 0,
    hit: Some((TABLE, [8, 117, 8])),
    can_place: false,
};

fn layout(w: &mut World, count: usize) {
    let mut left = count;
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            for y in 0..=1 {
                let ring = x.abs().max(z.abs()) == 2 && (x != 0 || z != 2);
                let block = if ring && left > 0 {
                    left -= 1;
                    Block::Bookshelf
                } else {
                    Block::Air
                };
                w.set(8 + x, 116 + y, 8 + z, block);
            }
        }
    }
    assert_eq!(left, 0);
    w.set(8, 116, 8, Block::EnchantingTable);
}

fn act(life: &mut Life, w: &mut World, a: &mut Explorer, c: Command) {
    life.act(w, a, AIM, false, Some(c));
}

fn open(life: &mut Life, w: &mut World, owner: u64, mode: Mode, stack: Stack) -> Explorer {
    let mut a = Explorer::default();
    a.owner = owner;
    a.mode = mode;
    a.gear.levels = 50;
    a.pack.items.belt[1] = Some(stack);
    act(life, w, &mut a, Command::Use);
    assert!(matches!(a.station, Station::Enchant(TABLE)));
    act(life, w, &mut a, Command::Click(Slot::Belt(1), false));
    assert_eq!(a.pack.cursor, Some(stack));
    assert!(a.pack.items.belt[1].is_none());
    a
}

fn quote(a: &Explorer, i: u8) -> Command {
    a.gear.enchant_command(i, a.pack.cursor)
}

#[test]
fn paired_offers_refresh_without_reroll_or_payment_until_accepted() {
    for seed in 1..=128 {
        let mut w = World::new(seed);
        let mut life = Life::default();
        for (before, after) in [(0, 0), (0, 30), (30, 0), (30, 30)] {
            for i in 0u8..3 {
                layout(&mut w, before);
                let target = Stack::one(278);
                let mut actors =
                    [1, 2].map(|owner| open(&mut life, &mut w, owner, Mode::Survival, target));
                let old = enchant::offers(seed ^ 1, before as u8);
                let prices = enchant::offers(seed ^ 1, after as u8);
                let price = prices[usize::from(i)];
                let commands = actors.each_ref().map(|a| quote(a, i));
                assert!(actors.iter().all(|a| a.gear.offers == old));
                layout(&mut w, after);
                // One click races the terrain change. The other arrives
                // after a regular actor tick has already updated the menu.
                life.tick_actor(&mut w, &mut actors[1], AIM.feet, false);
                assert_eq!(actors[1].gear.offers, prices);
                let mut paid = [0; 2];
                let mut spells = [0; 2];
                for (n, a) in actors.iter_mut().enumerate() {
                    act(&mut life, &mut w, a, commands[n]);
                    paid[n] = 50 - a.gear.levels;
                    if before != after {
                        assert_eq!(a.pack.cursor, Some(target));
                        assert_eq!(a.gear.levels, 50);
                        assert_eq!(a.gear.nonce, 1);
                        assert_eq!(a.gear.offers, prices);
                        let current = quote(a, i);
                        act(&mut life, &mut w, a, current);
                    }
                    assert_eq!(a.gear.levels, 50 - u32::from(price));
                    assert_eq!(a.gear.nonce, 2);
                    assert_eq!(a.gear.offers, enchant::offers(seed ^ 2, after as u8));
                    spells[n] = a.pack.cursor.unwrap().spells().0;
                    assert_ne!(spells[n], 0);
                }
                assert_eq!(paid[0], paid[1]);
                assert_eq!(spells[0], spells[1]);
                record(
                    "table_offer",
                    format!("{seed}/{before}/{after}/{i}"),
                    json!({
                        "old":old[usize::from(i)], "price":price, "initial_paid":paid[0],
                        "final_paid":50-actors[0].gear.levels, "nonce":actors[0].gear.nonce,
                        "viewers":actors.len(), "spells":spells[0],
                    }),
                );
            }
        }
    }
}

#[test]
fn all_shelf_gaps_must_be_clear_at_both_heights() {
    let mut w = World::new(49);
    let mut life = Life::default();
    for layer in [0, 1] {
        layout(&mut w, 0);
        for x in -2i32..=2 {
            for z in -2i32..=2 {
                if x.abs().max(z.abs()) == 2 {
                    w.set(8 + x, 116 + layer, 8 + z, Block::Bookshelf);
                }
            }
        }
        let mut a = open(&mut life, &mut w, 1, Mode::Creative, Stack::one(278));
        let clear = enchant::offers(49 ^ 1, 16);
        assert_eq!(a.gear.offers, clear);
        for dx in -1..=1 {
            for dz in -1..=1 {
                if (dx, dz) == (0, 0) {
                    continue;
                }
                // A cardinal opening serves one shelf on this layer. Each
                // diagonal opening serves the corner and two flanking shelves.
                let accessible = if dx == 0 || dz == 0 { 15 } else { 13 };
                let obstructed = enchant::offers(49 ^ 1, accessible);
                assert_ne!(obstructed, clear);
                for dy in 0..=1 {
                    for block in [
                        Block::Glass,
                        Block::Slab,
                        Block::Stone,
                        Block::Torch,
                        Block::Water,
                    ] {
                        let gap = [8 + dx, 116 + dy, 8 + dz];
                        let old = quote(&a, 2);
                        life.change(&mut w, gap, block);
                        life.tick_actor(&mut w, &mut a, AIM.feet, false);
                        assert_eq!(a.gear.offers, obstructed);
                        act(&mut life, &mut w, &mut a, old);
                        assert_eq!(a.pack.cursor, Some(Stack::one(278)));
                        assert_eq!(a.gear.levels, 50);
                        life.change(&mut w, gap, Block::Air);
                        assert!(life.validate_station(&mut w, &mut a, AIM.feet));
                        assert_eq!(a.gear.offers, clear);
                        assert_eq!(a.gear.nonce, 1);
                        record(
                            "table_gap",
                            format!("{block:?}/{layer}/{dy}/{dx}/{dz}"),
                            json!({
                                "shelves":accessible,"clear":clear,"blocked":obstructed,"restored":a.gear.offers,
                                "nonce":a.gear.nonce,"paid":50-a.gear.levels,
                            }),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn stale_or_invalid_targets_cannot_charge_or_mutate_a_replacement() {
    for mode in [Mode::Survival, Mode::Creative] {
        let mut life = Life::default();
        let mut w = World::new(49);
        layout(&mut w, 30);
        let original = Stack {
            meta: 7,
            ..Stack::one(278)
        };
        let mut a = open(&mut life, &mut w, 1, mode, original);
        let c = quote(&a, 2);
        // Even a valid replacement cannot inherit another item's click.
        for target in [Stack::one(278), Stack::one(277)] {
            a.pack.cursor = Some(target);
            act(&mut life, &mut w, &mut a, c);
            assert_eq!(a.pack.cursor, Some(target));
            assert_eq!((a.gear.levels, a.gear.nonce), (50, 1));
        }
        for target in [
            None,
            Some(Stack::one(340)),
            Some(Stack {
                count: 2,
                ..original
            }),
            Some(Stack {
                count: 0,
                ..original
            }),
            Some(Stack {
                meta: 8191,
                ..original
            }),
            Some(Stack {
                meta: 8192,
                ..original
            }),
        ] {
            a.pack.cursor = target;
            let invalid = quote(&a, 2);
            act(&mut life, &mut w, &mut a, invalid);
            assert_eq!(a.pack.cursor, target);
            assert_eq!((a.gear.levels, a.gear.nonce), (50, 1));
        }
        a.pack.cursor = Some(original);
        for index in [3, 255] {
            let invalid = quote(&a, index);
            act(&mut life, &mut w, &mut a, invalid);
        }
        assert_eq!(a.gear.offers[2], 48);
        a.gear.levels = 47;
        act(&mut life, &mut w, &mut a, c);
        assert_eq!(a.pack.cursor, Some(original));
        assert_eq!((a.gear.levels, a.gear.nonce), (47, 1));
        a.gear.levels = 50;
        a.gear.progress = 91;
        act(&mut life, &mut w, &mut a, c);
        let upgraded = a.pack.cursor.unwrap();
        assert_ne!(upgraded.spells().0, 0);
        assert_eq!(upgraded.damage(), 7);
        assert_eq!((a.gear.levels, a.gear.progress, a.gear.nonce), (2, 7, 2));
        a.gear.gain(1);
        assert_eq!((a.gear.levels, a.gear.progress), (2, 8));
        // A duplicate packet cannot buy another upgrade, even when an
        // identical unenriched stack has since moved onto the cursor.
        a.pack.cursor = Some(original);
        a.gear.levels = 50;
        act(&mut life, &mut w, &mut a, c);
        assert_eq!(a.pack.cursor, Some(original));
        assert_eq!((a.gear.levels, a.gear.nonce), (50, 2));
    }
}

#[test]
fn removing_replacing_or_leaving_the_table_closes_once_without_losing_the_cursor() {
    for replace in [false, true] {
        let mut w = World::new(1);
        let mut life = Life::default();
        layout(&mut w, 30);
        let mut a = open(&mut life, &mut w, 1, Mode::Survival, Stack::one(278));
        let command = quote(&a, 1);
        life.change(&mut w, TABLE, Block::Air);
        if replace {
            life.change(&mut w, TABLE, Block::EnchantingTable);
        }
        act(&mut life, &mut w, &mut a, command);
        assert!(matches!(a.station, Station::Closed));
        assert_eq!((a.gear.levels, a.gear.nonce), (50, 1));
        assert!(a.pack.cursor.is_none());
        assert_eq!(
            a.pack
                .items
                .belt
                .iter()
                .flatten()
                .filter(|s| s.id == 278)
                .count(),
            1
        );
        life.close(&mut a, AIM.feet);
        assert!(life.entities.is_empty());
    }
    let mut w = World::new(49);
    let mut life = Life::default();
    layout(&mut w, 30);
    let mut a = open(&mut life, &mut w, 1, Mode::Survival, Stack::one(278));
    let c = quote(&a, 2);
    let far = Aim {
        feet: [-4., 116., 8.],
        ..AIM
    };
    for command in [c, Command::Use] {
        life.act(&mut w, &mut a, far, false, Some(command));
        assert!(matches!(a.station, Station::Closed));
        assert_eq!((a.gear.levels, a.gear.nonce), (50, 1));
    }
}
