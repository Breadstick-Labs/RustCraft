//! Source cells for hand-edged ingredients. The output positions still
//! come from origin(stack), shared by held, dropped and inventory items.
use super::{Sheet, Stack};
#[cfg(test)]
use super::{Sprite, draw, origin, sheet};

static GOODS: Sheet = Sheet::new(include_bytes!("../../../assets/classic/minerals.png"), 6, 5);
static DROPS: Sheet = Sheet::new(include_bytes!("../../../assets/classic/trophies.png"), 8, 6);

static SPROUTS: Sheet = Sheet::new(include_bytes!("../../../assets/classic/sprouts.png"), 4, 4);
static MEALS: Sheet = Sheet::new(include_bytes!("../../../assets/classic/pantry.png"), 7, 6);

pub(super) fn portrait(stack: Stack) -> Option<(&'static Sheet, u32)> {
    minerals(stack)
        .map(|i| (&GOODS, i))
        .or_else(|| drops(stack).map(|i| (&DROPS, i)))
        .or_else(|| pantry(stack.id).map(|i| (&MEALS, i)))
        .or_else(|| sprout(stack.id).map(|i| (&SPROUTS, i)))
}

fn sprout(id: u16) -> Option<u32> {
    Some(match id {
        190 => 0,
        195..=201 => 1 + u32::from(id - 195),
        203 => 8,
        4278 | 4279 => 9 + u32::from(id - 4278),
        4281 | 4282 => 11 + u32::from(id - 4281),
        684 => 13,
        687 | 688 => 14 + u32::from(id - 687),
        _ => return None,
    })
}

fn minerals(stack: Stack) -> Option<u32> {
    Some(match stack.id {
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
        _ => return None,
    })
}

fn drops(stack: Stack) -> Option<u32> {
    Some(match stack.id {
        280 => 0,
        288 => 1,
        289 => 2,
        332 => 3,
        334 => 4,
        341 => 5,
        344 if stack.is_variant("blue_egg") => 7,
        344 if stack.is_variant("brown_egg") => 8,
        344 => 6,
        352 => 9,
        353 => 10,
        368..=370 => 11 + u32::from(stack.id - 368),
        375..=378 => 14 + u32::from(stack.id - 375),
        381 => 18,
        385 => 19,
        415 => 20,
        586 => 21,
        587 => 22,
        589..=591 => 23 + u32::from(stack.id - 589),
        601 => 26,
        602 => 27,
        683 => 28,
        689..=691 => 29 + u32::from(stack.id - 689),
        702 => 32,
        704 => 33 + u32::from(super::horn_index(stack)),
        705 => 41,
        723 => 42,
        287 => 43,
        331 => 44,
        724 => 45,
        _ => return None,
    })
}

fn pantry(id: u16) -> Option<u32> {
    Some(match id {
        260 => 0,
        281 => 1,
        282 => 2,
        296 => 3,
        297 => 4,
        319 => 5,
        320 => 6,
        322 => 7,
        349 => 8,
        350 => 9,
        357 => 10,
        360 => 11,
        363..=367 => 12 + u32::from(id - 363),
        382 => 17,
        411..=413 => 18 + u32::from(id - 411),
        423 => 21,
        424 => 22,
        515..=518 => 23 + u32::from(id - 515),
        584 => 27,
        650 => 28,
        651 => 29,
        // All flower effects have the same unmarked surface.
        682 => 30,
        685 => 31,
        686 => 32,
        701 => 33,
        720 => 34,
        354 => 35,
        585 => 36,
        295 => 37,
        361 => 38,
        362 => 39,
        338 => 40,
        372 => 41,
        _ => return None,
    })
}

#[test]
fn each_horn_keeps_its_own_band_through_atlas_assembly() {
    let mut icons = std::collections::HashSet::new();
    for (n, horn) in rustcraft_survival::life::GoatHorn::ALL
        .into_iter()
        .enumerate()
    {
        let [x, y] = origin(horn.stack());
        let icon = std::array::from_fn::<_, 256, _>(|i| {
            let u = i as u32 % 16;
            let v = i as u32 / 16;
            let pixel = sheet()[(x + u, y + v)].0;
            assert_eq!(
                pixel,
                DROPS
                    .cutout(33 + n as u32, u, v)
                    .map_or([0; 4], |[r, g, b]| [r, g, b, 255])
            );
            pixel
        });
        assert!(icons.insert(icon));
    }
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

#[test]
fn seed_clusters_have_distinct_cutouts_and_leave_room_around_the_grains() {
    let atlas = sheet();
    let mut shapes = std::collections::HashSet::new();
    for id in [295, 361, 362] {
        let [x, y] = origin(Stack::one(id));
        let mask = std::array::from_fn::<_, 256, _>(|i| {
            atlas[(x + i as u32 % 16, y + i as u32 / 16)][3] > 0
        });
        let area = mask.iter().filter(|&&opaque| opaque).count();
        assert!((40..100).contains(&area), "seed cluster {id}: {area}");
        assert!(shapes.insert(mask), "shared seed silhouette {id}");
    }
}

#[test]
fn roasting_opens_the_fruit_and_keeps_room_for_an_outline() {
    let [raw, popped] = [650, 651].map(|id| {
        let mut image = Sprite::default();
        draw(&mut image, Stack::one(id));
        let mask = image.pixels.map(|row| row.map(|p| p.is_some()));
        for i in 0..16 {
            assert!(!mask[i][0] && !mask[i][15]);
            assert!(!mask[0][i] && !mask[15][i]);
        }
        mask
    });
    assert!(raw[1][8] && !popped[1][8]);
    assert!(popped[1][5] && !raw[1][5]);
}
