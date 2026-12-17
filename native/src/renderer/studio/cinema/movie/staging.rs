//! FFmpeg needs a seekable file to finish the index and duration. Each job
//! owns one movie in Studio's cache. The OS drops the lock even on a crash.
use super::*;
use std::io::{self, ErrorKind};
use tempfile::{NamedTempFile, TempPath};

fn cache() -> Result<PathBuf> {
    Ok(
        directories::ProjectDirs::from("org", "Breadstick Labs", "RustCraft Studio")
            .context("No user cache folder for Studio")?
            .cache_dir()
            .join("movies-v1"),
    )
}

pub(super) struct Staging {
    // Drop the movie before releasing its lease.
    pub path: TempPath,
    lease: NamedTempFile,
}

impl Staging {
    pub fn new() -> Result<Self> {
        Self::in_dir(&cache()?).context("Create temporary movie in the Studio cache")
    }

    pub(super) fn in_dir(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        let lease = tempfile::Builder::new()
            .prefix("export-")
            .rand_bytes(24)
            .suffix(".lock")
            .tempfile_in(root)?;
        lease.as_file().try_lock()?;
        lease.reopen()?; // Detect a concurrent startup that claimed this lock first.
        let path = lease.path().with_extension("part");
        fs::File::create_new(&path)?;
        Ok(Self {
            path: TempPath::try_from_path(path)?,
            lease,
        })
    }

    pub fn publish(
        mut self,
        dest: &Destination,
        mut check: impl FnMut() -> Result<()>,
    ) -> Result<()> {
        let input = fs::File::options()
            .read(true)
            .write(true)
            .open(&self.path)?;
        ensure!(
            input.metadata()?.len() > 0,
            "FFmpeg returned an empty movie"
        );
        input.sync_all()?;
        drop(input);
        check()?;
        let persist = |file: TempPath, replace: bool| {
            if replace {
                file.persist(&dest.path)
            } else {
                file.persist_noclobber(&dest.path)
            }
        };
        match persist(self.path, dest.check_version()?) {
            Ok(()) => Ok(()),
            Err(e) if e.error.kind() == ErrorKind::CrossesDevices => {
                // Renames cannot cross volumes. Copy only the finished video
                // to the target disk, with a second version check before rename.
                let mut input = fs::File::open(&e.path)?;
                let folder = dest.path.parent().context("Choose a movie filename")?;
                let mut local = external_copy(&mut self.lease, folder)?;
                loop {
                    check()?;
                    if io::copy(&mut (&mut input).take(1024 * 1024), &mut local)? == 0 {
                        break;
                    }
                }
                local.as_file().sync_all()?;
                check()?;
                persist(local.into_temp_path(), dest.check_version()?).map_err(|e| e.error)?;
                Ok(())
            }
            Err(e) => Err(e.error.into()),
        }
    }
}

