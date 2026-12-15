//! Read only the client from the same archives used for manual downloads.
//! No archive-supplied path, permission or link is applied to the filesystem.
use super::release::{Platform, Verified};
use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use std::{
    fs::{self, File},
    io::{self, Cursor, Read},
    path::Path,
};

const APP: &[&str] = &[
    "RustCraft.app/Contents/MacOS/RustCraft",
    "RustCraft.app/Contents/Info.plist",
    "RustCraft.app/Contents/Resources/RustCraft.icns",
    "RustCraft.app/Contents/Resources/LICENSE",
    "RustCraft.app/Contents/_CodeSignature/CodeResources",
];
const MAX_FILE: u64 = 128 * 1024 * 1024;

impl Platform {
    pub fn client(self) -> &'static str {
        match self {
            Self::Windows => "RustCraft.exe",
            Self::Linux => "rustcraft",
            Self::AppleSilicon | Self::IntelMac => "RustCraft.app",
        }
    }

    fn files(self) -> &'static [&'static str] {
        match self {
            Self::Windows => &["RustCraft.exe"],
            Self::Linux => &["rustcraft"],
            Self::AppleSilicon | Self::IntelMac => APP,
        }
    }

    // Do not discard custom files (including any player data) accidentally
    // stored inside an old app bundle when cleaning up the previous version.
    #[cfg(target_os = "macos")]
    pub fn check_bundle(self, root: &Path, directory: &Path) -> Result<()> {
        for entry in directory.read_dir()? {
            let entry = entry?;
            let path = entry.path();
            let relative = path.strip_prefix(root)?;
            let kind = entry.file_type()?;
            if kind.is_dir()
                && self
                    .files()
                    .iter()
                    .any(|f| Path::new(f).starts_with(relative))
            {
                self.check_bundle(root, &path)?;
            } else {
                ensure!(
                    kind.is_file()
                        && (entry.file_name() == ".DS_Store"
                            || self.files().iter().any(|f| Path::new(f) == relative)),
                    "Extra files in RustCraft.app. Please update manually."
                );
            }
        }
        Ok(())
    }
    pub fn executable(self) -> &'static str {
        self.files()[0]
    }
}

impl Verified {
    pub fn unpack(&self, directory: &Path) -> Result<()> {
        let platform = self.release.platform;
        let mut version = None;
        let mut read = |name: &str, input: &mut dyn Read| -> Result<()> {
            if name == "Version.txt" {
                ensure!(version.is_none(), "Duplicate version");
                let mut text = String::new();
                input.take(129).read_to_string(&mut text)?;
                ensure!(text.len() <= 128, "Invalid version");
                version = Some(text.trim().to_owned());
            } else if let Some(file) = platform.files().iter().find(|&&file| file == name) {
                let destination = directory.join(file);
                fs::create_dir_all(destination.parent().unwrap())?;
                let mut output = File::create_new(&destination)?;
                let size = io::copy(&mut input.take(MAX_FILE + 1), &mut output)?;
                ensure!((1..=MAX_FILE).contains(&size), "Invalid file size");
                #[cfg(unix)]
                if name == platform.executable() {
                    use std::os::unix::fs::PermissionsExt;
                    output.set_permissions(fs::Permissions::from_mode(0o755))?;
                }
                output.sync_all()?;
            } else {
                // The rest of the package is flat (tools, guides and revision).
                ensure!(
                    !name.contains(['/', '\\', ':']) && !matches!(name, "." | ".."),
                    "Unexpected archive path"
                );
            }
            Ok(())
        };
        if platform == Platform::Windows {
            let mut archive = zip::ZipArchive::new(Cursor::new(self.bytes()))?;
            ensure!(
                archive.len() <= 128 && !archive.has_duplicate_names(),
                "Invalid ZIP directory"
            );
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i)?;
                ensure!(entry.is_file(), "Unexpected ZIP entry");
                let name = entry.name()?.into_owned();
                read(&name, &mut entry)?;
            }
        } else {
            let gzip = GzDecoder::new(self.bytes()).take(384 * 1024 * 1024);
            let mut archive = tar::Archive::new(gzip);
            for (i, entry) in archive.entries()?.enumerate() {
                ensure!(i < 128, "Too many archive entries");
                let mut entry = entry?;
                let kind = entry.header().entry_type();
                if kind.is_dir() {
                    continue;
                }
                ensure!(kind.is_file(), "Unexpected TAR entry");
                let path = String::from_utf8(entry.path_bytes().into_owned())?;
                // BSD tar may emit AppleDouble metadata alongside each bundle file.
                if !path
                    .rsplit('/')
                    .next()
                    .is_some_and(|name| name.starts_with("._"))
                {
                    read(path.strip_prefix("./").unwrap_or(&path), &mut entry)?;
                }
            }
            // Also validate the gzip trailer, beyond the tar end marker.
            let mut gzip = archive.into_inner();
            io::copy(&mut gzip, &mut io::sink())?;
            ensure!(gzip.limit() > 0, "Archive exceeds unpacking limit");
        }
        ensure!(
            version.context("Missing version")? == self.release.version.to_string(),
            "Mismatched package version"
        );
        for file in platform.files() {
            ensure!(directory.join(file).is_file(), "Missing client file {file}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn tarball(files: &[(&str, &[u8])], symlink: bool) -> Result<Verified> {
        let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for &(name, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o666);
            if symlink && name == "rustcraft" {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_link_name("../world")?;
            }
            archive.append_data(&mut header, name, data)?;
        }
        Ok(Verified::fixture(
            Platform::Linux,
            archive.into_inner()?.finish()?,
        ))
    }

    #[test]
    fn tar_requires_a_single_regular_client_and_the_matching_version() -> Result<()> {
        let version = ("Version.txt", env!("CARGO_PKG_VERSION").as_bytes());
        let client = ("rustcraft", &b"game"[..]);
        for bad in [
            tarball(&[version], false)?,
            tarball(&[version, client], true)?,
            tarball(&[version, client, client], false)?,
            tarball(&[("Version.txt", b"0.9.0"), client], false)?,
        ] {
            assert!(bad.unpack(tempfile::tempdir()?.path()).is_err());
        }
        let dir = tempfile::tempdir()?;
        tarball(&[version, client, ("rustcraft-server", b"server")], false)?.unpack(dir.path())?;
        assert_eq!(fs::read(dir.path().join("rustcraft"))?, client.1);
        assert_eq!(dir.path().read_dir()?.count(), 1);
        Ok(())
    }

    #[test]
    fn zip_cannot_write_paths_or_links_outside_the_client() -> Result<()> {
        for name in ["RustCraft.exe", "../world", "link"] {
            let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
            let options = SimpleFileOptions::default();
            zip.start_file("Version.txt", options)?;
            writeln!(zip, "{}", env!("CARGO_PKG_VERSION"))?;
            if name == "link" {
                zip.add_symlink("RustCraft.exe", "../world", options)?;
            } else {
                zip.start_file(name, options)?;
                zip.write_all(b"game")?;
            }
            let archive = Verified::fixture(Platform::Windows, zip.finish()?.into_inner());
            let root = tempfile::tempdir()?;
            let staging = tempfile::tempdir_in(root.path())?;
            let result = archive.unpack(staging.path());
            if name == "RustCraft.exe" {
                result?;
                assert_eq!(fs::read(staging.path().join(name))?, b"game");
            } else {
                assert!(result.is_err());
            }
            assert!(!root.path().join("world").exists());
        }
        Ok(())
    }
}
