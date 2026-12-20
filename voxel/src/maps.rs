//! A map stores surveyed ground. Remote or unexplored pixels remain blank.
use crate::{Block, ChunkPos, HEIGHT, WIDTH, World};
use serde::{Deserialize, Serialize};

pub const SIZE: i32 = 128;
const SCALE: i32 = 8;
pub const WINDOW: i32 = 31;

/// Shared pigment swatches for both concrete families, in wool order.
pub const CONCRETE: [[u8; 3]; 16] = [
    [228, 232, 230],
    [227, 110, 31],
    [183, 62, 171],
    [66, 163, 212],
    [236, 190, 39],
    [101, 171, 45],
    [224, 126, 157],
    [65, 72, 77],
    [150, 151, 146],
    [28, 129, 144],
    [117, 53, 161],
    [53, 66, 155],
    [111, 72, 47],
    [72, 110, 52],
    [169, 46, 37],
    [29, 30, 39],
];

/// Earthier than dyes. The uncolored clay comes last, after all wool colors.
pub const TERRACOTTA: [[u8; 3]; 17] = [
    [213, 184, 163],
    [167, 87, 40],
    [151, 84, 110],
    [115, 111, 143],
    [194, 135, 37],
    [107, 124, 54],
    [166, 81, 84],
    [62, 49, 44],
    [137, 111, 100],
    [87, 97, 99],
    [125, 75, 95],
    [79, 64, 94],
    [88, 60, 46],
    [78, 85, 44],
    [154, 65, 47],
    [45, 32, 27],
    [155, 98, 72],
];

/// Only these colors, never the underlying block ID, are visible on a held map.
pub fn ink(id: u8) -> Option<[u8; 3]> {
    Some(match id {
        0 => return None,
        128..=143 => CONCRETE[usize::from(id - 128)],
        144..=160 => TERRACOTTA[usize::from(id - 144)],
        161 => [73, 73, 82],
        162 => [0, 217, 58],
        8 | 9 => [57, 112, 167],
        10 | 11 => [208, 93, 37],
        12 | 24 | 121 => [217, 199, 140],
        45 => [153, 51, 51],
        112 | 113 => [112, 2, 0],
        17 | 18 => [49, 96, 53],
        78..=80 => [220, 232, 233],
        1 | 4 | 48 | 98 => [124, 128, 126],
        _ => [115, 148, 78],
    })
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapSheet {
    origin: [i32; 2],
    pixels: Vec<u8>,
}
impl MapSheet {
    fn new(p: [i32; 2]) -> Self {
        Self {
            origin: p.map(|v| {
                v.saturating_add(SIZE * SCALE / 2)
                    .div_euclid(SIZE * SCALE)
                    .saturating_mul(SIZE * SCALE)
                    .saturating_sub(SIZE * SCALE / 2)
            }),
            pixels: vec![0; (SIZE * SIZE) as usize],
        }
    }
    fn coord(&self, x: i32, z: i32) -> [i32; 2] {
        [
            (x - self.origin[0]).div_euclid(SCALE),
            (z - self.origin[1]).div_euclid(SCALE),
        ]
    }
    fn visit(&mut self, w: &World, at: [i32; 2]) {
        let [cx, cz] = self.coord(at[0], at[1]);
        for dz in -6..=6 {
            for dx in -6..=6 {
                if dx * dx + dz * dz > 36 {
                    continue;
                }
                let (px, pz) = (cx + dx, cz + dz);
                if !(0..SIZE).contains(&px) || !(0..SIZE).contains(&pz) {
                    continue;
                }
                let (x, z) = (
                    self.origin[0] + px * SCALE + 4,
                    self.origin[1] + pz * SCALE + 4,
                );
                let Some(col) = w.loaded(ChunkPos::at(x, z)) else {
                    continue;
                };
                let (lx, lz) = (
                    x.rem_euclid(WIDTH as i32) as usize,
                    z.rem_euclid(WIDTH as i32) as usize,
                );
                let b = (0..HEIGHT)
                    .rev()
                    .map(|y| col.get(lx, y, lz))
                    .find(|&b| b != Block::Air)
                    .unwrap_or_default();
                let b = b.wall_source().unwrap_or(b);
                let b = b.stair().map_or(b, |s| s.source());
                let b = b.slab().map_or(b, |slab| slab.source);
                self.pixels[(pz * SIZE + px) as usize] = match b.launch_id() {
                    // The low half preserves historical terrain samples.
                    35 => 128 + b.variant(),
                    id @ 0..=127 => id as u8,
                    128 | 129 | 142 | 149 => 1,
                    143 => 161,
                    144 => 162,
                    130..=132 => 24,
                    133 => 121,
                    134..=136 => 112,
                    159 => 144 + b.variant(),
                    172 => 160,
                    160 | 171 | 235 | 251..=253 => 128 + b.variant(),
                    _ => 2,
                };
            }
        }
    }
    fn view(&self, p: [i32; 2]) -> Vec<u8> {
        let [cx, cz] = self.coord(p[0], p[1]);
        let mut out = Vec::with_capacity((WINDOW * WINDOW) as usize);
        for z in cz - WINDOW / 2..=cz + WINDOW / 2 {
            for x in cx - WINDOW / 2..=cx + WINDOW / 2 {
                out.push(if (0..SIZE).contains(&x) && (0..SIZE).contains(&z) {
                    self.pixels[(z * SIZE + x) as usize]
                } else {
                    0
                });
            }
        }
        out
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Atlas {
    sheets: Vec<MapSheet>,
}
impl Atlas {
    pub fn contains(&self, id: u16) -> bool {
        id != 0 && usize::from(id) <= self.sheets.len()
    }

    /// Map zero is a freshly crafted, unbound map. All holders of a bound map share its survey.
    pub fn survey(&mut self, w: &World, id: &mut u16, p: [i32; 2]) -> Vec<u8> {
        if *id == 0 {
            if self.sheets.len() >= u16::MAX as usize {
                return vec![];
            }
            self.sheets.push(MapSheet::new(p));
            *id = self.sheets.len() as u16;
        }
        let Some(sheet) = self.sheets.get_mut(*id as usize - 1) else {
            return vec![];
        };
        sheet.visit(w, p);
        sheet.view(p)
    }
}

#[test]
fn wall_samples_match_their_materials_including_moss_and_water() {
    let mut w = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    for (i, pigment) in [45, 4, 24, 4, 4, 112, 112, 24, 4].into_iter().enumerate() {
        let dry = Block::from_item(150, i as u64).unwrap();
        let source = dry.wall_source().unwrap();
        let mut sample = |block| {
            w.set(4, 117, 4, block);
            let view = atlas.survey(&w, &mut id, [4, 4]);
            view[view.len() / 2]
        };
        let slot = sample(source);
        assert_eq!(ink(slot), ink(pigment), "{source:?}");
        assert_ne!(ink(slot), ink(2));
        assert_eq!(sample(dry), slot);
        assert_eq!(sample(dry.with_waterlogged(true)), slot);
    }
}

#[test]
fn carpets_wool_and_colored_shapes_record_the_top_color_instead_of_their_support() {
    let mut w = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    w.set(4, 116, 4, Block::Stone);
    for meta in 0..16 {
        for item in [35, 145, 146, 147, 148, 171] {
            w.set(4, 117, 4, Block::from_item(item, meta).unwrap());
            let view = atlas.survey(&w, &mut id, [4, 4]);
            let color = view[view.len() / 2];
            assert_eq!(color, 128 + meta as u8);
            assert_eq!(ink(color), Some(CONCRETE[meta as usize]));
        }
    }
}
