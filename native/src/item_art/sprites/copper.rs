//! Separate copper and wax silhouettes for the portable resource stacks.
use super::Sprite;

pub(super) fn draw(c: &mut Sprite, id: u16) {
    // Opaque interiors. Every drawing has a one-pixel margin for its outline.
    let copper = [
        [72, 41, 46],
        [117, 50, 34],
        [159, 69, 42],
        [202, 95, 50],
        [226, 120, 67],
        [253, 165, 90],
        [255, 220, 152],
        [34, 104, 94],
        [37, 152, 133],
        [112, 214, 167],
    ];
    match id {
        603 => c.stamp(
            [1, 1],
            &[
                b".....2222.....",
                b"....265552....",
                b"....254432....",
                b"..2225433222..",
                b".265521125552.",
                b"26544222254432",
                b"25433266544312",
                b"24331254332111",
                b".211243332211.",
                b"..11243112652.",
                b"....2112254312",
                b".....112543311",
                b"........21111.",
                b".........111..",
            ],
            &[
                [87, 34, 17],
                [117, 48, 13],
                [179, 84, 8],
                [217, 122, 11],
                [248, 159, 23],
                [255, 204, 52],
                [255, 235, 128],
            ],
        ),
        604 => c.stamp(
            [1, 1],
            &[
                b"...1554.......",
                b"..1566133.....",
                b"..15432995....",
                b".135329887451.",
                b"19531488735431",
                b"17456277444321",
                b"12554424452111",
                b".3443145663971",
                b".2431215542871",
                b"..11132443271.",
                b"....29121321..",
                b"....1871211...",
                b".....1111.....",
            ],
            &copper,
        ),
        605 => c.stamp(
            [1, 3],
            &[
                b".......6554...",
                b"......655554..",
                b".....65554454.",
                b"....6554444341",
                b"...65544443331",
                b"..655444332221",
                b".655443322211.",
                b"65544332211...",
                b"145332211.....",
                b".122211.......",
                b"..111.........",
            ],
            &copper,
        ),
        606 => c.stamp(
            [4, 4],
            &[
                b"....554.",
                b"...65442",
                b"..655332",
                b".6544311",
                b"1544321.",
                b"144321..",
                b".2211...",
                b"..11....",
            ],
            &copper,
        ),
        _ => unreachable!(),
    }
}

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
            b"5444444431",
            b"431____131",
            b"43_4__4_31",
            b"32__44__31",
            b"43_3__4_31",
            b"43______31",
            b"4323333231",
            b"4322222501",
            b"4344444011",
            b"4332233231",
            b"3233332231",
            b"4333222231",
            b"4321111231",
            b"3211111110",
        ],
        &crate::textures::copper::door_inks(age),
    );
}

// Two broad eyes, joined by a narrow link turned across the viewer.
// Cut the openings through the outline even at hotbar scale.
pub(super) fn chain(c: &mut Sprite, age: usize) {
    c.stamp(
        [4, 1],
        &[
            b"..4543..",
            b".53__32.",
            b".4____6.",
            b".3_43_7.",
            b".62_412.",
            b"..21320.",
            b"....42..",
            b"...63...",
            b"..47321.",
            b".54_1_2.",
            b".4_21_6.",
            b".3____3.",
            b".62__21.",
            b"..2310..",
        ],
        &crate::textures::chain::inks(age, false),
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
