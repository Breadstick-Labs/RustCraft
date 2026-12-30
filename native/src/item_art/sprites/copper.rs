//! Cutouts for copper doors and chain links.
use super::Sprite;

#[test]
fn copper_stack_sprites_own_independent_cells_and_leave_the_old_goods_visible() {
    use std::collections::BTreeSet;
    let sheet = super::sheet();
    let mut images = BTreeSet::new();
    let mut painted = [0usize; 4];
    for id in 603..=606 {
        let s = rustcraft_survival::Stack::one(id);
        let [x, y] = super::origin(s);
        let n = usize::from(id - 603);
        assert_eq!(usize::try_from(y + x / 16).unwrap(), 784 + n);
        let rgba = (0..256)
            .map(|j| sheet[(x + j % 16, y + j / 16)].0)
            .collect::<Vec<_>>();
        assert!(rgba.iter().all(|p| p[3] == 0 || p[3] == 255));
        painted[n] = rgba.iter().filter(|p| p[3] == 255).count();
        assert!((40..210).contains(&painted[n]));
        assert!(images.insert(rgba));
    }
    assert!(painted[3] < painted[2] && painted[2] < painted[1]);
    for &(id, m) in rustcraft_survival::creative::PALETTE {
        if !(603..=606).contains(&id) && crate::item_art::sprite_item(id) {
            let [x, y] = super::origin(rustcraft_survival::Stack {
                id,
                meta: m.into(),
                count: 1,
            });
            assert!(!(784..=787).contains(&(y + x / 16)), "{id}:{m}");
        }
    }
}

// The portable outline stays inside the common 16px slot border.
pub(super) fn door(c: &mut Sprite, age: usize) {
    c.stamp(
        [3, 1],
        &[
            b"5444444432",
            b"434____431",
            b"43_4__4_31",
            b"01__42__31",
            b"43_24_2_31",
            b"434____431",
            b"4333333231",
            b"4322220001",
            b"4343330501",
            b"4332330001",
            b"4333331231",
            b"0123341231",
            b"4334444231",
            b"3211111111",
        ],
        &crate::textures::copper::patina(age),
    );
}

// Two broad eyes, joined by a narrow link turned across the viewer.
// Cut the openings through the outline even at hotbar scale.
pub(super) fn chain(c: &mut Sprite, age: usize) {
    c.stamp(
        [4, 1],
        &[
            b"..4432..",
            b".43__32.",
            b".5____2.",
            b".4_23_3.",
            b".62_411.",
            b"..12332.",
            b"...13...",
            b"...42...",
            b".32542..",
            b".41_2_3.",
            b".3_21_6.",
            b".4____3.",
            b".62__21.",
            b"..3221..",
        ],
        &crate::textures::chain::inks(age),
    );
}

#[test]
fn copper_chain_icons_keep_both_eyes_open_and_share_only_waxed_pairs() {
    use rustcraft_survival::Stack;
    let [width, height] = crate::item_art::SPRITE_SIZE;
    let mut atlas = image::RgbaImage::new(width, height);
    let mut seen = std::collections::BTreeSet::new();
    for meta in 0..8 {
        let stack = Stack {
            meta,
            ..Stack::one(254)
        };
        let [x, y] = super::origin(stack);
        assert_eq!(y + x / 16, 945 + meta as u32 % 4);
        super::rasterize(&mut atlas, stack);
        let tile: Vec<_> = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect();
        for row in [3, 12] {
            assert_eq!(tile[row * 16 + 7][3], 0);
            assert_eq!(tile[row * 16 + 5][3], 255);
            assert_eq!(tile[row * 16 + 10][3], 255);
        }
        assert_eq!(seen.insert(tile), meta < 4);
    }
}
