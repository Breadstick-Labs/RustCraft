#[path = "machines/receivers.rs"]
mod receivers;
#[path = "machines/repeaters.rs"]
mod repeaters;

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

#[test]
fn doors_gates_and_trapdoors_follow_live_dust_arms_at_the_lower_cell() {
    use Block::*;
    let lever = [14, 119, 8];
    let wire = [15, 119, 8];
    let branch = [15, 119, 7];
    let load = [16, 119, 8];
    for entry in [
        WoodDoor,
        IronDoor,
        CopperDoor,
        FenceGate,
        Trapdoor,
        CopperTrapdoor,
    ] {
        let (mut w, mut m) = (World::new(814), Machines::default());
        for [x, y, z] in [lever, wire, branch, load] {
            place(&mut w, &mut m, [x, y - 1, z], Stone);
        }
        place(&mut w, &mut m, load, entry);
        place(&mut w, &mut m, lever, Lever);
        place(&mut w, &mut m, wire, RedstoneWire);
        assert!(m.interact(&mut w, lever, 0));
        for (tick, arm) in [(0, RedstoneWire), (1, Air), (2, RedstoneWire)] {
            place(&mut w, &mut m, branch, arm);
            m.tick(&mut w, tick);
            let open = arm == Air;
            assert_eq!(m.signal(wire), 15);
            let b = w.loaded_block(load).unwrap();
            assert_eq!(
                b.is_open_door() || b.is_open_trapdoor() || b.is_open_gate(),
                open,
                "{entry:?} tick {tick}"
            );
            if let Some((top, expected)) = b.door_partner(load) {
                assert_eq!(w.loaded_block(top), Some(expected));
            }
        }
    }
}

#[test]
fn dust_does_not_power_new_devices_directly_above_it() {
    use Block::*;
    let lever = [14, 119, 8];
    let wire = [15, 119, 8];
    let load = [15, 120, 8];
    for entry in [
        Trapdoor,
        CopperTrapdoor,
        IronTrapdoor,
        NoteBlock,
        Dispenser,
        Piston,
        StickyPiston,
    ] {
        let (mut w, mut m) = (World::new(814), Machines::default());
        for [x, y, z] in [lever, wire] {
            place(&mut w, &mut m, [x, y - 1, z], Stone);
        }
        place(&mut w, &mut m, lever, Lever);
        place(&mut w, &mut m, wire, RedstoneWire);
        place(&mut w, &mut m, load, entry);
        let before = w.loaded_block(load);
        for tick in 0..=1 {
            assert!(m.interact(&mut w, lever, tick));
            m.tick(&mut w, tick);
            assert_eq!(m.signal(wire), if tick == 0 { 15 } else { 0 });
            assert_eq!(m.adjacent(&mut w, load), 0, "{entry:?}");
            assert_eq!(m.signal(load), 0, "{entry:?}");
            assert_eq!(w.loaded_block(load), before);
        }
    }
}

#[test]
fn bell_rings_only_when_live_dust_turns_toward_it() {
    use Block::*;
    use rustcraft_voxel::BellMount::Floor;
    let (mut w, mut m) = (World::new(814), Machines::default());
    let wire = [15, 119, 8];
    let north = [15, 119, 7];
    let south = [15, 119, 9];
    let bell = [16, 119, 8];
    for [x, y, z] in [wire, north, south, bell] {
        place(&mut w, &mut m, [x, y - 1, z], Stone);
    }
    place(&mut w, &mut m, bell, Bell);
    for p in [wire, north, south] {
        place(&mut w, &mut m, p, RedstoneWire);
    }
    // Power from above keeps the wire at 15 while its horizontal arms change.
    place(&mut w, &mut m, [15, 120, 8], RedstoneBlock);
    for (tick, edit, powered, ring) in [
        (0, None, false, false),
        (1, Some((north, Air)), false, false),
        (2, Some((south, Air)), true, true),
        (3, None, true, false),
        (4, Some((north, RedstoneWire)), false, false),
        (5, Some((north, Air)), true, true),
    ] {
        if let Some((p, block)) = edit {
            place(&mut w, &mut m, p, block);
        }
        m.tick(&mut w, tick);
        assert_eq!(m.signal(wire), 15);
        assert_eq!(
            w.loaded_block(bell),
            Some(Block::bell(0, Floor, powered)),
            "tick {tick}"
        );
        if ring {
            assert_eq!(m.take_effects(), [Effect::Ring { at: bell }]);
        } else {
            assert!(m.take_effects().is_empty(), "tick {tick}");
        }
    }
}

