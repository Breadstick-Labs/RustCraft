use super::*;
use rustcraft_voxel::{
    Block,
    machines::{Instrument, Note},
};

const A: Id = [1; 32];
const B: Id = [2; 32];
const AT: [i32; 3] = [15, 116, 0];

fn setup(root: &std::path::Path) -> Result<Realm> {
    let mut r = Realm::open(root, "33", None)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for z in -4..=4 {
        for y in 114..=117 {
            layer
                .world
                .set(15, y, z, if y == 114 { Block::Stone } else { Block::Air });
        }
    }
    layer.world.set(15, 115, 0, Block::DoubleWoodenSlab);
    layer.world.set(15, 116, 0, Block::NoteBlock);
    for (id, name, z) in [(A, "North", 3.5), (B, "South", -2.5)] {
        r.join(id, name.into(), 2)?;
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([15.5, 115., z]);
    }
    Ok(r)
}

fn snapshot(r: &Realm, id: Id) -> Result<Frame> {
    let f = r.frame(&id, &mut Baseline::default())?;
    Ok(postcard::from_bytes(&postcard::to_allocvec(&f)?)?)
}

fn press(r: &mut Realm, id: Id, cmd: Command) -> Result<()> {
    r.input(
        &id,
        Input {
            command: Some(cmd),
            edit: matches!(cmd, Command::Attack).then_some(Edit::Mine(AT)),
            yaw: if id == A { 0. } else { std::f32::consts::PI },
            ..Default::default()
        },
    )
}

#[test]
fn both_sides_hear_one_shared_sequence_and_only_tuning_survives_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    press(&mut r, A, Command::Use)?;
    r.step();
    let frame = snapshot(&r, B)?;
    let first = Note {
        at: AT,
        instrument: Instrument::Bass,
        pitch: 1,
        tick: frame.simulation_clock,
    };
    assert_eq!(frame.notes, [first]);
    assert_eq!(snapshot(&r, A)?.notes, frame.notes);
    // Two actions in one sample must reach each peer once in host order.
    press(&mut r, B, Command::Use)?;
    press(&mut r, A, Command::Use)?;
    r.step();
    for id in [A, B] {
        let f = snapshot(&r, id)?;
        let second = Note {
            pitch: 2,
            tick: first.tick + 1,
            ..first
        };
        assert_eq!(f.simulation_clock, second.tick);
        assert_eq!(f.notes, [first, second, Note { pitch: 3, ..second }]);
    }
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "33", None)?;
    r.join(A, "North".into(), 2)?;
    r.join(B, "South".into(), 2)?;
    assert!(snapshot(&r, B)?.notes.is_empty());
    press(&mut r, A, Command::Attack)?;
    r.step();
    let f = snapshot(&r, A)?;
    assert_eq!(f.mining_cell, Some(AT));
    assert_eq!(
        f.notes,
        [Note {
            pitch: 3,
            tick: f.simulation_clock,
            ..first
        }]
    );
    r.step();
    assert_eq!(snapshot(&r, B)?.notes, f.notes);
    press(&mut r, B, Command::Use)?;
    r.step();
    assert_eq!(
        snapshot(&r, A)?.notes,
        [
            f.notes[0],
            Note {
                pitch: 4,
                tick: f.simulation_clock + 2,
                ..first
            }
        ]
    );
    Ok(())
}

#[test]
fn a_serialized_frame_respects_the_sphere_the_layer_and_the_replay_window() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    press(&mut r, A, Command::Use)?;
    r.step();
    for dx in [-48., -47.875, 32., 47.875, 48.] {
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([15.5 + dx, 116.5, 0.5]);
        assert_eq!(snapshot(&r, B)?.notes.len(), usize::from(dx.abs() < 48.));
    }
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([15.5, 115., -2.5]);
    r.explorers.get_mut(&B).unwrap().journey.dimension = Dimension::Nether;
    assert!(snapshot(&r, B)?.notes.is_empty());
    r.explorers.get_mut(&B).unwrap().journey.dimension = Dimension::Overworld;
    for _ in 0..9 {
        r.step();
    }
    let late = snapshot(&r, B)?;
    assert_eq!(late.notes.len(), 1);
    assert_eq!(late.simulation_clock - late.notes[0].tick, 9);
    r.step();
    assert!(snapshot(&r, B)?.notes.is_empty());
    Ok(())
}

#[test]
fn only_nearby_listeners_receive_the_door_and_its_motion_is_not_replayed_after_restart()
-> Result<()> {
    use rustcraft_voxel::machines::DeviceSound;
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert!(layer.life.change(&mut layer.world, AT, Block::WoodDoor));
    layer
        .life
        .machines
        .edit(&mut layer.world, AT, [0., 0., -1.], [0, -1, 0]);
    press(&mut r, A, Command::Use)?;
    r.step();
    let frame = snapshot(&r, B)?;
    assert_eq!(frame.devices.len(), 1);
    assert_eq!(frame.devices[0].at, AT);
    assert_eq!(frame.devices[0].tick, frame.simulation_clock);
    assert_eq!(frame.devices[0].sound, DeviceSound::WoodDoor(true));
    assert_eq!(snapshot(&r, A)?.devices, frame.devices);
    assert_eq!(snapshot(&r, A)?.placement, None);
    for _ in 0..7 {
        r.step();
        assert_eq!(snapshot(&r, B)?.devices, frame.devices);
    }
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([15.5, 116.5, 16.5]);
    assert!(snapshot(&r, B)?.devices.is_empty());
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "33", None)?;
    r.join(A, "North".into(), 2)?;
    assert!(snapshot(&r, A)?.devices.is_empty());
    // The original ray goes straight through an open doorway. Turn
    // toward the panel, which now occupies x in [15, 15 + 3/16].
    press(&mut r, A, Command::Use)?;
    r.step();
    assert!(snapshot(&r, A)?.devices.is_empty());
    r.input(
        &A,
        Input {
            command: Some(Command::Use),
            yaw: -0.13,
            ..Default::default()
        },
    )?;
    r.step();
    let f = snapshot(&r, A)?;
    assert_eq!(f.devices.len(), 1);
    assert_eq!(f.devices[0].sound, DeviceSound::WoodDoor(false));
    Ok(())
}

#[test]
fn a_head_above_the_block_overrides_its_material_for_both_listeners() -> Result<()> {
    use rustcraft_voxel::machines::HeadSound;
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(15, 117, 0, Block::PiglinHead);
    press(&mut r, A, Command::Use)?;
    r.step();
    let frame = snapshot(&r, B)?;
    assert_eq!(frame.notes.len(), 1);
    assert_eq!(
        frame.notes[0].instrument,
        Instrument::Imitate(HeadSound::Piglin)
    );
    assert_eq!(snapshot(&r, A)?.notes, frame.notes);
    Ok(())
}
