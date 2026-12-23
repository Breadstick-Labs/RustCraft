//! Sign materials, mounting hardware and raw ink.
use super::*;

// A curved sac with a silver lip above its narrow neck. The cool
// reflection distinguishes it from the dish of loose black dye.
pub(super) fn ink(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b"..........22..",
            b".........6742.",
            b"........655542",
            b".......2531122",
            b".......3655541",
            b".......254332.",
            b".....24554321.",
            b"...2456753221.",
            b"..35786543310.",
            b".256654332110.",
            b"265543322110..",
            b"36433211100...",
            b".22111000.....",
            b"..0000........",
        ],
        &[
            [29, 28, 43],
            [37, 37, 55],
            [48, 48, 71],
            [61, 62, 86],
            [77, 81, 105],
            [96, 105, 134],
            [124, 140, 165],
            [163, 188, 200],
            [216, 228, 228],
        ],
    );
}

pub(super) fn board(c: &mut Sprite, s: Stack) {
    let Some(wood) = rustcraft_voxel::wood::get(s.meta) else {
        return;
    };
    let plank = crate::textures::joinery::pigment(wood.planks).map(|v| (255. * v).round() as u8);
    let palette = [
        shade(plank, 106),
        shade(plank, 157),
        shade(plank, 213),
        plank,
        light(plank, 61),
        light(plank, 96),
        [64, 70, 88],
        [123, 137, 158],
        [187, 202, 213],
        [226, 237, 231],
    ];
    if s.id == 600 {
        c.stamp(
            [1, 1],
            &[
                b"..87......87..",
                b".9_6......8_6.",
                b"..78......78..",
                b"..6_7....6_7..",
                b"..87......87..",
                b"55599444449943",
                b"43376233337632",
                b"33332223322222",
                b"32223333333231",
                b"21111121111111",
                b"43334333332432",
                b"33332224333322",
                b"32333233332221",
                b"11101111011110",
            ],
            &palette,
        );
    } else {
        c.stamp(
            [1, 2],
            &[
                b"55554444443443",
                b"43333233333332",
                b"32822332222821",
                b"34333323333321",
                b"21121111111110",
                b"44333433322432",
                b"32823332332821",
                b"11101111011110",
            ],
            &palette,
        );
        let post = crate::textures::joinery::sign_post(wood).map(|v| (255. * v).round() as u8);
        c.stamp(
            [7, 10],
            &[b"10", b"31", b"21", b"20", b"10"],
            &[shade(post, 127), shade(post, 193), post, light(post, 43)],
        );
    }
}
pub(super) fn chain(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b"..........443.",
            b".........42_21",
            b"........42__10",
            b".......43__10.",
            b".......24110..",
            b".....34220....",
            b"....32__11....",
            b"....41__10....",
            b"....34210.....",
            b"..34310.......",
            b".42_11........",
            b"42__10........",
            b"31_10.........",
            b".210..........",
        ],
        &[
            [44, 48, 62],
            [73, 81, 98],
            [117, 126, 146],
            [169, 182, 201],
            [226, 236, 242],
        ],
    );
}
pub(super) fn nugget(c: &mut Sprite) {
    c.stamp(
        [5, 6],
        &[b".34432", b"455432", b"343221", b"21110."],
        &[
            [65, 57, 61],
            [104, 95, 92],
            [154, 147, 137],
            [183, 184, 175],
            [225, 226, 216],
            [255, 255, 245],
        ],
    );
}

#[test]
fn standing_sign_icons_keep_their_bark_below_the_writing_area() {
    let sprites = sheet();
    // The original oak icon has its own handwritten design.
    for wood in &rustcraft_voxel::wood::ALL[1..] {
        let [x, y] = origin(Stack {
            id: 323,
            meta: u64::from(wood.meta),
            count: 1,
        });
        let post = match wood.origin {
            rustcraft_voxel::Block::BambooBlock => crate::textures::joinery::pigment(wood.planks),
            log => crate::textures::timber::pigment(log),
        };
        let [r, g, b] = post.map(|c| (c * 255.).round() as u8);
        assert_eq!(sprites[(x + 7, y + 12)].0, [r, g, b, 255], "{}", wood.name);
    }
}

#[test]
fn loose_iron_nugget_fits_its_small_beveled_profile() {
    let [x, y] = origin(Stack::one(452));
    let sprites = sheet();
    let visible = |i, j| sprites[(x + i, y + j)][3] != 0;
    for j in 0..16 {
        for i in 0..16 {
            if visible(i, j) {
                assert!((4..12).contains(&i) && (5..11).contains(&j), "{i},{j}");
            }
        }
    }
    assert!(visible(4, 8) && visible(11, 7));
    assert!(sprites[(x + 6, y + 7)][0] > sprites[(x + 9, y + 9)][0]);
}

#[test]
fn every_board_iron_part_and_ink_sac_has_a_unique_tile_and_drawing() {
    let sheet = sheet();
    let mut taken = std::collections::HashSet::new();
    let mut seen = std::collections::HashSet::new();
    let stacks = (0..13)
        .flat_map(|meta| [323, 600].map(|id| Stack { id, meta, count: 1 }))
        .chain([Stack::one(214), Stack::one(452), Stack::one(601)]);
    for s in stacks {
        let [x, y] = origin(s);
        assert!(taken.insert((x, y)));
        let art =
            std::array::from_fn::<_, 256, _>(|i| sheet[(x + i as u32 % 16, y + i as u32 / 16)].0);
        assert!(art.iter().any(|c| c[3] == 0));
        assert!(art.iter().filter(|c| c[3] == 255).count() >= 40);
        assert!(seen.insert(art), "{s:?}");
        if s.id == 600 {
            assert_eq!(sheet[(x + 3, y + 2)][3], 0);
            assert_eq!(sheet[(x + 12, y + 2)][3], 0);
        }
        if s.id == 214 {
            assert_eq!(sheet[(x + 8, y + 7)][3], 0);
        }
        if s.id == 601 {
            // The upper lip stays visible against the dark aperture at slot size.
            let lip = sheet[(x + 11, y + 2)];
            let opening = sheet[(x + 11, y + 4)];
            assert_eq!([lip[3], opening[3]], [255; 2]);
            assert!(lip[2].saturating_sub(opening[2]) > 100);
        }
    }
    assert_eq!(seen.len(), 29);
    assert_eq!(origin(Stack::one(601)), [176, 720]);
    let [x, y] = origin(Stack::one(351));
    let black =
        std::array::from_fn::<_, 256, _>(|i| sheet[(x + i as u32 % 16, y + i as u32 / 16)].0);
    assert!(!seen.contains(&black));
    assert_eq!(origin(Stack::one(323)), [48, 64]);
    for index in 0..rustcraft_survival::creative::PALETTE.len() {
        let Some(s) = rustcraft_survival::creative::stack(index) else {
            continue;
        };
        if !sprite_item(s.id) || matches!(s.id, 323 | 600 | 214 | 452 | 601) {
            continue;
        }
        let [x, y] = origin(s);
        assert!(!taken.contains(&(x, y)), "{s:?}");
    }
}
