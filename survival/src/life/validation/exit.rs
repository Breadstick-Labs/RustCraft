//! The exit is a real place the player can use. Test that path after edits
//! and a restart on the penultimate tick, including the one-time reward.
use super::*;
use crate::dragon::{Dragon, Phase};
use crate::encounter::Ending;
use Block::*;
use rustcraft_voxel::HEIGHT;

fn restore(w: &mut World) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
}

#[test]
fn the_exit_has_a_floor_clearance_and_one_egg_without_overwriting_construction() {
    for seed in [0, 1, 8, 15] {
        for setup in [
            "normal", "hollow", "low", "roof", "ring", "overhang", "alone", "workshop", "tower",
        ] {
            let mut world = World::with_generator(seed, Generator::End);
            let surface = (0..120)
                .rev()
                .find(|&y| world.get(0, y, 0) == EndStone)
                .unwrap();
            let mut keep = Vec::new();
            if matches!(setup, "hollow" | "low") {
                for y in 0..120 {
                    world.set(
                        0,
                        y,
                        0,
                        if y == 0 && setup == "low" {
                            EndStone
                        } else {
                            Air
                        },
                    );
                }
            }
            for x in -3..=3 {
                for z in -3..=3 {
                    let point = (x, z);
                    let center = point == (0, 0);
                    let (block, start, end) = match setup {
                        "roof" => (EndStone, surface + 2, surface + 2),
                        "ring" if !center => (EndStone, surface + 2, surface + 2),
                        "overhang" if !center => (Obsidian, surface + 3, surface + 3),
                        "alone" if center => (EndStone, 119, 119),
                        "workshop" if point == (1, 0) => (Chest, surface + 1, surface + 1),
                        "workshop" if point == (-1, -1) => (Furnace, surface, surface),
                        "tower" if center => (Planks, surface, HEIGHT as i32 - 1),
                        _ => continue,
                    };
                    for y in start..=end {
                        world.set(x, y, z, block);
                        keep.push(([x, y, z], block));
                    }
                }
            }
            let mut dragon = Dragon::new(seed);
            dragon.phase = Phase::Dying(0);
            dragon.health = 0;
            for _ in 0..199 {
                let tick = dragon.tick(&mut world, &[]);
                assert!(tick.changes.is_empty() && tick.experience.is_none());
            }
            let mut dragon = reload(&dragon);
            restore(&mut world);
            let tick = dragon.tick(&mut world, &[]);
            let (p, xp) = tick.experience.expect("the one-time reward");
            assert_eq!(xp, 12_000);
            let [u, h, v] = cell(p);
            let y = h - 1;
            assert_eq!(dragon.phase, Phase::Finished);
            if setup != "tower" {
                assert_eq!((u, v), (0, 0));
            }
            assert!(
                y >= surface && y + 4 < HEIGHT as i32,
                "{seed}/{setup} at {p:?}"
            );
            assert_eq!(world.get(u, y + 4, v), DragonEgg);
            for (pos, b) in keep {
                assert_eq!(at(&mut world, pos), b, "{seed}/{setup} lost {pos:?}");
            }
            let mut portal = 0;
            let mut floor = 0;
            for dx in -3..=3 {
                for dz in -3..=3 {
                    if dx * dx + dz * dz > 12 {
                        continue;
                    }
                    let (x, z) = (u + dx, v + dz);
                    assert_eq!(world.get(x, y - 1, z), Bedrock);
                    floor += 1;
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let interior = dx * dx + dz * dz < 7;
                    assert_eq!(
                        world.get(x, y, z),
                        if interior { EndPortal } else { Bedrock }
                    );
                    for dh in 1..=2 {
                        assert_eq!(
                            world.get(x, y + dh, z),
                            Air,
                            "{seed}/{setup} cover at {x} {y} {z}"
                        );
                    }
                    if interior {
                        let mut journey = crate::travel::Journey::default();
                        journey.dimension = Dimension::End;
                        let exit = journey
                            .contact(&mut world, [x as f32 + 0.5, y as f32, z as f32 + 0.5])
                            .unwrap();
                        assert!(exit.return_home);
                        assert_eq!(exit.dest, Dimension::Overworld);
                        portal += 1;
                    }
                }
            }
            assert_eq!((floor, portal), (37, 20));
            let unique = tick
                .changes
                .iter()
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(tick.changes.len(), unique.len());
            assert_eq!(unique.len(), 78);
            restore(&mut world);
            let repeat = reload(&dragon).tick(&mut world, &[]);
            assert!(repeat.changes.is_empty() && repeat.experience.is_none());
            record(
                "exit",
                format!("{seed}/{setup}"),
                json!({"height":y,"origin":[u,v],"portal":portal,"floor":floor,"xp":xp,"cells":unique.len(),"repeat":repeat.experience.is_some()}),
            );
        }
    }
}

