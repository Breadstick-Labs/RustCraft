//! Built-in outfits and their export names.
use image::{Rgba, RgbaImage};

pub(super) struct Style {
    pub key: &'static str,
    pub label: &'static str,
    pub filename: &'static str,
}

// Keys never end in ".png", keeping them distinct from imported files.
pub(super) const STYLES: [Style; 3] = [
    Style {
        key: "",
        label: "Lantern keeper",
        filename: "Keeper.png",
    },
    Style {
        key: "coast",
        label: "Shore scout",
        filename: "Scout.png",
    },
    Style {
        key: "grove",
        label: "Orchard hand",
        filename: "Orchard.png",
    },
];

pub(super) fn style(key: &str) -> Option<&'static Style> {
    STYLES.iter().find(|style| style.key == key)
}

pub fn ranger() -> RgbaImage {
    outfit("")
}
pub(super) fn outfit(style: &str) -> RgbaImage {
    let mut im = RgbaImage::new(64, 64);
    let mut fill = |x: u32, y: u32, w: u32, h: u32, hex: u32| {
        for j in y..y + h {
            for i in x..x + w {
                let n = ((i * 17 + j * 31 + i * j * 7) % 9) as u8;
                let [r, g, b] =
                    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8].map(|v| v.saturating_sub(n));
                im.put_pixel(i, j, Rgba([r, g, b, 255]));
            }
        }
    };
    let [hair, skin, coat, pants, leather, gold, scarf, lip] = match style {
        "coast" => [
            0x282136, 0x955132, 0x384b82, 0x293346, 0x503137, 0x69e0cc, 0xffbc59, 0x612d2b,
        ],
        "grove" => [
            0x963f25, 0xffc58c, 0x587846, 0x443150, 0x583834, 0xfacf75, 0xa92749, 0xbb5641,
        ],
        _ => [
            0x462b33, 0xd99262, 0x287376, 0x36405a, 0x633931, 0xffbc59, 0xd95832, 0xa04c43,
        ],
    };
    fill(0, 0, 32, 16, hair);
    fill(0, 16, 56, 16, coat);
    fill(8, 10, 8, 6, skin);
    fill(8, 10, 2, 1, hair);
    fill(14, 10, 2, 1, hair);
    for x in [9, 13] {
        fill(x, 12, 2, 1, 0xffedd3);
    }
    for x in [10, 13] {
        fill(x, 12, 1, 1, 0x213043);
    }
    fill(11, 14, 2, 1, lip);
    for x in [5, 17] {
        fill(x, 12, 2, 2, skin);
    }
    match style {
        "coast" => {
            // A white knit cap with a blue band and a diamond badge.
            fill(32, 8, 32, 2, 0xf0e8d5);
            fill(40, 0, 8, 8, 0xe7decc);
            fill(32, 10, 32, 1, coat);
            fill(43, 9, 2, 2, gold);
            fill(9, 15, 6, 1, hair);
            fill(8, 13, 1, 3, hair);
            fill(15, 13, 1, 3, hair);
        }
        "grove" => {
            // Long hair, two small braids and a flower behind one ear.
            fill(32, 8, 8, 8, hair);
            fill(48, 8, 16, 8, hair);
            fill(40, 0, 8, 8, hair);
            fill(40, 8, 8, 2, hair);
            fill(40, 10, 1, 3, hair);
            fill(47, 10, 1, 3, hair);
            fill(46, 9, 3, 1, 0xf599a8);
            fill(47, 8, 1, 3, 0xf599a8);
            fill(47, 9, 1, 1, gold);
            for x in [33, 38] {
                fill(x, 36, 2, 7, hair);
                fill(x, 42, 2, 1, scarf);
            }
        }
        _ => {
            fill(32, 8, 32, 2, 0xb34e34);
            fill(40, 0, 8, 8, 0xa44335);
            fill(32, 8, 32, 1, 0xea7640);
            fill(45, 8, 2, 2, gold);
        }
    }
    fill(16, 16, 24, 16, coat);
    fill(23, 21, 2, 9, 0x1f525d);
    fill(16, 20, 24, 2, scarf);
    fill(21, 22, 2, 3, scarf);
    fill(16, 29, 24, 2, leather);
    fill(23, 29, 2, 2, gold);
    for i in 0..8 {
        fill(20 + i, 27 - i, 2, 2, leather);
        fill(32 + i, 20 + i, 1, 2, leather);
    }
    for (x, y) in [(40, 16), (32, 48)] {
        fill(x, y, 16, 16, coat);
        fill(x, y + 10, 16, 2, leather);
        fill(x, y + 10, 16, 1, gold);
        fill(x, y + 12, 16, 4, skin);
        fill(x + 8, y, 4, 4, skin);
    }
    for (x, y) in [(0, 16), (16, 48)] {
        fill(x, y, 16, 16, pants);
        fill(x, y + 12, 16, 4, leather);
        fill(x, y + 15, 16, 1, hair);
        fill(x + 8, y, 4, 4, hair);
        fill(x + 5, y + 12, 2, 1, gold);
    }
    im
}
