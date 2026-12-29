//! The common deep-rock palette fits two blocks per byte. This is an
//! in-memory optimization only. Unlisted blocks keep full state IDs, and
//! the first edit expands a section before changing it.
use super::{Block, SECTION_VOLUME};
use Block::*;

const PALETTE: [Block; 16] = [
    Deepslate,
    Air,
    Tuff,
    Bedrock,
    Lava,
    DiamondOre,
    RedstoneOre,
    LapisOre,
    GoldOre,
    IronOre,
    Stone,
    Water,
    CoalOre,
    Granite,
    Diorite,
    Andesite,
];
// New deep galleries use the same geology with the deepslate form of
// each ore. Keep old columns representable and retain a dense fallback
// when edits mix the two families in the same section.
const VEINS: [Block; 16] = [
    Deepslate,
    Air,
    Tuff,
    Bedrock,
    Lava,
    DeepslateDiamondOre,
    DeepslateRedstoneOre,
    DeepslateLapisOre,
    DeepslateGoldOre,
    DeepslateIronOre,
    Stone,
    Water,
    DeepslateCoalOre,
    Granite,
    Diorite,
    DeepslateCopperOre,
];

const fn codes(palette: [Block; 16]) -> [u8; Block::ALL.len()] {
    let mut codes = [u8::MAX; Block::ALL.len()];
    let mut i = 0;
    while i < palette.len() {
        codes[palette[i] as usize] = i as u8;
        i += 1;
    }
    codes
}
const CODE: [u8; Block::ALL.len()] = codes(PALETTE);
const VEIN_CODE: [u8; Block::ALL.len()] = codes(VEINS);

pub(super) struct Packed(pub(super) [u8; SECTION_VOLUME / 2], pub(super) bool);
impl Packed {
    pub(super) fn new(cells: &[Block; SECTION_VOLUME]) -> Option<Self> {
        Self::encode(cells, &CODE, false).or_else(|| Self::encode(cells, &VEIN_CODE, true))
    }
    fn encode(cells: &[Block; SECTION_VOLUME], code: &[u8], veins: bool) -> Option<Self> {
        let mut out = Self([0; SECTION_VOLUME / 2], veins);
        for (byte, pair) in out.0.iter_mut().zip(cells.as_chunks::<2>().0) {
            let lo = code[pair[0] as usize];
            let hi = code[pair[1] as usize];
            if (lo | hi) > 15 {
                return None;
            }
            *byte = lo | (hi << 4);
        }
        Some(out)
    }
    #[inline]
    pub(super) fn get(&self, i: usize) -> Block {
        let palette = if self.1 { &VEINS } else { &PALETTE };
        palette[((self.0[i / 2] >> ((i & 1) * 4)) & 15) as usize]
    }
}

#[test]
fn deep_ore_sections_keep_their_palette_and_expand_for_mixed_edits() {
    let mut cells = std::array::from_fn(|i| VEINS[i % 16]);
    let packed = Packed::new(&cells).unwrap();
    for (i, &cell) in cells.iter().enumerate() {
        assert_eq!(cell, packed.get(i));
    }
    cells[0] = DiamondOre;
    assert!(Packed::new(&cells).is_none());
}

#[test]
fn deep_cells_survive_packing_cloning_and_wide_edits() {
    use super::{Column, Section};
    let mut col = Column::empty_for(crate::Generator::Tall);
    for y in -64..-48 {
        for z in 0..16 {
            for x in 0..16 {
                col.set_signed(x, y, z, PALETTE[(x + z + (y + 64) as usize) % 16]);
            }
        }
    }
    let original = col.clone();
    col.compact();
    assert!(matches!(col.sections[0], Section::Deep(_)));
    let snapshot = col.clone();
    col.set_signed(15, -49, 15, SpiderSpawner);
    col.compact();
    assert!(matches!(col.sections[0], Section::Dense(..)));
    for y in -64..-48 {
        for z in 0..16 {
            let row = snapshot.map_row((y + 64) as usize, z, &CODE);
            for (x, id) in row.into_iter().enumerate() {
                let b = original.get_signed(x, y, z);
                assert_eq!(PALETTE[id as usize], b);
                assert_eq!(snapshot.get_signed(x, y, z), b);
                assert_eq!(
                    col.get_signed(x, y, z),
                    if (x, y, z) == (15, -49, 15) {
                        SpiderSpawner
                    } else {
                        b
                    }
                );
            }
        }
    }
}
