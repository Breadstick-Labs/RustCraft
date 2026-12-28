//! Original metalwork and open lattice. Wax seals a face without changing its
//! pattern. Only oxidation and a live lightning pulse change its pigment.
use super::{Look, Rgba, RgbaImage, Tile, builtin, grain, storybook};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1480;
pub(crate) const HEIGHT: u32 = COUNT.div_ceil(16) * 16 + 16;
const COUNT: u32 = 96;
type Rgb = [u8; 3];

// Recess, shadow, brushed metal, raised metal, light, glint.
const PATINA: [[u32; 6]; 4] = [
    [0x632e2a, 0x92463a, 0xb6593e, 0xd87b50, 0xf19f6c, 0xffcc92],
    [0x4f3c37, 0x735140, 0x975f44, 0xb57d5a, 0xcf9a71, 0xe4ba87],
    [0x264a48, 0x3a6456, 0x477961, 0x5c947b, 0x79ac87, 0xa3cfa2],
    [0x173d41, 0x20675f, 0x2a877b, 0x42a493, 0x60c0aa, 0x96d9b9],
];
const LIVE: [u32; 6] = [0x6c7e90, 0x99aebd, 0xbfcede, 0xdbe7ea, 0xeefbff, 0xffffff];
fn rgb(packed: u32) -> Rgb {
    let [_, r, g, b] = packed.to_be_bytes();
    [r, g, b]
}
pub(crate) fn door_inks(age: usize) -> [Rgb; 6] {
    PATINA[age].map(rgb)
}
fn metal(age: usize, value: usize) -> Rgb {
    rgb(PATINA[age][value])
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    let age = u32::from(block.variant() % 4);
    FIRST
        + match block.launch_id() {
            218 => u32::from(block.variant()),
            222 => 3,
            228 | 229 => panel_slot(block, face, age),
            226 => 32 + 4 * u32::from(face != 0) + age,
            227 => 40 + 4 * u32::from(face != 0) + age,
            219 => 4 + age,
            220 if block.variant() >= 8 => 12 + age,
            220 | 224 | 225 => 8 + age,
            221 if block.rod_powered() => 28 + u32::from(face != 0),
            221 => 16 + 4 * face.min(2) + age,
            223 => match face {
                0 => 30,
                1 => 31,
                _ => 16,
            },
            _ => unreachable!(),
        }
}
pub(crate) const fn index(tile: u32) -> Option<u32> {
    if tile >= FIRST && tile < FIRST + COUNT {
        Some(tile - FIRST)
    } else {
        None
    }
}

/// A custom pack can influence the grain without flattening a motif.
/// All inputs are from the original 256 × 384 PNG.
pub(crate) fn source(tile: u32) -> u32 {
    match index(tile).unwrap() {
        0 => 3,
        1 => 4 * 3,
        2 => 15 * 3,
        3 => 89 * 3,
        4..=7 => 42 * 3 + 1,
        8..=11 => 98 * 3,
        12..=15 => 45 * 3,
        20..=23 | 29 => 42 * 3 + 1,
        30 => 50 * 3,
        31 => 50 * 3 + 1,
        32..=35 => 101 * 3,
        36..=39 => 101 * 3 + 2,
        44..=47 | 64..=87 => 42 * 3 + 1,
        88..=95 => 42 * 3 + 2,
        _ => 42 * 3,
    }
}

pub(crate) fn pigment(b: Block) -> Rgb {
    match b {
        Block::CopperOre => [143, 126, 111],
        Block::DeepslateCopperOre => [91, 85, 86],
        Block::RawCopperBlock => [172, 99, 59],
        Block::HoneycombBlock => [217, 134, 30],
        _ if b.launch_id() == 223 => [85, 216, 138],
        _ if b.rod_powered() => rgb(LIVE[3]),
        _ => metal(usize::from(b.variant() % 4), 3),
    }
}

