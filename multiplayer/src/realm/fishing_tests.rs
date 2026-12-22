//! The host advances the clock before processing Use. Each accepted catch
//! starts as a regular pickup where the angler stands.
use super::*;
use rustcraft_survival::{
    Stack,
    environment::Weather,
    life::{Body, Point},
};
use rustcraft_voxel::Block;
use std::path::Path;

const ANGLER: Id = [1; 32];
const VIEWER: Id = [2; 32];

fn open(dir: &Path) -> Result<Realm> {
    let mut r = Realm::open(dir, "79", None)?;
    r.join(ANGLER, "Angler".into(), 2)?;
    r.join(VIEWER, "Viewer".into(), 2)?;
    Ok(r)
}

fn dock(r: &mut Realm, full: bool) {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -2i32..=2 {
        for z in -7..=6 {
            for y in 114..=120 {
                let b = match y {
                    114 => Block::Stone,
                    115 if x.abs() < 2 && (-6..=-1).contains(&z) => Block::Water,
                    115 => Block::Stone,
                    _ => Block::Air,
                };
                layer.world.set(x, y, z, b);
            }
        }
    }
    for (id, z) in [(ANGLER, 0.5), (VIEWER, 4.5)] {
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., z]);
        r.explorers.get_mut(&id).unwrap().pack.items = Default::default();
    }
    let items = &mut r.explorers.get_mut(&ANGLER).unwrap().pack.items;
    if full {
        let stone = Some(Stack {
            count: 64,
            ..Stack::one(1)
        });
        items.belt.fill(stone);
        items.bag.fill(stone);
    }
    items.belt[0] = Some(Stack::one(346));
}

fn press(r: &mut Realm, id: Id, input: Input) -> Result<()> {
    r.input(&id, postcard::from_bytes(&postcard::to_allocvec(&input)?)?)?;
    r.step();
    Ok(())
}

fn select(r: &mut Realm, id: Id, slot: u8) -> Result<()> {
    press(
        r,
        id,
        Input {
            slot,
            ..Default::default()
        },
    )
}

fn reel(r: &mut Realm) -> Result<()> {
    press(
        r,
        ANGLER,
        Input {
            command: Some(Command::Use),
            pitch: -0.55,
            ..Default::default()
        },
    )
}

fn frames(r: &Realm) -> Result<[Frame; 2]> {
    let read = |id| -> Result<Frame> {
        let f = r.frame(&id, &mut Baseline::default())?;
        Ok(postcard::from_bytes(&postcard::to_allocvec(&f)?)?)
    };
    let a = read(ANGLER)?;
    let b = read(VIEWER)?;
    assert_eq!(a.simulation_clock, b.simulation_clock);
    assert_eq!(a.weather, Weather::Clear);
    assert_eq!(b.weather, Weather::Clear);
    // A moved selection projects the held item from the live slot, not slot
    // zero; the default-slot cases still compare against belt[0].
    let a_slot = r.online[&ANGLER].player.slot;
    let b_slot = r.online[&VIEWER].player.slot;
    assert_eq!(b.peers[0].held, a.explorer.pack.items.belt[a_slot]);
    assert_eq!(a.peers[0].held, b.explorer.pack.items.belt[b_slot]);
    assert_ne!(a.explorer.owner, b.explorer.owner);
    Ok([a, b])
}

fn line(r: &Realm) -> Result<u64> {
    let pair = frames(r)?;
    let owner = pair[0].explorer.owner;
    assert_eq!(pair[0].explorer.pack.items.belt[0], Some(Stack::one(346)));
    assert_eq!(pair.each_ref().map(fish), [0, 0]);
    let first = pair[0].furnishings.lines[&owner];
    assert!(first.cast < first.nibble && first.nibble - first.cast <= 3000);
    for f in &pair {
        assert_eq!(f.furnishings.lines.len(), 1);
        let seen = f.furnishings.lines[&owner];
        assert_eq!(
            (seen.float, seen.nibble, seen.cast),
            (first.float, first.nibble, first.cast)
        );
        assert_eq!(seen.float[1].floor(), 115.);
        assert_eq!(
            seen.biting(f.simulation_clock),
            (first.nibble..first.nibble + 18).contains(&f.simulation_clock)
        );
    }
    Ok(first.nibble)
}

/// The (cast, nibble, float) identity of the angler's and the viewer's
/// lines as both clients project them. The two frames must agree on the
/// same set, and a reeled-in line stays absent from both.
fn projected(r: &Realm) -> Result<[Option<(u64, u64, Point)>; 2]> {
    let owner = r.explorers[&ANGLER].owner;
    let seen = r.explorers[&VIEWER].owner;
    let read = |f: &Frame| {
        [owner, seen].map(|key| {
            f.furnishings
                .lines
                .get(&key)
                .map(|l| (l.cast, l.nibble, l.float))
        })
    };
    let pair = frames(r)?;
    assert_eq!(read(&pair[0]), read(&pair[1]));
    Ok(read(&pair[0]))
}

