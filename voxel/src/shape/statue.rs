use super::Shape;
use crate::CopperStatue;

// A short plinth, two feet, a jacket, two arms, a square head with a
// projecting nose and a top pin. Keep the part order stable in every pose
// so the inventory and terrain can draw details on the same faces.
pub(super) fn statue(s: CopperStatue) -> Shape {
    let mut shape = Shape::empty();
    let mut part = |mut lo: [u8; 3], mut hi: [u8; 3]| {
        for _ in 0..s.turn {
            (lo, hi) = ([16 - hi[2], lo[1], lo[0]], [16 - lo[2], hi[1], hi[0]]);
        }
        shape.add(lo, hi);
    };
    part([2, 0, 2], [14, 2, 14]);
    let waist = if s.pose == 1 { 3 } else { 5 };
    match s.pose {
        1 => {
            part([5, 2, 2], [7, 4, 6]);
            part([9, 2, 2], [11, 4, 6]);
        }
        2 => {
            part([5, 2, 3], [7, 5, 8]);
            part([9, 3, 8], [11, 5, 13]);
        }
        3 => {
            part([3, 2, 7], [7, 5, 9]);
            part([9, 2, 7], [13, 5, 9]);
        }
        _ => {
            part([5, 2, 6], [7, 5, 10]);
            part([9, 2, 6], [11, 5, 10]);
        }
    }
    part([5, waist, 6], [11, waist + 4, 10]);
    match s.pose {
        2 => {
            part([3, 7, 6], [5, 9, 13]);
            part([11, 7, 3], [13, 9, 10]);
        }
        3 => {
            part([0, 7, 7], [5, 9, 9]);
            part([11, 7, 7], [16, 9, 9]);
        }
        _ => {
            part([3, waist - 1, 7], [5, waist + 4, 9]);
            part([11, waist - 1, 7], [13, waist + 4, 9]);
        }
    }
    part([4, waist + 4, 5], [12, waist + 9, 11]);
    part([7, waist + 4, 3], [9, waist + 7, 5]);
    part([7, waist + 9, 7], [9, waist + 11, 9]);
    shape
}
