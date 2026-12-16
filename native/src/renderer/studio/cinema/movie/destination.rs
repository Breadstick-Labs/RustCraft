//! Choose a specific movie before rendering. CLI writes never replace a
//! file. A native Save dialog can authorize replacing the file it showed.
use super::*;
use std::{io::ErrorKind, time::SystemTime};

#[derive(Debug, PartialEq, Eq)]
struct Version {
    len: u64,
    modified: SystemTime,
    created: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64),
}

fn version(path: &Path) -> Result<Option<Version>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    ensure!(meta.is_file(), "Choose a regular movie file");
    ensure!(!meta.permissions().readonly(), "The movie is read-only");
    Ok(Some(Version {
        len: meta.len(),
        modified: meta.modified()?,
        created: meta.created().ok(),
        #[cfg(unix)]
        identity: {
            use std::os::unix::fs::MetadataExt;
            (meta.dev(), meta.ino())
        },
    }))
}

pub(in crate::renderer::studio::cinema) struct Destination {
    pub path: PathBuf,
    pub format: Format,
    previous: Option<Version>,
}

impl Destination {
    pub fn new(path: PathBuf, replace: bool) -> Result<Self> {
        // Resolve the complete filename first. For a bare CLI name, parent()
        // alone would be empty when publishing to a different volume.
        let path = std::path::absolute(path)?;
        let format = [Format::WebM, Format::Mp4]
            .into_iter()
            .find(|f| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(f.extension()))
            })
            .context("Choose a .webm or .mp4 movie filename")?;
        let previous = version(&path)?;
        ensure!(
            replace || previous.is_none(),
            "Movie already exists. Choose a new filename."
        );
        ensure!(
            path.parent().is_some_and(Path::is_dir),
            "Choose an existing folder for the movie"
        );
        Ok(Self {
            path,
            format,
            previous,
        })
    }

    pub fn from_dialog(mut path: PathBuf, format: Format) -> Result<Self> {
        let confirmed = path.extension().is_some();
        if !confirmed {
            path.set_extension(format.extension());
        }
        let dest = Self::new(path, confirmed)?;
        ensure!(
            dest.format == format,
            "Choose a .{} file",
            format.extension()
        );
        Ok(dest)
    }

    pub(super) fn check_version(&self) -> Result<bool> {
        ensure!(
            version(&self.path)? == self.previous,
            "The destination changed during export. Choose a new filename."
        );
        Ok(self.previous.is_some())
    }

    pub fn validate(&self, film: &Script, preview: bool) -> Result<[u32; 2]> {
        let options = Selection {
            webm: self.format == Format::WebM,
            mp4: self.format == Format::Mp4,
            preview,
            ..Default::default()
        };
        let _ = options.frames(film)?;
        Ok(options.size(film))
    }

    pub fn record(
        &self,
        state: RenderState,
        pixels: &image::RgbaImage,
        film: &Script,
        preview: bool,
        mut progress: impl FnMut(u32, u32) -> Result<()>,
    ) -> Result<()> {
        let size = self.validate(film, preview)?;
        let encoder = Encoder::find(self.format)?;
        let output = staging::Staging::new()?;
        progress(0, film.length)?;
        encoder.stream(
            &output.path,
            film,
            size,
            &mut progress,
            |pipe, stop, count| {
                let mut reader = worker::Reader::new(state, size, pixels)?;
                for n in 0..film.length {
                    let still = reader.seek(film, n, stop)?;
                    pipe.write_all(still.image.as_raw())
                        .context("Send frame to FFmpeg")?;
                    count.store(n + 1, Ordering::Relaxed);
                }
                Ok(())
            },
        )?;
        output
            .publish(self, || progress(film.length, film.length))
            .with_context(|| format!("Save {}", self.path.display()))
    }
}
