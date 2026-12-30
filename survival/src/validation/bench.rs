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
    a.pack.items.bag[0] = Some(Stack {
        count: 3,
        ..Stack::one(775)
    });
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
                    assert_eq!(
                        a.journal.has(crate::progress::Goal::Enchant),
                        before == after
                    );
                    if before != after {
                        assert_eq!(a.pack.cursor, Some(target));
                        assert_eq!(a.gear.levels, 50);
                        assert_eq!(a.gear.nonce, 1);
                        assert_eq!(a.gear.offers, prices);
                        let current = quote(a, i);
                        act(&mut life, &mut w, a, current);
                    }
                    assert_eq!(a.gear.levels, 50 - u32::from(price));
                    assert!(a.journal.has(crate::progress::Goal::Enchant));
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
            Some(Stack::one(403)),
            Some(Stack {
                count: 2,
                ..Stack::one(340)
            }),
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

#[test]
fn table_checks_real_lapis_and_levels_before_spending_either_once() {
    use rustcraft_voxel::Generator;
    for index in 0..3 {
        let (mut w, mut life) = (
            World::with_generator(49, Generator::Fields),
            Life::default(),
        );
        layout(&mut w, 30);
        let tool = Stack::one(762);
        let mut actor = open(&mut life, &mut w, 1, Mode::Survival, tool);
        assert_eq!(actor.enchant_lapis_costs(), [1, 2, 3]);
        let dye = Stack {
            count: 12,
            meta: 4,
            ..Stack::one(351)
        };
        actor.pack.items.belt[2] = Some(dye);
        actor.pack.items.bag[0] = (index != 0).then_some(Stack {
            count: index,
            ..Stack::one(775)
        });
        let offer = quote(&actor, index);
        let price = u32::from(actor.gear.offers[usize::from(index)]);
        act(&mut life, &mut w, &mut actor, offer);
        assert_eq!(actor.lapis_count(), u16::from(index));
        assert_eq!(
            (actor.pack.cursor, actor.gear.levels, actor.gear.nonce),
            (Some(tool), 50, 1)
        );
        actor.pack.items.belt[8] = Some(Stack {
            count: 2,
            ..Stack::one(775)
        });
        actor.gear.levels = price - 1;
        act(&mut life, &mut w, &mut actor, offer);
        assert_eq!(actor.lapis_count(), u16::from(index) + 2);
        assert_eq!(actor.gear.nonce, 1);
        actor.gear.levels = 50;
        act(&mut life, &mut w, &mut actor, offer);
        act(&mut life, &mut w, &mut actor, offer);
        assert_ne!(actor.pack.cursor.unwrap().spells().0, 0);
        assert_eq!((actor.gear.levels, actor.gear.nonce), (50 - price, 2));
        assert_eq!(actor.pack.items.belt[2], Some(dye));
        assert_eq!(actor.pack.items.bag[0], None);
        assert_eq!(actor.pack.items.belt[8], Some(Stack::one(775)));
    }
}

#[test]
fn fields_tables_quote_each_new_target_and_debit_exactly_once() {
    use rustcraft_voxel::Generator;
    for mode in [Mode::Survival, Mode::Creative] {
        for id in [261, 340, 531, 532, 678] {
            let mut w = World::with_generator(49, Generator::Fields);
            let mut life = Life::default();
            layout(&mut w, 30);
            let mut input = Stack::one(id);
            if let Some(points) = input.durability() {
                input.set_damage(points.total - 1);
                input.record_work(2);
            }
            if id == 532 {
                input.load_arrow(Stack::one(262));
            }
            assert!(input.valid());
            let mut actor = open(&mut life, &mut w, 1, mode, input);
            let preview = actor.gear.enchant_preview(2, Some(input)).unwrap();
            assert!(preview.valid() && preview.valid_for_transfer());
            assert_ne!(preview.spells().0, 0);
            if id == 340 {
                assert_eq!(preview.id, 403);
                assert_eq!(preview.spells().level(enchant::FROST_WALKER), 0);
                assert_eq!(preview.spells().level(enchant::SOUL_SPEED), 0);
            } else {
                assert_eq!(preview.id, id);
                assert_eq!(preview.damage(), input.damage());
                assert_eq!(preview.previous_work(), input.previous_work());
                assert_eq!(preview.loaded_arrow(), input.loaded_arrow());
            }
            let offer = quote(&actor, 2);
            let price = u32::from(actor.gear.offers[2]);
            actor.pack.cursor = Some(Stack::one(if id == 340 { 261 } else { 340 }));
            act(&mut life, &mut w, &mut actor, offer);
            assert_eq!(
                (actor.gear.nonce, actor.gear.levels, actor.lapis_count()),
                (1, 50, 3)
            );
            actor.pack.cursor = Some(input);
            let expected = if mode == Mode::Creative { 3 } else { 0 };
            for _ in 0..2 {
                act(&mut life, &mut w, &mut actor, offer);
                assert_eq!(actor.pack.cursor, Some(preview));
                assert_eq!(
                    (actor.gear.nonce, actor.gear.levels, actor.lapis_count()),
                    (2, 50 - price, expected)
                );
            }
            assert!(actor.gear.enchant_preview(2, actor.pack.cursor).is_none());
            let saved: Explorer =
                serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
            assert_eq!(saved.pack.cursor, Some(preview));
        }
    }
}

