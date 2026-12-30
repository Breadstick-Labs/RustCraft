//! Gallery pictures and vinyl records.
use super::*;

static GALLERY: Sheet = Sheet::new(include_bytes!("../../../assets/classic/gallery.png"), 4, 2);

pub(super) fn draw(c: &mut Sprite, id: u16) {
    let surface = match id {
        838 => 0,  // frame
        839 => 1,  // glowing frame
        321 => 2,  // sunset canvas
        817 => 3,  // fragment
        2266 => 5, // chipped edge
        2276 => 6, // red shellac
        2270 => 7, // teal
        _ => 4,
    };
    c.cutout(&GALLERY, surface);
    if surface >= 4 {
        label(c, id);
    }
}

#[test]
fn named_and_blank_tags_share_a_cutout_without_borrowing_another_item() {
    let tag = Stack::one(421);
    let [x, y] = origin(tag);
    assert_eq!(origin(Stack { meta: 9, ..tag }), [x, y]);
    for item in rustcraft_survival::ITEMS
        .iter()
        .filter(|i| i.id != tag.id && sprite_item(i.id))
    {
        assert_ne!(origin(Stack::one(item.id)), [x, y], "{}", item.id);
    }
    let pixels = sheet();
    assert_eq!(pixels[(x + 11, y + 3)][3], 0);
    assert_eq!(pixels[(x + 6, y + 8)].0, [91, 57, 63, 255]);
    assert_eq!(pixels[(x + 11, y + 1)].0, [253, 105, 64, 255]);
}

fn label(c: &mut Sprite, id: u16) {
    let label = match id {
        2268 => [88, 205, 230],
        2269 => [170, 50, 23],
        2270 => [65, 224, 204],
        2271 => [242, 173, 70],
        2272 => [255, 147, 117],
        2273 => [224, 197, 149],
        2274 => [180, 234, 252],
        2275 => [149, 228, 137],
        2276 => [244, 202, 96],
        2277 => [97, 219, 244],
        2278 => [235, 166, 116],
        _ => DYES[usize::from(id % 16)],
    };
    c.stamp(
        [5, 5],
        &[
            b"122221", b"211110", b"21__10", b"21__10", b"111110", b"100001",
        ],
        &[shade(label, 204), label, light(label, 36)],
    );

    // Printed marks on the paper label. Keep the center square
    // clear so the spindle hole survives at ordinary inventory size.
    let mark = match id {
        2256 => [
            b".0.00.", b".0....", b"......", b"......", b"....0.", b".00.0.",
        ],
        2257 => [
            b".0..0.", b".0000.", b"......", b"......", b"......", b"......",
        ],
        2258 => [
            b".00...", b".00...", b"......", b"......", b"...00.", b"...00.",
        ],
        2259 => [
            b"...00.", b"..0..0", b"......", b"......", b"0..0..", b".00...",
        ],
        2260 => [
            b"......", b"......", b"......", b"......", b"000000", b"......",
        ],
        2261 => [
            b"......", b"..00..", b".0....", b"....0.", b"..00..", b"......",
        ],
        2262 => [
            b"...0..", b"....0.", b".....0", b"0.....", b".0....", b"..0...",
        ],
        2263 => [
            b"..00..", b"......", b"0....0", b"0....0", b"......", b"..00..",
        ],
        2264 => [
            b"......", b"000000", b"......", b"......", b"000000", b"......",
        ],
        2265 => [
            b"......", b"......", b"0....0", b"0....0", b".0..0.", b"..00..",
        ],
        2266 => [
            b"......", b".0..0.", b".0..0.", b".0..0.", b".0..0.", b"......",
        ],
        2267 => [
            b".0000.", b".0..0.", b"......", b"......", b".0..0.", b".0000.",
        ],
        2268 => [
            b"..00..", b".0..0.", b"0....0", b"0....0", b"0....0", b".0000.",
        ],
        2269 => [
            b".0..0.", b"0.00.0", b"......", b".0..0.", b"..00..", b"......",
        ],
        2270 => [
            b".0000.", b".0....", b"......", b"....0.", b"....0.", b".0000.",
        ],
        2271 => [
            b"...00.", b"..0..0", b".0....", b"0.....", b".0....", b"..0...",
        ],
        2272 => [
            b".0..0.", b".0..0.", b"0....0", b"0....0", b".0000.", b"......",
        ],
        2273 => [
            b"..00..", b"..00..", b"......", b"......", b"000000", b".0..0.",
        ],
        2274 => [
            b"..00..", b"0.00.0", b".0..0.", b".0..0.", b"0.00.0", b"..00..",
        ],
        2275 => [
            b".0....", b"0....0", b"....0.", b".0....", b"0....0", b"....0.",
        ],
        2276 => [
            b"......", b".0000.", b"......", b"0....0", b"0.00.0", b".0000.",
        ],
        2277 => [
            b"...00.", b"..00..", b".0....", b"....0.", b"..00..", b".00...",
        ],
        2278 => [
            b"..00..", b".0000.", b"00..00", b"00..00", b".0000.", b"..00..",
        ],
        _ => unreachable!(),
    };
    let ink = if matches!(id, 2258 | 2263 | 2265..=2267 | 2269) {
        [255, 244, 209]
    } else {
        shade(label, 105)
    };
    c.stamp([5, 5], &mark, &[ink]);
}

#[test]
fn record_labels_survive_a_two_tone_display() {
    let mut labels = std::collections::HashSet::new();
    for id in rustcraft_survival::furnishings::Record::DISCS {
        let [x, y] = origin(Stack::one(id));
        let pixels = std::array::from_fn::<_, 36, _>(|i| {
            let (u, v) = (i as u32 % 6, i as u32 / 6);
            let [r, g, b, a] = sheet()[(x + 5 + u, y + 5 + v)].0;
            assert_eq!(a == 0, (2..4).contains(&u) && (2..4).contains(&v));
            (3 * u16::from(r) + 6 * u16::from(g) + u16::from(b)) >= 1280
        });
        assert!(labels.insert(pixels), "indistinguishable label on {id}");
    }
}

#[test]
fn passage_bound_or_lost_compass_keeps_its_glint() {
    let compass = Stack::one(692);
    assert_eq!(origin(compass), [0, 1008]);
    assert_eq!(
        origin(compass),
        origin(Stack {
            meta: 257,
            ..compass
        })
    );
    let [x, y] = origin(compass);
    let art = image::imageops::crop_imm(sheet(), x, y, 16, 16);
    assert!(
        art.to_image()
            .pixels()
            .filter(|p| p[2] > p[1] && p[0] > 130)
            .count()
            > 12
    );
}
