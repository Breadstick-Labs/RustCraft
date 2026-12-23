//! Save the simulation and all three dimensions from the same tick.
//!
//! The host takes a snapshot on the tick thread and writes it in the background.
//! Each write targets the inactive files. Replacing the index publishes the new
//! generation only after all the world snapshots have been saved.
use super::{Id, Layer, Realm};
use crate::{identity::atomic, wire::Dimension};
use anyhow::{Context, Result, bail, ensure};
use fs2::FileExt;
use rustcraft_survival::{
    life::{Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Generator, Snapshot, World, player::Player, seed_from_text};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
};

pub(crate) mod backup;
#[cfg(test)]
mod tests;

const VERSION: u8 = 3;
const INDEX: &str = "level.rcnet";

pub(crate) struct Storage {
    pub(super) resumed: bool,
    folder: PathBuf,
    generation: bool,
    _lock: File,
}

// Both Postcard versions are positional. Keep field order in sync with the original files.
#[derive(Deserialize)]
struct PostcardV1 {
    version: u8,
    generation: bool,
    tick: u64,
    players: BTreeMap<Id, Player>,
}

#[derive(Deserialize)]
struct PostcardV2 {
    version: u8,
    generation: bool,
    tick: u64,
    players: BTreeMap<Id, Player>,
    explorers: BTreeMap<Id, rustcraft_survival::life::LegacyExplorer>,
    life: rustcraft_survival::life::LegacyLife,
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    #[serde(default)]
    mode: Mode,
    version: u8,
    generation: bool,
    tick: u64,
    #[serde(with = "rustcraft_survival::environment::entries")]
    players: BTreeMap<Id, Player>,
    #[serde(with = "rustcraft_survival::environment::entries")]
    explorers: BTreeMap<Id, Explorer>,
    life: Life,
    #[serde(default)]
    other_life: BTreeMap<Dimension, Life>,
}

impl Checkpoint {
    fn check_apiaries(&self) -> Result<()> {
        ensure!(
            Life::valid_books(
                std::iter::once((Dimension::Overworld, &self.life))
                    .chain(self.other_life.iter().map(|(&dim, life)| (dim, life))),
                self.explorers.values()
            ),
            "Invalid book custody"
        );
        ensure!(
            Life::valid_apiaries(
                std::iter::once((Dimension::Overworld, &self.life))
                    .chain(self.other_life.iter().map(|(&dim, life)| (dim, life))),
                self.explorers.values(),
            ),
            "Invalid bee home custody or shulker box inventory"
        );
        Ok(())
    }

    fn new(mode: Mode) -> Self {
        Self {
            version: VERSION,
            mode,
            generation: false,
            tick: 0,
            players: BTreeMap::new(),
            explorers: BTreeMap::new(),
            life: Life::default(),
            other_life: BTreeMap::new(),
        }
    }

    fn decode(bytes: &[u8]) -> Result<Self> {
        // V1 and V2 store the version as the first Postcard field. V3 prefixes JSON.
        match bytes.first().copied() {
            Some(1) => {
                let old: PostcardV1 = postcard::from_bytes(bytes)?;
                ensure!(old.version == 1, "Invalid checkpoint");
                let mut state = Self::new(Mode::default());
                state.generation = old.generation;
                state.tick = old.tick;
                state.players = old.players;
                state.life = Life::legacy();
                state.life.time = old.tick;
                Ok(state)
            }
            Some(2) => {
                let old: PostcardV2 = postcard::from_bytes(bytes)?;
                ensure!(old.version == 2, "Invalid checkpoint");
                Ok(Self {
                    version: VERSION,
                    mode: Mode::default(),
                    generation: old.generation,
                    tick: old.tick,
                    players: old.players,
                    explorers: old
                        .explorers
                        .into_iter()
                        .map(|(id, actor)| (id, actor.into()))
                        .collect(),
                    life: old.life.into(),
                    other_life: BTreeMap::new(),
                })
            }
            Some(VERSION) => Ok(serde_json::from_slice(&bytes[1..])?),
            _ => bail!("Unsupported game checkpoint"),
        }
    }
}

// Existing saves use opposite suffixes for the Overworld and the extra dimensions.
fn world_file(folder: &Path, generation: bool, dim: Dimension) -> PathBuf {
    let (prefix, use_a) = match dim {
        Dimension::Overworld => ("level", generation),
        Dimension::Nether | Dimension::End => (dim.file_prefix(), !generation),
    };
    let suffix = if use_a { "a" } else { "b" };
    folder.join(format!("{prefix}-{suffix}.rcvox"))
}

fn lock_world(folder: &Path) -> Result<File> {
    fs::create_dir_all(folder)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join("voxel.lock"))?;
    lock.try_lock_exclusive()
        .context("Another server is using this world")?;
    Ok(lock)
}

