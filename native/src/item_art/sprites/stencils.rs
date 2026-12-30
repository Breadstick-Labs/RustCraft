//! Reusable pattern cards. Most motifs sample the same weave as the loom.
use super::{Sprite, Stack};
use crate::textures::pennants::masks::ink;
use rustcraft_survival::stations::stencil_pattern;

const INKS: [[u8; 3]; 3] = [[49, 57, 77], [136, 91, 75], [214, 159, 97]];

// At eight pixels the woven charge, globe and snout collapse to the same
// dark shape. Give their cards a burst, a globe grid and a pair of tusks.
fn small_motif(id: u16) -> Option<[&'static [u8; 8]; 8]> {
    Some(match id {
        766 => [
            b"...0...2",
            b"0..01.0.",
            b".00000..",
            b".00..000",
            b"000..00.",
            b"..00000.",
            b".0.10..0",
            b"2...0...",
        ],
        770 => [
            b"..0000..",
            b".0..0.0.",
            b"0..01..0",
            b"00000000",
            b"0..01..0",
            b"0..01..0",
            b".0..0.0.",
            b"..0000..",
        ],
        773 => [
            b"........",
            b".100001.",
            b"0......0",
            b"0.0..0.0",
            b"0.0..0.0",
            b".000000.",
            b".01..10.",
            b".0....0.",
        ],
        _ => return None,
    })
}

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
    if let Some(motif) = small_motif(id) {
        c.stamp([4, 4], &motif, &INKS);
        return;
    }
    for y in 0..8 {
        for x in 0..8 {
            let coverage = (0..8)
                .filter(|n| ink(pattern, (4 * y + n / 2) * 16 + 2 * x + n % 2))
                .count();
            if coverage > 0 {
                c.pixels[4 + y][4 + x] = Some(if coverage >= 4 {
                    INKS[0]
                } else if coverage > 1 {
                    INKS[1]
                } else {
                    INKS[2]
                });
            }
        }
    }
}

#[test]
fn all_patterns_have_separate_legible_cards() {
    let sheet = super::sheet();
    let mut cards = std::collections::HashSet::new();
    let mut silhouettes = std::collections::HashSet::new();
    for &(id, _) in rustcraft_survival::stations::STENCILS {
        let [x, y] = super::origin(Stack::one(id));
        assert!(y + 16 <= super::SPRITE_SIZE[1]);
        let card: Vec<_> = (0..256)
            .map(|i| sheet[(x + i % 16, y + i / 16)].0)
            .collect();
        // The motif should identify every card even if the lighter
        // shades of ink blend into the parchment at hotbar scale.
        let mut dark = 0u64;
        for row in card.chunks_exact(16).skip(4).take(8) {
            for &pixel in &row[4..12] {
                dark = (dark << 1) | u64::from(pixel == [49, 57, 77, 255]);
            }
        }
        assert_ne!(dark, 0, "missing dark motif for {id}");
        assert!(silhouettes.insert(dark), "duplicate dark motif for {id}");
        assert!(cards.insert(card), "{id}");
    }
}
