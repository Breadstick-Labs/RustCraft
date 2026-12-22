//! The host advances the clock before processing Use. Each accepted catch
//! starts as a regular pickup where the angler stands.
use super::*;
use rustcraft_survival::{Stack, environment::Weather, life::Body};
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
    assert_eq!(b.peers[0].held, a.explorer.pack.items.belt[0]);
    assert_eq!(a.peers[0].held, b.explorer.pack.items.belt[0]);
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
