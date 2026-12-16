//! One directory selected by the operator, never by the model.
use super::*;
use std::io::Read;

pub(in crate::renderer::studio::cinema) fn valid_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    let device = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let numbered = device
        .strip_prefix("COM")
        .or_else(|| device.strip_prefix("LPT"));
    ext.eq_ignore_ascii_case("shot")
        && !stem.starts_with(['.', ' '])
        && !stem.ends_with(['.', ' '])
        && !stem.is_empty()
        && !stem.contains("..")
        && stem
            .chars()
            .all(|c| c.is_alphanumeric() || " _-().".contains(c))
        && name.len() <= 255
        && !matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !matches!(
            numbered,
            Some("0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
        )
}

fn regular(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return false;
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT includes junctions and cloud links.
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_file()
}

fn open(path: &Path) -> Result<fs::File> {
    const REGULAR: &str = "Only regular .shot files are shared";
    ensure!(regular(&fs::symlink_metadata(path)?), REGULAR);
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::fs::OFlags;
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    ensure!(regular(&file.metadata()?), REGULAR);
    Ok(file)
}

fn read(file: &fs::File) -> Result<String> {
    let mut source = String::new();
    file.take(script::MAX_SOURCE as u64 + 1)
        .read_to_string(&mut source)?;
    ensure!(source.len() <= script::MAX_SOURCE, "Script exceeds 512 KiB");
    Ok(source)
}

pub(super) struct Folder {
    dir: PathBuf,
    original: same_file::Handle,
}

impl Folder {
    pub fn new(dir: &Path) -> Result<Self> {
        let dir = dir.canonicalize()?;
        ensure!(dir.is_dir(), "Choose an existing directory for Studio MCP");
        Ok(Self {
            original: same_file::Handle::from_path(&dir)?,
            dir,
        })
    }

    fn root(&self) -> Result<&Path> {
        ensure!(
            same_file::Handle::from_path(&self.dir)? == self.original,
            "The scripts folder changed. Restart Studio MCP."
        );
        Ok(&self.dir)
    }

    fn path(&self, name: &str) -> Result<PathBuf> {
        ensure!(
            valid_name(name),
            "Use a plain .shot filename, with no folders"
        );
        Ok(self.root()?.join(name))
    }

    pub fn list(&self) -> Result<Vec<String>> {
        let mut names = vec![];
        for entry in fs::read_dir(self.root()?)? {
            let entry = entry?;
            if let Ok(name) = entry.file_name().into_string()
                && valid_name(&name)
                && fs::symlink_metadata(entry.path()).is_ok_and(|m| regular(&m))
            {
                names.push(name);
                ensure!(
                    names.len() <= 2048,
                    "Choose a folder with at most 2048 scripts"
                );
            }
        }
        names.sort();
        Ok(names)
    }

    pub fn read(&self, name: &str) -> Result<String> {
        read(&open(&self.path(name)?)?)
    }

    // Windows cannot atomically replace an open destination with MoveFileEx.
    // Serialize the short check-and-publish step with a separate, exclusive
    // handle. A process exit also releases it. Never open an existing lock.
    #[cfg(windows)]
    fn update_guard(&self) -> Result<fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
            .open(self.root()?.join(".rustcraft-studio-write.lock"))
            .context("Cannot reserve the scripts folder for an update. Read the script again before saving")
    }

    pub fn save(&self, name: &str, text: &str, expected: Option<&str>) -> Result<()> {
        let path = self.path(name)?;
        let mut temp = tempfile::NamedTempFile::new_in(self.root()?)?;
        temp.write_all(text.as_bytes())?;
        temp.flush()?;
        if let Some(expected) = expected {
            #[cfg(windows)]
            let _guard = self.update_guard()?;
            let previous = open(&path).context("Open the script for a version check")?;
            #[cfg(not(windows))]
            fs2::FileExt::try_lock_exclusive(&previous)
                .context("Script is busy. Read it again before saving")?;
            ensure!(
                hash(read(&previous)?.as_bytes()) == expected
                    && same_file::Handle::from_file(previous.try_clone()?)?
                        == same_file::Handle::from_path(&path)?,
                "Script changed. Read it again and review the changes before saving"
            );
            let permissions = previous.metadata()?.permissions();
            ensure!(!permissions.readonly(), "Script is read-only");
            #[cfg(not(windows))]
            temp.as_file().set_permissions(permissions)?;
            #[cfg(windows)]
            drop(previous);
            temp.persist(&path)
                .map_err(|e| e.error)
                .context("Replace the checked script")?;
        } else {
            temp.persist_noclobber(&path).map_err(|e| e.error).context(
                "Choose a new filename or read the existing file and supply its expected_sha256",
            )?;
        }
        Ok(())
    }
}
