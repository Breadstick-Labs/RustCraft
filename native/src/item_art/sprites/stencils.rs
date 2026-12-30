//! Woven charges lose fine gaps when compressed to a quarter of their
//! height. Stamp each scroll with a small ink drawing of the loom motif.
use super::Sprite;
#[cfg(test)]
use super::Stack;
const INKS: [[u8; 3]; 3] = [[49, 57, 77], [136, 91, 75], [214, 159, 97]];
const CARD: [&[u8; 16]; 16] = [
    b"...00000000000..",
    b"..0688888777760.",
    b"..0734555556540.",
    b"..0443333333320.",
    b"..0378888888750.",
    b"..0478888888750.",
    b"..0478888888750.",
    b"..0478888887650.",
    b"..0478888887650.",
    b"..0478888877650.",
    b"..0478888877650.",
    b"..0477777777650.",
    b".00233333333200.",
    b".06778777776650.",
    b".02443333333210.",
    b"..000000000000..",
];

pub(super) fn draw(c: &mut Sprite, id: u16) {
    let motif = match id {
        765 => [
            b"00000000",
            b"00.00.00",
            b"0......0",
            b"00....00",
            b"00....00",
            b"0......0",
            b"00.00.00",
            b"00000000",
        ],
        766 => [
            b"1......1",
            b".00..00.",
            b".00..00.",
            b"...00...",
            b"..0000..",
            b"..0000..",
            b"..0..0..",
            b"1......1",
        ],
        767 => [
            b"000.0000",
            b"111..111",
            b".0000.00",
            b".1111.11",
            b"000.0000",
            b"111.1111",
            b".0000.00",
            b".1111.11",
        ],
        768 => [
            b"..10....",
            b".00.0..0",
            b"00...00.",
            b"....1...",
            b"..00...0",
            b".0..0.00",
            b"0....00.",
            b"........",
        ],
        769 => [
            b"...00...",
            b".010010.",
            b".000000.",
            b"000..000",
            b"000..000",
            b".000000.",
            b".010010.",
            b"...00...",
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
        771 => [
            b"..1000..",
            b".00..00.",
            b"00.0..00",
            b"0.000..0",
            b"0.0.0..0",
            b"0.000.00",
            b".0...00.",
            b"..00....",
        ],
        772 => [
            b"..0000..",
            b".00..00.",
            b"00....00",
            b"0..00..0",
            b"0..00..0",
            b"00....00",
            b".00..00.",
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
        774 => [
            b"..0000..",
            b".000000.",
            b"00000000",
            b"0..00..0",
            b"0..00..0",
            b".000000.",
            b".00.0.0.",
            b".01.0.0.",
        ],
        _ => unreachable!("loom stencil {id}"),
    };
    c.portrait(
        &CARD,
        &[
            0x301c26, 0x532723, 0x75442a, 0xa5693d, 0xc1894b, 0xe2aa60, 0xf8ca7b, 0xfadc99,
            0xfff2cb,
        ],
    );
    c.stamp([4, 4], &motif, &INKS);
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
        for row in &card.as_chunks::<16>().0[4..12] {
            for &pixel in &row[4..12] {
                dark = (dark << 1) | u64::from(pixel == [49, 57, 77, 255]);
            }
        }
        assert_ne!(dark, 0, "missing dark motif for {id}");
        assert!(silhouettes.insert(dark), "duplicate dark motif for {id}");
        assert!(cards.insert(card), "{id}");
    }
}
