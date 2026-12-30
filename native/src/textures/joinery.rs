//! One row per species, from the same table as portable stacks. These
//! generated rows follow the editable pack and the other runtime sheets.
//! Faces of a door share one physical latch, including after a swing.
use super::{Rgba, RgbaImage, grain, timber};
use rustcraft_voxel::{Block, wood};

// A hanging panel can reflect either axis independently. Cache the four
// extra faces per species (two reflections of each side) after the foliage.
// Twenty-seven leaf masks and thirteen compact end-grain cuts fill the
// space between the cane and the reflected hatch faces.
const CAPS: u32 = LEAVES + 27;
const REFLECTED: u32 = CAPS + wood::ALL.len() as u32;
const _: () = assert!(REFLECTED.is_multiple_of(2) && FIRST + HEIGHT == 1344);
const IRON: u32 = REFLECTED + 4 * wood::ALL.len() as u32;
const SLOTS: u32 = IRON + 2;
pub(crate) const HEIGHT: u32 = SLOTS.div_ceil(16) * 16;
const FIRST: u32 = 1024;
pub(crate) const TILES: std::ops::Range<u32> = FIRST..FIRST + SLOTS;
const CANE: u32 = 208;
const LEAVES: u32 = 224;
const _: () = assert!(wood::ALL.len() * 16 == CANE as usize);
type Rgb = [u8; 3];

pub(crate) fn index(tile: u32) -> Option<u32> {
    TILES.contains(&tile).then(|| tile - FIRST)
}

pub(crate) fn selector(b: Block, face: u32) -> Option<u32> {
    let offset = match b.launch_id() {
        64 | 71 => {
            let [x, _, z] = b.fixture_side()?;
            let mirror = if b.is_open_door() {
                x > 0 || z > 0
            } else {
                (x < 0 || z > 0) != b.left_hinge()
            };
            let upper = b.is_upper_door() || face == 1;
            if b.launch_id() == 71 {
                return (mirror && face != 2).then_some(FIRST + IRON + u32::from(upper));
            }
            if face == 2 {
                2
            } else {
                u32::from(upper) + u32::from(mirror) * 3
            }
        }
        96 => {
            let [x, _, z] = b.fixture_side()?;
            let turn = match (x, z) {
                (1, _) => 1,
                (_, 1) => 2,
                (-1, _) => 3,
                _ => 0,
            };
            if b.is_open_trapdoor() {
                if face == 2 {
                    13
                } else {
                    // In world UVs the axis along the hinge never changes.
                    // Distance away from it now runs vertically.
                    let reverse_u = turn >= 2;
                    let reverse_v = !b.is_upper_hatch();
                    if reverse_u != reverse_v {
                        let pair = 4 * u32::from(b.variant()) + 2 * face;
                        return Some(FIRST + REFLECTED + pair + u32::from(reverse_v));
                    }
                    5 + 4 * face + 2 * u32::from(reverse_u)
                }
            } else if face == 0 {
                13
            } else {
                5 + turn + 4 * (face - 1)
            }
        }
        85 if face == 1 => return Some(FIRST + CAPS + u32::from(b.variant())),
        85 => 14,
        107 => 15,
        5 if b == Block::BambooPlanks => return Some(FIRST + CANE),
        205 => return Some(FIRST + CANE + 1),
        204 => {
            let grain = match face {
                1 | 2 => face,
                0 if b.timber_axis() != Some(1) => 3,
                _ => 0,
            };
            return Some(FIRST + CANE + 2 + 4 * u32::from(b.variant()) + grain);
        }
        203 => {
            return Some(
                FIRST
                    + CANE
                    + match b.stalk() {
                        None => 14,
                        Some((thick, _, _)) => 10 + 2 * u32::from(thick) + u32::from(face != 0),
                    },
            );
        }
        _ => return None,
    };
    let species = u32::from(b.variant());
    // The two rail slots are normally taken from fitted stock, even
    // for oak. Its editable side, top and underside stay independent.
    if species == 0 && (offset <= 2 || offset >= 14 && face != 0) {
        return None;
    }
    Some(FIRST + species * 16 + offset)
}

pub(crate) fn leaves(stage: u8, center: u8) -> u32 {
    debug_assert!((1..=3).contains(&stage) && (4..=12).contains(&center));
    FIRST + LEAVES + 9 * u32::from(stage - 1) + u32::from(center - 4)
}

fn unreflected(index: u32) -> u32 {
    if !(REFLECTED..IRON).contains(&index) {
        return index;
    }
    let pair = index - REFLECTED;
    16 * (pair / 4) + 5 + 4 * (pair / 2 % 2)
}

