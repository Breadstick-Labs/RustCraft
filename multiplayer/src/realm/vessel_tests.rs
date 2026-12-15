//! Competing presses, framed inventories and sparse world updates.
use super::*;
use rustcraft_survival::{Stack, progress::Mode};
use rustcraft_voxel::Block;

const PLAYERS: [Id; 2] = [[1; 32], [2; 32]];
const SITE: [i32; 3] = [0, 116, -2];

fn join(r: &mut Realm) -> Result<()> {
    for id in PLAYERS {
        r.join(id, format!("Guest{}", id[0]), 2)?;
    }
    Ok(())
}

fn view(r: &mut Realm, id: Id, viewer: &mut (Baseline, World), level: u8) -> Result<Explorer> {
    let frame = r.frame(&id, &mut viewer.0)?;
    let frame: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
    for patch in frame.patches {
        let cells: Vec<_> = patch
            .cells
            .into_iter()
            .map(|(i, b)| (i, Block::from_state_id(b).unwrap()))
            .collect();
        assert!(viewer.1.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &cells
        ));
    }
    assert_eq!(viewer.1.get(0, 116, -2), Block::cauldron(level));
    assert_eq!(viewer.1.get(0, 116, -1), Block::Air);
    assert_eq!(viewer.1.get(0, 116, -3), Block::Air);
    let screen = r.agent_view(&id, &crate::agent::Action::default())?;
    assert_eq!(screen["crosshair"]["water"], level);
    Ok(frame.explorer)
}

#[test]
fn two_players_at_opposite_rims_share_the_last_measure_and_reload_it() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut r = Realm::open(dir.path(), "49", None)?;
        r.mode = mode;
        join(&mut r)?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        for z in -5..=1 {
            for y in 115..=120 {
                layer
                    .world
                    .set(0, y, z, if y == 115 { Block::Stone } else { Block::Air });
            }
        }
        layer
            .life
            .change(&mut layer.world, SITE, Block::CauldronOne);
        let mut viewers = PLAYERS.map(|_| (Baseline::default(), World::new(49)));
        let hands = [374, 373, 326, 373, 325, 326, 374];
        for (id, z) in PLAYERS.into_iter().zip([0.5, -3.5]) {
            r.online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([0.5, 116., z]);
            let a = r.explorers.get_mut(&id).unwrap();
            for (slot, item) in hands.into_iter().enumerate() {
                a.pack.items.belt[slot] = Some(Stack::one(item));
            }
        }
        // Each pair uses the same input item in a fresh slot. At 2/3
        // neither player can pour a whole bucket, but one bottle still fits.
        for (slot, (water, accepted, output)) in [
            (0, 1, 373),
            (2, 2, 374),
            (2, 0, 325),
            (3, 1, 374),
            (0, 1, 326),
            (3, 1, 325),
            (1, 2, 373),
        ]
        .into_iter()
        .enumerate()
        {
            for (id, yaw) in PLAYERS.into_iter().zip([0., std::f32::consts::PI]) {
                let input = Input {
                    yaw,
                    pitch: -0.55,
                    slot: slot as u8,
                    command: Some(Command::Use),
                    ..Default::default()
                };
                r.input(&id, postcard::from_bytes(&postcard::to_allocvec(&input)?)?)?;
            }
            r.step();
            let mut received = 0;
            for (id, viewer) in PLAYERS.into_iter().zip(&mut viewers) {
                let a = view(&mut r, id, viewer, water)?;
                let held = a.pack.items.belt[slot].unwrap();
                if held == Stack::one(output) {
                    received += 1;
                } else {
                    assert_eq!(held, Stack::one(hands[slot]));
                }
            }
            assert_eq!(received, if mode == Mode::Creative { 0 } else { accepted });
            if slot == 3 || slot == 6 {
                let saved = PLAYERS.map(|id| r.explorers[&id].pack.items.clone());
                r.checkpoint().write()?;
                drop(r);
                r = Realm::open(dir.path(), "49", None)?;
                join(&mut r)?;
                for ((id, viewer), items) in PLAYERS.into_iter().zip(&mut viewers).zip(saved) {
                    *viewer = (Baseline::default(), World::new(49));
                    let a = view(&mut r, id, viewer, water)?;
                    assert_eq!(a.mode, mode);
                    assert_eq!(a.pack.items, items);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn a_covered_cauldron_and_an_out_of_reach_floor_cannot_be_used_through_a_stale_face() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    r.mode = Mode::Creative;
    let id = PLAYERS[0];
    r.join(id, "Guest".into(), 1)?;
    let p = &mut r.online.get_mut(&id).unwrap().player;
    p.relocate([0.5, 119.82, -1.5]);
    let a = r.explorers.get_mut(&id).unwrap();
    a.flying = true;
    a.pack.items.belt[0] = Some(Stack::one(374));
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for y in 117..=122 {
        layer.world.set(0, y, -2, Block::Air);
    }
    layer
        .life
        .change(&mut layer.world, SITE, Block::CauldronOne);
    for (cover, command, reading, level) in [
        (Block::Stone, Some(Command::Use), None, 1),
        (Block::Air, None, Some(1), 1),
        (Block::Air, Some(Command::Use), None, 0),
    ] {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.change(&mut layer.world, [0, 118, -2], cover);
        let input = Input {
            pitch: -1.54,
            command,
            edit: command.map(|_| Edit::Place([0, 117, -2])),
            ..Default::default()
        };
        r.input(&id, input)?;
        r.step();
        let view = r.agent_view(&id, &crate::agent::Action::default())?;
        assert_eq!(view["crosshair"]["water"].as_u64(), reading);
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.world.get(0, 116, -2), Block::cauldron(level));
    }
    Ok(())
}
