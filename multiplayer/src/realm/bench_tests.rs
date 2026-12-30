//! Exercise the command queue and framed menu that a remote player sees.
use super::*;
use rustcraft_survival::{Slot, Stack, enchant, progress::Mode};
use rustcraft_voxel::{Block, vehicles::VehicleKind};
const A: Id = [1; 32];
const B: Id = [2; 32];
const SITE: [i32; 3] = [0, 116, -2];

fn join(r: &mut Realm) -> Result<()> {
    r.join(A, "First".into(), 2)?;
    r.join(B, "Second".into(), 2)?;
    Ok(())
}

fn setup(path: &std::path::Path, mode: Mode) -> Result<Realm> {
    let mut r = Realm::open(path, "49", None)?;
    r.mode = mode;
    join(&mut r)?;
    prepare_ground(&mut r, Dimension::Overworld);
    for id in [A, B] {
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
    }
    Ok(r)
}

fn prepare_ground(r: &mut Realm, dimension: Dimension) {
    let layer = r.layers.get_mut(&dimension).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -3..=3 {
        for z in -5..=2 {
            for y in 115..=120 {
                layer
                    .world
                    .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
            }
        }
    }
}

fn send(r: &mut Realm, id: Id, cmd: Command, yaw: f32) -> Result<()> {
    let input = Input {
        yaw,
        pitch: -0.55,
        command: Some(cmd),
        ..Default::default()
    };
    r.input(&id, postcard::from_bytes(&postcard::to_allocvec(&input)?)?)
}

fn menu(r: &Realm, id: Id) -> Result<Explorer> {
    let f = r.frame(&id, &mut Baseline::default())?;
    let received: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
    Ok(received.explorer)
}

fn shelves(r: &mut Realm, block: Block) {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            if x.abs().max(z.abs()) == 2 && (x, z) != (0, 2) {
                for y in [116, 117] {
                    layer.life.change(&mut layer.world, [x, y, z - 2], block);
                }
            }
        }
    }
}

#[test]
fn rejoining_in_the_nether_derives_the_lapis_cost_before_the_first_table_visit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path(), Mode::Survival)?;
    prepare_ground(&mut r, Dimension::Nether);
    let layer = r.layers.get_mut(&Dimension::Nether).unwrap();
    layer
        .life
        .change(&mut layer.world, SITE, Block::EnchantingTable);
    let actor = r.explorers.get_mut(&A).unwrap();
    actor.journey.teleported(Dimension::Nether);
    actor.gear.levels = 50;
    actor.pack.items.belt[1] = Some(Stack::one(278));
    // No previous table supplied a price, and the home marker is transient.
    assert_eq!(actor.enchant_lapis_costs(), [0; 3]);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "49", None)?;
    join(&mut r)?;
    let here = r.layers[&Dimension::Nether].world.generator();
    assert!(r.explorers[&A].journey.fields_rules(here));
    send(&mut r, A, Command::Use, 0.)?;
    send(&mut r, A, Command::Click(Slot::Belt(1), false), 0.)?;
    r.step();
    r.step();
    let view = menu(&r, A)?;
    assert!(matches!(view.station, Station::Enchant(SITE)));
    assert_eq!(view.enchant_lapis_costs(), [1, 2, 3]);
    assert_eq!(view.lapis_count(), 0);
    assert_eq!(view.pack.cursor, Some(Stack::one(278)));
    send(
        &mut r,
        A,
        view.gear.enchant_command(0, view.pack.cursor),
        0.,
    )?;
    r.step();
    let denied = menu(&r, A)?;
    assert_eq!(denied.pack.cursor, view.pack.cursor);
    assert_eq!(denied.gear.levels, 50);
    assert_eq!(denied.gear.nonce, view.gear.nonce);
    Ok(())
}

