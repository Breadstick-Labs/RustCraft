//! Keep a reproducible take separate from its artwork and encoder.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, PartialEq)]
pub(super) struct Pack {
    pub look: Look,
    pub terrain_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobs_sha256: Option<String>,
}

// The same physical adapter can run both arm64 and Intel builds. Transcendental
// math in camera tracks and transforms can differ between those processes.
#[derive(Serialize, Deserialize, PartialEq)]
pub(super) struct Platform {
    pub os: String,
    pub arch: String,
    pub driver: String,
    pub driver_info: String,
    pub revision: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Manifest {
    pub format: u8,
    pub version: String,
    pub adapter: String,
    pub backend: String,
    pub platform: Option<Platform>,
    pub script_sha256: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub packs: BTreeMap<String, Pack>,
    pub terrain_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobs_sha256: Option<String>,
    #[serde(default)]
    pub look: Look,
    pub size: [u32; 2],
    #[serde(default)]
    pub selection: Selection,
    pub fps: u32,
    pub samples: u32,
    pub shutter: f32,
    pub length: u32,
    pub start: u32,
    pub frames: Rows,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Exposure {
    pub number: u32,
    pub shot: String,
    pub local: u32,
    pub tick: u64,
    pub camera: Camera,
    pub scene_sha256: String,
    pub rgba_sha256: String,
}

// Poll once per buffer, not once per JSON token. A long sequence can
// spend seconds copying the disk index even after its last PNG is saved.
struct Checked<'a, F>(&'a mut fs::File, F);

impl<F: FnMut() -> Result<()>> Write for Checked<'_, F> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        (self.1)().map_err(std::io::Error::other)?;
        self.0.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

fn finish(dir: &Path, rows: &impl Serialize, mut check: impl FnMut() -> Result<()>) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    {
        let mut out = std::io::BufWriter::new(Checked(temp.as_file_mut(), &mut check));
        serde_json::to_writer_pretty(&mut out, rows)?;
        out.flush()?;
    }
    check()?;
    temp.persist_noclobber(dir.join("film.json"))?;
    Ok(())
}

impl Manifest {
    pub fn write(&self, dir: &Path, check: impl FnMut() -> Result<()>) -> Result<()> {
        finish(dir, self, check)
    }

    fn read(dir: &Path) -> Result<Self> {
        let path = dir.join("film.json");
        let file = fs::File::open(&path)
            .with_context(|| format!("open completed take {}", path.display()))?;
        let take: Self = serde_json::from_reader(std::io::BufReader::new(file))?;
        let source = Script::read(&dir.join("source.shot"))?;
        ensure!(
            hash(source.as_bytes()) == take.script_sha256,
            "source.shot has changed in {}",
            dir.display()
        );
        let film = Script::parse(&source)?;
        let selected = take.selection.frames(&film)?;
        let names: BTreeSet<_> = film
            .shots
            .iter()
            .flat_map(|s| s.packs.0.values().map(|p| p.name.as_str()))
            .filter(|&name| name != "current")
            .collect();
        let digest = |v: &str| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit());
        ensure!(
            take.mobs_sha256.as_deref().is_none_or(digest),
            "invalid mob skin hash"
        );
        ensure!(
            take.packs.keys().map(String::as_str).eq(names)
                && take
                    .packs
                    .values()
                    .all(|p| digest(&p.terrain_sha256)
                        && p.mobs_sha256.as_deref().is_none_or(digest)),
            "invalid named texture packs in {}",
            path.display()
        );
        ensure!(
            take.format == 1
                && take.length == film.length
                && take.fps == film.fps
                && take.start == film.start
                && take.samples == film.samples
                && take.shutter == film.shutter
                && take.size == take.selection.size(&film)
                && take.frames.count == take.selection.count(&film),
            "invalid capture settings in {}",
            path.display()
        );
        for ordinal in 0..take.frames.count {
            let (row, _) = take.frames.get(ordinal)?;
            let n = row.number;
            ensure!(
                selected(n) && take.selection.ordinal(n) == ordinal,
                "invalid output frame {n}"
            );
            let (i, local) = film.locate(n);
            ensure!(
                film.shots[i].name == row.shot
                    && local == row.local
                    && row.tick == u64::from(local) * 20 / u64::from(film.fps),
                "invalid shot timing for frame {n}"
            );
        }
        Ok(take)
    }

    fn verify(&self, dir: &Path, row: &Exposure) -> Result<()> {
        let file = dir.join(format!("{:04}.png", row.number));
        let reader = image::ImageReader::open(&file)
            .with_context(|| format!("open {}", file.display()))?
            .with_guessed_format()?;
        ensure!(
            reader.format() == Some(image::ImageFormat::Png)
                && reader.into_dimensions()? == self.size.into(),
            "unexpected dimensions or format for {}",
            file.display()
        );
        let img = image::open(&file)?.into_rgba8();
        ensure!(
            hash(img.as_raw()) == row.rgba_sha256,
            "pixels have changed in {}",
            file.display()
        );
        Ok(())
    }
}

