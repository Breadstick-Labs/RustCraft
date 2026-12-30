//! One row of small, tintable particle frames. Panel art follows this
//! strip so all item addresses and the book's end-relative UVs are stable.
pub(super) const TOP: u32 = 1168;
pub(super) const END: u32 = TOP + 16;

pub(crate) const SPRITE: u32 = 480 | crate::terrain::MINIATURE | crate::terrain::BRIGHT;
// One half-row between the last filled bundle and the hopper. Larger
// particles need full 16px masks to leave a clean opening in each puff.
const BLAST: u32 = 672;
pub(crate) fn blast_patch(age: u64, life: u64, seed: u32) -> u32 {
    let frame = (age * 8 / life).min(7) as u32;
    // The chip shader takes the tile in the low word, reflections in
    // the next two bits. Keep the orientation fixed throughout flight.
    (BLAST + frame) | ((seed & 3) << 16)
}

pub(super) fn install(sheet: &mut image::RgbaImage) {
    let sprites = image::load_from_memory(include_bytes!("../../assets/classic/particles.png"))
        .expect("built-in particle frames")
        .into_rgba8();
    assert_eq!(sprites.dimensions(), (sheet.width(), END - TOP));
    image::imageops::replace(sheet, &sprites, 0, i64::from(TOP));
    let blast = image::load_from_memory(include_bytes!("../../assets/classic/burst.png"))
        .expect("blast frames")
        .into_rgba8();
    assert_eq!(blast.dimensions(), (128, 16));
    image::imageops::replace(sheet, &blast, 0, i64::from(BLAST));
}

#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum Particle {
    Bubble,
    Vortex,
    Hydrate,
    Spore,
    Pollen,
    Honey,
    Impact,
    Firefly,
    Mist,
    Splash,
    Swirl,
    Trail,
    Flame,
    Smoke,
    Ember,
    Steam,
}

impl Particle {
    pub(crate) fn origin(self, frame: u64) -> [f32; 2] {
        let n = 4 * self as u32 + (frame % 4) as u32;
        [(8 * (n % 32)) as f32, (TOP + (n / 32) * 8) as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blast_opens_in_place_between_the_bundles_and_hopper() {
        let atlas = super::super::sprite_sheet();
        let mut frames = std::collections::HashSet::new();
        for frame in 0..8 {
            let index = blast_patch(frame, 8, 3);
            assert_eq!(index & 0xffff, BLAST + frame as u32);
            assert_eq!(index >> 16, 3);
            let t = image::imageops::crop_imm(atlas, 16 * frame as u32, BLAST, 16, 16).to_image();
            assert!(
                t.pixels()
                    .all(|p| p[0] == p[1] && p[1] == p[2] && matches!(p[3], 0 | 255))
            );
            if frame < 2 {
                assert_eq!(t[(7, 7)][3], 255);
            }
            if frame > 3 {
                assert_eq!(t[(7, 7)][3], 0);
            }
            assert!(t.pixels().any(|p| p[3] > 0));
            assert!(frames.insert(t.into_raw()));
        }
    }

    #[test]
    fn four_unique_tint_masks_per_effect_with_hollow_bubbles() {
        let sheet = super::super::sprite_sheet();
        let mut frames = std::collections::HashSet::new();
        for i in 0..64 {
            let x = 8 * (i % 32);
            let y = TOP + 8 * (i / 32);
            let tile = image::imageops::crop_imm(sheet, x, y, 8, 8).to_image();
            assert!(
                tile.pixels()
                    .all(|p| p[0] == p[1] && p[0] == p[2] && matches!(p[3], 0 | 255))
            );
            let coverage = tile.pixels().filter(|p| p[3] > 0).count();
            assert!((3..60).contains(&coverage));
            if i < 8 {
                assert_eq!(tile[(3, 3)][3], 0);
                assert_eq!(tile[(4, 3)][3], 0);
            }
            assert!(frames.insert(tile.into_raw()));
        }
    }
}
