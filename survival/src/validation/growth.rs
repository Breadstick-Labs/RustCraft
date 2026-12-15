//! Plant through the shared Use path, including direct stacks from old saves.
use super::record;
use crate::{
    Stack,
    life::{Aim, Command, Explorer, Life},
};
use rustcraft_voxel::{Block, Generator, HEIGHT, World};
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
            (361, Farmland, PumpkinStem),
            (362, Farmland, MelonStem),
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
                    let out = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
                    let ok = can_place && (face == UP || bed) && old == Air && p[1] < HEIGHT as i32;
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
                attempt(UP, HEIGHT as i32 - 1, true, Air, false);
                attempt(UP, HEIGHT as i32 - 2, true, Stone, false);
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
