//! Derive the final stair and any newly occupied parts of adjacent
//! stairs before committing the edit. The server repeats this from aim.
use super::{Block, Cell, World, replaceable, shape};

const SIDES: [[i32; 3]; 4] = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];

#[derive(Clone, Copy)]
pub(crate) struct StairEdit {
    pub at: Cell,
    pub placed: Block,
    pub mask: u8,
    growth: [u8; 4],
}

impl StairEdit {
    pub fn blocked(self, mut test: impl FnMut(Cell, &shape::Shape) -> bool) -> bool {
        test(self.at, &shape::octants(self.mask))
            || self.growth.iter().zip(SIDES).any(|(&added, d)| {
                added != 0
                    && test(
                        std::array::from_fn(|i| self.at[i] + d[i]),
                        &shape::octants(added),
                    )
            })
    }
}

pub(crate) fn stair_edit(
    w: &mut World,
    material: Block,
    (hit, at): (Cell, Cell),
    height: f32,
    direction: [f32; 3],
) -> Option<StairEdit> {
    if !(0..rustcraft_voxel::HEIGHT as i32).contains(&at[1]) {
        return None;
    }
    let mut read = |[x, y, z]: Cell| w.get(x, y, z);
    let old = read(at);
    if !replaceable(old) {
        return None;
    }
    let side = at[1] - hit[1];
    let upper = side < 0 || (side == 0 && height > 0.5);
    let stair = material.facing(direction).stair()?;
    let placed = stair.block(stair.facing, upper, old == Block::Water);
    let neighbors = shape::horizontal(at, &mut read);
    let mask = placed.stair()?.octants(neighbors);
    let mut growth = [0; 4];
    for (i, neighbor) in neighbors.into_iter().enumerate() {
        if let Some(other) = neighbor.stair()
            && other.upper == upper
        {
            let q = std::array::from_fn(|axis| at[axis] + SIDES[i][axis]);
            let mut around = shape::horizontal(q, &mut read);
            let before = other.octants(around);
            around[i ^ 1] = placed;
            growth[i] = other.octants(around) & !before;
        }
    }
    Some(StairEdit {
        at,
        placed,
        mask,
        growth,
    })
}

#[test]
fn constructing_an_inner_corner_cannot_expand_into_an_occupied_quarter() {
    use rustcraft_voxel::machines::PressureBody;
    let mut w = World::new(88);
    let neighbor = [15, 116, 0];
    w.set(15, 116, 0, Block::BirchStairsNorth);
    let edit = stair_edit(
        &mut w,
        Block::StoneStairs,
        ([14, 116, 1], [15, 116, 1]),
        0.25,
        [1., 0., 0.],
    )
    .unwrap();
    let body = PressureBody::Creature {
        radius: 0.1,
        height: 0.3,
    };
    for (x, blocked) in [(15.25, false), (15.75, true)] {
        let at = [x, 116.55, 0.75];
        assert!(!body.intersects(at, neighbor, Block::BirchStairsNorth));
        assert_eq!(
            edit.blocked(|p, s| body.intersects_shape(at, p, s)),
            blocked
        );
    }
}