#[test]
fn only_dust_pointing_at_the_track_drives_rails_and_turns_junctions() {
    use Block::*;
    let wire = [15, 119, 8];
    let track = [16, 119, 8];
    let branch = [15, 119, 7];
    for (off, on) in [
        (PoweredRailEastWest, ActivePoweredRailEastWest),
        (ActivatorRailEastWest, ActiveActivatorRailEastWest),
        (RailSouthEast, RailNorthEast),
        // An unshaped legacy T samples power on cart entry and keeps its old ID.
        (Rail, Rail),
    ] {
        let (mut w, mut m) = (World::new(813), Machines::default());
        for [x, y, z] in [wire, track, branch] {
            place(&mut w, &mut m, [x, y - 1, z], Stone);
        }
        if off.launch_id() == 66 {
            for (x, z, arm) in [
                (16, 7, RailNorthSouth),
                (16, 9, RailNorthSouth),
                (17, 8, RailEastWest),
            ] {
                place(&mut w, &mut m, [x, 118, z], Stone);
                place(&mut w, &mut m, [x, 119, z], arm);
            }
        }
        place(&mut w, &mut m, track, off);
        place(&mut w, &mut m, wire, RedstoneWire);
        place(&mut w, &mut m, [15, 120, 8], RedstoneBlock);
        for tick in 0..6 {
            let connected = tick % 3 == 1;
            if tick == 3 {
                place(&mut w, &mut m, branch, Stone);
            }
            place(
                &mut w,
                &mut m,
                if tick >= 3 { [15, 120, 7] } else { branch },
                if connected { Air } else { RedstoneWire },
            );
            m.tick(&mut w, tick);
            assert_eq!(m.signal(wire), 15);
            assert_eq!(
                m.adjacent(&mut w, track),
                if connected { 15 } else { 0 },
                "{off:?} at {tick}"
            );
            assert_eq!(
                w.loaded_block(track),
                Some(if connected { on } else { off }),
                "{off:?} at {tick}"
            );
        }
    }
}

#[test]
fn isolated_dust_toggles_lateral_output_without_changing_strength_or_support_power() {
    use Block::*;
    let (mut w, mut m) = (World::new(811), Machines::default());
    let wire = [8, 119, 8];
    let upper = [8, 120, 8];
    let lower = [8, 118, 8];
    let east = [9, 119, 8];
    for (p, b) in [
        (lower, RedstoneLamp),
        (wire, RedstoneWire),
        (east, RedstoneLamp),
        (upper, RedstoneBlock),
    ] {
        place(&mut w, &mut m, p, b);
    }
    m.tick(&mut w, 0);
    assert_eq!(w.loaded_block(wire), Some(LitWire));
    assert_eq!(w.loaded_block(east), Some(LitRedstoneLamp));
    assert!(m.interact(&mut w, wire, 1));
    assert_eq!(w.loaded_block(wire), Some(LitRedstoneDot));
    assert_eq!(m.signal(wire), 15);
    for t in 1..=5 {
        m.tick(&mut w, t);
    }
    assert_eq!(w.loaded_block(east), Some(RedstoneLamp));
    assert_eq!(w.loaded_block(lower), Some(LitRedstoneLamp));
    place(&mut w, &mut m, upper, Air);
    m.tick(&mut w, 6);
    assert_eq!(w.loaded_block(wire), Some(RedstoneDot));
    assert_eq!(m.signal(wire), 0);
    place(&mut w, &mut m, upper, RedstoneBlock);
    m.tick(&mut w, 7);
    assert_eq!(w.loaded_block(wire), Some(LitRedstoneDot));
    assert!(m.interact(&mut w, wire, 8));
    m.tick(&mut w, 8);
    assert_eq!(w.loaded_block(wire), Some(LitWire));
    assert_eq!(w.loaded_block(east), Some(LitRedstoneLamp));
}

