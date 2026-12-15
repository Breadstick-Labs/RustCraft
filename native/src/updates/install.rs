//! Replace only the packaged client, on the same volume as the original.
//! Never use a world, profile, download directory or working directory as a target.
use super::release::{Platform, Verified};
use anyhow::{Context, Result, ensure};
use same_file::Handle;
#[cfg(windows)]
use std::fs;
use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

pub(super) struct Installation {
    root: PathBuf,
    platform: Platform,
    original: Handle,
}

fn probe(exe: &Path, expected: &str) -> Result<()> {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let mut child = Command::new(exe)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("The new client could not start.")?;
    let started = Instant::now();
    while child.try_wait()?.is_none() {
        if started.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("The new client took too long to report its version.");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == expected,
        "The new client did not report the expected version."
    );
    Ok(())
}

impl Installation {
    pub fn current() -> Option<Self> {
        let platform = Platform::current()?;
        let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
        let installation = Self::locate(platform, &exe).ok()?;
        #[cfg(windows)]
        clean_previous(&installation.root);
        Some(installation)
    }

    pub(super) fn locate(platform: Platform, exe: &Path) -> Result<Self> {
        let relative = Path::new(platform.executable());
        ensure!(
            exe.ends_with(relative),
            "Use the packaged client to install updates."
        );
        let root = exe
            .ancestors()
            .nth(relative.components().count())
            .context("Missing installation folder")?;
        Ok(Self {
            root: root.to_owned(),
            platform,
            original: Handle::from_file(File::open(exe)?)?,
        })
    }

    pub fn install(&self, verified: Verified) -> Result<()> {
        self.prepare_and_restart(verified, |command| command.spawn().map(|_| ()))
    }

