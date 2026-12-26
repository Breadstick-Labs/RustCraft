//! Plant through the shared Use path, including direct stacks from old saves.
use super::record;
use crate::{
    Stack,
    life::{Aim, Command, Explorer, Life},
};
use rustcraft_voxel::{Block, Generator, World};
use serde_json::json;

#[test]
fn planting_needs_a_clear_supported_destination_below_the_build_limit() {
    use Block::*;
    const UP: [i32; 3] = [0, 1, 0];
    for (name, generator) in [
        ("surface", Generator::CURRENT),
        ("nether", Generator::Nether),
        ("end", Generator::End),
    ] {
        let mut world = World::with_generator(47, generator);
        for (seed, soil, crop) in [
            (295, Farmland, Wheat0),
            (361, Farmland, PumpkinStem0),
            (362, Farmland, MelonStem0),
            (372, SoulSand, NetherWart),
        ] {
            for item in [seed, crop.launch_id()] {
                let mut trials = 0;
                let mut edits = 0;
                let mut spent = 0;
                let mut age = None;
                let mut attempt = |face: [i32; 3], y, can_place, old, bed| {
                    let mut life = Life::default();
                    let mut actor = Explorer::default();
                    actor.pack.items.belt[0] = Some(Stack::one(item));
                    let hit = [15, y, 4];
                    let p = [15 + face[0], y + face[1], 4 + face[2]];
                    world.set(15, y, 4, soil);
                    world.set(p[0], p[1], p[2], old);
                    if face != UP {
                        world.set(15, y, 4, if bed { Stone } else { soil });
                        world.set(p[0], p[1] - 1, p[2], if bed { soil } else { Air });
                    }
                    let aim = Aim {
                        feet: [15.5, 114., 6.5],
                        direction: [0., -1., 0.],
                        slot: 0,
                        can_place,
                        hit: Some((hit, p)),
                    };
                    // Light the destination from the side opposite the clicked block.
                    let lamp_x = p[0] + if face[0] < 0 { -1 } else { 1 };
                    let lamp = (crop == Wheat0 && p[1] < generator.max_y()).then(|| {
                        let previous = world.get(lamp_x, p[1], p[2]);
                        world.set(lamp_x, p[1], p[2], Glowstone);
                        previous
                    });
                    let out = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
                    if let Some(previous) = lamp {
                        world.set(lamp_x, p[1], p[2], previous);
                    }
                    let ok =
                        can_place && (face == UP || bed) && old == Air && p[1] < generator.max_y();
                    assert_eq!(out.changed, ok.then_some(p), "{name} {item} {face:?} {y}");
                    assert_eq!(actor.pack.items.belt[0], (!ok).then_some(Stack::one(item)));
                    assert_eq!(world.get(p[0], p[1], p[2]), if ok { crop } else { old });
                    if ok {
                        age = Some(life.environment.crop_age(p, crop));
                        assert_eq!(age, Some(0));
                    }
                    trials += 1;
                    edits += i32::from(out.changed.is_some());
                    spent += i32::from(actor.pack.items.belt[0].is_none());
                };
                for face in [UP, [0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]] {
                    for clear in [false, true] {
                        attempt(face, 110, clear, Air, false);
                    }
                }
                attempt(UP, generator.max_y() - 1, true, Air, false);
                attempt(UP, generator.max_y() - 2, true, Stone, false);
                attempt([1, 0, 0], 110, true, Air, true);
                attempt([0, -1, 0], 110, true, Air, true);
                assert_eq!((trials, edits, spent), (16, 3, 3));
                record(
                    "plant",
                    format!("{name}/{item}"),
                    json!({"material":crop.launch_id(),"trials":trials,"edits":edits,"spent":spent,"age":age}),
                );
            }
        }
    }
}

#[test]
fn a_tree_requires_room_for_the_user_other_players_and_living_animals() {
    use crate::life::Creature;
    const ROOT: [i32; 3] = [15, 110, 0];
    let clear = [15.5, 110., 3.5];
    let dose = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    for (meta, sapling, trunk) in [
        (0, Block::Sapling, Block::Log),
        (1, Block::SpruceSapling, Block::SpruceLog),
        (2, Block::BirchSapling, Block::BirchLog),
    ] {
        let mut world = World::new(64);
        world.set(15, 109, 0, Block::Grass);
        world.set(15, 110, 0, sapling);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(dose);
        let apply = |world: &mut World, life: &mut Life, actor: &mut Explorer, feet| {
            let aim = Aim {
                feet,
                direction: [0., -1., 0.],
                slot: 0,
                hit: Some((ROOT, [15, 111, 0])),
                can_place: true,
            };
            life.act(world, actor, aim, false, Some(Command::Use))
                .changed
        };
        let mut rejected = 0;
        for case in 0..3 {
            let mut feet = clear;
            match case {
                0 => feet = [15.5, 110., 0.5],
                1 => life.tick(&mut world, &[clear, [16.15, 110., 0.5]]),
                _ => {
                    life.tick(&mut world, &[clear]);
                    life.spawn_creature([15.5, 110., 0.5], Creature::Cow);
                }
            }
            life.take_changes();
            assert!(apply(&mut world, &mut life, &mut actor, feet).is_none());
            assert_eq!(world.get(15, 109, 0), Block::Grass);
            assert_eq!(world.get(15, 110, 0), sapling);
            assert_eq!(actor.pack.items.belt[0], Some(dose));
            assert!(!actor.journal.used.contains_key(&351));
            assert!(life.take_changes().is_empty());
            rejected += 1;
        }
        life.entities.clear();
        life.drop_stack([15.5, 110., 0.5], Stack::one(4));
        assert_eq!(apply(&mut world, &mut life, &mut actor, clear), Some(ROOT));
        let log = world.get(15, 110, 0);
        assert_eq!(log, trunk);
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(actor.journal.used[&351], 1);
        record(
            "tree_space",
            format!("6:{meta}"),
            json!({"item":6,"variant":meta,"rejected":rejected,"used":actor.journal.used[&351],"trunk":log.launch_id(),"wood":log.variant()}),
        );
    }
}