fn catch(s: Stack) -> bool {
    matches!(s.id, 349 | 515 | 516 | 518) && s.meta == 0
}

fn fish(f: &Frame) -> u16 {
    let items = &f.explorer.pack.items;
    items
        .belt
        .iter()
        .chain(&items.bag)
        .flatten()
        .filter(|s| catch(**s))
        .map(|s| u16::from(s.count))
        .sum()
}

fn check(r: &Realm, caught: bool, ground_at: Option<u64>, counts: [u16; 2]) -> Result<Option<u64>> {
    let pair = frames(r)?;
    let rod = pair[0].explorer.pack.items.belt[0].unwrap();
    assert_eq!(
        rod,
        Stack {
            meta: u64::from(caught),
            ..Stack::one(346)
        }
    );
    assert_eq!(pair.each_ref().map(fish), counts);
    assert_eq!(
        counts[0] + counts[1] + u16::from(ground_at.is_some()),
        u16::from(caught)
    );
    let mut id = None;
    for f in pair {
        assert!(f.furnishings.lines.is_empty());
        let mut drops = f
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if catch(s)));
        let drop = drops.next();
        assert!(drops.next().is_none());
        assert_eq!(drop.map(|_| f.simulation_clock), ground_at);
        if let Some(e) = drop {
            assert!(matches!(e.body, Body::Drop(s) if catch(s) && s.count == 1));
            assert_eq!(*id.get_or_insert(e.id), e.id);
        }
    }
    Ok(id)
}

#[test]
fn lucky_ink_catch_follows_the_anglers_item_set_across_restart() -> Result<()> {
    use crate::{HOPPER_PROTOCOL, INSCRIPTION_PROTOCOL, wire::item_set};
    use rustcraft_survival::{
        ItemSet,
        alchemy::{Delivery, Effect, Formula, Grade, Kind},
    };

    let older = item_set(HOPPER_PROTOCOL);
    let newer = item_set(INSCRIPTION_PROTOCOL);
    for (angler, viewer, lucky, id, count) in [
        (older, newer, true, 351, 10),
        (newer, older, false, 518, 1),
        (newer, older, true, 601, 10),
        (ItemSet::Current, older, true, 601, 10),
    ] {
        let reward = Stack { id, meta: 0, count };
        assert!(reward.valid() && angler.allows(reward));
        let dir = tempfile::tempdir()?;
        let terrain = dir.path().join("dock.rcvox");
        World::with_generator(10445, rustcraft_voxel::Generator::LushCaves).save(&terrain)?;
        let connect = |import: Option<&Path>| -> Result<Realm> {
            let mut r = Realm::open(dir.path(), "10445", import)?;
            for (id, name, tier) in [(ANGLER, "Angler", angler), (VIEWER, "Viewer", viewer)] {
                if tier != ItemSet::Current {
                    r.check_legacy(&id, tier)?;
                }
                r.join(id, name.into(), 2)?;
                r.set_item_set(id, tier);
            }
            Ok(r)
        };
        let mut r = connect(Some(&terrain))?;
        dock(&mut r, false);
        let actor = r.explorers.get_mut(&ANGLER).unwrap();
        if lucky {
            let luck = Formula::find(Kind::Luck, Grade::Base).unwrap();
            actor.gear.effects.extend(luck.doses(Delivery::Drink));
        }
        let mut expected = actor.pack.items.clone();
        expected.belt[0].as_mut().unwrap().meta = 1;

        // The first cast on this seed rolls the ten-sac junk entry with Luck I.
        reel(&mut r)?;
        let bite = line(&r)?;
        assert_eq!(bite, 443);
        while r.layers[&Dimension::Overworld].life.time + 1 < bite {
            r.step();
        }
        assert_eq!(
            r.explorers[&ANGLER].gear.active(Effect::Luck),
            lucky.then_some(0)
        );
        reel(&mut r)?;
        assert_eq!(r.layers[&Dimension::Overworld].life.time, bite);

        let check_catch = |r: &Realm, ground: bool| {
            let life = &r.layers[&Dimension::Overworld].life;
            assert!(life.furnishings.lines.is_empty());
            let mut drops = life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            });
            assert_eq!(drops.next(), ground.then_some(reward), "{angler:?}");
            assert!(drops.next().is_none());
            let mut pack = expected.clone();
            if !ground {
                pack.belt[1] = Some(reward);
            }
            assert_eq!(r.explorers[&ANGLER].pack.items, pack);
            assert_eq!(r.explorers[&VIEWER].pack.items, Default::default());
        };
        check_catch(&r, true);
        for _ in 0..9 {
            r.step();
        }
        r.checkpoint().write()?;
        drop(r);
        let mut r = connect(None)?;
        check_catch(&r, true);
        r.step();
        check_catch(&r, false);
    }
    Ok(())
}