// Pairs of adjacent faces line up at eight-pixel boundaries, including
// the upper half of a slab and each exposed tread in a corner.
fn plate(i: u32, x: u32, y: u32) -> Rgb {
    let grain_bits = grain(0xc401, x, y);
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let brush = 2 + usize::from(!(grain_bits >> 5).is_multiple_of(5));
    let value = match i / 4 {
        1 => match (u, v) {
            (0, _) | (_, 0) => 1,
            (2, 2) => {
                if x < 8 {
                    5
                } else {
                    4
                }
            }
            (2, 3) => 0,
            (1, _) | (_, 1) if x == 1 || y == 1 => 4,
            (1, _) | (_, 1) => 2,
            _ => brush,
        },
        2 => match (x % 8, y % 8) {
            (7, _) | (_, 7) => 0,
            (0, _) | (_, 0) => 4,
            (6, _) | (_, 6) => 1,
            (1, 1) | (2, 1) => 5,
            _ => brush,
        },
        _ => match (u.min(v), u + v) {
            (0, _) => 0,
            (1, _) => {
                if x == 1 || y == 1 {
                    4
                } else {
                    2
                }
            }
            (_, 4..=6) => 1,
            (_, 7 | 10) => 0,
            (_, 8) => 5,
            (_, 9) => 3,
            (_, 11) => 4,
            (_, 12..=13) => 1,
            _ => brush,
        },
    };
    let age = match (i % 4, grain(0x701, x / 2, y / 2) % 11) {
        (1, 0..=2) => 2,
        (2, 0) => 1,
        (2, 1..=2) => 3,
        (age, _) => age,
    };
    metal(age as usize, value)
}

// Broken copper veins, with flecks of green along the fracture. The same
// outcrop carries across both rocks. Gaps expose the host underneath.
const VEIN: Tile = Tile {
    colors: &[
        0x884838, 0xad5d40, 0xd77952, 0xf29967, 0xffc28e, 0x356456, 0x478c75, 0x68b58e, 0x94d2aa,
    ],
    rows: &[
        b".....61.........",
        b"..6.............",
        b"..6321....76....",
        b"...210...8432...",
        b".........521....",
        b"..............23",
        b"1.....32.......6",
        b".....4215.......",
        b"..6..165........",
        b".872......3.....",
        b".51......7321...",
        b"..........10....",
        b".............76.",
        b"....4........65.",
        b"....32..76......",
        b".....27.........",
    ],
};

// Overlapping flakes of slate. Broken bedding planes run along the
// grain and end at lighter split faces.
const SLATE: Tile = Tile {
    colors: &[
        0x28292d, 0x333439, 0x404146, 0x494a50, 0x55565b, 0x606166, 0x707174,
    ],
    rows: &[
        b"3443321123444433",
        b"2211045433322222",
        b"4355443221100123",
        b"3342222103456543",
        b"1221103454433332",
        b"0013443322322211",
        b"6543311110234445",
        b"4332105443222344",
        b"2212454343210022",
        b"3422332232104554",
        b"2201122113433332",
        b"1045654433222121",
        b"3334423211101344",
        b"4332211235544323",
        b"3211034333322122",
        b"1055443221111011",
    ],
};

// Larger pieces of native copper interlock across the edges. Pockets of
// verdigris follow the cracks between ochre shadows and salmon facets.
const RAW_COPPER: Tile = Tile {
    colors: &[
        0x663b30, 0x824632, 0xa5553b, 0xbf6748, 0xd5805e, 0xe99a74, 0xffbc90, 0x395e49, 0x518865,
        0x79bb8e,
    ],
    rows: &[
        b"2321078454311344",
        b"1120787433107982",
        b"8701332212038879",
        b"7732453212344228",
        b"2344653278345433",
        b"2443432178346432",
        b"3322107721234322",
        b"3112873443201234",
        b"2107934653217823",
        b"2877833442189701",
        b"3432102321077234",
        b"5643277123453234",
        b"3432898712544123",
        b"1221783442333101",
        b"0344212354121787",
        b"3453210333112872",
    ],
};

fn mineral(i: u32, x: u32, y: u32) -> Rgb {
    if i == 2 {
        return RAW_COPPER.solid(x, y);
    }
    VEIN.sample(x, y).unwrap_or_else(|| {
        let host = if i == 0 {
            let [r, g, b, _] = super::geology::pixel(1, 0, x, y);
            [r, g, b]
        } else {
            SLATE.solid(x, y)
        };
        // A sliver of shadow above the exposed metal seats it in the rock.
        if VEIN.sample(x, (y + 1) % 16).is_some() {
            host.map(|c| c.saturating_sub(21))
        } else {
            host
        }
    })
}

