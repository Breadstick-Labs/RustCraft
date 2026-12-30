//! Cast metal, minerals and other gathered ingredients. Read the same
//! hand-edged portraits when extruding stacks and drawing inventory tiles.
use super::{Sprite, Stack};
static GOODS: super::Sheet =
    super::Sheet::new(include_bytes!("../../../assets/classic/minerals.png"), 6, 5);

pub(super) fn draw(c: &mut Sprite, stack: Stack) {
    let tile = match stack.id {
        263 => u32::from(stack.is_variant("charcoal")),
        264..=266 => 2 + u32::from(stack.id - 264),
        318 => 5,
        336 => 6,
        337 => 7,
        348 => 8,
        371 => 9,
        388 => 10,
        405 => 11,
        452 => 12,
        560 => 13,
        603..=606 => 14 + u32::from(stack.id - 603),
        644..=649 => 18 + u32::from(stack.id - 644),
        654 => 24,
        655 => 25,
        775 => 26,
        818 => 27,
        653 => 28,
        656 => 29,
        _ => unreachable!(),
    };
    c.cutout(&GOODS, tile);
}

#[test]
fn ingredients_have_distinct_outlines_with_room_for_the_ink_edge() {
    let mut seen = Vec::new();
    for id in [656, 644, 645, 646] {
        let mut canvas = Sprite::default();
        draw(&mut canvas, Stack::one(id));
        let silhouette = canvas.pixels.map(|row| row.map(|p| p.is_some()));
        assert!(!seen.contains(&silhouette));
        assert!(silhouette.iter().flatten().filter(|&&p| p).count() > 64);
        for i in 0..16 {
            assert!(!silhouette[0][i] && !silhouette[15][i]);
            assert!(!silhouette[i][0] && !silhouette[i][15]);
        }
        seen.push(silhouette);
    }
}

#[test]
fn shard_and_crystals_leave_a_pixel_for_the_outline() {
    let [shard, crystals] = [648, 649].map(|id| {
        let mut c = Sprite::default();
        draw(&mut c, Stack::one(id));
        let mask = c.pixels.map(|row| row.map(|p| p.is_some()));
        for i in 0..16 {
            assert!(!mask[i][0] && !mask[i][15]);
            assert!(!mask[0][i] && !mask[15][i]);
        }
        mask
    });
    assert!(shard[1][14] && !crystals[1][14]);
    assert!(crystals[1][7] && !shard[1][7]);
}

#[test]
fn ingredients_leave_room_for_the_outline() {
    let [clump, brick, shard] = [653, 654, 655].map(|id| {
        let mut c = Sprite::default();
        draw(&mut c, Stack::one(id));
        let mask = c.pixels.map(|row| row.map(|p| p.is_some()));
        for i in 0..16 {
            assert!(!mask[i][0] && !mask[i][15]);
            assert!(!mask[0][i] && !mask[15][i]);
        }
        mask
    });
    assert!(clump[2][9] && !brick[2][9]);
    assert!(brick[9][14] && !clump[9][14]);
    assert!(shard[1][14] && shard[14][2]);
}

#[test]
fn scrap_keeps_a_torn_gap_after_outlining() {
    let mut sprite = Sprite::default();
    draw(&mut sprite, Stack::one(647));
    let mut icon = image::RgbaImage::new(16, 16);
    super::paint(&mut icon, [0, 0], &sprite);
    assert_eq!(icon[(10, 5)][3], 255);
    assert_eq!(icon[(10, 7)][3], 0);
    assert_eq!(icon[(10, 9)][3], 255);
}
