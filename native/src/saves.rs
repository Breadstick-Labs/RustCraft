//! Each slot owns one portable engine snapshot. Replacement occurs on the same volume.
use directories::ProjectDirs;
use rustcraft::expedition::{Expedition, MAX_SAVE_BYTES};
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
    let (current, legacy) = profile_paths()?;
    Ok(profile_root(&current, &legacy)?.join("worlds"))
}

fn profile_paths() -> io::Result<(PathBuf, PathBuf)> {
    let path = |name| {
        ProjectDirs::from("org", "Breadstick Labs", name)
            .map(|p| p.data_local_dir().to_path_buf())
            .ok_or_else(|| io::Error::other("Could not find your application data folder."))
    };
    Ok((path("RustCraft")?, path("Faultglass")?))
}

fn profile_root(current: &Path, legacy: &Path) -> io::Result<PathBuf> {
    if current.try_exists()? || !legacy.is_dir() {
        return Ok(current.to_owned());
    }
    if let Some(parent) = current.parent() {
        fs::create_dir_all(parent)?;
    }
    // Move worlds, player keys, host credentials and trusted pins as one profile.
    // An older running copy can keep the directory locked on Windows.
    match fs::rename(legacy, current) {
        Ok(()) => Ok(current.to_owned()),
        Err(_) if current.is_dir() => Ok(current.to_owned()),
        Err(_) if legacy.is_dir() => Ok(legacy.to_owned()),
        Err(e) => Err(e),
    }
}

pub fn new_slot(folder: &Path) -> PathBuf {
    folder.join(format!("{}.rustcraft", Uuid::new_v4()))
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
    let legacy = profile_paths().ok().and_then(|(current, old)| {
        let worlds = old.join("worlds");
        (folder == current.join("worlds") && worlds.is_dir()).then_some(worlds)
    });
    list_profiles(folder, legacy.as_deref())
}

fn list_profiles(current: &Path, legacy: Option<&Path>) -> io::Result<Vec<Slot>> {
    fs::create_dir_all(current)?;
    let mut slots = Vec::new();
    for folder in std::iter::once(current).chain(legacy) {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let path = entry.path();
            if !matches!(
                path.extension().and_then(OsStr::to_str),
                Some("rustcraft" | "faultglass")
            ) || !entry.file_type()?.is_file()
            {
                continue;
            }
            let label = match read(&path) {
                Ok(g) => format!(
                    "{}   ·   Day {}   ·   Tick {}",
                    g.seed(),
                    1 + g.tick() / rustcraft::expedition::DAY_LENGTH,
                    g.tick()
                ),
                Err(e) => format!("{}   ·   {e}", entry.file_name().to_string_lossy()),
            };
            let label = if folder != current {
                format!("Import - {label}")
            } else {
                label
            };
            slots.push(Slot {
                path,
                label,
                modified: entry.metadata()?.modified()?,
            });
        }
    }
    slots.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(slots)
}

pub fn destination(folder: &Path, source: &Path, import: bool) -> PathBuf {
    if import || source.parent() != Some(folder) {
        new_slot(folder)
    } else {
        source.to_owned()
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_profiles_import_legacy_slots_without_replacing_keys_or_worlds() {
        let temp = tempfile::tempdir().unwrap();
        let (old, current) = (temp.path().join("old"), temp.path().join("new"));
        for (root, seed, key) in [(&old, "Shale", 5u8), (&current, "Basalt", 11u8)] {
            fs::create_dir_all(root.join("network")).unwrap();
            fs::write(root.join("network/player.key"), [key; 32]).unwrap();
            write(
                &root.join("worlds/shared.faultglass"),
                &Expedition::seeded(seed).unwrap(),
            )
            .unwrap();
        }
        assert_eq!(profile_root(&current, &old).unwrap(), current);
        let worlds = current.join("worlds");
        let slots = list_profiles(&worlds, Some(&old.join("worlds"))).unwrap();
        assert_eq!(slots.len(), 2);
        let legacy = slots
            .iter()
            .find(|s| s.label.starts_with("Import"))
            .unwrap();
        let target = destination(&worlds, &legacy.path, false);
        assert_eq!(target.parent(), Some(worlds.as_path()));
        write(&target, &read(&legacy.path).unwrap()).unwrap();
        assert_eq!(
            read(&worlds.join("shared.faultglass")).unwrap().seed(),
            "Basalt"
        );
        assert_eq!(read(&legacy.path).unwrap().seed(), "Shale");
        assert_eq!(
            fs::read(current.join("network/player.key")).unwrap(),
            [11; 32]
        );
    }
    #[test]
    fn rename_preserves_slots_worlds_and_character_keys() {
        let temp = tempfile::tempdir().unwrap();
        let old = temp.path().join("Faultglass");
        let new = temp.path().join("RustCraft");
        fs::create_dir_all(old.join("network")).unwrap();
        fs::create_dir_all(old.join("worlds")).unwrap();
        fs::write(old.join("network/player.key"), [13; 32]).unwrap();
        fs::write(
            old.join("worlds/old.faultglass"),
            include_bytes!("../../tests/fixtures/edited-v2.faultglass"),
        )
        .unwrap();
        let root = profile_root(&new, &old).unwrap();
        assert_eq!(root, new);
        assert_eq!(fs::read(root.join("network/player.key")).unwrap(), [13; 32]);
        let slots = list(&root.join("worlds")).unwrap();
        assert_eq!(slots.len(), 1);
        assert_eq!(read(&slots[0].path).unwrap().tick(), 9);
    }
}
