//! Meal authority through two connections, wire frames and a real checkpoint.
use super::rest_tests::{setup, snapshot};
use super::{Command, Dimension, Id, Input, Realm};
use anyhow::Result;
use rustcraft_survival::{Stack, alchemy::Effect};
use rustcraft_voxel::Block;

const A: Id = [1; 32];
const B: Id = [2; 32];

fn tick(r: &mut Realm, command: Option<Command>) -> Result<()> {
    r.input(
        &A,
        Input {
            command,
            ..Default::default()
        },
    )?;
    r.step();
    Ok(())
}

fn eat(r: &mut Realm, item: Stack) -> Result<()> {
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(item);
    tick(r, Some(Command::Eat))?;
    for _ in 1..32 {
        tick(r, None)?;
    }
    let f = snapshot(r, A)?;
    assert!(f.interaction.eating());
    assert_eq!(f.explorer.pack.items.belt[0], Some(item));
    tick(r, Some(Command::EndMeal))
}

fn restart(r: Realm, dir: &std::path::Path) -> Result<Realm> {
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir, "Resume", None)?;
    r.join(A, "First".into(), 2)?;
    r.join(B, "Second".into(), 2)?;
    Ok(r)
}

#[test]
fn chorus_moves_one_player_once_and_cannot_restart_its_use_on_reconnect() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for x in -8..=8 {
        for z in -8..=8 {
            for y in 107..=125 {
                world.set(x, y, z, if y <= 115 { Block::Stone } else { Block::Air });
            }
        }
    }
    let mut fruit = Stack::one(650);
    fruit.count = 2;
    eat(&mut r, fruit)?;
    let dest = snapshot(&r, A)?.player.feet;
    assert_ne!(dest, [0.5, 116., 0.5]);
    let peer = snapshot(&r, B)?;
    assert_eq!(peer.peers[0].feet, dest);
    assert_eq!(peer.player.feet, [0.5, 116., 0.5]);
    assert!(!peer.explorer.journal.used.contains_key(&650));
    let mut r = restart(r, dir.path())?;
    tick(&mut r, Some(Command::Eat))?;
    assert!(!snapshot(&r, A)?.interaction.eating());
    tick(&mut r, Some(Command::EndMeal))?;
    let f = snapshot(&r, A)?;
    assert_eq!(f.player.feet, dest);
    assert_eq!(f.explorer.pack.items.belt[0], Some(Stack::one(650)));
    assert_eq!(f.explorer.journal.used[&650], 1);
    for _ in 0..20 {
        tick(&mut r, None)?;
    }
    tick(&mut r, Some(Command::Eat))?;
    assert!(snapshot(&r, A)?.interaction.eating());
    Ok(())
}

#[test]
fn stew_returns_one_bowl_and_preserves_only_the_eaters_timer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    eat(
        &mut r,
        Stack {
            meta: 6,
            ..Stack::one(682)
        },
    )?;
    let saved = snapshot(&r, A)?.explorer.gear.effects;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].effect, Effect::Blindness);
    assert!((219..=220).contains(&saved[0].ticks));
    let mut r = restart(r, dir.path())?;
    tick(&mut r, Some(Command::EndMeal))?;
    let a = snapshot(&r, A)?.explorer;
    assert_eq!(a.gear.effects[0].ticks, saved[0].ticks - 1);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(281)));
    assert_eq!(a.journal.used[&682], 1);
    assert_eq!(a.journal.diet_count(), (1, 40));
    let b = snapshot(&r, B)?.explorer;
    assert!(b.gear.effects.is_empty());
    assert_eq!(b.journal.diet_count(), (0, 40));
    assert!(b.pack.items.belt[0].is_none());
    Ok(())
}

#[test]
fn stronger_apple_expires_first_after_checkpoint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    eat(&mut r, Stack::one(701))?;
    eat(&mut r, Stack::one(322))?;
    let a = snapshot(&r, A)?.explorer;
    assert_eq!(a.gear.absorption(), 16);
    let mut r = restart(r, dir.path())?;
    for _ in 0..a.gear.absorption_ticks() {
        r.step();
    }
    let a = snapshot(&r, A)?.explorer;
    assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (4, 33));
    assert_eq!(snapshot(&r, B)?.explorer.gear.absorption(), 0);
    for _ in 0..33 {
        r.step();
    }
    assert_eq!(snapshot(&r, A)?.explorer.gear.absorption(), 0);
    Ok(())
}
