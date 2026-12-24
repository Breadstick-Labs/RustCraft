//! Four panes of smoked glass held by rolled copper rails. Only the lens
//! follows the latch. A separate ruby in the socket follows incoming power.
use super::{Look, Rgba, RgbaImage, builtin, chain, copper};

pub(crate) const FIRST: u32 = 2025;
pub(crate) const TOP: u32 = 1728;
pub(crate) const HEIGHT: u32 = 32;
pub(crate) const SOURCE: u32 = 89 * 3;

type Rgb = [u8; 3];

pub(crate) fn selector(finish: u8, lit: bool, powered: bool, face: u32) -> u32 {
    FIRST
        + 4 * u32::from(finish % 4)
        + 2 * u32::from(lit)
        + u32::from(face != 0)
        + 16 * u32::from(powered)
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < 32)
}

pub(crate) fn pigment(finish: u8, lit: bool) -> Rgb {
    let age = usize::from(finish % 4);
    if lit {
        [
            [255, 211, 132],
            [241, 184, 99],
            [194, 164, 98],
            [142, 156, 109],
        ][age]
    } else {
        copper::door_inks(age)[2]
    }
}

// The brightest part of each pane points at the hub. Broad amber facets
// gradually replace the pale hot center as the copper ages.
fn glass(age: usize, lit: bool, story: bool, x: u32, y: u32, depth: u32) -> Rgb {
    let glint = matches!(
        (x, y),
        (3, 5) | (4, 4) | (4, 5) | (5, 4) | (10, 4) | (4, 10)
    );
    if !lit {
        let ink = copper::door_inks(age);
        let band = match depth {
            _ if glint => 3,
            11.. => 2,
            9..=10 => 1,
            _ => 0,
        };
        let [r, g, b] = ink[band].map(|v| v - v / 4);
        return if story { [r, g, b + 21] } else { [r, g, b] };
    }
    let band = match depth {
        0..=7 => 0,
        8 => 1,
        9..=10 => 2,
        _ => 3,
    };
    let ramp = if story {
        [
            [190, 88, 50],
            [247, 145, 51],
            [255, 211, 108],
            [255, 249, 196],
            [255, 255, 233],
        ]
    } else {
        [
            [185, 83, 31],
            [227, 131, 43],
            [255, 193, 79],
            [255, 231, 145],
            [255, 252, 221],
        ]
    };
    let [r, g, b]: Rgb = ramp[if glint { 4 } else { band }];
    let step = age as u8;
    [r - step * 12, g - step * 17, b.saturating_sub(step * 24)]
}

fn pixel(slot: u32, x: u32, y: u32, story: bool) -> Rgb {
    let age = (slot / 4 % 4) as usize;
    let cap = slot & 1 != 0;
    let lit = slot & 2 != 0;
    let powered = slot >= 16;
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let (edge, depth) = (u.min(v), u + v);
    let bright = if u < v { x < 8 } else { y < 8 };
    // Patches of verdigris cross the rolled edge in small groups.
    let stage = match (age, x / 3, y / 3) {
        (1, 0, 3) | (1, 3, 0) | (1, 4, 4) => 2,
        (2, 0, 1) | (2, 3, 4) => 1,
        (2, 2, 0) | (2, 4, 3) => 3,
        (3, 0, 2) | (3, 4, 0) | (3, 2, 4) => 2,
        _ => age,
    };
    let ink = chain::inks(stage, story);
    let band = match (edge, depth) {
        (7, _) if powered && x + y == 14 => return [255, 102, 78],
        (7, _) if powered => return [242, 25, 35],
        (7, _) => return ink[0].map(|v| v / 2),
        (_, 13) => 0,
        (0, _) if x == 15 || y == 15 => 1,
        (0, _) => 3,
        _ if x == 7 || y == 7 => 4,
        _ if x == 8 || y == 8 => 2,
        (2, 4) if story => return [255, 218, 135],
        (2, 4) => 5,
        (2, 5) if story => return [180, 108, 54],
        (1, 2) => 4,
        (_, 2..=5) => 2 + usize::from(bright),
        (1, _) => 3 + usize::from(bright),
        (2, _) if !cap => 0,
        (_, 6) => 0,
        _ => return glass(age, lit, story, x, y, depth),
    };
    ink[band]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = builtin(pack, SOURCE / 3, 0);
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let slot = x / 16 + 16 * (y / 16);
        let (u, v) = (x % 16, y % 16);
        let mut color = pixel(slot, u, v, look == Some(Look::Storybook));
        if look.is_none() {
            let tint = pack[(SOURCE % 16 * 16 + u, SOURCE / 16 * 16 + v)];
            let base = super::pixel(SOURCE / 3, 0, u, v);
            for c in 0..3 {
                let delta =
                    (i32::from(tint[c]) - i32::from(base[c])) * i32::from(tint[3]) / (4 * 255);
                color[c] = (i32::from(color[c]) + delta).clamp(0, 255) as u8;
            }
        }
        let [r, g, b] = color;
        Rgba([r, g, b, 255])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wax_and_undersides_share_tiles_but_power_and_light_are_independent() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 32), None);
        let mut tiles = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            assert!(art.pixels().all(|p| p[3] == 255));
            let mut previous = u8::MAX;
            for age in 0..4 {
                let slot = index(selector(age, true, false, 0)).unwrap();
                let glow = art[(slot * 16 + 6, 6)][1];
                assert!(glow < previous);
                previous = glow;
                for lit in [false, true] {
                    assert_eq!(pigment(age, lit), pigment(age + 4, lit));
                    for face in 0..2 {
                        let frame = |powered| {
                            let tile = selector(age, lit, powered, face);
                            assert_eq!(tile, selector(age + 4, lit, powered, face));
                            if face == 1 {
                                assert_eq!(tile, selector(age, lit, powered, 2));
                            }
                            let slot = index(tile).unwrap();
                            image::imageops::crop_imm(&art, slot % 16 * 16, slot / 16 * 16, 16, 16)
                                .to_image()
                        };
                        let off = frame(false);
                        let on = frame(true);
                        for (x, y, p) in on.enumerate_pixels() {
                            let center = matches!(x, 7 | 8) && matches!(y, 7 | 8);
                            assert_eq!(off[(x, y)] != *p, center);
                            if center {
                                assert!(p[0] > 220 && p[1] < 110 && p[2] < 90);
                            }
                        }
                        assert_eq!(off[(6, 6)][1] > 150, lit);
                        assert!(tiles.insert(off.into_raw()));
                        assert!(tiles.insert(on.into_raw()));
                    }
                }
            }
        }
    }

    #[test]
    fn custom_glowstone_washes_only_the_edited_texel_in_every_state() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let pos = (SOURCE % 16 * 16 + 5, SOURCE / 16 * 16 + 6);
        pack[pos] = Rgba([0, 255, 255, 255]);
        for (x, y, p) in sheet(&pack).enumerate_pixels() {
            assert_eq!(before[(x, y)] != *p, x % 16 == 5 && y % 16 == 6);
        }
        pack[pos][3] = 0;
        assert_eq!(before, sheet(&pack));
    }
}
