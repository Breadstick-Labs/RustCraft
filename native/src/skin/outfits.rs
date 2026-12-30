//! Built-in outfits and their export names.
use image::RgbaImage;

pub(super) struct Style {
    pub key: &'static str,
    pub label: &'static str,
    pub filename: &'static str,
    art: &'static [u8],
}

// Keys never end in ".png", keeping them distinct from imported files.
pub(super) const STYLES: [Style; 3] = [
    Style {
        key: "",
        label: "Lantern keeper",
        filename: "Keeper.png",
        art: include_bytes!("../../assets/classic/keeper.png"),
    },
    Style {
        key: "coast",
        label: "Shore scout",
        filename: "Scout.png",
        art: include_bytes!("../../assets/classic/scout.png"),
    },
    Style {
        key: "grove",
        label: "Orchard hand",
        filename: "Orchard.png",
        art: include_bytes!("../../assets/classic/orchard.png"),
    },
];

pub(super) fn style(key: &str) -> Option<&'static Style> {
    STYLES.iter().find(|style| style.key == key)
}

pub fn ranger() -> RgbaImage {
    outfit("")
}
pub(super) fn outfit(key: &str) -> RgbaImage {
    let source = style(key).unwrap_or(&STYLES[0]);
    image::load_from_memory(source.art)
        .expect("built-in explorer skin")
        .into_rgba8()
}

#[test]
fn explorer_templates_have_complete_bodies_and_individual_outer_layers() {
    let mut masks = std::collections::HashSet::new();
    for style in STYLES {
        let image = outfit(style.key);
        assert_eq!(image.dimensions(), (64, 64));
        for (left, top, width) in [(0, 0, 32), (0, 16, 56), (16, 48, 32)] {
            let base = image::imageops::crop_imm(&image, left, top, width, 16);
            assert!(base.to_image().pixels().all(|p| p[3] == 255));
        }
        for (left, top, width) in [(32, 0, 32), (16, 32, 24), (40, 32, 16), (48, 48, 16)] {
            let overlay = image::imageops::crop_imm(&image, left, top, width, 16).to_image();
            let silhouette = overlay.pixels().map(|p| p[3]).collect::<Vec<_>>();
            assert!(silhouette.contains(&0) && silhouette.contains(&255));
            assert!(silhouette.iter().all(|&a| matches!(a, 0 | 255)));
            // Right and left sleeves share a pattern.
            if top < 48 {
                assert!(masks.insert(silhouette));
            }
        }
    }
}