fn load_or_create(
    folder: &Path,
    seed: &str,
    import: Option<&Path>,
    mode: Mode,
    structures: bool,
) -> Result<(World, Checkpoint)> {
    let index = folder.join(INDEX);
    if index.try_exists()? {
        let state = Checkpoint::decode(&fs::read(index)?)?;
        state.check_apiaries()?;
        ensure!(
            state.version == VERSION && state.players.values().all(Player::valid),
            "Invalid 3D checkpoint"
        );
        ensure!(
            std::iter::once(&state.life)
                .chain(state.other_life.values())
                .all(|life| life.valid_horses() && life.valid_fish()),
            "Invalid saved fish, horse or equipment"
        );
        let path = world_file(folder, state.generation, Dimension::Overworld);
        return Ok((World::load(&path)?, state));
    }
    ensure!(
        !world_file(folder, true, Dimension::Overworld).try_exists()?
            && !world_file(folder, false, Dimension::Overworld).try_exists()?,
        "World has terrain but no level.rcnet. Restore a complete backup into a new folder."
    );
    let world = match import {
        Some(path) => World::load(path)?,
        None => {
            let generator = if structures {
                Generator::CURRENT
            } else {
                Generator::WILDERNESS
            };
            World::with_generator(seed_from_text(seed), generator)
        }
    };
    let mut state = Checkpoint::new(mode);
    if import.is_some() && world.generator().legacy_overworld() {
        state.life = Life::legacy();
    }
    Ok((world, state))
}

impl Realm {
    #[cfg(test)]
    pub fn open(folder: &Path, seed: &str, import: Option<&Path>) -> Result<Self> {
        Self::open_with_rules(folder, seed, import, Mode::default(), true)
    }

    pub fn open_with_rules(
        folder: &Path,
        seed: &str,
        import: Option<&Path>,
        mode: Mode,
        structures: bool,
    ) -> Result<Self> {
        let lock = lock_world(folder)?;
        let resumed = folder.join(INDEX).try_exists()?;
        let (world, mut state) = load_or_create(folder, seed, import, mode, structures)?;
        let seed = world.seed();
        let home = world.generator();
        ensure!(home.is_overworld(), "Expected an overworld generator");
        let mut layers = BTreeMap::new();
        layers.insert(Dimension::Overworld, Layer::new(world, state.life));
        for dim in [Dimension::Nether, Dimension::End] {
            let (world, life) = if let Some(life) = state.other_life.remove(&dim) {
                let world = World::load(&world_file(folder, state.generation, dim))?;
                ensure!(
                    world.seed() == seed && world.generator() == dim.generator_for(home),
                    "Mismatched dimension in checkpoint"
                );
                (world, life)
            } else {
                (
                    World::with_generator(seed, dim.generator_for(home)),
                    Life::default(),
                )
            };
            layers.insert(dim, Layer::new(world, life));
        }
        Ok(Self {
            mode: state.mode,
            layers,
            tick: state.tick,
            storage: Storage {
                resumed,
                generation: state.generation,
                folder: folder.into(),
                _lock: lock,
            },
            locations: Default::default(),
            online: BTreeMap::new(),
            offline: state.players,
            #[cfg(test)]
            trial: None,
            #[cfg(test)]
            palette_snapshot: false,
            explorers: state.explorers,
        })
    }

    /// Capture players and terrain together before the host advances its next tick.
    pub fn checkpoint(&self) -> Save {
        let mut players = self.offline.clone();
        players.extend(
            self.online
                .iter()
                .map(|(id, session)| (*id, session.player)),
        );
        Save {
            worlds: self
                .layers
                .iter()
                .map(|(&dim, layer)| (dim, layer.world.snapshot()))
                .collect(),
            state: Checkpoint {
                mode: self.mode,
                version: VERSION,
                life: self.layers[&Dimension::Overworld].life.clone(),
                other_life: self
                    .layers
                    .iter()
                    .filter(|(dim, _)| **dim != Dimension::Overworld)
                    .map(|(&dim, layer)| (dim, layer.life.clone()))
                    .collect(),
                explorers: self.explorers.clone(),
                tick: self.tick,
                generation: !self.storage.generation,
                players,
            },
            folder: self.storage.folder.clone(),
        }
    }

    /// Called by the host only when the background write succeeded.
    pub fn committed(&mut self) {
        self.storage.generation = !self.storage.generation;
    }
}

pub(crate) struct Save {
    worlds: Vec<(Dimension, Snapshot)>,
    state: Checkpoint,
    folder: PathBuf,
}

impl Save {
    pub fn write(self) -> Result<()> {
        self.state.check_apiaries()?;
        for (dim, snapshot) in self.worlds {
            snapshot.save(&world_file(&self.folder, self.state.generation, dim))?;
        }
        let mut bytes = vec![VERSION];
        serde_json::to_writer(&mut bytes, &self.state)?;
        atomic(&self.folder.join(INDEX), &bytes, true)
    }
}