fn job_id(lock: &Path) -> Option<&str> {
    lock.file_name()?
        .to_str()?
        .strip_prefix("export-")?
        .strip_suffix(".lock")
        .filter(|s| s.len() == 24 && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

// For an external disk the lease records only the folder and the identity
// of our hidden copy. No user-supplied filename is ever a cleanup target.
#[derive(serde::Serialize, serde::Deserialize)]
struct CopyRecord {
    folder: PathBuf,
    created: Option<std::time::SystemTime>,
    #[cfg(unix)]
    inode: u64,
}

impl CopyRecord {
    fn from_file(folder: PathBuf, meta: fs::Metadata) -> Self {
        Self {
            folder,
            created: meta.created().ok(),
            #[cfg(unix)]
            inode: std::os::unix::fs::MetadataExt::ino(&meta),
        }
    }
}

fn external_copy(lease: &mut NamedTempFile, folder: &Path) -> Result<NamedTempFile> {
    let folder = std::path::absolute(folder)?;
    let id = job_id(lease.path()).context("Invalid Studio export lock")?;
    let path = folder.join(format!(".rustcraft-{id}.part"));
    let mut options = fs::File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.attributes(0x02); // FILE_ATTRIBUTE_HIDDEN until persist
    }
    let file = options.write(true).create_new(true).open(&path)?;
    let local = NamedTempFile::from_parts(file, TempPath::try_from_path(path)?);
    let record = CopyRecord::from_file(folder, local.as_file().metadata()?);
    serde_json::to_writer(&mut *lease, &record)?;
    lease.as_file().sync_all()?;
    Ok(local)
}

fn recover_copy(lease: &fs::File, id: &str) -> io::Result<()> {
    if lease.metadata()?.len() == 0 {
        return Ok(());
    }
    let Ok(record) = serde_json::from_reader::<_, CopyRecord>(lease.take(64 * 1024)) else {
        return Ok(());
    };
    if !record.folder.is_absolute() {
        return Ok(());
    }
    let path = record.folder.join(format!(".rustcraft-{id}.part"));
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => meta,
        Ok(_) => return Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound && record.folder.is_dir() => return Ok(()),
        Err(e) => return Err(e),
    };
    let actual = CopyRecord::from_file(record.folder, meta);
    #[cfg(unix)]
    if actual.inode != record.inode {
        return Ok(());
    }
    if actual.created == record.created {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub(in crate::renderer::studio) fn recover() {
    if let Ok(root) = cache() {
        recover_in(&root);
    }
}

// Only look for our own locks in the private cache. Never enumerate the
// user's output directory, follow links or recursively delete anything.
pub(super) fn recover_in(root: &Path) {
    let Ok(entries) = root.read_dir() else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(id) = job_id(&path) else { continue };
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let Ok(lease) = fs::File::options().read(true).write(true).open(&path) else {
            continue;
        };
        if lease.try_lock().is_err() {
            continue;
        }
        let part = path.with_extension("part");
        if fs::symlink_metadata(&part).is_ok_and(|m| !m.is_file()) {
            continue;
        }
        if let Err(e) = fs::remove_file(part)
            && e.kind() != ErrorKind::NotFound
        {
            continue;
        }
        if recover_copy(&lease, id).is_ok() {
            drop(lease);
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_recovery_skips_live_exports_and_unrelated_files() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let cache = temp.path().join("cache");
        let mut job = Staging::in_dir(&cache)?;
        fs::write(&job.path, b"unfinished movie")?;
        let mut copy = external_copy(&mut job.lease, temp.path())?;
        copy.write_all(b"unfinished copy")?;
        let keep = temp.path().join("user movie.webm");
        fs::write(&keep, b"saved earlier")?;
        for name in [
            "personal.lock",
            "personal.part",
            "export-bad.lock",
            "export-bad.part",
        ] {
            fs::write(cache.join(name), b"leave alone")?;
        }
        recover_in(&cache);
        assert!(job.path.is_file() && job.lease.path().is_file() && copy.path().is_file());
        // Give up the handles without running their normal unlink-on-drop.
        let partial = job.path.keep()?;
        let (_, copied) = copy.keep()?;
        let (_, lease) = job.lease.keep()?;
        let active = Staging::in_dir(&cache)?;
        recover_in(&cache);
        recover_in(&cache);
        assert!(!partial.exists() && !lease.exists() && !copied.exists());
        assert!(active.path.is_file());
        drop(active);
        assert_eq!(cache.read_dir()?.count(), 4);
        assert_eq!(fs::read(keep)?, b"saved earlier");
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn recovery_leaves_a_replaced_external_copy_and_links_alone() -> Result<()> {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir()?;
        let cache = temp.path().join("cache");
        let mut job = Staging::in_dir(&cache)?;
        let copy = external_copy(&mut job.lease, temp.path())?;
        let (_, copied) = copy.keep()?;
        fs::rename(&copied, temp.path().join("moved"))?;
        fs::write(&copied, b"unrelated")?;
        job.path.keep()?;
        job.lease.keep()?;
        let guard = temp.path().join("important");
        fs::write(&guard, b"retain")?;
        let link = cache.join("export-123456789012345678901234.lock");
        symlink(&guard, &link)?;
        recover_in(&cache);
        assert!(link.is_symlink());
        assert_eq!(fs::read(copied)?, b"unrelated");
        assert_eq!(fs::read(guard)?, b"retain");
        Ok(())
    }
}
