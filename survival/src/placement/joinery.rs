use super::{Block, Cell, World, shape};

/// Pick the outside edge of a double doorway, even across finishes. The
/// adjacent lower leaf affects only placement. Use and removal still check
/// the exact partner above or below the clicked block.
pub(super) fn hinged(
    w: &mut World,
    b: Block,
    p: Cell,
    direction: [f32; 3],
    local: [f32; 3],
) -> Block {
    let door = b.facing(direction.map(|x| -x));
    let edge = door.fixture_side().unwrap();
    let left = [-edge[2], 0, edge[0]];
    let mut side = |sign: i32| {
        let [x, y, z] = std::array::from_fn(|i| p[i] + sign * left[i]);
        let low = w.get(x, y, z);
        let high = w.get(x, y + 1, z);
        let leaf = matches!(low.launch_id(), 64 | 71 | 228) && !low.is_upper_door();
        let wall = [low, high]
            .into_iter()
            .filter(|&part| part.is_solid() && shape::at(part, [Block::Air; 4], true).full())
            .count();
        (leaf, wall)
    };
    let (left_door, left_wall) = side(1);
    let (right_door, right_wall) = side(-1);
    let on_left = if (left_door && !right_door) || right_wall > left_wall {
        false
    } else if (right_door && !left_door) || left_wall > right_wall {
        true
    } else {
        (local[0] - 0.5) * left[0] as f32 + (local[2] - 0.5) * left[2] as f32 >= 0.
    };
    door.with_hinge(on_left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;

    const AT: Cell = [15, 115, -16];

    #[test]
    fn center_and_edge_hits_choose_the_same_hinge_for_every_finish() {
        let mut w = World::new(95);
        let doors = rustcraft_voxel::wood::ALL
            .iter()
            .map(|kind| Block::from_item(64, u64::from(kind.meta)).unwrap())
            .chain((0..8).map(|m| Block::from_item(228, m).unwrap()))
            .chain([IronDoor]);
        for door in doors {
            for (view, left) in [
                ([0., 0., -1.], [-1., 0., 0.]),
                ([1., 0., 0.], [0., 0., -1.]),
                ([0., 0., 1.], [1., 0., 0.]),
                ([-1., 0., 0.], [0., 0., 1.]),
            ] {
                for offset in [-0.25, 0., 0.25] {
                    let hit = left.map(|v| 0.5 + offset * v);
                    let placed = hinged(&mut w, door, AT, view, hit);
                    assert_eq!(placed.left_hinge(), offset >= 0., "{door:?} {view:?}");
                    assert_eq!(placed.variant(), door.variant());
                    assert_eq!(placed.launch_id(), door.launch_id());
                }
            }
        }
    }

    #[test]
    fn a_neighbor_sets_the_outer_hinge_and_only_full_cubes_bias_the_wall() {
        let mut w = World::new(69);
        let mut place = |left: [Block; 2], right: [Block; 2], x| {
            for (side, column) in [(14, left), (16, right)] {
                w.set(side, 115, -16, column[0]);
                w.set(side, 116, -16, column[1]);
            }
            hinged(&mut w, WoodDoor, AT, [0., 0., -1.], [x, 0., 0.5]).left_hinge()
        };
        // The neighbor's old hinge, heading, finish and upper half do
        // not choose the new hinge. A stray upper half cannot pair.
        for left in [true, false] {
            let adjacent = WaxedOxidizedCopperDoor.with_hinge(left);
            assert!(!place([adjacent, Air], [Air; 2], 0.1));
            assert!(place([Air; 2], [IronDoor.with_hinge(left), Air], 0.9));
        }
        assert!(place([UpperWoodDoor, Air], [Air; 2], 0.1));
        assert!(place([Air, Stone], [Air; 2], 0.9));
        assert!(!place([Air; 2], [Air, Stone], 0.1));
        assert!(place([Air; 2], [HoneyBlock, Air], 0.1));
        assert!(!place([Stone, Air], [Stone, Air], 0.9));
        assert!(place([IronDoor, Air], [WoodDoor, Air], 0.1));
    }
}