    fn prepare_and_restart(
        &self,
        verified: Verified,
        launch: impl FnOnce(&mut Command) -> io::Result<()>,
    ) -> Result<()> {
        ensure!(
            self.platform == verified.release.platform,
            "Wrong update platform."
        );
        let mut builder = tempfile::Builder::new();
        builder.prefix(".rustcraft-update-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(std::fs::Permissions::from_mode(0o700));
        }
        let staging = builder
            .tempdir_in(&self.root)
            .context("Move RustCraft to a writable folder or use a manual download.")?;
        verified
            .unpack(staging.path())
            .context("The downloaded client did not pass package checks.")?;

        // Future publisher verification belongs here, before the first execution.
        let staged = staging.path().join(self.platform.executable());
        probe(&staged, &format!("RustCraft {}", verified.release.version))?;

        let exe = self.root.join(self.platform.executable());
        let client = self.root.join(self.platform.client());
        let lock = File::open(&exe)?;
        lock.try_lock().context("Another update is in progress.")?;
        ensure!(
            Handle::from_path(&exe)? == self.original && exe.canonicalize()? == exe,
            "The installed client changed. Restart and check again."
        );
        #[cfg(target_os = "macos")]
        self.platform.check_bundle(&self.root, &client)?;
        replace(staging, &client, Command::new(exe), launch)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn replace(
    staging: TempDir,
    client: &Path,
    mut command: Command,
    launch: impl FnOnce(&mut Command) -> io::Result<()>,
) -> Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    // One atomic exchange works for a Linux executable or a complete Mac bundle.
    let staged = staging.path().join(client.file_name().unwrap());
    let exchange = || renameat_with(CWD, client, CWD, &staged, RenameFlags::EXCHANGE);
    exchange().context("Could not replace this installation. Try a manual download.")?;
    if let Err(error) = launch(&mut command) {
        if exchange().is_err() {
            let backup = staging.keep();
            anyhow::bail!(
                "Restart failed. The previous client is in {}",
                backup.display()
            );
        }
        return Err(error).context("Restart failed. The previous client was restored.");
    }
    Ok(())
}

#[cfg(windows)]
const BACKUP_ID: &str = "RUSTCRAFT_PREVIOUS_CLIENT";

#[cfg(windows)]
fn replace(
    staging: TempDir,
    client: &Path,
    mut command: Command,
    launch: impl FnOnce(&mut Command) -> io::Result<()>,
) -> Result<()> {
    // Windows permits renaming the running image but keeps it locked until exit.
    let id = uuid::Uuid::new_v4();
    let backup = client.with_file_name(format!("RustCraft.previous-{id}.exe"));
    fs::rename(client, &backup).context("Close other copies of RustCraft and try again.")?;
    command.env(BACKUP_ID, id.to_string());
    if let Err(error) =
        fs::rename(staging.path().join("RustCraft.exe"), client).and_then(|()| launch(&mut command))
    {
        fs::rename(&backup, client).with_context(|| {
            format!(
                "Restart failed. The previous client is at {}",
                backup.display()
            )
        })?;
        return Err(error).context("Restart failed. The previous client was restored.");
    }
    Ok(())
}

#[cfg(windows)]
fn clean_previous(root: &Path) {
    // Accept only an ID, never a path, and never delete a directory.
    let Some(id) = std::env::var(BACKUP_ID)
        .ok()
        .and_then(|s| uuid::Uuid::parse_str(&s).ok())
    else {
        return;
    };
    let previous = root.join(format!("RustCraft.previous-{id}.exe"));
    let _ = std::thread::Builder::new().spawn(move || {
        for _ in 0..60 {
            match fs::remove_file(&previous) {
                Err(e)
                    if e.kind() == io::ErrorKind::PermissionDenied
                        || e.raw_os_error() == Some(32) =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(250))
                }
                _ => break,
            }
        }
    });
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn replace(
    _: TempDir,
    _: &Path,
    _: Command,
    _: impl FnOnce(&mut Command) -> io::Result<()>,
) -> Result<()> {
    anyhow::bail!("Use a manual download for this platform.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_recognize_packaged_layouts() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let renamed = folder.path().join("rustcraft-native");
        fs::write(&renamed, [])?;
        for platform in [
            Platform::Windows,
            Platform::Linux,
            Platform::AppleSilicon,
            Platform::IntelMac,
        ] {
            assert!(Installation::locate(platform, &renamed).is_err());
            let exe = folder.path().join(platform.executable());
            fs::create_dir_all(exe.parent().unwrap())?;
            fs::write(&exe, b"previous")?;
            assert_eq!(Installation::locate(platform, &exe)?.root, folder.path());
        }
        Ok(())
    }

    #[test]
    fn if_launch_fails_the_previous_client_is_restored() -> Result<()> {
        let Some(platform) = Platform::current() else {
            return Ok(());
        };
        let directory = tempfile::tempdir()?;
        let stage = tempfile::tempdir_in(directory.path())?;
        let client = directory.path().join(platform.client());
        fs::write(&client, b"original")?;
        fs::write(stage.path().join(platform.client()), b"updated")?;
        let mut attempted = false;
        let result = replace(stage, &client, Command::new(&client), |_| {
            attempted = true;
            assert_eq!(fs::read(&client)?, b"updated");
            Err(io::Error::other("simulated restart failure"))
        });
        assert!(attempted && result.is_err());
        assert_eq!(fs::read(&client)?, b"original");
        assert_eq!(directory.path().read_dir()?.count(), 1);
        Ok(())
    }

    // Exercise the real lock/rename rules on a *running* image. The test
    // runner plays the installed version and the packaged game is its update.
    #[test]
    #[ignore = "requires native/package.ps1 output in dist/"]
    fn local_package() -> Result<()> {
        let platform = Platform::current().unwrap();
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../dist")
            .join(platform.archive());
        let profile = [
            "preferences.json",
            "world.rustcraft",
            "rustcraft-server",
            "Version.txt",
        ];
        if std::env::var_os("RUSTCRAFT_UPDATER_CHILD").is_some() {
            let installation =
                Installation::current().context("Cannot locate the copied test player")?;
            let update = || Verified::fixture(platform, fs::read(&file).unwrap());
            let mut attempted = false;
            installation
                .prepare_and_restart(update(), |_| {
                    attempted = true;
                    Err(io::Error::other("forced failure"))
                })
                .unwrap_err();
            assert!(attempted);
            let exe = installation.root.join(platform.executable());
            assert_eq!(Handle::from_path(&exe)?, installation.original);
            return installation.prepare_and_restart(update(), |command| {
                let result = command.arg("--smoke-test").status()?;
                if !result.success() {
                    return Err(io::Error::other("new client failed its smoke test"));
                }
                Ok(())
            });
        }

        let root = tempfile::Builder::new()
            .prefix("RustCraft update test ")
            .tempdir()?;
        let exe = root.path().join(platform.executable());
        fs::create_dir_all(exe.parent().unwrap())?;
        fs::copy(std::env::current_exe()?, &exe)?;
        for name in profile {
            fs::write(root.path().join(name), b"keep me")?;
        }
        let status = Command::new(&exe)
            .args([
                "--ignored",
                "--exact",
                "updates::install::tests::local_package",
                "--nocapture",
            ])
            .env("RUSTCRAFT_UPDATER_CHILD", "1")
            .env("RUSTCRAFT_DATA_DIR", root.path())
            .status()?;
        assert!(status.success());
        let output = Command::new(&exe).arg("--version").output()?;
        assert_eq!(
            String::from_utf8(output.stdout)?.trim(),
            concat!("RustCraft ", env!("CARGO_PKG_VERSION"))
        );
        for name in profile {
            assert_eq!(fs::read(root.path().join(name))?, b"keep me");
        }
        Ok(())
    }
}
