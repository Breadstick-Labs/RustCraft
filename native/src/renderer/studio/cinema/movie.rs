//! Optional local video export. Only the operator can request this from the
//! GUI/CLI. Shot files have no paths, process calls or encoder arguments.
use super::*;
use std::{
    env,
    io::{Read, Seek},
    process::{Command, Stdio},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Format {
    WebM,
    Mp4,
}

impl Format {
    pub fn filename(self) -> &'static str {
        match self {
            Self::WebM => "film.webm",
            Self::Mp4 => "film.mp4",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::WebM => "WebM",
            Self::Mp4 => "MP4",
        }
    }

    fn codec(self) -> &'static str {
        match self {
            Self::WebM => "libvpx-vp9",
            Self::Mp4 => "libx264",
        }
    }
}

pub(super) struct Encoder {
    pub format: Format,
    executable: PathBuf,
}

impl Encoder {
    pub fn find(format: Format) -> Result<Self> {
        let dirs = env::var_os("PATH").unwrap_or_default();
        let paths = env::split_paths(&dirs);
        // macOS app bundles don't normally inherit the user's shell PATH.
        #[cfg(target_os = "macos")]
        let paths = paths.chain([
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ]);
        let exe = format!("ffmpeg{}", env::consts::EXE_SUFFIX);
        let executable = paths
            .filter(|d| d.is_absolute())
            .map(|d| d.join(&exe))
            .find(|p| p.is_file())
            .with_context(|| format!(
                "{} needs FFmpeg with {}. Install it on your PATH, or use Full film for the PNG sequence.",
                format.name(), format.codec()
            ))?;
        Ok(Self { format, executable })
    }

    pub fn encode(
        &self,
        dir: &Path,
        film: &Script,
        mut progress: impl FnMut(u32, u32) -> Result<()>,
    ) -> Result<()> {
        let filename = self.format.filename();
        println!("Encoding {filename} with {}", self.executable.display());
        let path = tempfile::Builder::new()
            .suffix(filename)
            .tempfile_in(dir)?
            .into_temp_path();
        let mut errors = tempfile::tempfile()?;
        // Only overwrite the private temporary file, then publish on success.
        // Pass a fixed pattern relative to the take even if its path contains %.
        let mut command = Command::new(&self.executable);
        command
            .current_dir(dir)
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-xerror",
                "-y",
                "-framerate",
            ])
            .arg(film.fps.to_string())
            .args(["-start_number", "0", "-i", "%04d.png", "-frames:v"])
            .arg(film.length.to_string())
            .args([
                "-an",
                "-c:v",
                self.format.codec(),
                "-vf",
                "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
                "-colorspace",
                "bt709",
                "-color_primaries",
                "bt709",
                "-color_trc",
                "bt709",
            ]);
        match self.format {
            // Avoid a randomly generated WebM segment ID on each export.
            Format::WebM => command.args([
                "-b:v",
                "0",
                "-crf",
                "28",
                "-deadline",
                "good",
                "-cpu-used",
                "3",
                "-threads",
                "4",
                "-row-mt",
                "1",
                "-fflags",
                "+bitexact",
            ]),
            Format::Mp4 => command.args(["-crf", "17", "-movflags", "+faststart"]),
        };
        command
            .arg(path.file_name().context("Missing movie name")?)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::from(errors.try_clone()?));
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn().context("Start FFmpeg")?;
        let status = loop {
            let poll = progress(film.length, film.length)
                .and_then(|()| child.try_wait().context("Wait for FFmpeg"));
            match poll {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(err);
                }
            }
        };
        if !status.success() {
            errors.rewind()?;
            let mut detail = Vec::new();
            errors.take(512).read_to_end(&mut detail)?;
            bail!(
                "FFmpeg failed ({status}). {} export requires {}. {}",
                self.format.name(),
                self.format.codec(),
                String::from_utf8_lossy(&detail)
            );
        }
        ensure!(path.metadata()?.len() > 0, "FFmpeg returned an empty file");
        path.persist_noclobber(dir.join(filename))?;
        Ok(())
    }
}
