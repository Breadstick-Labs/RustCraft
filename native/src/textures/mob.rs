//! One immutable, baked page per look. UVs address the same rectangle
//! across all successful repaints and exports in that look.
#[cfg(not(target_arch = "wasm32"))]
mod codec;
use image::RgbaImage;
use std::{
    ops::Range,
    sync::{Arc, OnceLock},
};

pub(crate) struct Skin {
    pub name: &'static str,
    pub origin: [u32; 2],
    pub size: (u32, u32),
    pub cutouts: bool,
    slots: Range<usize>,
}

pub(crate) struct Catalog {
    png: &'static [u8],
    slots: OnceLock<Box<[u8]>>,
    compressed: &'static [u8],
    pub skins: &'static [Skin],
}

include!(concat!(env!("OUT_DIR"), "/mobs.rs"));

pub(crate) fn catalog() -> &'static Catalog {
    &CLASSIC
}

impl Catalog {
    pub fn skin(&self, name: &str) -> Option<&Skin> {
        self.skins
            .binary_search_by_key(&name, |s| s.name)
            .ok()
            .map(|i| &self.skins[i])
    }

    pub fn boxes(&self, name: &str) -> &[[u8; crate::avatars::rig::STRIDE]] {
        let skin = self.skin(name).expect("baked skin");
        debug_assert!(
            skin.origin[0] + skin.size.0 <= 2048 && skin.origin[1] + skin.size.1 <= PAGE_HEIGHT
        );
        let slots = self.slots.get_or_init(|| {
            use std::io::Read as _;
            let mut decoder = flate2::read::ZlibDecoder::new(self.compressed);
            let mut data = vec![0; self.skins.last().expect("baked skins").slots.end];
            decoder.read_exact(&mut data).expect("baked box records");
            assert_eq!(decoder.read(&mut [0]).expect("box checksum"), 0);
            data.into_boxed_slice()
        });
        slots[skin.slots.clone()].as_chunks().0
    }
}

pub(crate) fn builtin() -> Arc<RgbaImage> {
    static PAGE: OnceLock<Arc<RgbaImage>> = OnceLock::new();
    PAGE.get_or_init(|| {
        let raw = catalog().png;
        let pixels = image::load_from_memory_with_format(raw, image::ImageFormat::Png)
            .expect("baked mob PNG")
            .into_rgba8();
        Arc::new(pixels)
    })
    .clone()
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn custom(dir: &std::path::Path) -> Result<(Arc<RgbaImage>, bool), String> {
    use std::{collections::BTreeMap, fs};
    let catalog = catalog();
    let metadata = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    if !metadata.is_dir() {
        return Err("expected a mob skin directory".into());
    }
    let mut files = BTreeMap::new();
    let mut bytes = 0;
    for (i, entry) in fs::read_dir(dir).map_err(|e| e.to_string())?.enumerate() {
        if i >= 512 {
            return Err("expected at most 512 files in the skin directory".into());
        }
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "expected UTF-8 file name")?;
        // parts.csv is for the offline model baker. Opening a source
        // directory reloads pixels only, never indices or executable data.
        if name.starts_with('.') || name == "parts.csv" {
            continue;
        }
        let stem = name
            .strip_suffix(".png")
            .ok_or_else(|| format!("{name}: expected .png"))?;
        let key = stem.split('.').next().unwrap();
        let layer = &stem[key.len()..];
        let skin = catalog
            .skin(key)
            .ok_or_else(|| format!("{name}: unknown mob skin"))?;
        let order = codec::MATERIALS
            .iter()
            .position(|&m| m == layer)
            .ok_or_else(|| format!("{name}: unknown material layer"))?;
        let len = fs::symlink_metadata(entry.path())
            .map_err(|e| format!("{name}: {e}"))?
            .len();
        bytes += len.min(codec::MAX_BYTES + 1);
        if bytes > 32 * 1024 * 1024 {
            return Err("mob pack exceeds 32 MiB".into());
        }
        files.insert((skin.name, order), (skin, entry.path(), name));
    }
    if files.is_empty() {
        return Err("no mob PNGs in this directory".into());
    }
    // Built-in cutouts are already handled by the corresponding herd.
    let mut cutouts = false;
    let mut page = builtin();
    let scratch = Arc::make_mut(&mut page);
    debug_assert_eq!(scratch.width(), codec::SIDE);
    for ((_, order), (skin, path, name)) in files {
        let png = codec::read(&path, Some(skin.size)).map_err(|e| format!("{name}: {e}"))?;
        if order == 0 {
            let (opaque, clear) = coverage(&png, skin, catalog);
            if !opaque {
                return Err(format!("{name}: empty skin"));
            }
            cutouts |= clear && !skin.cutouts && skin.name != "Dragon";
        }
        codec::apply(scratch, skin.origin, codec::MATERIALS[order], &png)
            .map_err(|e| format!("{name}: {e}"))?;
    }
    Ok((page, cutouts))
}