pub(super) fn compare(base: &Path, take: &Path, art: bool) -> Result<()> {
    let a = Manifest::read(base)?;
    let b = Manifest::read(take)?;
    if a.platform != b.platform
        || a.adapter != b.adapter
        || a.backend != b.backend
        || a.version != b.version
    {
        // Report provenance separately. Never weaken camera, scene or pixel checks.
        eprintln!(
            "Render environments differ. For an exact repeat use the same Studio build, CPU architecture, graphics adapter and driver."
        );
        for (label, capture) in [("Reference", &a), ("Take", &b)] {
            eprintln!(
                "{label}  Studio {:?}  {:?} / {:?}  {}",
                capture.version,
                capture.adapter,
                capture.backend,
                serde_json::to_string(&capture.platform)?
            );
        }
    }
    ensure!(
        a.fps == b.fps
            && a.length == b.length
            && a.start == b.start
            && a.size == b.size
            && a.samples == b.samples
            && a.shutter == b.shutter,
        "capture settings differ"
    );
    if a.packs != b.packs {
        ensure!(
            art,
            "named texture packs differ, compare with --art for an art review"
        );
        println!("Named texture packs changed");
    }
    if let (Some(left), Some(right)) = (&a.mobs_sha256, &b.mobs_sha256)
        && left != right
    {
        ensure!(
            art,
            "mob skins differ, compare with --art for an art review"
        );
        println!("Mob skins changed");
    }
    if a.look != b.look {
        ensure!(
            art,
            "built-in looks differ, compare with --art for an art review"
        );
        println!(
            "Built-in look changed from {} to {}",
            a.look.name(),
            b.look.name()
        );
    }
    let mut changed = 0;
    let mut first = None;
    for i in 0..b.frames.count {
        let (frame, _) = b.frames.get(i)?;
        let n = frame.number;
        ensure!(
            n >= a.selection.range.map_or(0, |r| r.0),
            "missing reference for frame {n}"
        );
        let j = a.selection.ordinal(n);
        ensure!(j < a.frames.count, "missing reference for frame {n}");
        let (original, _) = a.frames.get(j)?;
        ensure!(original.number == n, "missing reference for frame {n}");
        ensure!(
            original.shot == frame.shot
                && original.local == frame.local
                && original.camera == frame.camera
                && original.scene_sha256 == frame.scene_sha256,
            "scene changed at output frame {n} ({} frame {})",
            frame.shot,
            frame.local
        );
        a.verify(base, &original)?;
        b.verify(take, &frame)?;
        if original.rgba_sha256 != frame.rgba_sha256 {
            changed += 1;
            first.get_or_insert(n);
        }
    }
    println!(
        "{} matched scene and timing · {changed} changed {} · terrain atlas {}",
        frame_count(b.frames.count),
        if changed == 1 { "image" } else { "images" },
        if a.terrain_sha256 == b.terrain_sha256 {
            "unchanged"
        } else {
            "changed"
        }
    );
    if let Some(n) = first {
        ensure!(
            art,
            "pixel changes begin at frame {n}. Use --art to allow artwork changes"
        );
    }
    Ok(())
}

#[test]
fn a_cancelled_index_copy_never_marks_a_take_complete() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let mut count = 0;
    let rows = vec![13u32; 60000];
    let error = finish(dir, &rows, || {
        count += 1;
        ensure!(count < 3, "stopped while indexing");
        Ok(())
    })
    .unwrap_err();
    assert!(error.to_string().contains("stopped while indexing"));
    assert!(dir.read_dir()?.next().is_none());
    finish(dir, &rows, || Ok(()))?;
    let saved: Vec<u32> = serde_json::from_reader(fs::File::open(dir.join("film.json"))?)?;
    assert_eq!(saved, rows);
    assert!(finish(dir, &vec![1], || Ok(())).is_err());
    Ok(())
}
