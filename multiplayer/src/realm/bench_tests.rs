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
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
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
    for id in [A, B] {
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
    }
    Ok(r)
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
        for _ in 0..17 {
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
        assert_eq!(saved["crafts"][0]["fuel"], 64798);
        assert_eq!(saved["crafts"][0]["dir"][1], -1.);
    }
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
