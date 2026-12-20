//! A world step settles the previous batch before ordered player inputs.
//! Check the framed menu after both actors, including across checkpoints.
use super::*;
use rustcraft_survival::{
    Slot, Stack,
    life::Body,
    progress::{Goal, Mode},
};
use rustcraft_voxel::Block;
use std::path::Path;

mod fuel;

const A: Id = [1; 32];
const B: Id = [2; 32];
const SITE: [i32; 3] = [0, 116, -2];

fn bottle(meta: u64) -> Option<Stack> {
    Some(Stack {
        meta,
        ..Stack::one(373)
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
    let frame = r.frame(&id, &mut Baseline::default())?;
    let received: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
    Ok(received.explorer)
}

fn check(
    r: &mut Realm,
    time: u16,
    bottles: [Option<Stack>; 3],
    reagent: Option<Stack>,
) -> Result<()> {
    for id in [A, B] {
        let actor = view(r, id)?;
        assert!(matches!(actor.station, Station::Brew(SITE)));
        let stand = actor.gear.stand.unwrap();
        assert_eq!(
            (stand.remaining, stand.bottles, stand.ingredient),
            (time, bottles, reagent)
        );
        let screen = r.agent_view(&id, &crate::agent::Action::default())?;
        assert_eq!(
            screen.get("brewing_percent").and_then(|v| v.as_u64()),
            (time > 0).then_some(u64::from(100 - time.div_ceil(4)))
        );
    }
    Ok(())
}

fn restart(path: &Path, r: Realm) -> Result<Realm> {
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(path, "49", None)?;
    r.join(A, "First".into(), 2)?;
    r.join(B, "Second".into(), 2)?;
    Ok(r)
}

fn prepare(path: &Path, mode: Mode, held: Option<Stack>) -> Result<Realm> {
    let mut r = Realm::open(path, "49", None)?;
    r.mode = mode;
    r.join(A, "First".into(), 2)?;
    r.join(B, "Second".into(), 2)?;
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
    layer
        .life
        .change(&mut layer.world, SITE, Block::BrewingStand);
    for id in [A, B] {
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
        let a = r.explorers.get_mut(&id).unwrap();
        for g in [
            Goal::Pack,
            Goal::Wood,
            Goal::Bench,
            Goal::Pick,
            Goal::Furnace,
            Goal::Iron,
            Goal::Diamonds,
            Goal::Nether,
            Goal::Rod,
        ] {
            assert!(a.journal.award(g));
        }
        a.pack.items.belt[1] = if id == A { bottle(8194) } else { held };
        send(&mut r, id, Command::Use)?;
    }
    let dust = Some(Stack::one(348));
    r.explorers.get_mut(&A).unwrap().pack.items.belt[2] = dust;
    r.explorers.get_mut(&A).unwrap().pack.items.belt[3] = Some(Stack::one(377));
    send(&mut r, A, Command::QuickMove(Slot::Belt(3)))?;
    send(&mut r, A, Command::QuickMove(Slot::Belt(1)))?;
    send(&mut r, A, Command::QuickMove(Slot::Belt(2)))?;
    send(&mut r, B, Command::Click(Slot::Belt(1), false))?;
    for _ in 0..4 {
        r.step();
    }
    check(&mut r, 0, [bottle(8194), None, None], dust)?;
    for _ in 0..399 {
        r.step();
    }
    check(&mut r, 2, [bottle(8194), None, None], dust)?;
    assert_eq!(view(&r, B)?.pack.cursor, held);
    Ok(r)
}

#[test]
fn a_second_player_can_join_a_batch_but_cannot_bridge_a_gap_across_a_restart() -> Result<()> {
    let dust = Some(Stack::one(348));
    for mode in [Mode::Survival, Mode::Creative] {
        for (withdraw, slot, held) in [
            (false, 1, bottle(8193)),
            (true, 0, bottle(8193)),
            (true, 3, dust),
        ] {
            let dir = tempfile::tempdir()?;
            let mut r = prepare(dir.path(), mode, held)?;
            let click = Command::Click(Slot::Brew(slot), false);
            if withdraw {
                send(&mut r, A, click)?;
            }
            send(&mut r, B, click)?;
            r.step();
            let edited = match slot {
                0 => [bottle(8193), None, None],
                1 => [bottle(8194), bottle(8193), None],
                _ => [bottle(8194), None, None],
            };
            for _ in 0..2 {
                check(&mut r, u16::from(!withdraw), edited, dust)?;
                let a = view(&r, A)?;
                let b = view(&r, B)?;
                assert_eq!(
                    a.pack.cursor,
                    match slot {
                        0 => bottle(8194),
                        3 => dust,
                        _ => None,
                    }
                );
                assert_eq!(b.pack.cursor, None);
                assert_eq!(a.journal.has(Goal::Potion), slot == 0);
                assert!(!b.journal.has(Goal::Potion));
                r = restart(dir.path(), r)?;
            }
            r.step();
            if withdraw {
                check(&mut r, 0, edited, dust)?;
                r.step();
                check(&mut r, 400, edited, dust)?;
            } else {
                check(&mut r, 0, [bottle(8226), bottle(8225), None], None)?;
                // A is first in input order and takes the only dose in this slot.
                for id in [A, B] {
                    send(&mut r, id, Command::QuickMove(Slot::Brew(0)))?;
                }
                r.step();
                check(&mut r, 0, [None, bottle(8225), None], None)?;
                for id in [A, B] {
                    let a = view(&r, id)?;
                    assert_eq!(a.journal.has(Goal::Potion), id == A);
                    assert_eq!(
                        a.pack.items.belt[0],
                        if id == A { bottle(8226) } else { None }
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn replaced_stand_rejects_a_queued_edit_and_returns_every_item_once() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut r = prepare(dir.path(), mode, bottle(8193))?;
        r.step();
        check(&mut r, 1, [bottle(8194), None, None], Some(Stack::one(348)))?;
        r = restart(dir.path(), r)?;
        send(&mut r, B, Command::Click(Slot::Brew(1), false))?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        for block in [Block::Air, Block::BrewingStand] {
            assert!(layer.life.change(&mut layer.world, SITE, block));
        }
        r.step();
        for _ in 0..2 {
            let mut contents = Vec::new();
            for id in [A, B] {
                let a = view(&r, id)?;
                assert!(matches!(a.station, Station::Closed));
                assert!(a.pack.cursor.is_none() && a.gear.stand.is_none());
                assert!(!a.journal.has(Goal::Potion));
                if id == B {
                    assert_eq!(a.pack.items.belt[0], bottle(8193));
                }
                contents.extend(
                    a.pack
                        .items
                        .belt
                        .into_iter()
                        .chain(a.pack.items.bag)
                        .flatten(),
                );
            }
            contents.extend(
                r.layers[&Dimension::Overworld]
                    .life
                    .entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) => Some(s),
                        _ => None,
                    }),
            );
            contents.sort_by_key(|s| (s.id, s.meta));
            assert_eq!(
                contents,
                [
                    Stack::one(348),
                    bottle(8193).unwrap(),
                    bottle(8194).unwrap()
                ]
            );
            r = restart(dir.path(), r)?;
        }
        for id in [A, B] {
            send(&mut r, id, Command::Use)?;
        }
        r.step();
        check(&mut r, 0, [None; 3], None)?;
    }
    Ok(())
}

#[test]
fn a_returning_viewer_can_drink_the_product_then_interrupt_or_finish_milk() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut r = prepare(dir.path(), mode, bottle(8193))?;
        send(&mut r, B, Command::Click(Slot::Brew(1), false))?;
        r.step();
        r.leave(&A);
        r.step();
        r.join(A, "First".into(), 2)?;
        assert!(view(&r, A)?.gear.stand.is_none());
        send(&mut r, A, Command::Use)?;
        r.step();
        check(&mut r, 0, [bottle(8226), bottle(8225), None], None)?;
        send(&mut r, A, Command::QuickMove(Slot::Brew(0)))?;
        send(&mut r, A, Command::Close)?;
        r.input(
            &A,
            Input {
                pitch: 0.35,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        for _ in 0..3 {
            r.step();
        }
        for tick in 1..=32 {
            let before = view(&r, A)?;
            assert_eq!(before.gear.speed(), 1.);
            assert_eq!(before.pack.items.belt[0], bottle(8226));
            r.input(
                &A,
                Input {
                    command: (tick == 32).then_some(Command::EndMeal),
                    ..Default::default()
                },
            )?;
            r.step();
        }
        let a = view(&r, A)?;
        assert_eq!(a.gear.speed(), 1.4);
        let ticks = a.gear.effects[0].ticks;
        let creative = mode == Mode::Creative;
        assert_eq!(
            a.pack.items.belt[0],
            if creative {
                bottle(8226)
            } else {
                Some(Stack::one(374))
            }
        );
        r = restart(dir.path(), r)?;
        r.explorers.get_mut(&A).unwrap().pack.items.belt[3] = Some(Stack::one(335));
        for end in [31, 32] {
            for t in 0..=end {
                let command = if t == 0 {
                    Some(Command::Eat)
                } else {
                    (t == end).then_some(Command::EndMeal)
                };
                r.input(
                    &A,
                    Input {
                        slot: 3,
                        command,
                        ..Default::default()
                    },
                )?;
                r.step();
            }
            let a = view(&r, A)?;
            let finished = end == 32;
            assert_eq!(
                a.pack.items.belt[3],
                Some(Stack::one(if finished && !creative { 325 } else { 335 }))
            );
            assert_eq!(a.gear.effects.is_empty(), finished);
            if !finished {
                assert_eq!(a.gear.effects[0].ticks, ticks - 32);
            }
            assert_eq!(a.gear.speed(), if finished { 1. } else { 1.4 });
        }
        assert_eq!(view(&r, B)?.gear.speed(), 1.);
    }
    Ok(())
}