pub(crate) fn source(tile: u32) -> u32 {
    let index = unreflected(tile - FIRST);
    if index >= IRON {
        return 71 * 3 + (index - IRON);
    }
    if (CAPS..REFLECTED).contains(&index) {
        return 85 * 3 + 1;
    }
    if index >= CANE {
        return match index - CANE {
            0 | 1 => 5 * 3,
            i @ 2..=9 => 17 * 3 + ((i - 2) % 4) % 3,
            _ => 83 * 3,
        };
    }
    match index % 16 {
        i @ 0..=4 => 64 * 3 + i % 3,
        5..=8 => 96 * 3 + 1,
        9..=12 => 96 * 3 + 2,
        13 => 96 * 3,
        14 => 85 * 3,
        _ => 107 * 3,
    }
}

fn boards(species: u32) -> Rgb {
    if species == 12 {
        [213, 179, 88]
    } else {
        timber::WOOD[species as usize][2]
    }
}
pub(crate) fn pigment(b: Block) -> [f32; 3] {
    let rgb = match b.launch_id() {
        203 => [94, 153, 58],
        204 if b.variant() == 0 => [141, 158, 69],
        204 | 205 => boards(12),
        _ => boards(u32::from(b.variant())),
    };
    rgb.map(|v| f32::from(v) / 255.)
}

/// Standing signs have bark or stem posts. Bamboo uses the yellow culm
/// and the original oak model retains its warm brown support.
pub(crate) fn sign_post(kind: &wood::Kind) -> [f32; 3] {
    match kind.origin {
        Block::Log => [0.41, 0.26, 0.15],
        Block::BambooBlock => pigment(kind.planks),
        origin => timber::pigment(origin),
    }
}

fn shade(rgb: Rgb, delta: i32) -> Rgb {
    rgb.map(|v| (i32::from(v) + delta).clamp(0, 255) as u8)
}
fn opaque([r, g, b]: Rgb) -> [u8; 4] {
    [r, g, b, 255]
}

// Keep every bar joined to its frame. Apertures differ between a tall
// panel and a matching hatch, even when both use the same timber.
fn opening(species: u32, hatch: bool, x: u32, y: u32) -> bool {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if u < 3 || v < 3 {
        return false;
    }
    match species {
        0 => u < 7 && v < 7,
        3 if hatch => u != 6 && v != 7 && u + v >= 8,
        3 => u + v >= 9 && u < 7,
        4 => u != 6 && u != 5,
        6 => hatch && u >= 5 && v >= 5,
        7 if hatch => !matches!(u, 3 | 6) && !matches!(v, 3 | 6),
        7 => (u >= 5 && v >= 5 && u != 6 && v != 6) || (u == 3 && v == 7) || (v == 3 && u == 7),
        9 => u + v >= if hatch { 11 } else { 10 },
        10 => hatch && matches!(v, 4 | 5),
        11 => hatch && (u == 7 || (u <= 4 && v != 6)),
        12 => {
            (u >= 6 && v >= 6)
                || ((u == 3 && !matches!(v, 5 | 6)) || (v == 3 && !matches!(u, 5 | 6)))
        }
        _ => false,
    }
}