#[test]
fn both_clients_see_one_catch_only_inside_the_bite_window() -> Result<()> {
    for (offset, caught) in [(-1, false), (0, true), (17, true), (18, false)] {
        for full in [false, true] {
            let dir = tempfile::tempdir()?;
            let mut r = open(dir.path())?;
            dock(&mut r, full);
            let original = r.explorers[&ANGLER].pack.items.clone();
            reel(&mut r)?;
            let bite = line(&r)?;
            let tick = bite.checked_add_signed(offset).unwrap();
            while r.layers[&Dimension::Overworld].life.time + 1 < tick {
                r.step();
                // The +18 case observes the full bite before reeling too late.
                if r.layers[&Dimension::Overworld].life.time >= bite {
                    assert_eq!(line(&r)?, bite);
                }
            }
            assert_eq!(line(&r)?, bite);
            if full {
                r.checkpoint().write()?;
                drop(r);
                r = open(dir.path())?;
                assert_eq!(line(&r)?, bite);
            }
            reel(&mut r)?;
            assert_eq!(r.layers[&Dimension::Overworld].life.time, tick);
            let ground_id = check(&r, caught, caught.then_some(tick), [0, 0])?;
            for _ in 0..9 {
                r.step();
            }
            assert_eq!(
                check(&r, caught, caught.then_some(tick + 9), [0, 0])?,
                ground_id
            );
            r.checkpoint().write()?;
            drop(r);
            r = open(dir.path())?;
            assert_eq!(
                check(&r, caught, caught.then_some(tick + 9), [0, 0])?,
                ground_id
            );
            r.step();
            let waiting = full && caught;
            let own = u16::from(caught && !full);
            assert_eq!(
                check(&r, caught, waiting.then_some(tick + 10), [own, 0])?,
                if waiting { ground_id } else { None }
            );
            if waiting {
                for _ in 0..10 {
                    r.step();
                }
                assert_eq!(check(&r, true, Some(tick + 20), [0, 0])?, ground_id);
                // With no room in the angler's pack, walk the observer up to the catch.
                for _ in 0..24 {
                    press(
                        &mut r,
                        VIEWER,
                        Input {
                            movement: [0, 1],
                            ..Default::default()
                        },
                    )?;
                    if fish(&frames(&r)?[1]) == 1 {
                        break;
                    }
                }
            }
            if full {
                let mut expected = original;
                expected.belt[0].as_mut().unwrap().meta = u64::from(caught);
                assert_eq!(r.explorers[&ANGLER].pack.items, expected);
            }
            let counts = [own, u16::from(waiting)];
            check(&r, caught, None, counts)?;
            r.checkpoint().write()?;
            drop(r);
            let r = open(dir.path())?;
            check(&r, caught, None, counts)?;
        }
    }
    Ok(())
}

