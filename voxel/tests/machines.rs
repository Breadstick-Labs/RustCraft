use rustcraft_voxel::{
    Block, World,
    machines::{Cell, Effect, Machines},
};
fn place(w: &mut World, m: &mut Machines, p: Cell, b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}
#[test]
fn dust_repeater_sticky_door_crosses_chunk_seam_and_retracts() {
    let (mut w, mut m) = (World::new(44), Machines::default());
    let y = 119;
    for (x, b) in [
        (13, Block::Lever),
        (14, Block::RedstoneWire),
        (15, Block::RedstoneWire),
        (16, Block::Repeater),
        (17, Block::StickyPiston),
        (18, Block::Stone),
    ] {
        place(&mut w, &mut m, [x, y, 1], b);
    }
    m.interact(&mut w, [13, y, 1], 0);
    m.tick(&mut w, 0);
    assert_eq!(m.signal([14, y, 1]), 15);
    assert_eq!(m.signal([15, y, 1]), 14);
    assert_eq!(w.get(18, y, 1), Block::Stone);
    m.tick(&mut w, 2);
    assert_eq!(w.get(18, y, 1), Block::PistonHeadEast);
    assert_eq!(w.get(19, y, 1), Block::Stone);
    m.interact(&mut w, [13, y, 1], 3);
    m.tick(&mut w, 3);
    m.tick(&mut w, 5);
    assert_eq!(w.get(18, y, 1), Block::Stone);
    assert_eq!(w.get(19, y, 1), Block::Air);
}
#[test]
fn a_diagonal_lever_wakes_the_piston_from_either_side_of_the_corner() {
    // The control is above its support. Depending on the axis, the
    // supporting block can be the first or second route to the piston.
    for [x, z] in [[14, 0], [15, 1], [15, -1]] {
        let (mut w, mut m) = (World::new(64), Machines::default());
        let lever = [x, 119, z];
        place(&mut w, &mut m, [15, 118, 0], Block::Piston);
        place(&mut w, &mut m, [x, 118, z], Block::Stone);
        place(&mut w, &mut m, lever, Block::Lever);
        m.tick(&mut w, 0);
        assert_eq!(w.get(16, 118, 0), Block::Air);
        assert!(m.interact(&mut w, lever, 1));
        m.tick(&mut w, 1);
        assert_eq!(w.get(16, 118, 0), Block::PistonHeadEast, "{lever:?}");
        assert!(m.interact(&mut w, lever, 2));
        m.tick(&mut w, 2);
        assert_eq!(w.get(16, 118, 0), Block::Air);
    }
}
#[test]
fn piston_rejects_thirteen_blocks_and_obsidian_without_partial_edits() {
    for (count, block) in [(13, Block::Stone), (1, Block::Obsidian), (12, Block::Stone)] {
        let (mut w, mut m) = (World::new(15), Machines::default());
        let p = [0, 120, 0];
        for x in 1..=count {
            w.set(x, 120, 0, block);
        }
        place(&mut w, &mut m, p, Block::Piston);
        place(&mut w, &mut m, [-1, 120, 0], Block::Lever);
        m.interact(&mut w, [-1, 120, 0], 0);
        m.tick(&mut w, 0);
        assert_eq!(
            w.get(1, 120, 0),
            if count == 12 {
                Block::PistonHeadEast
            } else {
                block
            }
        );
        assert_eq!(
            w.get(count + 1, 120, 0),
            if count == 12 { block } else { Block::Air }
        );
    }
}
#[test]
fn chest_dispenser_note_and_tnt_respond_once_to_a_pulse() {
    let (mut w, mut m) = (World::new(1), Machines::default());
    for (p, b) in [
        ([0, 121, 0], Block::StoneButton),
        ([1, 121, 0], Block::Dispenser),
        ([0, 121, 1], Block::NoteBlock),
        ([-1, 121, 0], Block::Tnt),
    ] {
        place(&mut w, &mut m, p, b);
    }
    assert!(m.load_dispenser(&mut w, [1, 121, 0], 262, 0, 64));
    m.interact(&mut w, [0, 121, 0], 0);
    m.tick(&mut w, 0);
    assert!(matches!(m.take_effects()[..], [Effect::Note { .. }]));
    for t in 1..4 {
        m.tick(&mut w, t);
        assert!(m.take_effects().is_empty());
    }
    m.tick(&mut w, 4);
    assert!(matches!(
        m.take_effects()[..],
        [Effect::Dispense { item: 262, .. }]
    ));
    for t in 5..80 {
        m.tick(&mut w, t);
    }
    assert_eq!(m.signal([0, 121, 0]), 0);
    assert!(m.take_effects().is_empty());
    m.tick(&mut w, 80);
    assert!(matches!(m.take_effects()[..], [Effect::Blast(_)]));
}

