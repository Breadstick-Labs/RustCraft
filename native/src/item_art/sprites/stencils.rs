//! Reusable pattern cards. Sample the same two-sided weave as the loom.
use super::{Sprite, Stack};
use crate::textures::pennants::masks::ink;
use rustcraft_survival::stations::stencil_pattern;

pub(super) fn draw(c: &mut Sprite, id: u16) {
    let pattern = stencil_pattern(Stack::one(id)).expect("loom stencil");
    c.stamp(
        [2, 1],
        &[
            b".2222222222.",
            b"233333333332",
            b"122222222221",
            b".1333333331.",
            b".1333333331.",
            b".1333333331.",
            b".1333333331.",
            b".1333333331.",
            b".1333333331.",
            b".1333333331.",
            b".1333333331.",
            b"012222222210",
            b"122222222221",
            b".0000000000.",
        ],
        &[
            [123, 74, 44],
            [182, 115, 61],
            [224, 174, 109],
            [251, 226, 175],
        ],
    );
    for y in 0..8 {
        for x in 0..8 {
            let coverage = (0..8)
                .filter(|n| ink(pattern, (4 * y + n / 2) * 16 + 2 * x + n % 2))
                .count();
            if coverage > 0 {
                c.pixels[4 + y][4 + x] = Some(if coverage >= 4 {
                    [49, 57, 77]
                } else if coverage > 1 {
                    [136, 91, 75]
                } else {
                    [214, 159, 97]
                });
            }
        }
    }
}

#[test]
fn all_patterns_have_separate_legible_cards() {
    let sheet = super::sheet();
    let mut cards = std::collections::HashSet::new();
    for &(id, _) in rustcraft_survival::stations::STENCILS {
        let [x, y] = super::origin(Stack::one(id));
        assert!(y + 16 <= super::SPRITE_SIZE[1]);
        let card: Vec<_> = (0..256)
            .map(|i| sheet[(x + i % 16, y + i / 16)].0)
            .collect();
        assert!(card.contains(&[49, 57, 77, 255]));
        assert!(cards.insert(card), "{id}");
    }
}
