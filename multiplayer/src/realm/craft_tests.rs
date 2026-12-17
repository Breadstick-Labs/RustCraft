//! Shared site, private work grids. Queue real wire commands, then inspect
//! the player frames and the persisted inventory, including carried stacks.
use super::*;
use rustcraft_survival::{Slot::*, Stack, life::Spread, progress::Mode};
use rustcraft_voxel::Block;
use std::path::Path;
const A: Id = [1; 32];
const B: Id = [2; 32];
const SITE: [i32; 3] = [0, 116, -2];
fn stack(id: u16, count: u8) -> Option<Stack> {
    Some(Stack {
        count,
        ..Stack::one(id)
    })
}

fn send(r: &mut Realm, id: Id, cmd: Command) -> Result<()> {
    let input = Input {
        pitch: -0.55,
        command: Some(cmd),
        ..Default::default()
    };
    r.input(&id, postcard::from_bytes(&postcard::to_allocvec(&input)?)?)
}
fn view(r: &Realm, id: Id) -> Result<Explorer> {
    let f = r.frame(&id, &mut Baseline::default())?;
    let v: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
    Ok(v.explorer)
}
fn open(path: &Path, mode: Mode) -> Result<Realm> {
    let mut r = Realm::open(path, "77", None)?;
    r.mode = mode;
    r.join(A, "Maker".into(), 2)?;
    r.join(B, "Visitor".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -3..=3 {
        for z in -4..=2 {
            for y in 115..=120 {
                layer
                    .world
                    .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
            }
        }
    }
    layer
        .life
        .change(&mut layer.world, SITE, Block::CraftingTable);
    for (id, held, slots) in [
        (A, stack(5, 5), &[0, 1, 3, 4][..]),
        (B, stack(17, 3), &[8][..]),
    ] {
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
        r.explorers.get_mut(&id).unwrap().pack.items.belt[1] = held;
        let mut spread = Spread::default();
        for &slot in slots {
            assert!(spread.visit(Grid(slot), held.unwrap(), None));
        }
        for cmd in [
            Command::Use,
            Command::Click(Belt(1), false),
            Command::Spread(spread),
        ] {
            send(&mut r, id, cmd)?;
        }
    }
    for _ in 0..3 {
        r.step();
    }
    for (id, output, cursor) in [
        (A, stack(58, 1), stack(5, 1)),
        (B, stack(5, 4), stack(17, 2)),
    ] {
        let a = view(&r, id)?;
        assert_eq!(a.station, Station::Table(SITE));
        assert_eq!(a.pack.grid.result(true), output);
        assert_eq!(a.pack.cursor, cursor);
        let text = r.agent_view(&id, &crate::agent::Action::default())?;
        assert_eq!(text["screen"], "table");
        assert!(text["slots"]["result"].is_string());
    }
    Ok(r)
}

#[test]
fn a_replacement_cancels_pending_commands_and_returns_each_visitors_own_work() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut r = open(dir.path(), mode)?;
        send(&mut r, A, Command::SwapBelt(CraftResult, 8))?;
        send(&mut r, B, Command::QuickMove(CraftResult))?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        for block in [Block::Air, Block::CraftingTable] {
            assert!(layer.life.change(&mut layer.world, SITE, block));
        }
        r.step();
        let check = |r: &Realm| -> Result<()> {
            for (id, held) in [(A, stack(5, 5)), (B, stack(17, 3))] {
                let a = view(r, id)?;
                assert_eq!(a.station, Station::Closed);
                assert_eq!(a.pack.cursor, None);
                assert_eq!(a.pack.grid.slots, [None; 9]);
                assert!(a.journal.made.is_empty());
                assert_eq!(a.pack.items.belt[0], held);
                assert!(
                    a.pack.items.belt[1..]
                        .iter()
                        .chain(&a.pack.items.bag)
                        .all(Option::is_none)
                );
            }
            assert!(r.layers[&Dimension::Overworld].life.entities.is_empty());
            Ok(())
        };
        check(&r)?;
        r.checkpoint().write()?;
        drop(r);
        let mut r = Realm::open(dir.path(), "77", None)?;
        r.join(A, "Maker".into(), 2)?;
        r.join(B, "Visitor".into(), 2)?;
        check(&r)?;
        for id in [A, B] {
            send(&mut r, id, Command::Use)?;
        }
        r.step();
        for id in [A, B] {
            let a = view(&r, id)?;
            assert_eq!(a.station, Station::Table(SITE));
            assert_eq!(a.pack.grid.slots, [None; 9]);
        }
    }
    Ok(())
}