#[test]
fn both_halves_of_a_door_open_and_close_from_the_upper_cell() {
    let (mut w, mut m) = (World::new(5), Machines::default());
    place(&mut w, &mut m, [15, 118, 0], Block::WoodDoor);
    assert_eq!(w.get(15, 119, 0), Block::UpperWoodDoor);
    assert!(m.interact(&mut w, [15, 119, 0], 0));
    m.tick(&mut w, 0);
    assert!(!w.get(15, 118, 0).is_solid());
    assert!(!w.get(15, 119, 0).is_solid());
    m.interact(&mut w, [15, 119, 0], 1);
    m.tick(&mut w, 1);
    assert!(w.get(15, 119, 0).is_solid());
    place(&mut w, &mut m, [15, 118, 0], Block::Air);
    assert_eq!(w.get(15, 119, 0), Block::Air);
}
#[test]
fn pressure_plate_drives_attached_torch_then_releases_and_ignores_items() {
    let (mut w, mut m) = (World::new(5), Machines::default());
    w.set(1, 119, 0, Block::Stone);
    place(&mut w, &mut m, [1, 120, 0], Block::StonePlate);
    w.set(0, 119, 0, Block::RedstoneTorch);
    m.edit(&mut w, [0, 119, 0], [0., 0., 1.], [1, 0, 0]);
    m.tick(&mut w, 0);
    m.tick(&mut w, 2);
    assert_eq!(m.signal([0, 119, 0]), 15);
    m.contact(&mut w, [1, 120, 0], false, true, 3);
    m.tick(&mut w, 3);
    assert_eq!(m.signal([1, 120, 0]), 0);
    for time in 4..=20 {
        m.contact(&mut w, [1, 120, 0], false, false, time);
        m.tick(&mut w, time);
        if time >= 6 {
            assert_eq!(w.get(0, 119, 0), Block::UnlitRedstoneTorch);
        }
    }
    for time in 21..=36 {
        m.tick(&mut w, time);
    }
    assert_eq!(w.get(0, 119, 0), Block::RedstoneTorch);
}
#[test]
fn blast_primes_nearby_tnt_and_leaves_hard_boundary_intact() {
    let (mut w, mut m) = (World::new(3), Machines::default());
    place(&mut w, &mut m, [15, 119, 0], Block::Tnt);
    place(&mut w, &mut m, [17, 119, 0], Block::Tnt);
    w.set(16, 119, 1, Block::Obsidian);
    assert!(m.prime(&mut w, [15, 119, 0], 0));
    m.tick(&mut w, 80);
    assert_eq!(w.get(17, 119, 0), Block::Air);
    assert_eq!(w.get(16, 119, 1), Block::Obsidian);
    assert!(matches!(
        m.take_effects()[..],
        [Effect::Blast(ref b)] if b.at==[15,119,0]
    ));
    m.tick(&mut w, 120);
    assert!(matches!(
        m.take_effects()[..],
        [Effect::Blast(ref b)] if b.at==[17,119,0]
    ));
}

#[test]
fn isolated_door_tops_cannot_use_the_wrong_controller() {
    let base = [0, 116, 0];
    let top = [0, 117, 0];
    for (upper, unrelated) in [
        (Block::UpperWoodDoor, Block::NoteBlock),
        (Block::UpperIronDoor, Block::Lever),
        (Block::UpperIronDoor, Block::WoodDoor),
        (Block::UpperWoodDoor, Block::WoodDoorEast),
        (Block::UpperWoodDoor, Block::UpperWoodDoor),
    ] {
        let (mut w, mut m) = (World::new(44), Machines::default());
        w.set(0, 115, 0, Block::Stone);
        w.set(0, 116, 0, unrelated);
        w.set(0, 117, 0, upper);
        assert!(!m.interact(&mut w, top, 1));
        m.tick(&mut w, 1);
        assert_eq!(m.note_pitch(base), 0);
        assert_eq!(w.get(0, 116, 0), unrelated);
        assert_eq!(w.get(0, 117, 0), upper);
        assert!(m.take_effects().is_empty());
        assert!(m.audible_devices(1, [0., 116., 0.]).next().is_none());
    }
}

#[test]
fn edge_power_checks_generated_support_only_when_driven_and_respects_edits() {
    use rustcraft_voxel::{ChunkPos, Generator};
    let at = [15, 14, 8];
    let edge = ChunkPos::at(16, 8);
    for driver in [Block::RedstoneWire, Block::Repeater] {
        let mut w = World::with_generator(64, Generator::LushCaves);
        let mut m = Machines::default();
        w.set(15, 14, 8, Block::BigDripleaf);
        assert_eq!(w.get(16, 14, 8), Block::Stone);
        assert!(w.edited_block([16, 14, 8]).is_none());
        w.set(17, 13, 8, Block::Stone);
        w.set(18, 13, 8, Block::Stone);
        w.set(17, 14, 8, driver);
        m.edit(&mut w, [17, 14, 8], [-1., 0., 0.], [0, -1, 0]);
        let lever = [18, 14, 8];
        place(&mut w, &mut m, lever, Block::Lever);
        m.tick(&mut w, 0);
        w.unload(edge);
        assert_eq!(m.adjacent(&mut w, at), 0);
        assert!(w.loaded(edge).is_none());

        assert!(m.interact(&mut w, lever, 1));
        m.tick(&mut w, 1);
        m.tick(&mut w, 3);
        assert_eq!(m.signal([17, 14, 8]), 15);
        w.unload(edge);
        assert_eq!(m.adjacent(&mut w, at), 15);
        let timer = if driver == Block::Repeater { 15 } else { 0 };
        for (support, expected) in [
            (Block::Air, 0),
            (Block::Glass, 0),
            (Block::Stone, 15),
            (Block::NoteBlock, timer),
            (Block::Dispenser, timer),
        ] {
            w.set(16, 14, 8, support);
            assert_eq!(m.adjacent(&mut w, at), expected);
            w.unload(edge);
            assert_eq!(m.adjacent(&mut w, at), expected);
            assert!(w.loaded(edge).is_none(), "{driver:?} through {support:?}");
        }
    }
}
