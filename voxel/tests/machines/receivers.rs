use super::{Block, Cell, Machines, World, place};
use Block::*;

const WIRE: Cell = [15, 119, 8];
const BRANCH: Cell = [15, 119, 9];
const LOAD: Cell = [16, 119, 8];
const NORTH: Cell = [16, 119, 7];

// The block overhead keeps the wire live. A branch along Z turns both
// horizontal ends away from the receiver across the chunk boundary.
fn circuit() -> (World, Machines) {
    let mut w = World::new(815);
    let mut m = Machines::default();
    for [x, y, z] in [WIRE, BRANCH, LOAD, NORTH] {
        place(&mut w, &mut m, [x, y - 1, z], Stone);
    }
    place(&mut w, &mut m, WIRE, RedstoneWire);
    place(&mut w, &mut m, [15, 120, 8], RedstoneBlock);
    (w, m)
}

fn branch(w: &mut World, m: &mut Machines, tick: u64, present: bool) {
    place(w, m, BRANCH, if present { RedstoneWire } else { Air });
    m.tick(w, tick);
    assert_eq!(m.signal(WIRE), 15);
}

#[test]
fn shelf_links_follow_dust_direction_without_losing_the_neighbor() {
    for wood in 0..13 {
        let (mut w, mut m) = circuit();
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
            let (mut w, mut m) = circuit();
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
        let (mut w, mut m) = circuit();
        place(&mut w, &mut m, LOAD, b);
        branch(&mut w, &mut m, 0, true);
        assert_eq!(w.loaded_block(LOAD), Some(b));
        assert_eq!(m.primed(0).next(), None);
        branch(&mut w, &mut m, 1, false);
        assert_eq!(w.loaded_block(LOAD), Some(Air));
        assert_eq!(m.primed(1).collect::<Vec<_>>(), [(LOAD, 80)]);
    }
}