#[test]
fn a_delayed_table_click_cannot_spend_more_or_enchant_a_swapped_cursor() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path(), Mode::Survival)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer
        .life
        .change(&mut layer.world, SITE, Block::EnchantingTable);
    let seed = layer.world.seed();
    for id in [A, B] {
        let a = r.explorers.get_mut(&id).unwrap();
        a.gear.levels = 50;
        a.pack.items.bag[0] = Some(Stack {
            count: 3,
            ..Stack::one(775)
        });
        a.pack.items.belt[1] = Some(Stack::one(278));
        a.pack.items.belt[2] = Some(Stack::one(277));
        send(&mut r, id, Command::Use, 0.)?;
        send(&mut r, id, Command::Click(Slot::Belt(1), false), 0.)?;
    }
    r.step();
    r.step();
    let initial = menu(&r, A)?;
    assert!(matches!(initial.station, Station::Enchant(SITE)));
    assert_eq!(initial.pack.cursor, Some(Stack::one(278)));
    assert_eq!(initial.gear.offers, enchant::offers(seed ^ 1, 0));
    let stale = initial.gear.enchant_command(2, initial.pack.cursor);
    send(&mut r, A, stale, 0.)?;
    shelves(&mut r, Block::Bookshelf);
    r.step();
    let prices = enchant::offers(seed ^ 1, 30);
    for id in [A, B] {
        let view = menu(&r, id)?;
        assert_eq!((view.gear.levels, view.gear.nonce), (50, 1));
        assert_eq!(view.gear.offers, prices);
        assert_eq!(view.pack.cursor, Some(Stack::one(278)));
    }
    let a = menu(&r, A)?;
    let quote = a.gear.enchant_command(2, a.pack.cursor);
    send(&mut r, A, Command::Click(Slot::Belt(2), false), 0.)?;
    send(&mut r, A, quote, 0.)?;
    // Index-only packets from an obsolete sender must not bypass the quote.
    send(&mut r, B, Command::Enchant(2), 0.)?;
    r.step();
    r.step();
    let a = menu(&r, A)?;
    assert_eq!((a.gear.levels, a.gear.nonce), (50, 1));
    assert_eq!(a.pack.cursor, Some(Stack::one(277)));
    assert_eq!(a.pack.items.belt[2], Some(Stack::one(278)));
    let b = menu(&r, B)?;
    assert_eq!((b.gear.levels, b.gear.nonce), (50, 1));
    let current = b.gear.enchant_command(2, b.pack.cursor);
    send(&mut r, B, current, 0.)?;
    send(&mut r, B, current, 0.)?;
    r.step();
    r.step();
    let b = menu(&r, B)?;
    assert_eq!(b.gear.levels, 50 - u32::from(prices[2]));
    assert_eq!(b.lapis_count(), 3 - u16::from(b.enchant_lapis_costs()[2]));
    assert_eq!(a.lapis_count(), 3);
    assert_eq!(b.gear.nonce, 2);
    assert_ne!(b.pack.cursor.unwrap().spells().0, 0);
    let a = menu(&r, A)?;
    assert_eq!(a.gear.offers, prices);
    assert_eq!(a.gear.nonce, 1);

    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "49", None)?;
    join(&mut r)?;
    let reloaded = menu(&r, B)?;
    assert_eq!(reloaded.pack.cursor, b.pack.cursor);
    assert_eq!(reloaded.gear.levels, b.gear.levels);
    assert_eq!(reloaded.lapis_count(), b.lapis_count());
    assert_eq!(reloaded.gear.nonce, 2);
    r.leave(&B);
    r.join(B, "Second".into(), 2)?;
    let joined = menu(&r, B)?;
    assert!(joined.pack.cursor.is_none());
    assert_eq!(
        joined
            .pack
            .items
            .belt
            .iter()
            .filter(|s| **s == b.pack.cursor)
            .count(),
        1
    );
    Ok(())
}