#[test]
fn dust_toggle_checks_loaded_seam_and_rejoins_flat_and_climbing_runs() {
    use Block::*;
    for dy in [-1, 0, 1] {
        let (mut w, mut m) = (World::new(812), Machines::default());
        let wire = [15, 119, 8];
        let neighbor = [16, 119 + dy, 8];
        place(&mut w, &mut m, [15, 118, 8], Stone);
        place(&mut w, &mut m, wire, RedstoneWire);
        m.tick(&mut w, 0);
        assert_eq!(w.loaded_block(neighbor), None);
        assert!(m.interact(&mut w, wire, 1));
        m.tick(&mut w, 1);
        assert_eq!(w.loaded_block(wire), Some(RedstoneDot));
        assert_eq!(w.loaded_block(neighbor), None);
        place(&mut w, &mut m, [16, 118 + dy, 8], Stone);
        place(&mut w, &mut m, neighbor, RedstoneWire);
        m.tick(&mut w, 2);
        assert_eq!(w.loaded_block(wire), Some(RedstoneWire));
        assert!(!m.interact(&mut w, wire, 3));
        assert!(!m.interact(&mut w, neighbor, 3));
        place(&mut w, &mut m, neighbor, Air);
        m.tick(&mut w, 4);
        assert_eq!(w.loaded_block(wire), Some(RedstoneWire));
        assert!(m.interact(&mut w, wire, 5));
    }
}

#[test]
fn dot_reconnects_to_an_aligned_component_and_rejects_missing_risers() {
    use Block::*;
    let (mut w, mut m) = (World::new(813), Machines::default());
    let wire = [8, 119, 8];
    let east = [9, 119, 8];
    place(&mut w, &mut m, [8, 118, 8], Stone);
    place(&mut w, &mut m, wire, RedstoneWire);
    // A high strand across a gap does not join. Nor does a repeater
    // facing across the wire. Turning it inline restores the arm.
    w.set(9, 120, 8, RedstoneWire);
    assert!(m.interact(&mut w, wire, 0));
    w.set(9, 120, 8, Air);
    w.set(9, 119, 8, Repeater);
    m.edit(&mut w, east, [0., 0., 1.], [0, -1, 0]);
    m.tick(&mut w, 1);
    assert_eq!(w.loaded_block(wire), Some(RedstoneDot));
    m.edit(&mut w, east, [1., 0., 0.], [0, -1, 0]);
    m.tick(&mut w, 2);
    assert_eq!(w.loaded_block(wire), Some(RedstoneWire));
    assert!(!m.interact(&mut w, wire, 3));
}

#[test]
fn steady_connection_reads_saved_dust_without_reloading_the_other_column() {
    use Block::*;
    let (mut w, mut m) = (World::new(815), Machines::default());
    let wire = [15, 119, 8];
    let neighbor = [16, 119, 8];
    for x in [15, 16] {
        place(&mut w, &mut m, [x, 118, 8], Stone);
        place(&mut w, &mut m, [x, 119, 8], RedstoneWire);
    }
    m.tick(&mut w, 0);
    w.unload(rustcraft_voxel::ChunkPos::at(16, 8));
    assert_eq!(w.edited_block(neighbor), Some(RedstoneWire));
    assert!(!m.interact(&mut w, wire, 1));
    // An ordinary change wakes both sides of the circuit.
    place(&mut w, &mut m, [14, 119, 8], Stone);
    m.tick(&mut w, 1);
    assert_eq!(w.loaded_block(neighbor), None);
    assert_eq!(w.loaded_block(wire), Some(RedstoneWire));
}