#[test]
fn dying_on_the_first_visit_is_not_a_trip_through_the_exit() {
    use crate::progress::Goal;
    let mut home = World::new(25);
    let mut end = World::with_generator(25, Generator::End);
    let mut island = Life::default();
    let mut actor = Explorer::default();
    home.set(8, 105, 8, EndPortal);
    let entry = actor.journey.contact(&mut home, [8.5, 105., 8.5]).unwrap();
    assert!(!actor.journal.has(Goal::End));
    let feet = island.arrive(&mut end, &mut actor, entry);
    assert!(actor.journal.has(Goal::End));
    island.hit_player(&mut actor, feet, 40, false);
    let mut actor = reload(&actor);
    let travel = island
        .act(
            &mut end,
            &mut actor,
            Aim { feet, ..AIM },
            false,
            Some(Command::Respawn),
        )
        .travel
        .unwrap();
    Life::default().arrive(&mut home, &mut actor, travel);
    assert!(actor.journal.has(Goal::End));
    assert!(!actor.journal.has(Goal::Dragon));
    assert!(!actor.journal.has(Goal::DragonKill));
}

#[test]
fn the_first_exit_finishes_the_journal_and_only_shows_the_ending_once() {
    use crate::progress::Goal::{
        Bench, Diamonds, Dragon, End, Furnace, Iron, Nether, Pack, Pick, Rod, Wood,
    };
    let path = [
        Pack, Wood, Bench, Pick, Furnace, Iron, Diamonds, Nether, Rod,
    ];
    for n in 0..=path.len() {
        for respawn in [false, true] {
            let mut home = World::new(25);
            let mut end = World::with_generator(25, Generator::End);
            let mut top = Life::default();
            let mut island = Life::default();
            home.set(8, 105, 8, EndPortal);
            end.set(0, 74, 0, EndPortal);
            let mut actor = Explorer::default();
            for g in &path[..n] {
                assert!(actor.journal.award(*g));
            }
            let mut readings = 0;
            let mut first = false;
            for visit in 0..3 {
                if visit == 1 {
                    for g in &path[n..] {
                        assert!(actor.journal.award(*g));
                    }
                }
                for _ in 0..80 {
                    assert!(actor.journey.contact(&mut home, [8.5, 106., 8.5]).is_none());
                }
                let from = [8.5, 105., 8.5];
                let entry = actor.journey.contact(&mut home, from).unwrap();
                top.depart(&mut actor, from);
                let feet = island.arrive(&mut end, &mut actor, entry);
                assert!(actor.journal.has(End));
                assert_eq!(actor.journal.has(Dragon), visit > 0);
                assert_eq!(actor.journey.dimension, Dimension::End);
                actor = reload(&actor);
                let died = visit == 1 && respawn;
                let travel = if died {
                    island.hit_player(&mut actor, feet, 40, false);
                    assert_eq!(actor.vitals.health, 0);
                    assert_eq!(actor.journal.deaths, 1);
                    actor = reload(&actor);
                    let action = island.act(
                        &mut end,
                        &mut actor,
                        Aim { feet, ..AIM },
                        false,
                        Some(Command::Respawn),
                    );
                    action.travel.unwrap()
                } else {
                    for _ in 0..80 {
                        assert!(actor.journey.contact(&mut end, feet).is_none());
                    }
                    let at = [0.5, 74., 0.5];
                    let trip = actor.journey.contact(&mut end, at).unwrap();
                    island.depart(&mut actor, at);
                    trip
                };
                let here = top.arrive(&mut home, &mut actor, travel);
                assert_eq!(actor.journey.dimension, Dimension::Overworld);
                actor = reload(&actor);
                if actor.journey.ending == Ending::Reading {
                    readings += 1;
                    top.act(
                        &mut home,
                        &mut actor,
                        Aim { feet: here, ..AIM },
                        false,
                        Some(Command::DismissEnding),
                    );
                }
                assert_eq!(actor.journey.ending, Ending::Seen);
                if visit == 0 {
                    first = actor.journal.has(Dragon);
                }
                assert!(
                    actor.journal.has(Dragon),
                    "prior goals {n}, visit {visit}, respawn {respawn}"
                );
            }
            assert_eq!(readings, 1);
            assert!(!actor.journal.award(Dragon));
            record(
                "return",
                format!("{n}/{respawn}"),
                json!({"first":first,"readings":readings,"completed":actor.journal.has(Dragon),"deaths":actor.journal.deaths}),
            );
        }
    }
}

mod crystals;
mod refight;