#[test]
fn opposite_presses_compete_for_one_cart_charge_and_hold_never_repeats_it() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path(), mode)?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.world.set(0, 116, -2, Block::Rail);
        let cart = layer
            .life
            .fleet
            .launch(
                &mut layer.world,
                VehicleKind::FurnaceCart,
                SITE,
                [0., 0., 1.],
            )
            .unwrap();
        for _ in 0..7 {
            assert!(layer.life.fleet.fuel(cart, [0., 0., 1.]));
        }
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([0.5, 116., -3.5]);
        for (id, yaw, meta) in [(A, 0., 1), (B, std::f32::consts::PI, 0)] {
            r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack {
                id: 263,
                meta,
                count: 3,
            });
            send(&mut r, id, Command::Use, yaw)?;
            send(&mut r, id, Command::RepeatUse, yaw)?;
        }
        r.step();
        r.step();
        r.checkpoint().write()?;
        drop(r);
        let mut r = Realm::open(dir.path(), "49", None)?;
        join(&mut r)?;
        let a = menu(&r, A)?;
        let b = menu(&r, B)?;
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack {
                id: 263,
                meta: 1,
                count: 3 - u8::from(mode == Mode::Survival)
            })
        );
        assert_eq!(
            b.pack.items.belt[0],
            Some(Stack {
                id: 263,
                meta: 0,
                count: 3
            })
        );
        let saved = serde_json::to_value(&r.layers[&Dimension::Overworld].life.fleet)?;
        assert_eq!(saved["crafts"][0]["fuel"], 28798);
        assert_eq!(saved["crafts"][0]["dir"][1], -1.);
    }
    Ok(())
}

#[test]
fn text_and_framed_players_see_the_same_book_and_only_one_payment() -> Result<()> {
    use crate::agent::{Action, Verb};
    let dir = tempfile::tempdir()?;
    let mut realm = setup(dir.path(), Mode::Survival)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer
        .life
        .change(&mut layer.world, SITE, Block::EnchantingTable);
    shelves(&mut realm, Block::Bookshelf);
    let actor = realm.explorers.get_mut(&A).unwrap();
    actor.gear.levels = 50;
    actor.pack.items.belt[1] = Some(Stack::one(340));
    actor.pack.items.bag[0] = Some(Stack {
        count: 3,
        ..Stack::one(775)
    });
    send(&mut realm, A, Command::Use, 0.)?;
    send(&mut realm, A, Command::Click(Slot::Belt(1), false), 0.)?;
    realm.step();
    realm.step();
    let action = Action {
        action: Verb::Enchant,
        index: Some(3),
        ..Default::default()
    };
    let first = menu(&realm, A)?;
    let preview = first.gear.enchant_preview(2, first.pack.cursor).unwrap();
    assert_eq!(preview.id, 403);
    let text = realm.agent_view(&A, &action)?;
    let name = text["enchantments"][2].as_str().unwrap();
    for (spell, rank) in preview.spells().names() {
        assert!(name.contains(&format!("{spell} {rank}")));
    }
    assert!(realm.agent_input(&A, &action, 0)?);
    realm.step();
    let current = menu(&realm, A)?;
    assert_eq!(current.pack.cursor, Some(preview));
    assert_eq!(current.gear.nonce, first.gear.nonce + 1);
    assert_eq!(current.gear.levels, 50 - u32::from(first.gear.offers[2]));
    assert_eq!(current.lapis_count(), 0);
    let text = realm.agent_view(&A, &action)?;
    assert_eq!(text["enchantments"], serde_json::json!([null, null, null]));
    Ok(())
}

#[test]
fn text_player_uses_the_quoted_menu_when_the_room_changes_before_the_next_step() -> Result<()> {
    use crate::agent::{Action, Verb};
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path(), Mode::Creative)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer
        .life
        .change(&mut layer.world, SITE, Block::EnchantingTable);
    let seed = layer.world.seed();
    shelves(&mut r, Block::Bookshelf);
    let a = r.explorers.get_mut(&A).unwrap();
    a.gear.levels = 50;
    a.pack.items.belt[1] = Some(Stack::one(278));
    send(&mut r, A, Command::Use, 0.)?;
    send(&mut r, A, Command::Click(Slot::Belt(1), false), 0.)?;
    r.step();
    r.step();
    let choose = Action {
        action: Verb::Enchant,
        index: Some(3),
        ..Default::default()
    };
    let initial = r.agent_view(&A, &choose)?;
    assert_eq!(
        initial["costs"],
        serde_json::json!(enchant::offers(seed ^ 1, 30))
    );
    assert!(r.agent_input(&A, &choose, 0)?);
    shelves(&mut r, Block::Air);
    r.step();
    let refreshed = r.agent_view(&A, &choose)?;
    let prices = enchant::offers(seed ^ 1, 0);
    assert_ne!(initial["costs"], refreshed["costs"]);
    assert_eq!(refreshed["costs"], serde_json::json!(prices));
    let view = menu(&r, A)?;
    assert_eq!((view.gear.levels, view.gear.nonce), (50, 1));
    assert_eq!(view.pack.cursor, Some(Stack::one(278)));
    assert!(r.agent_input(&A, &choose, 0)?);
    r.step();
    let view = menu(&r, A)?;
    assert_eq!(view.gear.levels, 50 - u32::from(prices[2]));
    assert_ne!(view.pack.cursor.unwrap().spells().0, 0);
    Ok(())
}

