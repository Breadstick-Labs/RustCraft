use super::{Block, Cell, Effect, Machines, World, place};
use Block::*;

const WIRE: Cell = [15, 119, 8];
const BRANCH: Cell = [15, 119, 9];
const LOAD: Cell = [16, 119, 8];
const NORTH: Cell = [16, 119, 7];
const ABOVE: Cell = [15, 120, 8];
// A source above the wire independently activates pistons and dispensers.
const WEST: Cell = [14, 119, 8];

// A branch along Z turns the live wire away from the receiver across the seam.
fn circuit(source: Cell) -> (World, Machines) {
    let mut w = World::new(815);
    let mut m = Machines::default();
    for [x, y, z] in [WIRE, BRANCH, LOAD, NORTH] {
        place(&mut w, &mut m, [x, y - 1, z], Stone);
    }
    place(&mut w, &mut m, WIRE, RedstoneWire);
    place(&mut w, &mut m, source, RedstoneBlock);
    (w, m)
}

fn branch(w: &mut World, m: &mut Machines, tick: u64, present: bool) {
    place(w, m, BRANCH, if present { RedstoneWire } else { Air });
    m.tick(w, tick);
    assert_eq!(m.signal(WIRE), 15);
}

#[test]
fn comparator_looks_through_conductors_across_the_seam() {
    let (mut w, mut m) = (World::new(815), Machines::default());
    for [x, y, z] in [WEST, WIRE, LOAD] {
        place(&mut w, &mut m, [x, y - 1, z], Stone);
    }
    place(&mut w, &mut m, WEST, Cake);
    place(&mut w, &mut m, LOAD, Comparator);
    let mut tick = 0;
    for (bridge, expected) in [
        (SlimeBlock, 14),
        (Piston, 0),
        (Mud, 14),
        (StickyPiston, 0),
        (SoulSand, 14),
        (Tnt, 0),
        (MangroveRoots, 14),
        (UnstableTnt, 0),
    ] {
        place(&mut w, &mut m, WIRE, bridge);
        for _ in 0..3 {
            m.tick(&mut w, tick);
            tick += 1;
        }
        assert_eq!(m.signal(LOAD), expected, "{bridge:?}");
    }
}

#[test]
fn shelf_links_follow_dust_direction_without_losing_the_neighbor() {
    for wood in 0..13 {
        let (mut w, mut m) = circuit(ABOVE);
        let shelf = |power| Block::wood_shelf(wood, 1, power, false);
        place(&mut w, &mut m, LOAD, shelf(0));
        place(&mut w, &mut m, NORTH, shelf(0));
        place(&mut w, &mut m, [17, 119, 7], RedstoneBlock);
        for (tick, passing) in [(0, true), (1, false), (2, true)] {
            branch(&mut w, &mut m, tick, passing);
            let [left, right] = if passing { [0, 1] } else { [2, 4] };
            assert_eq!(w.loaded_block(LOAD), Some(shelf(left)));
            assert_eq!(w.loaded_block(NORTH), Some(shelf(right)));
        }
    }
}

#[test]
fn floor_and_wall_heads_keep_their_pose_when_a_live_wire_turns() {
    for base in [
        CreeperHead,
        DragonHead,
        PiglinHead,
        PlayerHead,
        SkeletonSkull,
        WitherSkeletonSkull,
        ZombieHead,
    ] {
        for (wall, yaw) in [(false, 11), (true, 0)] {
            let (mut w, mut m) = circuit(ABOVE);
            place(&mut w, &mut m, NORTH, Stone);
            let pose = |on| base.head_pose(yaw, wall, on).unwrap();
            place(&mut w, &mut m, LOAD, pose(false));
            for (tick, passing) in [(0, true), (1, false), (2, true)] {
                branch(&mut w, &mut m, tick, passing);
                assert_eq!(w.loaded_block(LOAD), Some(pose(!passing)));
            }
        }
    }
}

