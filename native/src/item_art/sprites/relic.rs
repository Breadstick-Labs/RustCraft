//! A matching ward and split bow for each latch. The mace grip crosses
//! the same grip point as a pick so the head stays above the wrist.
use super::{Rgb, Sprite};

pub(super) fn draw(c: &mut Sprite, id: u16) {
    const STEEL: [Rgb; 5] = [
        [29, 32, 50],
        [66, 76, 101],
        [108, 122, 149],
        [172, 183, 205],
        [226, 234, 238],
    ];
    match id {
        675 | 676 => {
            let [shadow, metal, shine, eye] = if id == 675 {
                [
                    [130, 57, 45],
                    [216, 112, 59],
                    [255, 188, 104],
                    [255, 226, 130],
                ]
            } else {
                [[27, 91, 96], [35, 173, 162], [123, 241, 201], [255, 46, 97]]
            };
            if id == 676 {
                c.stamp(
                    [2, 1],
                    &[
                        b"1__________1",
                        b"22________22",
                        b"122______221",
                        b".11______11.",
                    ],
                    &STEEL,
                );
            }
            let [a, b, d, e, f] = STEEL;
            c.stamp(
                [4, 1],
                &[
                    b"..3443..",
                    b".322222.",
                    b"32____21",
                    b"21____21",
                    b"18822881",
                    b".117621.",
                    b"...76...",
                    b"...76...",
                    b"...7666.",
                    b"...7655.",
                    b"...76...",
                    b"...7677.",
                    b"...6655.",
                    b"...55...",
                ],
                &[a, b, d, e, f, shadow, metal, shine, eye],
            );
        }

        _ => unreachable!(),
    }
}