#[test]
fn coincident_views_share_only_the_public_entity_selection() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path(), Mode::Creative)?;
    for i in 3..=40 {
        r.join([i; 32], format!("Peer{i}"), 40)?;
    }
    let feet = r.online[&A].player.feet;
    let key = (Dimension::Overworld, feet.map(f32::to_bits));
    let layer = r.layers.get_mut(&key.0).unwrap();
    layer.world.set(8, 115, 0, Block::Stone);
    layer.world.set(8, 116, 0, Block::Rail);
    let cart = layer
        .life
        .fleet
        .launch(
            &mut layer.world,
            VehicleKind::from_item(408).unwrap(),
            [8, 116, 0],
            [1., 0., 0.],
        )
        .unwrap();
    for _ in 0..=Life::VIEW_LIMIT {
        layer.life.drop_stack(feet, Stack::one(265));
    }
    let plain = postcard::to_allocvec(&layer.life.visible(feet))?;
    let selected =
        postcard::to_allocvec(&layer.life.visible_for(feet, &Station::HopperCart(cart)))?;
    assert_ne!(plain, selected);

    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack::one(264));
    let mut first = r.frame(&A, &mut Baseline::default())?;
    assert_eq!(postcard::to_allocvec(&first.entities)?, plain);
    assert!(r.locations.get().unwrap().views[&key].get().is_some());
    first.entities.clear();
    let other = r.frame(&B, &mut Baseline::default())?;
    assert_eq!(postcard::to_allocvec(&other.entities)?, plain);
    assert_ne!(
        first.explorer.pack.items.belt[0],
        other.explorer.pack.items.belt[0]
    );
    r.explorers.get_mut(&B).unwrap().station = Station::HopperCart(cart);
    let open = r.frame(&B, &mut Baseline::default())?;
    assert_eq!(postcard::to_allocvec(&open.entities)?, selected);

    r.teleport_to(B, A)?;
    assert!(r.locations.get().is_none());
    r.frame(&A, &mut Baseline::default())?;
    r.step();
    assert!(r.locations.get().is_none());
    r.frame(&A, &mut Baseline::default())?;
    r.leave(&B);
    assert!(r.locations.get().is_none());
    Ok(())
}

#[test]
fn archaeology_agent_and_peer_share_one_find_through_reconnect() -> Result<()> {
    use crate::agent::{Action, Verb};
    use rustcraft_survival::life::{Body, brush_loot};
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path(), Mode::Survival)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let prize = brush_loot(layer.world.seed(), SITE, Block::DesertWellSand).unwrap();
    layer
        .life
        .change(&mut layer.world, SITE, Block::DesertWellSand);
    for id in [A, B] {
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(679));
    }
    let action = Action {
        action: Verb::Use,
        ticks: Some(48),
        ..Default::default()
    };
    for half in 0..2 {
        let player = &mut r.online.get_mut(&A).unwrap().player;
        player.pitch = -0.55;
        player.yaw = 0.;
        for tick in 0..48 {
            assert!(r.agent_input(&A, &action, tick)?);
            if half == 0 {
                send(
                    &mut r,
                    B,
                    if tick == 0 {
                        Command::Use
                    } else {
                        Command::RepeatUse
                    },
                    0.,
                )?;
            }
            r.step();
        }
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        let b = layer.world.get(0, 116, -2);
        if half == 0 {
            assert_eq!(b.dusted(), Some(2));
            r.checkpoint().write()?;
            drop(r);
            r = Realm::open(dir.path(), "49", None)?;
            join(&mut r)?;
        } else {
            assert_eq!(b, Block::Sand);
        }
    }
    let mut wear = 0;
    for id in [A, B] {
        let frame = r.frame(&id, &mut Baseline::default())?;
        let f: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        wear += f.explorer.pack.items.belt[0].unwrap().damage();
        assert_eq!(
            f.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==prize))
                .count(),
            1
        );
    }
    assert_eq!(wear, 1);
    Ok(())
}

