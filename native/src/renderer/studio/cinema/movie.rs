//! Optional local video export. Only the operator can request this from the
//! GUI/CLI. Shot files have no paths, process calls or encoder arguments.
mod destination;
mod staging;
#[cfg(test)]
mod tests;

use super::*;
pub(super) use destination::Destination;
use std::{
    env,
    io::{Read, Seek},
    process::{Child, ChildStdin, Command, Stdio},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    time::Duration,
};

pub(in crate::renderer::studio) use staging::recover;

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

    pub fn extension(self) -> &'static str {
        match self {
            Self::WebM => "webm",
            Self::Mp4 => "mp4",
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
                "{} needs FFmpeg with {}. Install it on your PATH, or choose PNG sequence from the export options.",
                format.name(), format.codec()
            ))?;
        Ok(Self { format, executable })
    }

    fn command(
        &self,
        film: &Script,
        input: &[&str],
        output: &Path,
        errors: &fs::File,
    ) -> Result<Command> {
        let mut command = Command::new(&self.executable);
        command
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
            .args(input)
            .arg("-frames:v")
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
            .args(["-f", self.format.extension()])
            .arg(output)
            .stdout(Stdio::null())
            .stderr(Stdio::from(errors.try_clone()?));
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        Ok(command)
    }

    /// Stream RGBA in display order, with no intermediate frame files. Poll
    /// separately so Cancel also interrupts a blocked pipe or a slow muxer.
    fn stream(
        &self,
        output: &Path,
        film: &Script,
        [width, height]: [u32; 2],
        mut progress: impl FnMut(u32, u32) -> Result<()>,
        produce: impl FnOnce(&mut ChildStdin, &AtomicBool, &AtomicU32) -> Result<()> + Send,
    ) -> Result<()> {
        let errors = tempfile::tempfile()?;
        let input = [
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            &format!("{width}x{height}"),
            "-i",
            "pipe:0",
        ];
        let mut child = self
            .command(film, &input, output, &errors)?
            .stdin(Stdio::piped())
            .spawn()
            .context("Start FFmpeg")?;
        let stdin = child.stdin.take().context("Open FFmpeg input")?;
        let count = AtomicU32::new(0);
        let stop = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let render = scope.spawn(|| {
                let mut pipe = stdin;
                produce(&mut pipe, &stop, &count)
            });
            let encoding = self.wait(&mut child, errors, || {
                progress(count.load(Ordering::Relaxed), film.length)
            });
            stop.store(true, Ordering::Relaxed);
            let frames = render
                .join()
                .map_err(|_| anyhow::anyhow!("Movie renderer stopped"))?;
            // A script error can leave FFmpeg without any input. An encoder
            // error can close its pipe. Surface the original cause of each.
            if let Err(e) = &frames
                && e.downcast_ref::<std::io::Error>().is_none()
            {
                return frames;
            }
            encoding?;
            frames?;
            ensure!(
                count.load(Ordering::Relaxed) == film.length,
                "Incomplete movie"
            );
            Ok(())
        })
    }

    // Explicit CLI takes retain the PNGs and manifest for compare and reshoots.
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
        let errors = tempfile::tempfile()?;
        let input = ["-start_number", "0", "-i", "%04d.png"];
        let relative = Path::new(path.file_name().context("Missing movie name")?);
        let mut child = self
            .command(film, &input, relative, &errors)?
            .current_dir(dir)
            .stdin(Stdio::null())
            .spawn()
            .context("Start FFmpeg")?;
        self.wait(&mut child, errors, || progress(film.length, film.length))?;
        ensure!(path.metadata()?.len() > 0, "FFmpeg returned an empty file");
        path.persist_noclobber(dir.join(filename))?;
        Ok(())
    }

    fn wait(
        &self,
        child: &mut Child,
        mut errors: fs::File,
        mut check: impl FnMut() -> Result<()>,
    ) -> Result<()> {
        let status = loop {
            let poll = check().and_then(|()| child.try_wait().context("Wait for FFmpeg"));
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
        Ok(())
    }
}
