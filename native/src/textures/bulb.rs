//! Four panes of smoked glass held by rolled copper rails. Only the lens
//! follows the latch. A separate ruby in the socket follows incoming power.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, copper, is_original_face};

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
        copper::patina(age)[2]
    }
}

// Four pairs of painted lenses, dark and lit, each with its own cap.
// Power reaches only the two-pixel redstone stud. It never selects a
// new lens or resets oxidation on the surrounding rails.
static GLASS: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/lamps.png"), 8, 2);

fn pixel(slot: u32, x: u32, y: u32) -> Rgb {
    if slot >= 16 && matches!(x, 7 | 8) && matches!(y, 7 | 8) {
        return match (x, y) {
            (7, 7) => [255, 104, 73],
            (8, 8) => [224, 18, 32],
            _ => [249, 39, 32],
        };
    }
    GLASS.opaque(slot % 16, x, y)
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = is_original_face(pack, SOURCE / 3, 0);
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let slot = x / 16 + 16 * (y / 16);
        let (u, v) = (x % 16, y % 16);
        let mut color = pixel(slot, u, v);
        if !look {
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
