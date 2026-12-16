//! Optional local MP4 delivery. Only the operator can request this from the
//! GUI/CLI. Shot files have no paths, process calls or encoder arguments.
use super::*;
use std::{
    env,
    io::{Read, Seek},
    process::{Command, Stdio},
    time::Duration,
};

pub(super) fn encoder() -> Result<PathBuf> {
    let dirs = env::var_os("PATH").unwrap_or_default();
    let paths = env::split_paths(&dirs);
    // macOS app bundles don't normally inherit the user's shell PATH.
    #[cfg(target_os = "macos")]
    let paths = paths.chain([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]);
    let exe = format!("ffmpeg{}", env::consts::EXE_SUFFIX);
    paths
        .filter(|d| d.is_absolute())
        .map(|d| d.join(&exe))
        .find(|p| p.is_file())
        .context(
            "MP4 needs FFmpeg with libx264. Install it on your PATH, or use Full film for the PNG sequence.",
        )
}

pub(super) fn encode(
    executable: &Path,
    dir: &Path,
    film: &Script,
    mut progress: impl FnMut(u32, u32) -> Result<()>,
) -> Result<()> {
    let path = tempfile::Builder::new()
        .suffix(".mp4")
        .tempfile_in(dir)?
        .into_temp_path();
    let mut errors = tempfile::tempfile()?;
    // This is a new, private temporary file. Publish it only on success.
    // Pass a fixed pattern relative to the take even if its path contains %.
    let mut command = Command::new(executable);
    command
        .current_dir(dir)
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-framerate",
        ])
        .arg(film.fps.to_string())
        .args(["-start_number", "0", "-i", "%04d.png", "-frames:v"])
        .arg(film.length.to_string())
        .args([
            "-an",
            "-c:v",
            "libx264",
            "-crf",
            "17",
            "-vf",
            "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-movflags",
            "+faststart",
        ])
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
        if let Err(err) = progress(film.length, film.length) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(err);
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !status.success() {
        errors.rewind()?;
        let mut detail = Vec::new();
        errors.take(512).read_to_end(&mut detail)?;
        bail!(
            "FFmpeg failed ({status}). {}",
            String::from_utf8_lossy(&detail)
        );
    }
    ensure!(path.metadata()?.len() > 0, "FFmpeg returned an empty file");
    path.persist_noclobber(dir.join("film.mp4"))?;
    Ok(())
}