#[test]
fn tnt_only_starts_a_fuse_when_the_wire_reaches_it() {
    for b in [Tnt, UnstableTnt] {
        let (mut w, mut m) = circuit(ABOVE);
        place(&mut w, &mut m, LOAD, b);
        branch(&mut w, &mut m, 0, true);
        assert_eq!(w.loaded_block(LOAD), Some(b));
        assert_eq!(m.primed(0).next(), None);
        branch(&mut w, &mut m, 1, false);
        assert_eq!(w.loaded_block(LOAD), Some(Air));
        assert_eq!(m.primed(1).collect::<Vec<_>>(), [(LOAD, 80)]);
    }
}

#[test]
fn a_live_wire_turns_toward_each_receiver_even_when_the_branch_is_raised() {
    for block in [
        Piston,
        StickyPiston,
        Dispenser,
        NoteBlock,
        Trapdoor,
        CopperTrapdoor,
        IronTrapdoor,
        FenceGate,
        Hopper,
    ] {
        for raised in [false, true] {
            let (mut w, mut m) = circuit(WEST);
            let tap = if raised {
                place(&mut w, &mut m, BRANCH, Stone);
                [15, 120, 9]
            } else {
                BRANCH
            };
            place(&mut w, &mut m, LOAD, block);
            if block == Dispenser {
                assert!(m.load_dispenser(&mut w, LOAD, 4, 0, 64));
            }
            for tick in 0..=6 {
                match tick {
                    0 | 2 => place(&mut w, &mut m, tap, RedstoneWire),
                    1 => place(&mut w, &mut m, tap, Air),
                    _ => (),
                }
                m.tick(&mut w, tick);
                let on = tick == 1;
                assert_eq!(m.signal(WIRE), 15);
                assert_eq!(
                    m.signal(LOAD),
                    15 * u8::from(on),
                    "{block:?} raised={raised} t{tick}"
                );
                if matches!(block, Piston | StickyPiston) {
                    assert_eq!(w.get(17, 119, 8), if on { PistonHeadEast } else { Air });
                } else if matches!(block, Trapdoor | CopperTrapdoor | IronTrapdoor) {
                    assert_eq!(w.loaded_block(LOAD).unwrap().is_open_trapdoor(), on);
                } else if block == FenceGate {
                    assert_eq!(w.loaded_block(LOAD).unwrap().is_open_gate(), on);
                }
                let effects = m.take_effects();
                match (block, tick) {
                    (NoteBlock, 1) => assert!(matches!(
                        effects.as_slice(),
                        [Effect::Note { at: LOAD, .. }]
                    )),
                    (Dispenser, 5) => assert!(matches!(
                        effects.as_slice(),
                        [Effect::Dispense { item: 4, .. }]
                    )),
                    _ => assert!(effects.is_empty(), "{effects:?}"),
                }
            }
        }
    }
}

#[test]
fn a_raised_branch_cuts_power_through_conductors_before_the_lamp_fades() {
    let note = [17, 119, 8];
    let step = [15, 120, 9];
    for conductor in [RedstoneLamp, Dropper, Crafter] {
        let (mut w, mut m) = circuit(WEST);
        place(&mut w, &mut m, BRANCH, Stone);
        place(&mut w, &mut m, LOAD, conductor);
        place(&mut w, &mut m, note, NoteBlock);
        for tick in 0..=6 {
            // The edit is three cells from LOAD. Only the direction of
            // the intervening wire changes, never its level.
            match tick {
                1 => place(&mut w, &mut m, step, RedstoneWire),
                6 => place(&mut w, &mut m, step, Air),
                _ => (),
            }
            m.tick(&mut w, tick);
            let on = tick == 0 || tick == 6;
            assert_eq!(m.signal(WIRE), 15);
            assert_eq!(
                m.adjacent(&mut w, LOAD),
                15 * u8::from(on),
                "{conductor:?} t{tick}"
            );
            assert_eq!(m.signal(note), 15 * u8::from(on), "{conductor:?} t{tick}");
            if conductor == RedstoneLamp {
                let lamp = if tick == 5 {
                    RedstoneLamp
                } else {
                    LitRedstoneLamp
                };
                assert_eq!(w.loaded_block(LOAD), Some(lamp), "t{tick}");
            } else {
                assert_eq!(m.signal(LOAD), 15 * u8::from(on), "{conductor:?} t{tick}");
            }
        }
    }
}

