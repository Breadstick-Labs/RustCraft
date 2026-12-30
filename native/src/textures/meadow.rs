//! Meadow cutouts. Draw tall plants as a single 16×32 silhouette so that
//! both halves share a root and a seam. Give them separate slot portraits.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 2121;
pub(crate) const TOP: u32 = 1824;
pub(crate) const HEIGHT: u32 = 64;
const CACTUS_FLOWER: u16 = 4187;
const SUNFLOWER: u16 = 4196;

// Slots 0–12 are portraits, then six pairs of tall stems. The sunflower
// head has a green reverse. The patches share one stem and rotate just
// two sets of painted blooms through the sixteen poses of each species.
static ART: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/meadow.png"), 10, 3);
pub(crate) const FILAMENT: u32 = FIRST + 59;

enum Growth {
    Single,
    Double(u32),
    Patch(u32),
}

struct Plant {
    parent: u32,
    tint: u32,
    growth: Growth,
}

const fn plant_art(parent: u32, tint: u32, growth: Growth) -> Plant {
    Plant {
        parent,
        tint,
        growth,
    }
}
use Growth::{Double, Patch, Single};
static PLANTS: [Plant; 13] = [
    plant_art(38, 0xee7690, Single),     // cactus flower
    plant_art(31, 0xb09c4a, Single),     // firefly bush
    plant_art(31, 0x517b26, Double(13)), // fern
    plant_art(38, 0xd989da, Double(15)), // lilac
    plant_art(38, 0xffbfc9, Double(17)), // peony
    plant_art(38, 0xf493b4, Patch(27)),  // pink petals
    plant_art(32, 0xc13921, Single),     // red shrub
    plant_art(38, 0xd72a29, Double(19)), // rose
    plant_art(32, 0xdcb978, Single),     // short dry grass
    plant_art(37, 0xffc523, Double(21)), // sunflower
    plant_art(32, 0xc5a061, Single),     // tall dry grass
    plant_art(31, 0x6ba831, Double(23)), // tall grass
    plant_art(37, 0xffda40, Patch(43)),  // wildflowers
];

fn plant(id: u16) -> Option<&'static Plant> {
    PLANTS.get(usize::from(id.checked_sub(CACTUS_FLOWER)?))
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 60)
}

pub(crate) fn source(id: u16) -> u32 {
    plant(id).expect("meadow plant").parent * 3
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    let [_, r, g, b] = plant(id).expect("meadow plant").tint.to_be_bytes();
    [r, g, b]
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    plant(id)?;
    Some(FIRST + u32::from(id - CACTUS_FLOWER))
}

// For patches, rotation counts clockwise quarter turns from north.
// The sunflower always looks east. Use 0 for the face and 2 for the back.
pub(crate) fn selector(id: u16, upper: bool, count: u8, rotation: u8) -> Option<u32> {
    let slot = match plant(id)?.growth {
        Growth::Single => return icon(id),
        Double(_) if id == SUNFLOWER && upper && rotation == 2 => 25,
        Double(start) => start + u32::from(upper),
        Patch(start) => start + 4 * u32::from(count.clamp(1, 4) - 1) + u32::from(rotation % 4),
    };
    Some(FIRST + slot)
}