#[test]
fn unequipping_the_selected_rod_reels_the_line_in_without_reward() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = open(dir.path())?;
    dock(&mut r, false);
    reel(&mut r)?;
    line(&r)?;
    let owner = r.explorers[&ANGLER].owner;
    let first = r.layers[&Dimension::Overworld].life.furnishings.lines[&owner];
    let first_id = (first.cast, first.nibble, first.float);

    // The viewer casts a real line beside the dock; a synthetic float
    // outside the water column would not survive the tick's water check.
    r.online
        .get_mut(&VIEWER)
        .unwrap()
        .player
        .relocate([1.5, 116., 0.5]);
    r.explorers.get_mut(&VIEWER).unwrap().pack.items.belt[0] = Some(Stack::one(346));
    press(
        &mut r,
        VIEWER,
        Input {
            command: Some(Command::Use),
            pitch: -0.55,
            ..Default::default()
        },
    )?;
    let seen = r.explorers[&VIEWER].owner;
    let viewer = r.layers[&Dimension::Overworld].life.furnishings.lines[&seen];
    assert_eq!(viewer.float[1].floor(), 115.);
    let viewer_id = (viewer.cast, viewer.nibble, viewer.float);
    assert_eq!(projected(&r)?, [Some(first_id), Some(viewer_id)]);

    // Selecting an empty slot reels the cast in; the viewer keeps theirs,
    // the rod stays undamaged and nothing swims into either pack.
    select(&mut r, ANGLER, 1)?;
    assert_eq!(projected(&r)?, [None, Some(viewer_id)]);
    assert_eq!(
        r.explorers[&ANGLER].pack.items.belt[0],
        Some(Stack::one(346))
    );
    let pair = frames(&r)?;
    assert_eq!(pair.each_ref().map(fish), [0, 0]);
    for f in &pair {
        assert!(f.entities.iter().all(|e| !matches!(e.body, Body::Drop(_))));
    }

    // Re-equipping alone does not restore the lost line.
    select(&mut r, ANGLER, 0)?;
    assert_eq!(projected(&r)?, [None, Some(viewer_id)]);

    // A fresh cast ends the same way when a non-rod takes the selection.
    reel(&mut r)?;
    let second = r.layers[&Dimension::Overworld].life.furnishings.lines[&owner];
    assert!(second.cast > first.cast);
    r.explorers.get_mut(&ANGLER).unwrap().pack.items.belt[1] = Some(Stack::one(1));
    select(&mut r, ANGLER, 1)?;
    assert_eq!(projected(&r)?, [None, Some(viewer_id)]);

    // The cleanup and the viewer's real cast both survive a reload.
    r.checkpoint().write()?;
    drop(r);
    r = open(dir.path())?;
    assert_eq!(projected(&r)?, [None, Some(viewer_id)]);
    assert_eq!(
        r.explorers[&ANGLER].pack.items.belt[0],
        Some(Stack::one(346))
    );

    // The cast is present before the toss; tossing it ends the line within
    // the same tick, with the rod on the ground and no stale frame.
    reel(&mut r)?;
    let third = r.layers[&Dimension::Overworld].life.furnishings.lines[&owner];
    assert!(third.cast > second.cast);
    press(
        &mut r,
        ANGLER,
        Input {
            command: Some(Command::Toss),
            ..Default::default()
        },
    )?;
    assert_eq!(projected(&r)?, [None, Some(viewer_id)]);
    assert!(r.explorers[&ANGLER].pack.items.belt[0].is_none());
    let drops: Vec<Stack> = r.layers[&Dimension::Overworld]
        .life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(drops, [Stack::one(346)]);
    let pair = frames(&r)?;
    assert_eq!(pair.each_ref().map(fish), [0, 0]);
    Ok(())
}

#[test]
fn a_pickup_landing_in_the_selected_slot_cannot_keep_the_cast() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = open(dir.path())?;
    dock(&mut r, false);
    reel(&mut r)?;
    line(&r)?;

    // A loose rod at the angler's feet reaches pickup age (10) on the same
    // tick the selection moves to an empty slot. The pickup landing in
    // that slot must not rescue the cast.
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .life
        .drop_stack([0.5, 116., 0.5], Stack::one(346));
    for _ in 0..9 {
        r.step();
    }
    select(&mut r, ANGLER, 1)?;
    assert_eq!(projected(&r)?, [None, None]);
    let belt = &r.explorers[&ANGLER].pack.items.belt;
    assert_eq!(belt[0], Some(Stack::one(346)));
    assert_eq!(belt[1], Some(Stack::one(346)));
    let pair = frames(&r)?;
    assert_eq!(pair.each_ref().map(fish), [0, 0]);
    for f in &pair {
        assert!(f.entities.iter().all(|e| !matches!(e.body, Body::Drop(_))));
    }

    // The reeled-in cast stays gone through a reload.
    r.checkpoint().write()?;
    drop(r);
    let r = open(dir.path())?;
    assert_eq!(projected(&r)?, [None, None]);
    Ok(())
}

#[test]
fn swapping_the_selected_rod_keeps_the_cast_through_a_reload() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = open(dir.path())?;
    dock(&mut r, false);
    reel(&mut r)?;
    line(&r)?;
    let owner = r.explorers[&ANGLER].owner;
    let first = r.layers[&Dimension::Overworld].life.furnishings.lines[&owner];
    let first_id = (first.cast, first.nibble, first.float);

    // A second rod in another slot keeps the cast when the selection moves.
    r.explorers.get_mut(&ANGLER).unwrap().pack.items.belt[1] = Some(Stack::one(346));
    select(&mut r, ANGLER, 1)?;
    assert_eq!(projected(&r)?, [Some(first_id), None]);

    // The cast projects through a checkpoint and survives the reload.
    r.checkpoint().write()?;
    drop(r);
    let mut r = open(dir.path())?;
    assert_eq!(projected(&r)?, [Some(first_id), None]);

    // Rod to rod back to the first slot still keeps the same cast; neither
    // rod shows wear and the swap alone rewards nothing.
    select(&mut r, ANGLER, 0)?;
    assert_eq!(projected(&r)?, [Some(first_id), None]);
    let belt = &r.explorers[&ANGLER].pack.items.belt;
    assert_eq!(belt[0], Some(Stack::one(346)));
    assert_eq!(belt[1], Some(Stack::one(346)));
    assert_eq!(frames(&r)?.each_ref().map(fish), [0, 0]);
    Ok(())
}
