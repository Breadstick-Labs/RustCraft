//! Validate profile PNGs and expand classic layouts before rendering or upload.
use super::outfits::{STYLES, outfit, style};
use image::RgbaImage;
use std::{fs, io, path::Path};

pub(super) fn installed(root: &Path) -> io::Result<Vec<String>> {
    let folder = root.join("skins");
    fs::create_dir_all(&folder)?;
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)?.flatten() {
        if entry.file_type().is_ok_and(|ty| ty.is_file())
            && let Ok(name) = entry.file_name().into_string()
            && name.to_ascii_lowercase().ends_with(".png")
        {
            files.push(name);
        }
    }
    files.sort();
    Ok(files)
}

pub(super) fn export(folder: &Path, name: &str) -> (&'static str, io::Result<()>) {
    let template = style(name).unwrap_or(&STYLES[0]);
    let result = fs::File::create_new(folder.join(template.filename)).and_then(|mut f| {
        outfit(template.key)
            .write_to(&mut f, image::ImageFormat::Png)
            .map_err(io::Error::other)
    });
    (template.filename, result)
}

fn normalize(mut im: RgbaImage) -> io::Result<RgbaImage> {
    if im.width() != 64 || !matches!(im.height(), 32 | 64) {
        return Err(io::Error::other("Use a 64×32 or 64×64 PNG."));
    }
    if im.height() == 32 {
        let mut full = RgbaImage::new(64, 64);
        image::imageops::replace(&mut full, &im, 0, 0);
        // Older fully opaque sheets often have an unused solid hat rectangle.
        if (0..16).all(|y| (32..64).all(|x| im[(x, y)][3] == 255)) {
            for y in 0..16 {
                for x in 32..64 {
                    full[(x, y)][3] = 0;
                }
            }
        }
        for (src, dst) in [(0, 16), (40, 32)] {
            for (from, to, y, h) in [
                (4, 4, 0, 4),
                (8, 8, 0, 4),
                (0, 8, 4, 12),
                (4, 4, 4, 12),
                (8, 0, 4, 12),
                (12, 12, 4, 12),
            ] {
                for j in y..y + h {
                    for i in 0..4 {
                        full[(dst + to + i, 48 + j)] = im[(src + from + 3 - i, 16 + j)];
                    }
                }
            }
        }
        im = full;
    }
    for (x, y, w) in [(0, 0, 32), (0, 16, 56), (16, 48, 32)] {
        for j in y..y + 16 {
            for i in x..x + w {
                im[(i, j)][3] = 255;
            }
        }
    }
    Ok(im)
}

fn read(path: &Path) -> io::Result<RgbaImage> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.len() > 1024 * 1024 || !metadata.is_file() {
        return Err(io::Error::other("Choose a PNG file under 1 MiB."));
    }
    let bytes = fs::read(path)?;
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png);
    if !matches!(
        reader.into_dimensions().map_err(io::Error::other)?,
        (64, 32 | 64)
    ) {
        return Err(io::Error::other("Use a 64×32 or 64×64 PNG."));
    }
    normalize(
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map_err(io::Error::other)?
            .to_rgba8(),
    )
}

pub fn load(root: &Path, name: &str) -> io::Result<RgbaImage> {
    if style(name).is_some() {
        return Ok(outfit(name));
    }
    if Path::new(name).file_name() != Some(name.as_ref())
        || !name.to_ascii_lowercase().ends_with(".png")
    {
        return Err(io::Error::other("Choose a PNG from the skins folder."));
    }
    read(&root.join("skins").join(name))
}

// Re-encode dropped files so the profile only stores the validated pixels.
// Never overwrite a player's original or an existing edited template.
pub(super) fn import(folder: &Path, path: &Path) -> io::Result<String> {
    let pixels = read(path)?;
    let stem = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("Explorer");
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    pixels
        .write_to(temp.as_file_mut(), image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    for i in 1..=999 {
        let name = if i == 1 {
            format!("{stem}.png")
        } else {
            format!("{stem} ({i}).png")
        };
        match temp.persist_noclobber(folder.join(&name)) {
            Ok(_) => return Ok(name),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => temp = e.file,
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::other("Rename the skin and try again."))
}

#[cfg(test)]
mod tests {
    use super::super::ranger;
    use super::*;
    use image::Rgba;

    #[test]
    fn legacy_limbs_are_mirrored_and_hat_cutouts_survive() {
        let mut im = RgbaImage::new(64, 32);
        im[(44, 20)] = Rgba([1, 2, 3, 0]);
        im[(0, 22)] = Rgba([4, 5, 6, 255]);
        im[(41, 10)] = Rgba([3, 7, 9, 255]);
        let im = normalize(im).unwrap();
        assert_eq!(im[(39, 52)], Rgba([1, 2, 3, 255]));
        assert_eq!(im[(27, 54)], Rgba([4, 5, 6, 255]));
        assert_eq!(im[(41, 10)][3], 255);
        assert_eq!(im[(40, 10)][3], 0);
        assert_eq!(im[(52, 52)][3], 0);
    }
    #[test]
    fn guarded_png_round_trip() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("skins");
        fs::create_dir(&path).unwrap();
        ranger().save(path.join("Test.png")).unwrap();
        assert!(load(root.path(), "../Test.png").is_err());
        assert_eq!(load(root.path(), "Test.png").unwrap(), ranger());
        RgbaImage::new(32, 32).save(path.join("small.png")).unwrap();
        assert!(load(root.path(), "small.png").is_err());
    }

    #[test]
    fn importing_never_replaces_an_edited_template() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("Trip.png");
        ranger().save(&src).unwrap();
        let before = fs::read(&src).unwrap();
        assert_eq!(import(d.path(), &src).unwrap(), "Trip (2).png");
        assert_eq!(fs::read(&src).unwrap(), before);
        assert_eq!(read(&d.path().join("Trip (2).png")).unwrap(), ranger());
    }

    #[test]
    fn starter_looks_are_distinct_and_have_opaque_bases() {
        let root = tempfile::tempdir().unwrap();
        let outfits = STYLES.map(|style| load(root.path(), style.key).unwrap());
        for (i, im) in outfits.iter().enumerate() {
            assert_eq!(&normalize(im.clone()).unwrap(), im);
            assert!(!outfits[..i].contains(im));
        }
    }

    #[test]
    fn skin_limits_reject_oversized_files_and_clear_unused_legacy_hat() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("huge.png");
        fs::File::create(&file)
            .unwrap()
            .set_len(1024 * 1024 + 1)
            .unwrap();
        assert!(read(&file).unwrap_err().to_string().contains("MiB"));
        let opaque = RgbaImage::from_pixel(64, 32, Rgba([50, 90, 10, 255]));
        let pixels = normalize(opaque).unwrap();
        assert_eq!(pixels[(45, 12)][3], 0);
        assert_eq!(pixels[(13, 12)][3], 255);
    }

    #[test]
    fn templates_export_the_selected_style_without_replacing_edits() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("skins");
        assert!(installed(root.path()).unwrap().is_empty());
        for style in STYLES {
            let (filename, saved) = export(&folder, style.key);
            saved.unwrap();
            assert_eq!(filename, style.filename);
            assert_eq!(load(root.path(), filename).unwrap(), outfit(style.key));
            fs::write(folder.join(filename), b"edited").unwrap();
            let (_, retry) = export(&folder, style.key);
            assert_eq!(retry.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
            assert_eq!(fs::read(folder.join(filename)).unwrap(), b"edited");
        }
        assert_eq!(
            installed(root.path()).unwrap(),
            ["Keeper.png", "Orchard.png", "Scout.png"]
        );
    }
}