#[test]
fn a_wire_pointing_at_the_piston_face_does_not_extend_it() {
    for block in [Piston, StickyPiston] {
        let (mut w, mut m) = circuit(WEST);
        w.set(16, 119, 8, block);
        m.edit(&mut w, LOAD, [-1., 0., 0.], [0, -1, 0]);
        m.tick(&mut w, 0);
        assert_eq!(m.adjacent(&mut w, LOAD), 15);
        assert_eq!(m.signal(LOAD), 0);
        assert_eq!(w.loaded_block(WIRE), Some(LitWire));
    }
}

// Run the line north to south until only one unit of power remains. Glass
// isolates the supports so the last wire can only power a side it reaches.
fn last_wire(riser: Block) -> (World, Machines) {
    let (mut w, mut m) = (World::new(816), Machines::default());
    place(&mut w, &mut m, [15, 119, 0], RedstoneBlock);
    for z in 1..=15 {
        place(&mut w, &mut m, [15, 118, z], Glass);
        place(&mut w, &mut m, [15, 119, z], RedstoneWire);
    }
    for x in [14, 16] {
        place(&mut w, &mut m, [x, 119, 15], riser);
    }
    (w, m)
}

// Swap the climbing arm across the seam without changing the input level.
// The upper wire cannot power the riser from above at this distance.
fn climb(w: &mut World, m: &mut Machines, tick: u64, x: i32) {
    for side in [14, 16] {
        place(
            w,
            m,
            [side, 120, 15],
            if side == x { RedstoneWire } else { Air },
        );
    }
    m.tick(w, tick);
    assert_eq!(m.signal([15, 119, 15]), 1);
    assert_eq!(m.signal([x, 120, 15]), 0);
}

#[test]
fn a_climbing_arm_powers_the_receiver_it_climbs_at_level_one() {
    let (mut w, mut m) = last_wire(NoteBlock);
    for (tick, on, off) in [(0, 16, 14), (1, 14, 16)] {
        climb(&mut w, &mut m, tick, on);
        assert_eq!(m.adjacent(&mut w, [on, 119, 15]), 1);
        assert_eq!(m.signal([on, 119, 15]), 15);
        assert_eq!(m.signal([off, 119, 15]), 0);
    }
}

#[test]
fn a_climbing_arm_powers_only_its_own_stone_riser_at_level_one() {
    let (mut w, mut m) = last_wire(Stone);
    for x in [13, 17] {
        place(&mut w, &mut m, [x, 119, 15], NoteBlock);
    }
    for (tick, step, on, off) in [(0, 16, 17, 13), (1, 14, 13, 17)] {
        climb(&mut w, &mut m, tick, step);
        assert_eq!(m.adjacent(&mut w, [on, 119, 15]), 1);
        assert_eq!(m.signal([on, 119, 15]), 15);
        assert_eq!(m.signal([off, 119, 15]), 0);
    }
}

#[test]
fn a_climbing_arm_reaches_a_dispenser_upper_input_at_level_one() {
    let (mut w, mut m) = last_wire(Glass);
    for x in [14, 16] {
        place(&mut w, &mut m, [x, 118, 15], Dispenser);
    }
    for (tick, on, off) in [(0, 16, 14), (1, 14, 16)] {
        climb(&mut w, &mut m, tick, on);
        assert_eq!(m.adjacent(&mut w, [on, 118, 15]), 0);
        assert_eq!(m.signal([on, 118, 15]), 15);
        assert_eq!(m.signal([off, 118, 15]), 0);
    }
}
