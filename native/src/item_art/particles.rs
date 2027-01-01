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

// Four weather cells, the sun and eight moon phases use the gap after
// the record fragments and before signs. See sky_light in voxel.wgsl.
const WEATHER_X: u32 = 3 * 16;
const WEATHER_Y: u32 = 43 * 16;
#[repr(u8)]
#[derive(Clone, Copy)]
pub(crate) enum WeatherMask {
    Rain,
    Snow,
    Splash,
    Drip,
}

impl WeatherMask {
    // The fourth instance lane stores one 8px cell address. A new frame
    // changes the UVs alone, so a shaft needs no extra vertices or buffers.
    pub(crate) fn frame(self, n: u32) -> f32 {
        let x = WEATHER_X / 8 + 2 * self as u32 + (n & 1);
        let y = WEATHER_Y / 8 + ((n >> 1) & 1);
        (y * 32 + x) as f32
    }
}

pub(super) fn install(sheet: &mut image::RgbaImage) {
    let sky = image::load_from_memory(include_bytes!("../../assets/classic/weather.png"))
        .expect("weather, sun and moon phases")
        .into_rgba8();
    assert_eq!(sky.dimensions(), (13 * 16, 16));
    image::imageops::replace(sheet, &sky, WEATHER_X.into(), WEATHER_Y.into());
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
    fn sky_art_matches_the_eight_world_phases_and_all_sixteen_weather_masks() {
        let sheet = super::super::sprite_sheet();
        let mut frames = std::collections::HashSet::new();
        for style in [
            WeatherMask::Rain,
            WeatherMask::Snow,
            WeatherMask::Splash,
            WeatherMask::Drip,
        ] {
            for i in 0..4 {
                let n = style.frame(i) as u32;
                let tile =
                    image::imageops::crop_imm(sheet, (n % 32) * 8, (n / 32) * 8, 8, 8).to_image();
                let cover = tile.pixels().filter(|p| p[3] > 0).count();
                assert!((8..60).contains(&cover));
                assert!(frames.insert(tile.into_raw()));
            }
        }
        let sun = image::imageops::crop_imm(sheet, 112, 688, 16, 16).to_image();
        assert!(sun.pixels().all(|p| p[3] == 255 && p[0] >= p[2]));
        // Same cycle used by wildlife, with the new moon at day four.
        for (day, lit) in [256, 192, 128, 64, 0, 64, 128, 192].into_iter().enumerate() {
            let phase =
                image::imageops::crop_imm(sheet, 128 + 16 * day as u32, 688, 16, 16).to_image();
            assert!(phase.pixels().all(|p| p[3] == 255));
            assert_eq!(phase.pixels().filter(|p| p[0] >= 90).count(), lit);
            assert!(frames.insert(phase.into_raw()));
        }
    }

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