// Assign a different frame, mortise or binding to each silhouette.
// x=0 is always the hinge in these unrotated coordinates.
pub(crate) fn panel(species: u32, upper: bool, hatch: bool, x: u32, y: u32) -> [u8; 4] {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let wood = boards(species);
    let n = (grain(species + 70, x, y / 3) % 15) as i32 - 7;
    let brass = match species {
        10 | 11 => [156, 223, 201],
        7 | 8 | 2 => [98, 59, 52],
        _ => [239, 188, 80],
    };
    if !hatch && !upper && (12..=13).contains(&x) && (1..=3).contains(&y) {
        return opaque(if y == 3 {
            [63, 46, 38]
        } else {
            shade(brass, if x == 12 { 20 } else { -18 })
        });
    }
    if (!hatch && x < 3 && v == 4 && (y < 8) == upper)
        || (hatch && y <= 2 && matches!(x, 3 | 4 | 11 | 12))
    {
        return opaque(if u == 1 { brass } else { [62, 53, 51] });
    }
    if (upper || hatch || species == 4) && opening(species, hatch, x, y) {
        return [0; 4];
    }
    if species == 2 && upper && u >= 3 && v >= 3 {
        let inset = if u == 3 || v == 3 { -24 } else { 0 };
        return opaque(shade([235, 228, 214], inset + n / 2));
    }
    if species == 8 && !hatch && (3..=4).contains(&v) && (y < 8) == upper {
        let pins = matches!(u, 3 | 4);
        return opaque(if pins { [138, 137, 128] } else { [70, 69, 72] });
    }
    // A continuous inlay crosses the seam between the two installed halves.
    if !hatch && species == 11 {
        let dx = (2 * x).abs_diff(15);
        let dy = (2 * (y + 16 * u32::from(!upper))).abs_diff(31);
        let radius2 = dx * dx + dy * dy;
        let relief = match radius2 {
            0..=10 => Some([84, 214, 180]),
            11..=44 => Some([12, 46, 56]),
            45..=80 => Some(if upper {
                [66, 181, 155]
            } else {
                [24, 131, 132]
            }),
            81..=120 => Some([17, 56, 67]),
            _ => None,
        };
        if let Some(tone) = relief {
            return opaque(shade(tone, n));
        }
    }
    if !hatch && species == 10 && v == 6 && (y < 8) == upper {
        return opaque(if u == 2 {
            [186, 118, 130]
        } else {
            [59, 24, 45]
        });
    }

    let relief = if u == 0 || v == 0 && (hatch || (y < 8) == upper) {
        if x == 0 || y == 0 { 13 } else { -35 }
    } else if u == 2 || v == 2 && (hatch || (y < 8) == upper) {
        -34
    } else if u < 2 || v < 2 && (hatch || (y < 8) == upper) {
        12
    } else {
        match species {
            1 | 3 | 4 if v == 4 && u > 1 => return opaque([89, 73, 64]),
            5 if u == 7 || (hatch && v == 7) => -32,
            5 | 8 if u == 4 || v == 4 => 12,
            6 if (8..=9).contains(&(u + v)) => 22,
            9 if !upper && x.abs_diff(8) == y / 2 => -31,
            11 if u + v == 9 || u + v == 10 => -24,
            10 | 11 if (x + 2 * (y / 3)).is_multiple_of(7) => 22,
            7 if !upper && u + v == 10 => 23,
            12 if v == 4 => -35,
            _ => [9, -10, -15, -26][(x % 4) as usize],
        }
    };
    opaque(shade(wood, n + relief))
}

// The four center columns land on the post and the long horizontal
// figures on the rails. A narrow shadow follows each mortise. Keep the
// ends of the hinged leaves as a separate cut with a central brass pin.
fn rail(kind: u32, gate: bool, x: u32, y: u32) -> [u8; 4] {
    let post = if gate {
        !(2..14).contains(&x)
    } else {
        (6..10).contains(&x)
    };
    if gate && (7..=8).contains(&x) && (3..=4).contains(&y) {
        return opaque(match (x, y) {
            (7, 3) => [239, 193, 94],
            (8, 3) => [158, 109, 47],
            _ => [78, 53, 35],
        });
    }
    let stock = if post {
        let bark = timber::log(kind, 3, x, y);
        let mid = boards(kind);
        std::array::from_fn(|i| ((2 * u16::from(bark[i]) + u16::from(mid[i])) / 3) as u8)
    } else {
        // The visible three-texel faces sit at y=2..4 and 9..11.
        let v = match y {
            2..=4 => y - 2,
            9..=11 => y - 1,
            _ => y,
        };
        timber::plank(kind, x, v)
    };
    let detail = match (post, y) {
        (true, 3 | 10) if kind == 12 => -34,
        (true, 4 | 11) if kind == 12 => 22,
        (true, 0) => 13,
        (true, 5 | 12) => -18,
        (true, 2 | 9) if x % 2 == 0 => -7,
        (true, _) if matches!(x, 0 | 6 | 14) => 11,
        (true, _) if matches!(x, 1 | 9 | 15) => -9,
        (false, 4 | 11) => -17,
        (false, _) if gate && x == 8 => -13,
        _ => 0,
    };
    opaque(shade(stock, detail))
}

fn post_end(kind: u32, x: u32, y: u32) -> [u8; 4] {
    if kind == 12 {
        return opaque(timber::log(kind, 4, x, y));
    }
    let ring = match (x, y) {
        (6, 6..=9) | (7..=9, 9) => -17,
        (7..=9, 6) | (9, 7..=8) => 12,
        (7, 7) | (8, 8) => -5,
        (8, 7) => -22,
        _ => 0,
    };
    opaque(shade(timber::log(kind, 4, x, y), ring))
}

fn fitting(kind: u32, slot: u32, x: u32, y: u32) -> [u8; 4] {
    match slot {
        0 | 1 | 3 | 4 => panel(kind, slot % 3 == 1, false, x, y),
        5..=12 => panel(kind, true, true, x, y),
        2 | 13 => opaque(shade(timber::log(kind, 3, x, y), -10 + 7 * (x % 3) as i32)),
        _ => rail(kind, slot == 15, x, y),
    }
}