fn wax(x: u32, y: u32) -> Rgb {
    let u = (x + 4 * (y / 8)) % 8;
    let v = y % 8;
    rgb(match (u, v, u.min(7 - u) + v.min(7 - v)) {
        (_, _, 0..=1) => 0x914418,
        (_, 0, _) | (0, _, _) => 0xf4a925,
        (7, _, _) | (_, 7, _) => 0xa35310,
        (_, _, 2) => 0xffcd43,
        (2..=4, 1, _) | (1, 2, _) => 0xffec79,
        (_, 6, _) | (6, _, _) => 0xc76b0c,
        _ => 0xe88b0e,
    })
}

fn finish(i: u32, x: u32, y: u32) -> Rgb {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let n = grain(0xd801, x, y);
    let value = match i {
        16..=19 | 28 => {
            if x == 7 || y == 7 {
                4
            } else if x == 8 || y == 8 {
                2
            } else {
                3
            }
        }
        20..=23 | 29 => match u.min(v) {
            7 => 0,
            6 if x < 7 || y < 7 => 5,
            6 => 3,
            _ => 2,
        },
        _ => {
            if u == 6 || v == 6 {
                4
            } else {
                2
            }
        }
    };
    match i {
        0..=2 => mineral(i, x, y),
        3 => wax(x, y),
        4..=15 => plate(i, x, y),
        16..=27 => metal((i % 4) as usize, value),
        28 | 29 => rgb(LIVE[value]),
        30 => rgb([0x674020, 0x865030, 0xa87240, 0xc89058][(x as usize + n as usize / 13 % 2) % 4]),
        31 => rgb([0x20b472, 0x4bd483, 0x88f9a9, 0xd6ffcf][(n % 4) as usize]),
        _ => unreachable!(),
    }
}

// Narrow cuts use the same oxidized edge color as their visible post.
// Keep holes unpainted even when the base pack supplies an opaque tile.
fn lattice(i: u32, x: u32, y: u32) -> Option<Rgb> {
    let stage = (i % 4) as usize;
    let variation = grain(0xb130, x, y) % 13;
    let value = match i {
        32..=35 => {
            // Three rolled uprights. Adjacent panels share the outer tie.
            let post = matches!(x, 2 | 3 | 7 | 8 | 12 | 13);
            let tie = (x <= 3 || x >= 12) && matches!(y, 7 | 8)
                || (2..=8).contains(&x) && matches!(y, 2 | 3)
                || (7..=13).contains(&x) && matches!(y, 12 | 13);
            if post {
                match (x % 5, variation) {
                    (2, 0) => 5,
                    (2, 1..=3) => 3,
                    (2, _) => 4,
                    (_, 0..=2) => 1,
                    (_, _) => 2,
                }
            } else if tie {
                if matches!(x, 4 | 6 | 9 | 11) {
                    1
                } else if matches!(y, 2 | 7 | 12) {
                    3
                } else {
                    2
                }
            } else {
                return None;
            }
        }
        36..=39 => {
            if !matches!(x, 7 | 8) && !matches!(y, 7 | 8) {
                return None;
            }
            if x == 7 || y == 7 {
                if variation < 2 { 5 } else { 4 }
            } else if variation < 4 {
                1
            } else {
                2
            }
        }
        _ => {
            // Opposed diagonals leave open diamonds. The perimeter closes
            // cleanly on both sides of every corner, including the lid.
            let cap = i >= 44;
            let edge = x == 0 || x == 15 || y == 0 || y == 15;
            let (a, b) = ((x + y + 1) % 8, (x + 16 - y) % 8);
            let rim = (x == 1 || x == 14) && (y == 1 || y == 14);
            if rim {
                if cap { 5 } else { 4 }
            } else if edge {
                if x == 0 || y == 0 {
                    3 + usize::from(cap)
                } else {
                    1
                }
            }
            // A one-pixel raised lip alone disappears at 16-pixel slot scale.
            // The dark inside edge keeps the border closed on both axes.
            else if x == 1 || x == 14 || y == 1 || y == 14 {
                if x == 14 || y == 14 {
                    2 + usize::from(cap)
                } else {
                    1
                }
            } else if a < 2 && b < 2 {
                if variation < 4 { 5 } else { 3 }
            } else if a == 0 || b == 0 {
                if variation < 3 { 3 } else { 4 }
            } else if a == 1 || b == 1 {
                if cap { 2 } else { 1 }
            } else {
                return None;
            }
        }
    };
    Some(metal(stage, value))
}

