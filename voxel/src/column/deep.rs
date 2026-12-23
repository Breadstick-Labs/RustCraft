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
const CODE: [u8; Block::ALL.len()] = {
    let mut codes = [u8::MAX; Block::ALL.len()];
    let mut i = 0;
    while i < PALETTE.len() {
        codes[PALETTE[i] as usize] = i as u8;
        i += 1;
    }
    codes
};

pub(super) struct Packed([u8; SECTION_VOLUME / 2]);
impl Packed {
    pub(super) fn new(cells: &[Block; SECTION_VOLUME]) -> Option<Self> {
        let mut out = Self([0; SECTION_VOLUME / 2]);
        for (byte, pair) in out.0.iter_mut().zip(cells.as_chunks::<2>().0) {
            let lo = CODE[pair[0] as usize];
            let hi = CODE[pair[1] as usize];
            if (lo | hi) > 15 {
                return None;
            }
            *byte = lo | (hi << 4);
        }
        Some(out)
    }
    #[inline]
    pub(super) fn get(&self, i: usize) -> Block {
        PALETTE[((self.0[i / 2] >> ((i & 1) * 4)) & 15) as usize]
    }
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
    assert!(matches!(col.sections[0], Section::Dense(_)));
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
