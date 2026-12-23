//! One atomic IndexedDB record contains player, simulation and all dimensions.
//! Terrain uses the desktop checksum and sparse edit format.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/web/platform.js")]
extern "C" {
    fn worlds() -> String;
    fn read_world(key: &str) -> Option<String>;
    fn commit_world(key: &str, name: &str, details: &str, data: &str);
    fn delete_world(key: &str);
}

#[derive(Serialize, Deserialize)]
struct Record {
    info: Info,
    terrain: String,
    others: BTreeMap<Dimension, String>,
}

fn encode(snapshot: &rustcraft_voxel::Snapshot) -> io::Result<String> {
    let mut data = Vec::new();
    snapshot.write_to(&mut data)?;
    Ok(STANDARD.encode(data))
}

fn decode(text: &str) -> io::Result<World> {
    World::from_bytes(&STANDARD.decode(text).map_err(io::Error::other)?)
}

impl Record {
    fn read(path: &Path) -> io::Result<Self> {
        let data = read_world(&path.to_string_lossy())
            .ok_or_else(|| io::Error::other("World no longer exists"))?;
        let record: Self = serde_json::from_str(&data)?;
        record.info.check_animals()?;
        Ok(record)
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        self.info.check_apiaries()?;
        let info = &self.info;
        let details = format!(
            "{:?}  ·  Day {}",
            info.explorer.mode,
            info.life.world_time() / 24_000 + 1
        );
        commit_world(
            &path.to_string_lossy(),
            &info.name,
            &details,
            &serde_json::to_string(self)?,
        );
        Ok(())
    }
}

pub fn list(_: &Path) -> io::Result<Vec<(PathBuf, WorldSummary)>> {
    let entries: Vec<(PathBuf, String, String)> = serde_json::from_str(&worlds())?;
    Ok(entries
        .into_iter()
        .map(|(key, name, details)| (key, WorldSummary { name, details }))
        .collect())
}

impl Slot {
    pub fn rename(path: &Path, name: &str) -> io::Result<()> {
        let mut record = Record::read(path)?;
        if name.trim().is_empty() {
            return Err(io::Error::other("Enter a world name."));
        }
        record.info.name = name.trim().to_owned();
        record.write(path)
    }

    pub fn open(path: PathBuf) -> io::Result<(Self, World)> {
        let Record {
            mut info,
            terrain,
            others,
        } = Record::read(&path)?;
        if !info.player.valid() {
            return Err(io::Error::other("Invalid saved player"));
        }
        if info.explorer.mode == rustcraft_survival::progress::Mode::Hardcore
            && crate::web::get(&path.to_string_lossy()).is_some()
        {
            info.explorer.vitals.health = 0;
        }
        let mut parked = BTreeMap::new();
        for (dim, data) in others {
            parked.insert(dim, decode(&data)?);
        }
        let world = decode(&terrain)?;
        Self::resume_dimensions(&mut info, &world, &parked)?;
        Ok((Self { path, info, parked }, world))
    }

    pub fn mark_fallen(&self) -> io::Result<()> {
        crate::web::set(&self.path.to_string_lossy(), "fallen")
    }

    pub fn delete_fallen(&self, _: &Path) -> io::Result<()> {
        if self.info.explorer.mode != rustcraft_survival::progress::Mode::Hardcore
            || self.info.explorer.vitals.health != 0
        {
            return Err(io::Error::other(
                "Only a fallen Hardcore world can be deleted",
            ));
        }
        delete_world(&self.path.to_string_lossy());
        Ok(())
    }
}

impl Save {
    pub fn write(&self) -> io::Result<()> {
        self.check_dimensions()?;
        let mut others = BTreeMap::new();
        for (dim, snapshot) in &self.others {
            others.insert(*dim, encode(snapshot)?);
        }
        Record {
            info: self.info.clone(),
            terrain: encode(&self.terrain)?,
            others,
        }
        .write(&self.path)
    }
}