fn bundle(slot: u32, x: u32, y: u32) -> [u8; 4] {
    let n = (grain(204, x, y) % 13) as i32 - 6;
    match slot {
        0 => opaque(timber::plank(12, x, y)),
        1 => {
            let (u, v) = if (x / 8 + y / 8).is_multiple_of(2) {
                (x, y)
            } else {
                (y, x)
            };
            let groove = match u % 8 {
                0 => -28,
                1 => 9,
                _ => 0,
            };
            opaque(shade(timber::plank(12, u, v), groove))
        }
        2..=9 => {
            let stripped = slot >= 6;
            let end = matches!(slot, 3 | 4 | 7 | 8);
            let face = 3 * u32::from(stripped) + u32::from(end);
            opaque(timber::log(12, face, x, y))
        }
        _ => {
            let [r, g, b] = timber::log(12, 0, x, y);
            let green = [r / 2, g.saturating_add(16), b];
            let d = match slot {
                11 | 13 => 28,
                14 => -22,
                _ if y == 4 => -27,
                _ => 0,
            };
            opaque(shade(green, d + n))
        }
    }
}

fn foliage(index: u32, x: u32, y: u32) -> [u8; 4] {
    let phase = index / 9;
    let dx = x as i32 - (4 + index % 9) as i32;
    let d = dx.unsigned_abs();
    let n = (grain(203, x, y) % 11) as i32 - 5;
    if phase == 2 {
        let r = 1 + y / 5;
        if y < 4 || d >= r {
            return [0; 4];
        }
        let edge = d + 1 == r;
        let rgb = if y > 12 {
            [119, 96, 53]
        } else if edge {
            [83, 132, 42]
        } else {
            [173, 192, 67]
        };
        return opaque(shade(rgb, n + if (y + d) % 4 == 1 { -28 } else { 0 }));
    }
    if d == 0 || d > 5 + phase * 3 {
        return [0; 4];
    }
    let shift = u32::from(dx > 0) * 2;
    let arc = 8 + shift + d.saturating_sub(4) / 2 - d.min(4).div_ceil(2);
    let width = u32::from(d <= 3 + 3 * phase);
    if y.abs_diff(arc) <= width || (d < 3 + 2 * phase && y.abs_diff(arc - d) <= width) {
        let rgb = if y < arc {
            [132, 181, 48]
        } else {
            [68, 137, 48]
        };
        opaque(shade(rgb, n))
    } else {
        [0; 4]
    }
}

fn local(index: u32, x: u32, y: u32) -> (u32, u32) {
    match index {
        IRON.. => (15 - x, y),
        REFLECTED.. if index.is_multiple_of(2) => (15 - x, y),
        REFLECTED.. => (x, 15 - y),
        CANE..LEAVES if matches!(index - CANE, 5 | 9) => (y, x),
        0..CANE => match index % 16 {
            3 | 4 => (15 - x, y),
            6 | 10 => (y, 15 - x),
            7 | 11 => (15 - x, 15 - y),
            8 | 12 => (15 - y, x),
            _ => (x, y),
        },
        _ => (x, y),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let faces = [5, 17, 64, 71, 83, 85, 96, 107]
        .map(|id| (id, [0, 1, 2].map(|f| super::is_original_face(pack, id, f))));
    let looks = std::array::from_fn::<_, { SLOTS as usize }, _>(|index| {
        let tile = source(FIRST + index as u32);
        faces.iter().find(|r| r.0 == tile / 3).unwrap().1[tile as usize % 3]
    });
    RgbaImage::from_fn(super::WIDTH, HEIGHT, |u, v| {
        let index = u / 16 + (v / 16) * 16;
        if index >= SLOTS {
            return Rgba([0; 4]);
        }
        let tile = source(FIRST + index);
        let (x, y) = local(index, u % 16, v % 16);
        let raw = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0;
        let original = unreflected(index);
        let kind = original / 16;
        let slot = original % 16;
        let base = match original {
            0..14 | IRON.. => return Rgba(raw),
            14..=15 | CAPS if !looks[index as usize] => return Rgba(raw),
            14..CANE => fitting(kind, slot, x, y),
            CAPS..REFLECTED => post_end(original - CAPS, x, y),
            CANE..LEAVES => bundle(slot, x, y),
            _ => foliage(original - LEAVES, x, y),
        };
        Rgba(match looks[index as usize] {
            true => base,
            false => {
                // Keep the custom grain and mask on fixtures. Plant holes
                // come from geometry so a reed silhouette cannot sever a stem.
                let [r, g, b, a] = raw;
                let mut mixed = base;
                for (c, ink) in mixed.iter_mut().zip([r, g, b]) {
                    *c = ((2 * u16::from(*c) + 3 * u16::from(ink)) / 5) as u8;
                }
                if original < CANE + 10 || original >= CAPS {
                    mixed[3] = a;
                }
                mixed
            }
        })
    })
}
