//! Small paintings for the bundled look. Decode once, then sample
//! in tile coordinates while assembling a pack's terrain and icon pages.
use image::RgbaImage;
use std::sync::OnceLock;

pub(crate) struct Sheet {
    png: &'static [u8],
    columns: u32,
    rows: u32,
    image: OnceLock<RgbaImage>,
}

impl Sheet {
    pub(crate) const fn new(png: &'static [u8], columns: u32, rows: u32) -> Self {
        Self {
            png,
            columns,
            rows,
            image: OnceLock::new(),
        }
    }

    pub(super) fn pixel(&self, tile: u32, x: u32, y: u32) -> [u8; 4] {
        let art = self.image.get_or_init(|| {
            let art = image::load_from_memory(self.png)
                .expect("bundled Classic art")
                .into_rgba8();
            assert_eq!(art.dimensions(), (self.columns * 16, self.rows * 16));
            art
        });
        debug_assert!(x < 16 && y < 16);
        art[(tile % self.columns * 16 + x, tile / self.columns * 16 + y)].0
    }

    pub(super) fn opaque(&self, tile: u32, x: u32, y: u32) -> [u8; 3] {
        let [r, g, b, a] = self.pixel(tile, x, y);
        debug_assert_eq!(a, 255);
        [r, g, b]
    }

    pub(crate) fn cutout(&self, tile: u32, x: u32, y: u32) -> Option<[u8; 3]> {
        let [r, g, b, a] = self.pixel(tile, x, y);
        (a != 0).then_some([r, g, b])
    }
}