pub(crate) fn sunflower_stem() -> u32 {
    FIRST + 26
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for (i, plant) in PLANTS.iter().enumerate() {
        let id = CACTUS_FLOWER + i as u16;
        let parent = source(id);
        let look = is_original_face(pack, parent / 3, 0);
        let mut paint = |tile: u32, picture: u32, count: u8, rotation: u8| {
            let slot = tile - FIRST;
            for y in 0..16 {
                for x in 0..16 {
                    let mut pixel = ART.pixel(picture, x, y);
                    if pixel[3] == 0 {
                        continue;
                    }

                    if count < 4 {
                        let quadrant = match (x < 8, y < 8) {
                            (true, true) => 1,
                            (false, true) => 2,
                            (false, false) => 3,
                            (true, false) => 4,
                        };
                        if quadrant > count {
                            continue;
                        }
                    }

                    // Apply edits before turning the patch. Its flowers and
                    // their tint should move together even in a custom pack.
                    if !look {
                        let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                        for c in 0..3 {
                            let delta = i32::from(tint[c]) - i32::from(pixel[c]);
                            pixel[c] = (i32::from(pixel[c])
                                + delta * i32::from(tint[3]) / (5 * 255))
                                as u8;
                        }
                    }
                    let (x, y) = match rotation {
                        1 => (15 - y, x),
                        2 => (15 - x, 15 - y),
                        3 => (y, 15 - x),
                        _ => (x, y),
                    };
                    art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(pixel);
                }
            }
        };
        paint(icon(id).unwrap(), i as u32, 4, 0);
        match plant.growth {
            Single => (),
            Double(start) => {
                paint(FIRST + start, start, 4, 0);
                paint(FIRST + start + 1, start + 1, 4, 0);
                if id == SUNFLOWER {
                    paint(sunflower_stem(), 26, 4, 0);
                    paint(FIRST + 25, 25, 4, 0);
                }
            }
            Patch(start) => {
                let picture = if start == 27 { 27 } else { 28 };
                for count in 1..=4 {
                    for rotation in 0..4 {
                        let tile = selector(id, false, count, rotation).unwrap();
                        paint(tile, picture, count, rotation);
                    }
                }
            }
        }
        if id == 4189 {
            // Grass supplies the shared green stalk, even when the
            // player has painted the editable flower faces a solid color.
            paint(FILAMENT, 29, 4, 0);
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::imageops::{crop_imm, rotate90};
    use std::collections::HashSet;

    fn crop(art: &RgbaImage, tile: u32) -> RgbaImage {
        let slot = index(tile).unwrap();
        crop_imm(art, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
    }

    fn mask(tile: &RgbaImage) -> Vec<u8> {
        tile.pixels().map(|p| p[3]).collect()
    }

    #[test]
    fn classic_and_repaints_fill_the_same_cutouts_and_keep_distinct_icons() {
        assert_eq!((FIRST, TOP, HEIGHT), (2121, 1824, 64));
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FILAMENT), Some(59));
        assert_eq!(index(FIRST + 60), None);
        for id in [31, 160, 4186, 4200] {
            assert_eq!(selector(id, false, 1, 0), None);
            assert_eq!(icon(id), None);
        }
        let [a, b] =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
        assert_eq!(a.dimensions(), (256, 64));
        let mut shapes = HashSet::new();
        for id in 4187..=4199 {
            assert!(shapes.insert(mask(&crop(&a, icon(id).unwrap()))), "{id}");
        }
        for tile in FIRST..=FILAMENT {
            let (a, b) = (crop(&a, tile), crop(&b, tile));
            assert_ne!(a, b, "slot {tile}");
            assert_eq!(mask(&a), mask(&b));
            assert!(a.pixels().any(|p| p[3] == 255));
            assert_eq!(a.pixels().any(|p| p[3] == 0), tile != FILAMENT);
            assert!(a.pixels().all(|p| p[3] == 255 || p.0 == [0; 4]));
        }
    }

    #[test]
    fn tall_stems_span_the_seam_and_only_the_east_side_shows_seeds() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            for id in [4189, 4190, 4191, 4194, 4196, 4198] {
                let lower = crop(&art, selector(id, false, 1, 0).unwrap());
                let upper = crop(
                    &art,
                    if id == 4196 {
                        sunflower_stem()
                    } else {
                        selector(id, true, 1, 0).unwrap()
                    },
                );
                assert_ne!(lower, upper);
                assert_ne!(lower, crop(&art, icon(id).unwrap()));
                assert!((0..16).any(|x| lower[(x, 15)][3] == 255), "{id}");
                assert!(
                    (0..16).any(|x| lower[(x, 0)][3] == 255 && upper[(x, 15)][3] == 255),
                    "{id}"
                );
            }
            let front = crop(&art, selector(4196, true, 1, 0).unwrap());
            let back = crop(&art, selector(4196, true, 1, 2).unwrap());
            assert_eq!(mask(&front), mask(&back));
            assert!(front[(7, 6)][0] > front[(7, 6)][1]);
            assert!(back[(7, 6)][0] < back[(7, 6)][1]);
            assert_eq!(crop(&art, sunflower_stem())[(7, 6)][3], 255);
        }
    }

    #[test]
    fn each_patch_gains_one_quadrant_and_turns_as_a_unit() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            for id in [4192, 4199] {
                let mut poses = HashSet::new();
                let mut previous = RgbaImage::new(16, 16);
                for count in 1..=4 {
                    let patch =
                        |rotation| crop(&art, selector(id, false, count, rotation).unwrap());
                    let north = patch(0);
                    let mut added = 0;
                    for (x, y, p) in north.enumerate_pixels() {
                        let old = previous[(x, y)];
                        if *p != old {
                            assert_eq!(old[3], 0);
                            assert_eq!((x < 8, y < 8), (matches!(count, 1 | 4), count <= 2));
                            added += 1;
                        }
                    }
                    assert!(added >= 12);
                    let mut facing = north.clone();
                    for turn in 0..4 {
                        assert_eq!(facing, patch(turn));
                        assert!(poses.insert(mask(&facing)));
                        facing = rotate90(&facing);
                    }
                    previous = north;
                }
            }
        }
    }

    #[test]
    fn editing_the_rose_tints_only_its_descendants_without_filling_gaps() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let parent = 38 * 3;
        for y in 0..16 {
            for x in 0..16 {
                pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)] = Rgba([12, 50, 255, 255]);
            }
        }
        let after = sheet(&pack);
        assert_eq!(mask(&before), mask(&after));
        for id in 4187..=4199 {
            let changed = matches!(id, 4187 | 4190..=4192 | 4194);
            for tile in [
                icon(id),
                selector(id, false, 2, 1),
                selector(id, true, 4, 3),
            ] {
                let tile = tile.unwrap();
                assert_eq!(crop(&before, tile) != crop(&after, tile), changed, "{id}");
            }
        }
    }
}
