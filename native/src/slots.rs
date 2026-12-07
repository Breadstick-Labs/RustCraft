use crate::controller::Player;
use directories::ProjectDirs;
use rustcraft_voxel::World;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Serialize, Deserialize)]
pub struct Info {
    #[serde(default)]
    checkpoint: Option<bool>,
    #[serde(default)]
    pub life: rustcraft_survival::life::Life,
    #[serde(default)]
    pub explorer: rustcraft_survival::life::Explorer,
    pub name: String,
    pub player: Player,
}
pub struct Slot {
    path: PathBuf,
    _lock: File,
    pub info: Info,
}
pub fn root() -> io::Result<PathBuf> {
    std::env::var_os("RUSTCRAFT_DATA_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            ProjectDirs::from("org", "Breadstick Labs", "RustCraft")
                .map(|p| p.data_local_dir().to_owned())
        })
        .ok_or_else(|| io::Error::other("Application data directory unavailable"))
}
pub fn islands(root: &Path) -> Vec<PathBuf> {
    let mut paths = vec![root.join("worlds")];
    if std::env::var_os("RUSTCRAFT_DATA_DIR").is_none()
        && let Some(p) = ProjectDirs::from("org", "Breadstick Labs", "Faultglass")
    {
        paths.push(p.data_local_dir().join("worlds"));
    }
    paths.retain(|p| p.is_dir());
    paths
}
pub fn list(root: &Path) -> io::Result<Vec<(PathBuf, String)>> {
    let folder = root.join("voxel-worlds");
    if !folder.exists() {
        return Ok(vec![]);
    }
    let mut entries = vec![];
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if let Ok(f) = File::open(path.join("player.json"))
            && let Ok(info) = serde_json::from_reader::<_, Info>(f)
        {
            entries.push((path, info.name));
        }
    }
    entries.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    Ok(entries)
}
impl Slot {
    fn lock(path: &Path) -> io::Result<File> {
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.join("session.lock"))?;
        fs2::FileExt::try_lock_exclusive(&file).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("World is already open or could not be locked: {e}"),
            )
        })?;
        Ok(file)
    }
    pub fn create(root: &Path, name: String, seed: u64) -> io::Result<(Self, World)> {
        let path = root
            .join("voxel-worlds")
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&path)?;
        let _lock = Self::lock(&path)?;
        let slot = Self {
            path,
            _lock,
            info: Info {
                checkpoint: None,
                life: Default::default(),
                explorer: Default::default(),
                name,
                player: Player::new(seed),
            },
        };
        let world = World::new(seed);
        slot.save(&world)?;
        Ok((slot, world))
    }
    pub fn open(path: PathBuf) -> io::Result<(Self, World)> {
        let _lock = Self::lock(&path)?;
        let info: Info = serde_json::from_reader(File::open(path.join("player.json"))?)
            .map_err(io::Error::other)?;
        if !info.player.valid() {
            return Err(io::Error::other("Invalid saved player"));
        }
        let world = World::load(&path.join(terrain_file(info.checkpoint)))?;
        Ok((Self { path, _lock, info }, world))
    }
    pub fn save(&self, world: &World) -> io::Result<()> {
        self.snapshot(world).write()
    }
    pub fn snapshot(&self, world: &World) -> Save {
        Save {
            path: self.path.clone(),
            info: self.info.clone(),
            terrain: world.snapshot(),
        }
    }
}
fn terrain_file(slot: Option<bool>) -> &'static str {
    match slot {
        None => "terrain.rcv",
        Some(false) => "terrain-a.rcv",
        Some(true) => "terrain-b.rcv",
    }
}

#[derive(Deserialize)]
struct Pointer {
    #[serde(default)]
    checkpoint: Option<bool>,
}
pub struct Save {
    path: PathBuf,
    info: Info,
    terrain: rustcraft_voxel::Snapshot,
}
impl Save {
    pub fn write(&self) -> io::Result<()> {
        let index = self.path.join("player.json");
        let old = match File::open(&index) {
            Ok(f) => {
                serde_json::from_reader::<_, Pointer>(f)
                    .map_err(io::Error::other)?
                    .checkpoint
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let mut info = self.info.clone();
        info.checkpoint = Some(!old.unwrap_or(true));
        self.terrain
            .save(&self.path.join(terrain_file(info.checkpoint)))?;
        let mut f = NamedTempFile::new_in(&self.path)?;
        serde_json::to_writer(&mut f, &info).map_err(io::Error::other)?;
        f.flush()?;
        f.as_file().sync_all()?;
        f.persist(self.path.join("player.json"))?;
        Ok(())
    }
}