// The hinge stays on the same physical edge when the leaf moves.
// Wax and power have no texture of their own.
fn panel_slot(b: Block, face: u32, age: u32) -> u32 {
    let pose = b.copper_fixture().unwrap();
    if !pose.hatch {
        if face == 2 {
            return 88 + age;
        }
        let [x, _, z] = b.fixture_side().unwrap();
        let mirror = if pose.open {
            x > 0 || z > 0
        } else {
            (x < 0 || z > 0) == pose.right
        };
        return 48 + age + 4 * u32::from(pose.upper || face == 1) + 8 * u32::from(mirror);
    }
    let turn = u32::from(pose.turn);
    let transform = if pose.open {
        if face == 2 {
            return 92 + age;
        }
        match (turn >= 2, !pose.upper) {
            (false, false) => 0,
            (true, true) => 2,
            (true, false) => 4,
            (false, true) => 5,
        }
    } else {
        if face == 0 {
            return 92 + age;
        }
        turn
    };
    64 + transform * 4 + age
}

// Convert world UVs before sampling grain. Light, latch and texture edits
// follow each rotation on either side of the pierced panel.
fn panel_local(i: u32, x: u32, y: u32) -> (u32, u32) {
    match i {
        56..=63 | 80..=83 => (15 - x, y),
        68..=71 => (y, 15 - x),
        72..=75 => (15 - x, 15 - y),
        76..=79 => (15 - y, x),
        84..=87 => (x, 15 - y),
        _ => (x, y),
    }
}

fn panel(i: u32, x: u32, y: u32) -> Option<Rgb> {
    let age = (i % 4) as usize;
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let burnish = 2 + usize::from(grain(0x93a1, x, y) & 3 != 0);
    let shine = if x < 8 || y < 8 { 4 } else { 1 };
    let value = if i >= 88 {
        // Solid rims must also cover the cut ends of a folded hatch.
        if (if i < 92 { x } else { y }).is_multiple_of(5) {
            1
        } else if (if i < 92 { y } else { x }) % 4 == 1 {
            4
        } else {
            burnish
        }
    } else if i >= 64 {
        // Two hinge straps along the mounted edge, a small lip opposite.
        if y <= 2 && matches!(x, 3 | 4 | 11 | 12) {
            if y == 1 { 5 } else { 1 }
        } else if y >= 14 && (6..=9).contains(&x) {
            if y == 14 { 1 } else { 4 }
        } else if u.min(v) == 0 {
            shine
        } else if u.min(v) == 1 {
            burnish
        } else if u.min(v) == 2 {
            if x > 12 || y > 12 { 4 } else { 1 }
        } else if u == 7 && v == 7 {
            if x == y { 5 } else { 3 }
        } else if u.abs_diff(v) <= 1 {
            if x > y { 3 } else { 4 }
        } else {
            return None;
        }
    } else {
        let upper = (i / 4) % 2 == 1;
        // A long recessed panel below the X brace, and a knurled
        // round pull on the free edge just below the middle rail.
        if !upper && (11..=13).contains(&x) && (1..=3).contains(&y) {
            if x == 12 && y == 1 {
                5
            } else if x == 12 && y == 2 {
                3
            } else {
                0
            }
        } else if x < 3 && v == 4 && (y < 8) == upper {
            if x == 1 { 5 } else { 0 }
        } else if u == 0 || v == 0 && (y < 8) == upper {
            shine
        } else if u < 2 || v < 2 {
            burnish
        } else if upper {
            if u == 2 || v == 2 {
                1
            } else if u == v {
                4
            } else if u == v + 1 {
                2
            } else {
                return None;
            }
        } else if u == 2 || v == 2 {
            if x > 12 || y > 12 { 4 } else { 1 }
        } else if u == 3 || v == 3 {
            if x == 3 || y == 3 { 4 } else { 1 }
        } else {
            burnish
        }
    };
    Some(metal(age, value))
}