#[test]
fn every_compatible_crossbow_charge_survives_the_table() {
    let (mut life, mut w) = (Life::default(), World::new(49));
    layout(&mut w, 30);
    let actor = open(&mut life, &mut w, 1, Mode::Survival, Stack::one(532));
    for load in Stack::projectiles().chain([Stack::one(crate::fireworks::ROCKET)]) {
        let mut tool = Stack::one(532);
        tool.load_arrow(load);
        let output = actor.gear.enchant_preview(2, Some(tool)).unwrap();
        assert_eq!(output.loaded_arrow(), Some(load));
        assert!(output.spells().level(34) > 0);
        assert_eq!(output.spells().names().count(), 1);
    }
}

#[test]
fn historical_tables_and_creative_keep_their_existing_level_payment() {
    use rustcraft_voxel::Generator;
    for (generator, mode) in [
        (Generator::Watersheds, Mode::Survival),
        (Generator::Fields, Mode::Creative),
    ] {
        let (mut w, mut life) = (World::with_generator(49, generator), Life::default());
        layout(&mut w, 30);
        let mut actor = open(&mut life, &mut w, 1, mode, Stack::one(278));
        actor.pack.items.bag[0] = None;
        assert_eq!(actor.enchant_lapis_costs(), [0; 3]);
        let price = actor.gear.offers[2];
        let offer = quote(&actor, 2);
        act(&mut life, &mut w, &mut actor, offer);
        assert_eq!(actor.gear.levels, 50 - u32::from(price));
        assert_ne!(actor.pack.cursor.unwrap().spells().0, 0);
    }
}

#[test]
fn identical_destination_terrain_keeps_each_homes_prices_after_travel_and_return() {
    use crate::travel::Dimension::{End, Nether, Overworld};
    use rustcraft_voxel::Generator;
    for (home, earlier) in [
        (Generator::Fields, Generator::Watersheds),
        (Generator::FieldsWilderness, Generator::WatershedsWilderness),
    ] {
        assert_eq!(home.nether(), earlier.nether());
        assert_eq!(home.end(), earlier.end());
        for (profile, cost) in [(home, 1u8), (earlier, 0)] {
            let mut actor = Explorer::default();
            actor.owner = 1;
            actor.mode = Mode::Survival;
            actor.gear.levels = 50;
            actor.journey.set_home(profile);
            for destination in [Nether, End, Overworld] {
                let mut world = World::with_generator(49, destination.generator_for(profile));
                let mut life = Life::default();
                layout(&mut world, 0);
                actor.journey.teleported(destination);
                actor.pack.items.belt[1] = Some(Stack::one(278));
                actor.pack.items.bag[0] = Some(Stack::one(775));
                act(&mut life, &mut world, &mut actor, Command::Use);
                assert_eq!(actor.enchant_lapis_costs(), [cost, cost * 2, cost * 3]);
                assert_eq!(actor.gear.can_enchant_books(), cost == 1);
                assert_eq!(
                    actor
                        .gear
                        .enchant_preview(0, Some(Stack::one(340)))
                        .is_some(),
                    cost == 1
                );
                act(
                    &mut life,
                    &mut world,
                    &mut actor,
                    Command::Click(Slot::Belt(1), false),
                );
                let offer = quote(&actor, 0);
                act(&mut life, &mut world, &mut actor, offer);
                assert_ne!(actor.pack.cursor.take().unwrap().spells().0, 0);
                assert_eq!(actor.lapis_count(), 1 - u16::from(cost));
                life.close(&mut actor, AIM.feet);
            }
        }
    }
}
