//! Each pair of strips has a full-width fire and a blue-green variant.
//! Campfires taper to a narrower footprint over the coals.
use super::{Rgba, RgbaImage, Sheet, WIDTH, is_original_face};

static ART: Sheet = Sheet::new(include_bytes!("../../assets/classic/flames.png"), 12, 4);
pub(super) const FRAMES: u32 = 12;
pub(super) const TOP: u32 = super::timber::END;
pub(super) const END: u32 = TOP + 16;

pub(super) fn fire(x: u32, y: u32, frame: u32, soul: bool) -> Option<[u8; 3]> {
    ART.cutout(frame % FRAMES + FRAMES * u32::from(soul), x, y)
}

pub(super) fn campfire(x: u32, y: u32, frame: u32, soul: bool) -> Option<u32> {
    let slot = frame % FRAMES + FRAMES * (2 + u32::from(soul));
    ART.cutout(slot, x, y)
        .map(|[r, g, b]| u32::from_be_bytes([0, r, g, b]))
}

// The inventory and editor keep their original 51:0 address. An edited
// mask scrolls through its own pixels. Only the bundled art uses rising tips.
pub(super) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let original = is_original_face(pack, 51, 0);
    let parent = 51 * 3;
    RgbaImage::from_fn(WIDTH, 16, |u, y| {
        let frame = u / 16;
        if frame >= FRAMES {
            Rgba([0; 4])
        } else if original {
            Rgba(ART.pixel(frame, u % 16, y))
        } else {
            pack[(
                parent % 16 * 16 + (u + frame * 16 / FRAMES) % 16,
                parent / 16 * 16 + y,
            )]
        }
    })
}

#[test]
fn tongues_separate_above_an_unbroken_foot_and_loop_in_both_palettes() {
    let pack = super::original();
    let art = sheet(&pack);
    let shader = include_str!("../voxel.wgsl");
    assert!(shader.contains(&format!(
        "vec2<i32>({} + i32(frame) * 16, {})",
        WIDTH,
        TOP % super::BANK_HEIGHT
    )));
    let mut seen = std::collections::HashSet::new();
    for step in 0..FRAMES {
        let mut pixels = Vec::new();
        for x in 0..16 {
            assert_eq!(art[(step * 16 + x, 15)][3], 255);
            for y in 0..16 {
                let pixel = art[(step * 16 + x, y)];
                assert_eq!(pixel.0, ART.pixel(step, x, y));
                assert_eq!(fire(x, y, step, false), fire(x, y, step + FRAMES, false));
                pixels.push(pixel);
            }
        }
        assert!(seen.insert(pixels));
    }
    let mut custom = pack;
    custom[(9 * 16 + 3, 9 * 16 + 14)] = Rgba([9, 31, 87, 134]);
    let strip = sheet(&custom);
    for frame in 0..FRAMES {
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    strip[(frame * 16 + x, y)],
                    custom[(9 * 16 + (x + frame * 16 / FRAMES) % 16, 9 * 16 + y)]
                );
            }
        }
    }
}
