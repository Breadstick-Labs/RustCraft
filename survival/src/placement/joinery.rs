use super::{Block, Cell, World, shape};

/// The door closes against the nearest edge. An adjacent complete
/// pair wins over wall area, which wins over the aimed half of the cell.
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
        let paired = low.launch_id() == b.launch_id()
            && (b.launch_id() != 228 || low.variant() == b.variant())
            && !low.is_upper_door()
            && low.fixture_side() == Some(edge)
            && low
                .door_partner([x, y, z])
                .is_some_and(|(_, upper)| upper == high);
        let face = left.map(|v| sign * v);
        let covered = [low, high]
            .into_iter()
            .filter(|&b| {
                b.is_solid()
                    && !matches!(b.launch_id(), 64 | 71 | 96 | 228 | 229 | 4275)
                    && shape::full_face(b, face)
            })
            .count();
        (paired.then_some(low.left_hinge()), covered)
    };
    let (l, lc) = side(1);
    let (r, rc) = side(-1);
    door.with_hinge(if l.is_some() != r.is_some() {
        !l.or(r).unwrap()
    } else if lc != rc {
        lc > rc
    } else {
        (local[0] - 0.5) * left[0] as f32 + (local[2] - 0.5) * left[2] as f32 > 0.
    })
}