#[test]
fn two_private_grids_survive_a_checkpoint_and_a_disconnect_mid_recipe() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let r = open(dir.path(), Mode::Survival)?;
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "77", None)?;
    r.join(A, "Maker".into(), 2)?;
    r.join(B, "Visitor".into(), 2)?;
    send(&mut r, A, Command::SwapBelt(CraftResult, 8))?;
    for cmd in [
        Command::TakeOutput(CraftResult),
        Command::Click(Belt(2), false),
        Command::TakeOutput(CraftResult),
        Command::TakeOutput(CraftResult),
    ] {
        send(&mut r, B, cmd)?;
    }
    r.step();
    let a = view(&r, A)?;
    assert_eq!(a.pack.items.belt[8], stack(58, 1));
    assert_eq!(a.pack.cursor, stack(5, 1));
    assert_eq!(a.journal.made[&58], 1);
    let b = view(&r, B)?;
    assert_eq!(b.pack.cursor, stack(17, 2));
    assert_eq!(b.pack.grid.result(true), stack(5, 4));
    assert!(b.journal.made.is_empty());
    r.leave(&A);
    for _ in 0..3 {
        r.step();
    }
    let b = view(&r, B)?;
    assert_eq!(b.pack.cursor, stack(5, 4));
    assert_eq!(b.pack.grid.slots, [None; 9]);
    assert_eq!(b.pack.items.belt[2], stack(17, 2));
    assert_eq!(b.journal.made[&5], 4);
    r.leave(&B);
    r.join(A, "Maker".into(), 2)?;
    r.join(B, "Visitor".into(), 2)?;
    for (id, n) in [(A, 1), (B, 4)] {
        let a = view(&r, id)?;
        assert_eq!(a.pack.items.belt[0], stack(5, n));
        assert_eq!(a.pack.cursor, None);
        assert_eq!(a.station, Station::Closed);
    }
    Ok(())
}

#[test]
fn only_creative_players_can_spread_a_single_item_without_spending_it() -> Result<()> {
    for mode in [Mode::Creative, Mode::Survival, Mode::Hardcore] {
        let dir = tempfile::tempdir()?;
        let mut r = Realm::open(dir.path(), "77", None)?;
        r.mode = mode;
        r.join(A, "Maker".into(), 2)?;
        send(&mut r, A, Command::Inventory)?;
        r.step();
        let held = Stack::one(1);
        for (mut targets, quantity) in [
            (Spread::CREATIVE_ONE, 1),
            (Spread::CREATIVE_EVEN, 1),
            (Spread::CREATIVE_FILL, 64),
        ] {
            let pack = &mut r.explorers.get_mut(&A).unwrap().pack;
            pack.items.belt.fill(None);
            pack.cursor = Some(held);
            for slot in 0..9 {
                assert!(targets.visit(Belt(slot), held, None));
            }
            send(&mut r, A, Command::Spread(targets))?;
            r.step();
            let actor = view(&r, A)?;
            assert_eq!(actor.mode, mode);
            assert_eq!(actor.pack.cursor, Some(held));
            let expected = (mode == Mode::Creative).then_some(Stack {
                count: quantity,
                ..held
            });
            assert_eq!(actor.pack.items.belt, [expected; 9], "{mode:?}");
        }
        if mode != Mode::Creative {
            // A client can mark many destinations, but a finite cursor
            // authorizes no more than the one item actually in the hand.
            let mut targets = Spread::default();
            for i in 0..9 {
                assert!(targets.visit(Belt(i), Stack { count: 9, ..held }, None));
            }
            send(&mut r, A, Command::Spread(targets))?;
            r.step();
            let pack = view(&r, A)?.pack;
            assert_eq!(pack.cursor, None);
            assert_eq!(pack.items.belt[0], Some(held));
            assert!(pack.items.belt[1..].iter().all(Option::is_none));
        }
    }
    Ok(())
}