#[test]
fn falling_archaeology_blocks_keep_their_identity_for_both_players() -> Result<()> {
    use rustcraft_survival::life::Body;
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path(), Mode::Survival)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for (x, b) in [(1, Block::DesertWellSand3Up), (2, Block::SuspiciousGravel2)] {
        layer.life.change(&mut layer.world, [x, 120, -2], b);
    }
    for _ in 0..4 {
        r.step();
    }
    let ids = |frame: &Frame| {
        let mut ids = frame
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::FallingBlock { id, .. } => Some(id),
                _ => None,
            })
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    };
    for id in [A, B] {
        let frame = r.frame(&id, &mut Baseline::default())?;
        let received: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(ids(&received), [4335, 4336]);
    }
    Ok(())
}

#[test]
fn fishing_books_and_the_paid_rod_stay_with_their_owners_after_restart() -> Result<()> {
    use rustcraft_survival::{Inventory, stonecutting::Target};

    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path(), Mode::Survival)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.change(&mut layer.world, SITE, Block::Anvil);
    let book = Stack {
        meta: 0x10f,
        ..Stack::one(403)
    };
    assert_eq!(book.spells().level(enchant::LUCK_OF_THE_SEA), 3);
    assert_eq!(book.spells().level(enchant::LURE), 3);
    let rod = Stack {
        meta: 23,
        ..Stack::one(346)
    };
    let bow = Stack::one(261);
    for (id, target) in [(A, rod), (B, bow)] {
        let a = r.explorers.get_mut(&id).unwrap();
        a.gear.levels = 20;
        a.pack.items.belt[1] = Some(target);
        a.pack.items.belt[2] = Some(book);
        for cmd in [
            Command::Use,
            Command::QuickMove(Slot::Belt(1)),
            Command::QuickMove(Slot::Belt(2)),
        ] {
            send(&mut r, id, cmd, 0.)?;
        }
    }
    for _ in 0..3 {
        r.step();
    }

    let quote = menu(&r, A)?.workshop().unwrap();
    assert_eq!(quote.levels, 12);
    assert_eq!(quote.result.damage(), 23);
    assert_eq!(quote.result.spells(), book.spells());
    let take = quote.command(Target::Inventory);
    // Same site and donor, but the second guest's bow cannot accept either rank.
    send(&mut r, B, take, 0.)?;
    r.step();
    let b = menu(&r, B)?;
    assert!(b.workshop().is_none());
    assert_eq!(b.gear.levels, 20);
    assert_eq!(&b.pack.grid.slots[..2], &[Some(bow), Some(book)]);
    assert_eq!(b.pack.items, Inventory::default());
    send(&mut r, B, Command::Close, 0.)?;
    send(&mut r, A, take, 0.)?;
    r.step();
    send(&mut r, A, Command::Close, 0.)?;
    r.step();

    // Include all single ranks. A level-30 treasure roll alone cannot cover I.
    let singles = [257, 258, 259, 260, 264, 268].map(|meta| {
        Some(Stack {
            meta,
            ..Stack::one(403)
        })
    });
    r.explorers.get_mut(&B).unwrap().pack.items.bag[..6].copy_from_slice(&singles);
    let check = |r: &Realm| -> Result<()> {
        let a = menu(r, A)?;
        let b = menu(r, B)?;
        assert_eq!((a.gear.levels, b.gear.levels), (8, 20));
        let mut first = Inventory::default();
        first.belt[0] = Some(quote.result);
        let mut second = Inventory::default();
        second.belt[..2].copy_from_slice(&[Some(bow), Some(book)]);
        second.bag[..6].copy_from_slice(&singles);
        assert_eq!(a.pack.items, first);
        assert_eq!(b.pack.items, second);
        for p in [a, b] {
            assert_eq!(p.pack.grid.slots, [None; 9]);
            assert_eq!(p.pack.cursor, None);
        }
        Ok(())
    };
    check(&r)?;
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "49", None)?;
    join(&mut r)?;
    check(&r)
}
