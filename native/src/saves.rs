//! Each slot owns one portable engine snapshot. Replacement occurs on the same volume.
use directories::ProjectDirs;
use faultglass::expedition::{Expedition, MAX_SAVE_BYTES};
use std::{
    ffi::OsStr,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use tempfile::NamedTempFile;
use uuid::Uuid;

pub fn directory() -> io::Result<PathBuf> {
    if let Some(root) = std::env::var_os("RUSTCRAFT_DATA_DIR").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(root).join("worlds"));
    }
    let project = ProjectDirs::from("org", "Breadstick Labs", "Faultglass")
        .ok_or_else(|| io::Error::other("Could not find your application data folder."))?;
    Ok(project.data_local_dir().join("worlds"))
}

pub fn new_slot(folder: &Path) -> PathBuf {
    folder.join(format!("{}.faultglass", Uuid::new_v4()))
}

pub fn read(path: &Path) -> io::Result<Expedition> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take((MAX_SAVE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    Expedition::restore(&bytes).map_err(|reason| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid world file ({reason})"),
        )
    })
}

pub fn write(path: &Path, game: &Expedition) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut stage = NamedTempFile::new_in(parent)?;
    stage.write_all(&game.snapshot())?;
    stage.as_file().sync_all()?;
    stage.persist(path)?;
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

pub struct Slot {
    pub path: PathBuf,
    pub label: String,
    pub modified: SystemTime,
}

pub fn list(folder: &Path) -> io::Result<Vec<Slot>> {
    fs::create_dir_all(folder)?;
    let mut slots = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension() != Some(OsStr::new("faultglass")) || !entry.file_type()?.is_file() {
            continue;
        }
        let label = match read(&path) {
            Ok(g) => format!(
                "{}   ·   Day {}   ·   Tick {}",
                g.seed(),
                1 + g.tick() / faultglass::expedition::DAY_LENGTH,
                g.tick()
            ),
            Err(e) => format!("{}   ·   {e}", entry.file_name().to_string_lossy()),
        };
        slots.push(Slot {
            path,
            label,
            modified: entry.metadata()?.modified()?,
        });
    }
    slots.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(slots)
}

/// Keep simultaneous instances from replacing a world that another window is playing.
pub fn claim(folder: &Path, slot: PathBuf) -> io::Result<(PathBuf, fs::File)> {
    fs::create_dir_all(folder)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(slot.with_extension("lock"))?;
    match lock.try_lock() {
        Ok(()) => Ok((slot, lock)),
        Err(fs::TryLockError::WouldBlock) => claim(folder, new_slot(folder)),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}