// The world atlas leaves one transparent row between profiles and lattice.
// Inventory crops use contiguous logical indices and skip this padding.
pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    paint(pack, HEIGHT, 16)
}

// The terrain layout leaves a row for the apiary between the panels.
pub(super) fn atlas_slot(tile: u32) -> Option<u32> {
    index(tile).map(|slot| if slot < 32 { slot } else { slot + 16 })
}

#[cfg(test)]
pub(crate) fn inventory_sheet(pack: &RgbaImage) -> RgbaImage {
    paint(pack, COUNT, 0)
}

fn paint(pack: &RgbaImage, height: u32, gap: u32) -> RgbaImage {
    let mut row = RgbaImage::new(256, height);
    let mut looks = [None; 384];
    for i in 0..COUNT {
        let tile = source(FIRST + i);
        let (id, face) = (tile / 3, tile % 3);
        let look = *looks[tile as usize].get_or_insert_with(|| builtin(pack, id, face));
        for y in 0..16 {
            for x in 0..16 {
                let (u, v) = panel_local(i, x, y);
                let ink = match i {
                    0..=31 => Some(finish(i, u, v)),
                    32..=47 => lattice(i, u, v),
                    _ => panel(i, u, v),
                };
                let Some([r, g, b]) = ink else { continue };
                let color = [r, g, b, 255];
                let sample = match look {
                    Some(Look::Classic) => color,
                    Some(Look::Storybook) => storybook::pixel(id, face, u, v, color),
                    None => {
                        let [rr, gg, bb, a] = pack[(tile % 16 * 16 + u, tile / 16 * 16 + v)].0;
                        let mix = |base: u8, tint: u8| {
                            (i32::from(base)
                                + (i32::from(tint) - i32::from(base)) * i32::from(a) / (7 * 255))
                                as u8
                        };
                        [mix(r, rr), mix(g, gg), mix(b, bb), 255]
                    }
                };
                let offset = if i >= 32 { gap } else { 0 };
                row[(i % 16 * 16 + x, i / 16 * 16 + y + offset)] = Rgba(sample);
            }
        }
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_tile, source_tile, tile_index};
    use std::collections::BTreeSet;

    fn pixels(art: &RgbaImage, i: u32) -> Vec<[u8; 4]> {
        (0..256)
            .map(|j| art[(i % 16 * 16 + j % 16, i / 16 * 16 + j / 16)].0)
            .collect()
    }

    #[test]
    fn copper_ores_share_inclusions_but_keep_their_hosts() {
        let mut inclusions = 0;
        let mut green = 0;
        for y in 0..16 {
            for x in 0..16 {
                let stone = finish(0, x, y);
                let slate = finish(1, x, y);
                if stone == slate {
                    inclusions += 1;
                    green += usize::from(stone[1] > stone[0]);
                } else {
                    assert!(stone[0] > slate[0], "host at {x},{y}");
                }
            }
        }
        assert!((40..=80).contains(&inclusions));
        assert!((inclusions / 4..inclusions / 2).contains(&green));
    }

    #[test]
    fn raw_copper_breaks_up_half_tile_repetition() {
        // Compare broad color families so grain cannot disguise a repeated stamp.
        let facet = |x, y| {
            let [r, g, _] = finish(2, x, y);
            (g > r, r / 64)
        };
        for (dx, dy) in [(8, 0), (0, 8), (8, 8)] {
            let changed = (0..256)
                .filter(|j| facet(j % 16, j / 16) != facet((j % 16 + dx) % 16, (j / 16 + dy) % 16))
                .count();
            assert!(changed > 96, "repeat at {dx},{dy}");
        }
    }

    #[test]
    fn copper_runtime_faces_are_exclusive_sealed_in_pairs_and_scoped_to_pack_edits() {
        let mut used = BTreeSet::new();
        for &b in Block::ALL {
            for f in 0..3 {
                let t = tile_index(face_tile(b, f));
                if !b.is_copper_addition() {
                    assert_eq!(index(t), None, "{b:?}");
                    continue;
                }
                let slot = index(t).unwrap();
                used.insert(slot);
                assert_eq!(source_tile(b, f), source(t));
                assert_eq!(selector(b, f), t);
                if let Some(mut p) = b.patina() {
                    p.waxed = !p.waxed;
                    let other = b.with_patina(p).unwrap();
                    assert_eq!(face_tile(b, f), face_tile(other, f));
                    assert_eq!(pigment(b), pigment(other));
                }
                if b.is_waterlogged() {
                    assert_eq!(face_tile(b, f), face_tile(b.with_waterlogged(false), f));
                }
                if matches!(b.launch_id(), 224 | 225) {
                    let source = Block::from_item(220, b.variant().into()).unwrap();
                    assert_eq!(face_tile(b, f), face_tile(source, f));
                }
            }
        }
        assert_eq!(used, (0..COUNT).collect());
        let mut rows = BTreeSet::new();
        let dark = RgbaImage::from_pixel(256, 384, Rgba([12, 12, 12, 255]));
        let bright = RgbaImage::from_pixel(256, 384, Rgba([243, 243, 243, 255]));
        for pack in [
            Look::Classic.terrain(),
            Look::Storybook.terrain(),
            dark,
            bright,
        ] {
            let row = inventory_sheet(&pack);
            assert_eq!(row.dimensions(), (256, 96));
            let world = sheet(&pack);
            assert_eq!(world.dimensions(), (256, 112));
            for (x, y, pixel) in world.enumerate_pixels() {
                match y {
                    0..32 => assert_eq!(*pixel, row[(x, y)]),
                    32..48 => assert_eq!(pixel.0, [0; 4]),
                    _ => assert_eq!(*pixel, row[(x, y - 16)]),
                }
            }
            assert!(row.pixels().take(256 * 32).all(|px| px[3] == 255));
            for n in 32..48 {
                let painted = pixels(&row, n).into_iter().filter(|p| p[3] == 255).count();
                assert!((48..=215).contains(&painted), "{n} {painted}");
            }
            let unique = (0..COUNT).map(|t| pixels(&row, t)).collect::<BTreeSet<_>>();
            assert_eq!(unique.len(), COUNT as usize);
            assert!(rows.insert(row.into_raw()));
        }
        let mut pack = Look::Classic.terrain();
        let first = inventory_sheet(&pack);
        let t = source(FIRST + 11);
        let cell = (t % 16 * 16 + 7, t / 16 * 16 + 8);
        pack[cell] = Rgba([247, 222, 11, 255]);
        let edited = inventory_sheet(&pack);
        for slot in 0..COUNT {
            let before = pixels(&first, slot);
            let after = pixels(&edited, slot);
            if source(FIRST + slot) == t {
                assert_ne!(before[8 * 16 + 7], after[8 * 16 + 7]);
            } else {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn copper_relief_stays_legible_at_the_half_block_crop_and_through_a_pulse() {
        for style in Look::ALL {
            let row = inventory_sheet(&style.terrain());
            let sum = |slot: u32, x: u32, y: u32| {
                row[(slot % 16 * 16 + x, slot / 16 * 16 + y)].0[..3]
                    .iter()
                    .map(|&v| u32::from(v))
                    .sum::<u32>()
            };
            for age in 0..4 {
                for y in [4, 12] {
                    assert!(sum(8 + age, 8, y) > sum(8 + age, 7, y));
                }
                for x in [4, 12] {
                    assert!(sum(8 + age, x, 8) > sum(8 + age, x, 7));
                }
                assert!(sum(20 + age, 6, 7) > sum(20 + age, 7, 7));
                assert!(sum(29, 7, 7) > sum(20 + age, 7, 7));
                assert!(sum(28, 7, 10) > sum(16 + age, 7, 10));
            }
            for slot in [4, 8, 12] {
                let mut total = [[0i32; 3]; 4];
                for (age, tone) in total.iter_mut().enumerate() {
                    for p in pixels(&row, slot + age as u32) {
                        for j in 0..3 {
                            tone[j] += i32::from(p[j]);
                        }
                    }
                }
                let hue = total.map(|[r, g, _]| r - g);
                assert!(hue.windows(2).all(|pair| pair[0] > pair[1]), "{hue:?}");
                assert!(hue[0] > 0 && hue[3] < 0);
            }
        }
    }
}

#[test]
fn copper_lattice_uses_the_same_holes_on_every_pack_and_keeps_the_old_selectors() {
    use crate::terrain::{face_tile, tile_index};
    for b in Block::ALL
        .iter()
        .copied()
        .filter(|b| b.is_copper_addition())
    {
        let id = b.launch_id();
        let grade = u32::from(b.variant() % 4);
        for side in 0..3 {
            let tile = tile_index(face_tile(b, side));
            match id {
                226 => assert_eq!(tile, 1512 + grade + 4 * u32::from(side != 0)),
                227 => assert_eq!(tile, 1520 + grade + 4 * u32::from(side != 0)),
                228 => assert!((1528..1544).contains(&tile) || tile == 1568 + grade),
                229 => assert!((1544..1568).contains(&tile) || tile == 1572 + grade),
                _ => assert!((1480..1512).contains(&tile)),
            }
        }
    }
    let mut masks: Vec<Vec<bool>> = Vec::new();
    let mut variants: Vec<[u8; 4]> = Vec::new();
    for pack in [
        Look::Classic.terrain(),
        Look::Storybook.terrain(),
        RgbaImage::from_pixel(256, 384, Rgba([255, 255, 255, 255])),
        RgbaImage::from_pixel(256, 384, Rgba([0, 0, 0, 255])),
        RgbaImage::from_pixel(256, 384, Rgba([255, 0, 255, 0])),
    ] {
        let sheet = inventory_sheet(&pack);
        for group in 0u32..4 {
            let mut samples = std::collections::BTreeSet::new();
            for stage in 0u32..4 {
                let px = |x: u32, y: u32| sheet[((group * 4 + stage) * 16 + x, 32 + y)].0;
                let mask = (0..256)
                    .map(|n| {
                        let rgba = px(n % 16, n / 16);
                        assert!(matches!(rgba[3], 0 | 255));
                        if rgba[3] == 0 {
                            assert_eq!(rgba, [0; 4]);
                        }
                        rgba[3] == 255
                    })
                    .collect::<Vec<_>>();
                if masks.len() == group as usize {
                    masks.push(mask.clone());
                }
                assert_eq!(mask, masks[group as usize]);
                let rgb = px(7, 0);
                assert_eq!(rgb[3], 255);
                assert!(samples.insert(rgb));
                variants.push(rgb);
                if group == 0 {
                    for x in [2, 3, 7, 8, 12, 13] {
                        assert!((0..16).all(|y| px(x, y)[3] == 255));
                    }
                    for (x, y) in [(1, 7), (5, 2), (10, 13), (14, 8)] {
                        assert_eq!(px(x, y)[3], 255);
                    }
                    for (x, y) in [(0, 0), (5, 7), (10, 3), (15, 15)] {
                        assert_eq!(px(x, y)[3], 0);
                    }
                } else if group == 1 {
                    for v in [7, 8] {
                        for p in 0..16 {
                            assert_eq!((px(v, p)[3], px(p, v)[3]), (255, 255));
                        }
                    }
                } else {
                    for p in 0..16 {
                        for (x, y) in [
                            (p, 0),
                            (p, 1),
                            (p, 14),
                            (p, 15),
                            (0, p),
                            (1, p),
                            (14, p),
                            (15, p),
                        ] {
                            assert_eq!(px(x, y)[3], 255);
                        }
                    }
                    assert!(mask.iter().filter(|&&solid| !solid).count() > 72);
                }
            }
        }
    }
    // The supplied pack changes the grain, but cannot fill a hole.
    for tile in 0..16 {
        assert_ne!(variants[32 + tile], variants[48 + tile]);
    }
}