// An isolated mark in the gutter of a sheet must not let an entirely
// blank body replace the last good generation. Cutout parts are legal.
#[cfg(not(target_arch = "wasm32"))]
fn coverage(png: &RgbaImage, skin: &Skin, catalog: &Catalog) -> (bool, bool) {
    use crate::avatars::rig::uv;
    let (mut opaque, mut clear) = (false, false);
    for slot in catalog.boxes(skin.name) {
        let (origin, size) = uv::unpack(slot);
        let [u, v] = origin.map(u32::from);
        let [w, h, d] = size.map(u32::from);
        let sail = skin.name == "Dragon" && slot[2] == 2;
        for y in 0..d + h {
            for x in 0..2 * (w + d) {
                if !codec::mapped([x, y], [w, h, d], sail) {
                    continue;
                }
                let p = (u + x - skin.origin[0], v + y - skin.origin[1]);
                let painted = png[p][3] != 0;
                opaque |= painted;
                clear |= !painted;
                if opaque && clear {
                    return (true, true);
                }
            }
        }
    }
    (opaque, clear)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::textures::{Art, Look};
    use image::Rgba;

    #[test]
    fn masks_keep_coverage_dye_and_emission_independent() {
        let blank = Rgba([0; 4]);
        let fixed = codec::compose(blank, "", Rgba([0, 0, 0, 255])).unwrap();
        assert_eq!(fixed, Rgba([0, 0, 0, codec::FIXED]));
        let dye = codec::compose(fixed, ".mask", Rgba([255, 0, 0, 255])).unwrap();
        assert_eq!(dye[3], codec::TINT);
        assert_eq!(codec::compose(dye, ".mask", blank).unwrap(), dye);
        assert_eq!(
            codec::compose(dye, ".mask", Rgba([0, 0, 0, 255])).unwrap(),
            fixed
        );
        let emissive = codec::compose(dye, ".mask", Rgba([255, 255, 0, 255])).unwrap();
        assert_eq!(emissive[3], codec::TINT | codec::LIGHT);
        assert_eq!(
            codec::compose(dye, ".coat", Rgba([255, 255, 255, 0])).unwrap(),
            dye
        );
        let white = codec::compose(dye, ".coat", Rgba([255; 4])).unwrap();
        assert_eq!(white, Rgba([255, 255, 255, codec::TINT]));
        let highlight = codec::compose(white, ".mask", Rgba([0, 255, 0, 255])).unwrap();
        assert_eq!(
            highlight,
            Rgba([255, 255, 255, codec::FIXED | codec::LIGHT])
        );
        assert_eq!(codec::compose(highlight, "", blank).unwrap(), blank);
        assert_eq!(
            codec::compose(blank, ".coat", Rgba([255; 4])).unwrap(),
            blank
        );
        assert!(codec::compose(blank, "", Rgba([0, 0, 0, 128])).is_err());
        assert!(codec::compose(blank, ".mask", Rgba([0, 128, 0, 255])).is_err());
    }

    #[test]
    fn cutouts_are_classified_from_mapped_texels_on_each_skin() {
        let page = catalog();
        let pixels = builtin();
        for skin in page.skins {
            let [x, y] = skin.origin;
            let local =
                image::imageops::crop_imm(&*pixels, x, y, skin.size.0, skin.size.1).to_image();
            assert_eq!(
                coverage(&local, skin, page),
                (true, skin.cutouts),
                "{}",
                skin.name
            );
        }
        assert!(page.skin("Skeleton").unwrap().cutouts);
        assert!(!page.skin("Cow").unwrap().cutouts);
    }

    #[test]
    fn a_dab_on_the_unused_half_of_a_sail_cannot_hide_the_dragon() {
        use crate::avatars::rig::uv;
        {
            let page = catalog();
            let dragon = page.skin("Dragon").unwrap();
            let slot = page.boxes("Dragon").iter().find(|s| s[2] == 2).unwrap();
            let (origin, size) = uv::unpack(slot);
            let [u, v, w, h] = uv::net(origin, size, uv::Face::Front).0.map(u32::from);
            let [x, y] = [u - dragon.origin[0], v - dragon.origin[1]];
            let mut paint = RgbaImage::new(dragon.size.0, dragon.size.1);
            paint.put_pixel(x - 1, y, Rgba([255; 4]));
            paint.put_pixel(x + w - 1, y, Rgba([255; 4]));
            assert_eq!(coverage(&paint, dragon, page), (false, true));
            paint.put_pixel(x, y + h - 1, Rgba([255; 4]));
            assert_eq!(coverage(&paint, dragon, page), (true, true));
        }
    }

    #[test]
    fn opening_the_published_source_directory_matches_the_bake() {
        {
            let dir = "classic";
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/mobs")
                .join(dir);
            let (loaded, cutouts) = custom(&path).unwrap();
            assert!(!cutouts, "the original sheets need no additional cutouts");
            assert!(loaded.as_raw() == builtin().as_raw());
        }
    }

    #[test]
    fn rejected_files_cannot_hide_a_skin_or_escape_a_paint_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let file = folder.join("Cow.png");
        let load = || custom(folder).unwrap_err();
        let (w, h) = catalog().skin("Cow").unwrap().size;
        let mut gutter = RgbaImage::new(w, h);
        gutter.put_pixel(0, 0, Rgba([255; 4]));
        gutter.save(&file).unwrap();
        assert!(load().contains("empty skin"));
        std::fs::File::create(&file)
            .unwrap()
            .set_len(codec::MAX_BYTES + 1)
            .unwrap();
        assert!(load().contains("4 MiB"));
        RgbaImage::new(codec::MAX_SKIN + 1, 1).save(&file).unwrap();
        assert!(load().contains("Cow.png"));
        std::fs::rename(&file, folder.join("Cow.glint.png")).unwrap();
        assert!(load().contains("unknown material layer"));
        std::fs::rename(folder.join("Cow.glint.png"), folder.join("Unlisted.png")).unwrap();
        assert!(load().contains("unknown mob skin"));
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().unwrap();
            let external = outside.path().join("Other.png");
            std::fs::rename(folder.join("Unlisted.png"), &external).unwrap();
            std::os::unix::fs::symlink(&external, &file).unwrap();
            assert!(load().contains("regular PNG"));
            let alias = outside.path().join("alias");
            std::os::unix::fs::symlink(folder, &alias).unwrap();
            assert!(custom(&alias).unwrap_err().contains("directory"));
        }
    }

    #[test]
    fn snapshots_pin_both_edits_while_an_invalid_layer_rejects_the_whole_update() {
        let dir = tempfile::tempdir().unwrap();
        for look in Look::ALL {
            let builtin = Art::builtin(look);
            let catalog = catalog();
            let cow = catalog.skin("Cow").unwrap();
            let [x, y] = cow.origin;
            let (w, h) = cow.size;
            let load = || Art::builtin(look).with_skins(Some(dir.path().into()));
            let paint = |rgb: [u8; 4]| {
                RgbaImage::from_pixel(w, h, Rgba(rgb))
                    .save(dir.path().join("Cow.png"))
                    .unwrap()
            };
            paint([2, 17, 255, 255]);
            let first = load().unwrap();
            let export = first.clone();
            assert!(Arc::ptr_eq(&first.mobs, &export.mobs));
            paint([254, 0, 80, 255]);
            let second = load().unwrap();
            assert!(!Arc::ptr_eq(&first.mobs, &second.mobs));
            let color = |page: &Art| page.mobs[(x, y)].0[..3] == [2, 17, 255];
            assert!(color(&export));
            assert_eq!(&second.mobs[(x, y)].0[..3], &[254, 0, 80]);
            assert_eq!(builtin.terrain, second.terrain);
            let bad = dir.path().join("Goat.mask.png");
            std::fs::write(&bad, b"bad image").unwrap();
            paint([56, 92, 250, 255]);
            let failed = load().unwrap_err();
            assert!(failed.contains("Goat.mask.png"));
            std::fs::remove_file(bad).unwrap();
            assert_eq!(&second.mobs[(x, y)].0[..3], &[254, 0, 80]);
            assert!(color(&export));
            assert!(Arc::ptr_eq(&builtin.mobs, &Art::builtin(look).mobs));
            RgbaImage::new(w + 1, h)
                .save(dir.path().join("Cow.png"))
                .unwrap();
            assert!(load().unwrap_err().contains("expected"));
        }
    }
}
