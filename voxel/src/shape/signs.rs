use super::Shape;
use crate::{
    Block,
    signs::{Board, Mount, ordinary_support},
};

/// Historical 68 has no direction in its terrain state. A lone support
/// identifies the board. In a corner pick only the thin candidate panels,
/// never the empty space between them.
pub(super) fn original_wall(neighbors: [Block; 4]) -> Shape {
    let mut shape = Shape::empty();
    for (block, turn) in neighbors.into_iter().zip([12, 4, 0, 8]) {
        if ordinary_support(block) {
            wall_face(&mut shape, turn);
        }
    }
    shape
}
fn wall_face(shape: &mut Shape, rotation: u8) {
    match rotation {
        0 => shape.add([0, 6, 0], [16, 14, 2]),
        4 => shape.add([14, 6, 0], [16, 14, 16]),
        8 => shape.add([0, 6, 14], [16, 14, 16]),
        _ => shape.add([0, 6, 0], [2, 14, 16]),
    }
}

/// The wood beam holds a player. The chains and the board itself can be
/// targeted, but never support an actor or prevent walking through the text.
pub(super) fn board(sign: Board, collision: bool) -> Shape {
    let mut shape = Shape::empty();
    let along_x = sign.rotation % 8 == 4;
    if sign.mount == Mount::Bracket {
        if along_x {
            shape.add([0, 14, 6], [16, 16, 10]);
            if !collision {
                shape.add([1, 0, 7], [15, 10, 9]);
            }
        } else {
            shape.add([6, 14, 0], [10, 16, 16]);
            if !collision {
                shape.add([7, 0, 1], [9, 10, 15]);
            }
        }
        return shape;
    }
    if collision {
        return shape;
    }
    if sign.mount == Mount::Wall {
        wall_face(&mut shape, sign.rotation);
        return shape;
    }
    let (bottom, top) = if sign.mount == Mount::Post {
        shape.add([7, 0, 7], [9, 7, 9]);
        (7, 14)
    } else {
        (0, 10)
    };
    if sign.rotation.is_multiple_of(4) {
        if along_x {
            shape.add([7, bottom, 1], [9, top, 15]);
        } else {
            shape.add([1, bottom, 7], [15, top, 9]);
        }
    } else {
        // Seven adjacent two-pixel spans keep the ray out of the empty
        // corners of a diagonal board. Selection follows the same profile.
        let [x, _, z] = sign.normal();
        for i in -3..=3 {
            let dx = (7. + 2. * i as f32 * z).round() as u8;
            let dz = (7. - 2. * i as f32 * x).round() as u8;
            shape.add([dx, bottom, dz], [dx + 2, top, dz + 2]);
        }
    }
    if sign.mount.hanging() {
        if sign.mount == Mount::Converging {
            shape.add([6, 10, 6], [10, 16, 10]);
        } else {
            let [x, _, z] = sign.normal();
            for side in [-5., 5.] {
                let dx = (7. + side * z).round() as u8;
                let dz = (7. - side * x).round() as u8;
                shape.add([dx, 10, dz], [dx + 2, 16, dz + 2]);
            }
        }
    }
    shape
}
