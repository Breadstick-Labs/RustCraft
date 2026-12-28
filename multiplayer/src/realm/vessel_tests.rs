//! Competing presses, framed inventories and sparse world updates.
use super::*;
use rustcraft_survival::{Stack, life::ActionSound, progress::Mode};
use rustcraft_voxel::Block;

mod scoops;
mod springs;

const PLAYERS: [Id; 2] = [[1; 32], [2; 32]];
const SITE: [i32; 3] = [0, 116, -2];

fn join(r: &mut Realm) -> Result<()> {
    for id in PLAYERS {
        r.join(id, format!("Guest{}", id[0]), 2)?;
    }
    Ok(())
}

fn deliver(r: &Realm, id: Id, viewer: &mut (Baseline, World)) -> Result<Frame> {
    let frame = r.frame(&id, &mut viewer.0)?;
    frame.deliver_vessel_view(&mut viewer.1)
}

impl Frame {
    /// Apply the same sparse scene to a simulated guest across delayed replies.
    pub(crate) fn deliver_vessel_view(&self, world: &mut World) -> Result<Self> {
        let frame = Self::from_scene(self.decode_scene()?).unwrap();
        for patch in &frame.patches {
            let cells: Vec<_> = patch
                .cells
                .iter()
                .map(|&(i, b)| (i, Block::from_state_id(b).unwrap()))
                .collect();
            assert!(world.apply_edits(
                ChunkPos {
                    x: patch.x,
                    z: patch.z
                },
                &cells
            ));
        }
        Ok(frame)
    }
}

fn sync_vessel(
    r: &mut Realm,
    id: Id,
    viewer: &mut (Baseline, World),
    level: u8,
) -> Result<Explorer> {
    let frame = deliver(r, id, viewer)?;
    assert_eq!(viewer.1.get(0, 116, -2), Block::cauldron(level));
    assert_eq!(viewer.1.get(0, 116, -1), Block::Air);
    assert_eq!(viewer.1.get(0, 116, -3), Block::Air);
    Ok(frame.explorer)
}

fn view(r: &mut Realm, id: Id, viewer: &mut (Baseline, World), level: u8) -> Result<Explorer> {
    let actor = sync_vessel(r, id, viewer, level)?;
    let screen = r.agent_view(&id, &crate::agent::Action::default())?;
    assert_eq!(screen["crosshair"]["water"], level);
    Ok(actor)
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
        // At two measures, only the first bucket tops up the cauldron.
        // Both players then see a full vessel that rejects the next bottles.
        for (slot, (water, accepted, output)) in [
            (0, 1, 373),
            (2, 2, 374),
            (3, 1, 325),
            (3, 0, 374),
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
                let f = r.frame(&id, &mut Baseline::default())?;
                let f: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
                assert_eq!(f.placement, None);
                let now = f.simulation_clock;
                let expected = if matches!(hands[slot], 325 | 374) {
                    ActionSound::DrawWater
                } else {
                    ActionSound::PourWater
                };
                let heard = std::iter::once(f.interaction.gesture(now))
                    .chain(f.peers.iter().map(|p| p.gesture))
                    .filter_map(|g| g.sound)
                    .filter(|&(tick, _)| tick == now)
                    .collect::<Vec<_>>();
                assert_eq!(heard, vec![(now, expected); accepted]);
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
                    let f = r.frame(&id, &mut Baseline::default())?;
                    assert_eq!(f.placement, None);
                    assert!(f.interaction.gesture(f.simulation_clock).sound.is_none());
                    assert!(f.peers.iter().all(|p| p.gesture.sound.is_none()));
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

#[test]
fn rain_and_one_burning_guest_update_both_views_across_reload() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "714", None)?;
    r.mode = Mode::Survival;
    join(&mut r)?;
    let mut viewers = PLAYERS.map(|_| (Baseline::default(), World::new(714)));
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    layer.life.environment.tick(&mut layer.world, 1, &[]);
    layer.life.time = 65722;
    layer
        .life
        .change(&mut layer.world, SITE, Block::CauldronOne);
    for (id, z) in PLAYERS.into_iter().zip([0, -4]) {
        layer.world.set(0, 115, z, Block::Stone);
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., z as f32 + 0.5]);
    }
    for level in [1, 2] {
        r.step();
        for (id, viewer) in PLAYERS.into_iter().zip(&mut viewers) {
            sync_vessel(&mut r, id, viewer, level)?;
        }
    }
    let id = PLAYERS[0];
    r.online
        .get_mut(&id)
        .unwrap()
        .player
        .relocate([0.5, 116.3125, -1.5]);
    r.explorers.get_mut(&id).unwrap().vitals.fire_ticks = 100;
    r.step();
    for (id, viewer) in PLAYERS.into_iter().zip(&mut viewers) {
        assert_eq!(sync_vessel(&mut r, id, viewer, 1)?.vitals.fire_ticks, 0);
    }
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "714", None)?;
    join(&mut r)?;
    for id in PLAYERS {
        let mut fresh = (Baseline::default(), World::new(714));
        assert_eq!(sync_vessel(&mut r, id, &mut fresh, 1)?.vitals.fire_ticks, 0);
    }
    Ok(())
}

#[test]
fn use_is_not_a_placement_receipt_and_accepted_placements_are_private() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    join(&mut r)?;
    let [a, b] = PLAYERS;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for z in -4..=2 {
        for y in 115..=120 {
            layer
                .world
                .set(0, y, z, if y == 115 { Block::Stone } else { Block::Air });
        }
    }
    for id in PLAYERS {
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.8]);
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(4));
    }
    let use_item = Input {
        pitch: -0.45,
        command: Some(Command::Use),
        edit: Some(Edit::Place([0, 116, -1])),
        ..Default::default()
    };
    let read = |r: &Realm, id| -> Result<Frame> {
        let f = r.frame(&id, &mut Baseline::default())?;
        Ok(postcard::from_bytes(&postcard::to_allocvec(&f)?)?)
    };
    for block in [Block::WoodDoor, Block::Lever, Block::NoteBlock] {
        let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
        l.life.change(&mut l.world, SITE, block);
        l.life
            .machines
            .edit(&mut l.world, SITE, [0., 0., -1.], [0, -1, 0]);
        r.input(&a, use_item)?;
        r.step();
        assert_eq!(read(&r, a)?.placement, None, "{block:?}");
        assert_eq!(
            r.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .get(0, 116, -1),
            Block::Air
        );
    }
    let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
    l.life.change(&mut l.world, SITE, Block::Stone);
    r.input(&b, use_item)?;
    r.step();
    assert_eq!(read(&r, a)?.placement, None);
    let f = read(&r, b)?;
    let expected = Some((f.simulation_clock, Block::Cobblestone.state_id()));
    assert_eq!(f.placement, expected);
    for _ in 0..7 {
        r.step();
        assert_eq!(read(&r, b)?.placement, expected);
    }
    r.step();
    assert_eq!(read(&r, b)?.placement, None);
    Ok(())
}
