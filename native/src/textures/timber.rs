//! Bark, growth rings and peeled faces travel together through the world,
//! held models and the icon baker. The editable PNG stays 256 × 384.
use super::{Look, Rgba, RgbaImage, grain, storybook};
use rustcraft_voxel::Block;

const FIRST: u32 = 528;
pub(crate) const HEIGHT: u32 = 96;

// Eight tiles per species. Two sets of side / top / bottom plus the
// transposed side of each for beams. A Z beam's top already runs along
// the grain in XZ world coordinates, so it uses the upright side.
pub(crate) fn selector(block: Block, face: u32) -> Option<u32> {
    if block.launch_id() == 204 {
        return None;
    }
    let axis = block.timber_axis()?;
    let id = block.launch_id();
    let species = u32::from(block.variant());
    if id == 17 && species < 3 && axis == 1 {
        return None; // preserve the pack and the original variant row
    }
    let peeled = u32::from(matches!(id, 151 | 153));
    let offset = match face {
        0 if axis != 1 => 6 + peeled,
        1 | 2 if matches!(id, 17 | 151) => peeled * 3 + face,
        _ => peeled * 3,
    };
    Some(FIRST + species * 8 + offset)
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + HEIGHT)
        .contains(&tile)
        .then(|| tile - FIRST)
}

pub(crate) fn source(tile: u32) -> u32 {
    let slot = (tile - FIRST) % 8;
    17 * 3 + if slot < 6 { slot % 3 } else { 0 }
}

type Rgb = [u8; 3];

// Bark, heartwood and boards. The outer sapwood catches more light
// than the end grain. Keep chroma in the shadows on the two dark oaks.
pub(super) const WOOD: [[Rgb; 3]; 12] = [
    [[108, 84, 49], [185, 152, 91], [164, 131, 79]],
    [[57, 37, 18], [123, 95, 53], [120, 87, 50]],
    [[218, 216, 207], [201, 182, 123], [193, 175, 122]],
    [[83, 66, 24], [178, 132, 87], [175, 123, 85]],
    [[102, 95, 87], [181, 94, 57], [171, 91, 49]],
    [[56, 42, 24], [75, 55, 32], [74, 47, 22]],
    [[86, 69, 42], [122, 54, 48], [121, 54, 49]],
    [[48, 29, 39], [202, 140, 143], [231, 183, 178]],
    [[83, 72, 70], [241, 237, 235], [240, 231, 229]],
    [[74, 56, 38], [160, 147, 135], [160, 148, 137]],
    [[72, 25, 41], [136, 56, 89], [107, 52, 76]],
    [[65, 37, 75], [55, 148, 144], [46, 111, 105]],
];

pub(crate) fn pigment(block: Block) -> [f32; 3] {
    let part = match block.launch_id() {
        5 => 2,
        151 | 153 => 1,
        _ => 0,
    };
    WOOD[usize::from(block.variant())][part].map(|c| f32::from(c) / 255.)
}

fn shade(rgb: Rgb, delta: i32) -> Rgb {
    rgb.map(|v| (i32::from(v) + delta).clamp(0, 255) as u8)
}

fn detail(species: u32, slot: u32, x: u32, y: u32) -> Rgb {
    let [bark, core, _] = WOOD[species as usize];
    let n = grain(species + 57, x, y);
    let dither = (n % 11) as i32 - 5;
    if !slot.is_multiple_of(3) {
        let rim = x.min(15 - x).min(y.min(15 - y));
        if slot < 3 && (rim == 0 || rim == 1 && n % 19 < 2) {
            return shade(bark, dither * 2);
        }
        let edge = match rim {
            0 | 3 | 6 => -24,
            1 | 4 => 17,
            7 => -11,
            _ => 0,
        };
        let end = match species {
            5 => [72, 47, 22],
            7 => [225, 173, 165],
            10 => [122, 61, 85],
            11 => [53, 128, 124],
            _ => core,
        };
        return shade(end, edge + dither + if x > y { 3 } else { -3 });
    }
    let streak = (grain(species, x, y / 6) % 15) as i32 - 7;
    if slot == 3 {
        return shade(core, streak + dither);
    }
    if species >= 10 {
        // Two different branching veins against a dark fibrous shell.
        let segment = (x + (y % 8).abs_diff(4) / 2 + species) % 5;
        let vein = if species == 10 {
            [136, 15, 12]
        } else {
            [13, 99, 99]
        };
        let band = segment == 0 || segment == 1 && n % 5 < 2;
        return shade(if band { vein } else { bark }, streak + dither * 2);
    }
    let (across, along) = if matches!(species, 3 | 6 | 7 | 9) {
        (y, x)
    } else {
        (x, y)
    };
    let groove = grain(species + 91, across, (along + across % 4) / 5);
    let cut = match groove % 9 {
        0 => -28,
        1 => -16,
        2 => 21,
        _ => (groove % 19) as i32 - 7,
    };
    shade(bark, cut + dither * 2)
}

pub(crate) fn sheet(pack: &RgbaImage, variants: &RgbaImage) -> RgbaImage {
    let looks = [0, 1, 2].map(|face| super::builtin(pack, 17, face));
    let mut sheet = RgbaImage::new(super::WIDTH, HEIGHT);
    for (u, v, out) in sheet.enumerate_pixels_mut() {
        let index = u / 16 + v / 16 * 16;
        let species = index / 8;
        let (slot, x, y) = match index % 8 {
            6 => (0, v % 16, u % 16),
            7 => (3, v % 16, u % 16),
            slot => (slot, u % 16, v % 16),
        };
        let face = slot % 3;
        let tile = source(FIRST + index);
        let raw = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
        *out = if slot < 3 && species < 3 {
            if species == 0 {
                raw
            } else {
                variants[((4 + (species - 1) * 3 + face) * 16 + x, y)]
            }
        } else {
            let [r, g, b] = detail(species, slot, x, y);
            let base = [r, g, b, 255];
            Rgba(match looks[face as usize] {
                Some(Look::Classic) => base,
                Some(Look::Storybook) => storybook::pixel(17, face, x, y, base),
                None => {
                    // A custom face supplies its own grain, color and mask.
                    let mix = |a: u8, b: u8| ((u16::from(a) + 2 * u16::from(b)) / 3) as u8;
                    [mix(r, raw[0]), mix(g, raw[1]), mix(b, raw[2]), raw[3]]
                }
            })
        };
    }
    sheet
}
