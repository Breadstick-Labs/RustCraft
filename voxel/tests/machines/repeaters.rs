use super::{Block, Cell, Machines, World, place};
use Block::*;
use rustcraft_voxel::Generator;

const RELAY: Cell = [15, 119, 15];
const FLOOR: Cell = [0, -1, 0];
const POSES: [(Cell, Block, Block); 4] = [
    ([0, 0, -1], RepeaterNorth, PoweredRepeaterNorth),
    ([1, 0, 0], RepeaterEast, PoweredRepeaterEast),
    ([0, 0, 1], RepeaterSouth, PoweredRepeaterSouth),
    ([-1, 0, 0], RepeaterWest, PoweredRepeaterWest),
];

fn at(d: Cell, steps: i32) -> Cell {
    std::array::from_fn(|i| RELAY[i] + d[i] * steps)
}

fn relay(w: &mut World, m: &mut Machines, p: Cell, [x, _, z]: Cell) {
    w.set(p[0], p[1] - 1, p[2], Glass);
    w.set(p[0], p[1], p[2], Repeater);
    // A steep downward look must still select a horizontal output.
    m.edit(w, p, [0.25 * x as f32, -0.96, 0.25 * z as f32], FLOOR);
}

fn reload_terrain(w: &mut World) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
}

#[test]
fn repeater_poses_expose_both_wire_contacts_and_keep_the_portable_form() {
    for (output, off, on) in POSES {
        for (base, pose) in [(Repeater, off), (PoweredRepeater, on)] {
            assert_eq!(Block::repeater(output, pose == on), pose);
            assert_eq!(base.facing(output.map(|v| v as f32)), pose);
            assert_eq!(pose.repeater_output_face(), Some(output));
            assert_eq!(pose.launch_id(), base.launch_id());
            assert_eq!(pose.variant(), 0);
            assert_eq!(Block::from_launch_id(pose.launch_id()), Some(base));
            assert_eq!(pose.support(), Some(FLOOR));
            assert!(!pose.is_solid());
            assert_eq!(pose.mining_state(), off);
            assert_eq!(base.repeater_output_face(), None);
            for (side, _, _) in POSES {
                assert!(!base.wire_contact(side));
                assert_eq!(
                    pose.wire_contact(side),
                    side == output || side == output.map(|v| -v)
                );
            }
        }
    }
}

#[test]
fn an_unregistered_powered_pose_connects_before_its_first_interaction() {
    let mut w = World::with_generator(819, Generator::Void);
    let mut m = Machines::default();
    w.set(15, 118, 15, Glass);
    w.set(15, 119, 15, PoweredRepeaterWest);
    let wire = [14, 119, 15];
    w.set(14, 118, 15, Glass);
    place(&mut w, &mut m, wire, RedstoneWire);
    assert!(!m.interact(&mut w, wire, 0));
    assert!(m.interact(&mut w, RELAY, 0));
    m.tick(&mut w, 0);
    assert_eq!(m.signal(wire), 15);
    m.tick(&mut w, 4);
    assert_eq!(m.signal(wire), 0);
    assert_eq!(w.get(15, 119, 15), RepeaterWest);
}

#[test]
fn visible_output_survives_a_side_lock_and_both_delayed_edges() {
    for (output @ [x, _, z], off, on) in POSES {
        let mut w = World::with_generator(817, Generator::Void);
        let mut m = Machines::default();
        let side = [z, 0, -x];
        let lock = at(side, 1);
        let inward = side.map(|v| -v);
        relay(&mut w, &mut m, RELAY, output);
        relay(&mut w, &mut m, lock, inward);
        place(&mut w, &mut m, at(side, 2), RedstoneBlock);
        place(&mut w, &mut m, at(output, 1), NoteBlock);
        assert!(m.interact(&mut w, RELAY, 0)); // Four-tick delay.
        for t in 0..=19 {
            match t {
                3 => place(&mut w, &mut m, at(output, -1), RedstoneBlock),
                8 => place(&mut w, &mut m, at(side, 2), Air),
                15 => place(&mut w, &mut m, at(output, -1), Air),
                12 | 17 => reload_terrain(&mut w),
                _ => (),
            }
            m.tick(&mut w, t);
            let locked = (2..10).contains(&t);
            let high = (14..19).contains(&t);
            assert_eq!(
                w.get(lock[0], lock[1], lock[2]),
                Block::repeater(inward, locked)
            );
            assert_eq!(w.get(15, 119, 15), if high { on } else { off }, "t{t}");
            assert_eq!(m.signal(at(output, 1)), 15 * u8::from(high), "t{t}");
        }
    }
}

#[test]
fn legacy_repeater_keeps_its_node_direction_and_continues_both_deadlines() {
    let mut w = World::with_generator(818, Generator::Void);
    let mut m = Machines::default();
    let east = [1, 0, 0];
    let rear = at(east, -1);
    let source = at(east, -2);
    relay(&mut w, &mut m, RELAY, east);
    // Recreate an old terrain record paired with an east-facing circuit.
    w.set(15, 119, 15, Repeater);
    assert!(m.interact(&mut w, RELAY, 0));
    w.set(14, 118, 15, Glass);
    place(&mut w, &mut m, rear, RedstoneWire);
    assert!(!m.interact(&mut w, rear, 0));
    place(&mut w, &mut m, source, RedstoneBlock);
    place(&mut w, &mut m, at(east, 1), NoteBlock);
    for t in 0..=9 {
        match t {
            2 | 7 => reload_terrain(&mut w),
            5 => place(&mut w, &mut m, source, Air),
            _ => (),
        }
        m.tick(&mut w, t);
        let high = (4..9).contains(&t);
        assert_eq!(
            w.get(15, 119, 15),
            if high { PoweredRepeater } else { Repeater }
        );
        assert_eq!(m.signal(at(east, 1)), 15 * u8::from(high));
    }
}
