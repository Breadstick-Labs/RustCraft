//! Save the simulation and all three dimensions from the same tick.
//!
//! The host takes a snapshot on the tick thread and writes it in the background.
//! Each write targets the inactive files. Replacing the index publishes the new
//! generation only after all the world snapshots have been saved.
use super::{Id, Layer, Realm};
use crate::{
    identity::atomic,
    recovery::{Pending, Recovery, Session},
    wire::Dimension,
};
use anyhow::{Context, Result, bail, ensure};
use fs2::FileExt;
use rustcraft_survival::{
    life::{Explorer, Life},
    migration::{Layers, Plan, ProfileFields, Schema, Source, read_json},
    progress::Mode,
};
use rustcraft_voxel::{Generator, Snapshot, World, player::Player, seed_from_text};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) mod backup;
#[cfg(test)]
mod tests;

const VERSION: u8 = 4;
const INDEX: &str = "level.rcnet";

pub(crate) struct Storage {
    pub(super) resumed: bool,
    writer: Arc<Session<Revision>>,
}

struct Revision {
    folder: PathBuf,
    generation: bool,
    root: Option<[u8; 32]>,
}

// All additional motion fields in the positional player encoded as unit
// (zero bytes). Never deserialize an old player through today's live type.
#[derive(Deserialize)]
struct Pose {
    feet: [f32; 3],
    yaw: f32,
    pitch: f32,
    slot: u64,
}

fn positions(old: BTreeMap<Id, Pose>) -> Result<BTreeMap<Id, Player>> {
    old.into_iter()
        .map(|(id, p)| {
            Ok((
                id,
                Player::from_pose(p.feet, p.yaw, p.pitch, p.slot.try_into()?),
            ))
        })
        .collect()
}

fn positional<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T> {
    let (value, tail) = postcard::take_from_bytes(bytes)?;
    ensure!(tail.is_empty(), "Trailing data in historical checkpoint");
    Ok(value)
}
#[derive(Deserialize)]
struct PostcardV1 {
    version: u8,
    generation: bool,
    tick: u64,
    #[serde(with = "rustcraft_survival::environment::entries")]
    players: BTreeMap<Id, Pose>,
}

#[derive(Deserialize)]
struct PostcardV2 {
    version: u8,
    generation: bool,
    tick: u64,
    #[serde(with = "rustcraft_survival::environment::entries")]
    players: BTreeMap<Id, Pose>,
    #[serde(with = "rustcraft_survival::environment::entries")]
    explorers: BTreeMap<Id, rustcraft_survival::life::LegacyExplorer>,
    life: rustcraft_survival::life::LegacyLife,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    #[serde(
        default,
        deserialize_with = "rustcraft_survival::migration::schema",
        skip_serializing_if = "Option::is_none"
    )]
    schema: Option<Schema>,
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
    #[serde(
        default,
        deserialize_with = "rustcraft_survival::migration::dimensions"
    )]
    other_life: BTreeMap<Dimension, Life>,
}

impl Checkpoint {
    fn check_layers(&self, folder: &Path) -> std::io::Result<()> {
        crate::recovery::check_legacy_layers(
            self.schema.as_ref(),
            Dimension::Overworld,
            &self.other_life,
            |dim| world_file(folder, self.generation, dim),
        )
    }

    fn new(mode: Mode) -> Self {
        Self {
            version: VERSION,
            schema: None,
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
                let old: PostcardV1 = positional(bytes)?;
                ensure!(old.version == 1, "Invalid checkpoint");
                let mut state = Self::new(Mode::default());
                state.generation = old.generation;
                state.tick = old.tick;
                state.version = 1;
                state.players = positions(old.players)?;
                state.life = Life::legacy();
                state.life.time = old.tick;
                Ok(state)
            }
            Some(2) => {
                let old: PostcardV2 = positional(bytes)?;
                ensure!(old.version == 2, "Invalid checkpoint");
                Ok(Self {
                    version: 2,
                    schema: None,
                    mode: Mode::default(),
                    generation: old.generation,
                    tick: old.tick,
                    players: positions(old.players)?,
                    explorers: old
                        .explorers
                        .into_iter()
                        .map(|(id, actor)| (id, actor.into()))
                        .collect(),
                    life: old.life.into(),
                    other_life: BTreeMap::new(),
                })
            }
            Some(version @ (3 | VERSION)) => {
                let state: Self = read_json(&bytes[1..])?;
                ensure!(
                    state.version == version && (version == VERSION) == state.schema.is_some(),
                    "Version markers disagree in level.rcnet. Restore a complete backup."
                );
                check_format(&bytes[1..], version == VERSION)?;
                Ok(state)
            }
            _ => bail!("Unsupported game checkpoint. Use the matching server build."),
        }
    }

    fn encode(&self) -> Result<Vec<u8>> {
        ensure!(
            self.version == VERSION && self.schema.is_some(),
            "Missing logical save version"
        );
        let mut bytes = vec![VERSION];
        serde_json::to_writer(&mut bytes, self)?;
        Ok(bytes)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.players.values().all(Player::valid),
            "Invalid saved player"
        );
        // A position can predate inventories (v1). An inventory without
        // its position would be stranded when that player joins again.
        ensure!(
            self.explorers
                .keys()
                .all(|id| self.players.contains_key(id)),
            "Saved inventory has no matching player position. Restore the complete server checkpoint."
        );
        ensure!(
            self.version < VERSION || self.explorers.len() == self.players.len(),
            "Saved position has no matching inventory. Restore the complete server checkpoint."
        );
        // Zero is unassigned in old profiles. A live owner links the
        // player to pets, equipment and queued events across all layers.
        let mut owners = BTreeSet::new();
        ensure!(
            self.explorers
                .values()
                .all(|p| p.owner == 0 || owners.insert(p.owner)),
            "Multiple saved players share one owner. Restore the complete server checkpoint."
        );
        rustcraft_survival::migration::validate_world(
            Dimension::Overworld,
            &self.life,
            &self.other_life,
            self.explorers.values(),
        )?;
        Ok(())
    }
}

// Early JSON servers wrote single-layer checkpoints, then travel, then
// modes. Server rules arrived later, so they always require all three.
fn check_format(bytes: &[u8], current: bool) -> Result<()> {
    use serde::de::IgnoredAny;
    #[derive(Deserialize)]
    struct Layer {
        rules: Option<IgnoredAny>,
    }
    #[derive(Deserialize)]
    struct Header {
        mode: Option<Mode>,
        other_life: Option<BTreeMap<Dimension, Layer>>,
        life: Layer,
        explorers: Vec<(IgnoredAny, ProfileFields)>,
    }
    let header: Header = serde_json::from_slice(bytes)?;
    let dimensions = header.other_life.is_some();
    let rules = header.life.rules.is_some();
    ensure!(
        (!current || rules)
            && (!rules || header.mode.is_some())
            && (header.mode.is_none() || dimensions)
            && header
                .other_life
                .iter()
                .flat_map(|v| v.values())
                .all(|layer| layer.rules.is_some() == rules),
        "Incomplete saved rules, mode or dimensions. Restore a complete backup."
    );
    for (_, explorer) in header.explorers {
        explorer.check(dimensions, header.mode.is_some())?;
        ensure!(
            explorer.mode.is_some() == header.mode.is_some(),
            "Incomplete server mode. Restore a complete backup."
        );
    }
    Ok(())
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

/// A stopped snapshot contains only visited layers. New dimensions are
/// initialized for play *after* verification and any conversion have ended.
struct Opened {
    state: Checkpoint,
    worlds: BTreeMap<Dimension, World>,
    applied: Vec<&'static str>,
}

impl Opened {
    fn read(folder: &Path, bytes: &[u8]) -> Result<Self> {
        let mut state = Checkpoint::decode(bytes)?;
        if state.version < VERSION {
            // A v1 player may have stayed offline through v2 and v3. Record
            // the same empty profile as a first join, without assigning an
            // owner or moving the player. Later files require both records.
            for &id in state.players.keys() {
                state.explorers.entry(id).or_insert_with(|| {
                    let mut player = Explorer::default();
                    player.mode = state.mode;
                    player
                });
            }
        }
        state.check_layers(folder)?;
        let mut worlds = BTreeMap::new();
        let mut layers = Layers::new();
        for dim in std::iter::once(Dimension::Overworld).chain(state.other_life.keys().copied()) {
            let file = world_file(folder, state.generation, dim);
            let (world, sum) = World::load_checked(&file).with_context(|| {
                format!("Cannot verify {dim:?} terrain. Restore the complete backup.")
            })?;
            layers.insert(dim, sum);
            worlds.insert(dim, world);
        }
        let home = &worlds[&Dimension::Overworld];
        ensure!(
            home.generator().is_overworld(),
            "Expected an overworld generator"
        );
        for (&dim, world) in &worlds {
            ensure!(
                world.seed() == home.seed()
                    && world.generator() == dim.generator_for(home.generator()),
                "Mismatched dimension in checkpoint"
            );
        }
        let source = match state.schema.as_ref() {
            Some(schema) => Source::Versioned(schema),
            None if state.version == 3 => Source::ServerJsonV3,
            None => Source::ServerPostcard,
        };
        let members = std::iter::once((Dimension::Overworld, home, &mut state.life)).chain(
            state
                .other_life
                .iter_mut()
                .map(|(&dim, life)| (dim, &worlds[&dim], life)),
        );
        let plan = Plan::prepare(source, layers, members)?;
        plan.check_profiles(state.explorers.values())?;
        state.validate()?;
        state.schema = Some(plan.schema);
        state.version = VERSION;
        Ok(Self {
            state,
            worlds,
            applied: plan.applied,
        })
    }

    /// Compare the complete normalized checkpoint with its actual readback,
    /// including equipment, relationships, events and both clocks. Terrain
    /// is immutable here and matched by dimension, generator and SHA-256.
    fn candidate(&self, folder: &Path) -> Result<Vec<u8>> {
        let bytes = self.state.encode()?;
        let check = Self::read(folder, &bytes)?;
        ensure!(
            check.applied.is_empty() && check.state.encode()? == bytes,
            "Checkpoint changed on readback. Nothing was published."
        );
        Ok(bytes)
    }

    fn upgrade(&self, folder: &Path, bytes: &[u8]) -> Result<[u8; 32]> {
        if self.applied.is_empty() {
            return Ok(Sha256::digest(bytes).into());
        }
        let recovery = Recovery::capture::<backup::Server>(folder, bytes)?;
        let destination = recovery.destination(folder);
        let candidate = self.candidate(folder)?;
        eprintln!(
            "Upgrading world before admitting players. Verifying {} bytes in {}",
            recovery.bytes(),
            destination.display()
        );
        recovery.publish::<backup::Server>(folder, &destination, &candidate)?;
        eprintln!(
            "World upgrade verified. Keep the private recovery folder to restore earlier play."
        );
        Ok(Sha256::digest(&candidate).into())
    }

    fn create(
        folder: &Path,
        seed: &str,
        import: Option<&Path>,
        mode: Mode,
        structures: bool,
    ) -> Result<Self> {
        for dim in [Dimension::Overworld, Dimension::Nether, Dimension::End] {
            for generation in [true, false] {
                ensure!(
                    !world_file(folder, generation, dim).try_exists()?,
                    "World has terrain but no level.rcnet. Restore a complete backup into a new folder."
                );
            }
        }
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
        ensure!(
            world.generator().is_overworld(),
            "Expected an overworld generator"
        );
        let mut state = Checkpoint::new(mode);
        if import.is_some() {
            state.life = Life::from_terrain(&world)?;
        }
        Ok(Self {
            worlds: BTreeMap::from([(Dimension::Overworld, world)]),
            state,
            applied: Vec::new(),
        })
    }
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum WorldAction {
    Inspect,
    DryRun,
    Verify,
    Upgrade,
}

/// Offline commands never fall back to world creation, bind a network
/// socket, initialize host credentials, or run a simulation tick.
pub fn world_action(folder: &Path, action: WorldAction) -> Result<String> {
    ensure!(
        folder.join(INDEX).is_file(),
        "Missing level.rcnet. Check --world or restore a backup."
    );
    if folder.join("rustcraft-backup.json").try_exists()? {
        ensure!(
            matches!(action, WorldAction::Verify),
            "Restore this backup into a fresh folder before opening."
        );
        Recovery::verify_backup::<backup::Server>(folder)?;
        return Ok("Verified the original backup without upgrading.".into());
    }
    let write = matches!(action, WorldAction::Upgrade);
    let _lock = write.then(|| lock_world(folder)).transpose()?;
    let probe = (!write)
        .then(|| crate::recovery::Inspection::begin(folder.join("voxel.lock")))
        .transpose()?;
    let bytes = fs::read(folder.join(INDEX))?;
    let opened = Opened::read(folder, &bytes)?;
    let recovery = Recovery::capture::<backup::Server>(folder, &bytes)?;
    backup::Server::verify_identity(folder)?;
    let path = recovery.destination(folder);
    let mut message = format!(
        "Container {}. Tick {}, life time {}, {} dimensions, {} players. {} migration steps.",
        bytes[0],
        opened.state.tick,
        opened.state.life.time,
        opened.worlds.len(),
        opened.state.players.len(),
        opened.applied.len()
    );
    if !opened.applied.is_empty() {
        message.push_str(&format!(
            " Recovery needs {} bytes plus a new index in {}. Available {} bytes.",
            recovery.bytes(),
            path.display(),
            fs2::available_space(folder)?
        ));
    }
    match action {
        WorldAction::Inspect => {}
        WorldAction::DryRun => {
            let size = opened.candidate(folder)?.len();
            message.push_str(&format!(
                " Verified {size}-byte candidate in memory. No publication."
            ));
        }
        WorldAction::Verify => {
            message.push_str(" Verified without upgrading.");
        }
        WorldAction::Upgrade => {
            opened.upgrade(folder, &bytes)?;
            let current = Opened::read(folder, &fs::read(folder.join(INDEX))?)?;
            ensure!(
                current.applied.is_empty(),
                "Upgrade still pending. Verify the world before retrying."
            );
            message.push_str(" Current and verified.");
        }
    }
    if let Some(probe) = probe {
        probe.finish()?;
    }
    Ok(message)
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
        ensure!(
            !folder.join("rustcraft-backup.json").try_exists()?,
            "Restore this backup into a fresh folder before starting a server."
        );
        let lock = lock_world(folder)?;
        let resumed = folder.join(INDEX).try_exists()?;
        let mut root = None;
        let Opened {
            mut worlds,
            mut state,
            ..
        } = if resumed {
            let bytes = fs::read(folder.join(INDEX))?;
            let opened = Opened::read(folder, &bytes)?;
            root = Some(opened.upgrade(folder, &bytes)?);
            opened
        } else {
            Opened::create(folder, seed, import, mode, structures)?
        };
        let world = worlds
            .remove(&Dimension::Overworld)
            .context("Missing home terrain")?;
        let seed = world.seed();
        let home = world.generator();
        let mut layers = BTreeMap::new();
        layers.insert(Dimension::Overworld, Layer::new(world, state.life));
        for dim in [Dimension::Nether, Dimension::End] {
            let world = worlds
                .remove(&dim)
                .unwrap_or_else(|| World::with_generator(seed, dim.generator_for(home)));
            layers.insert(
                dim,
                Layer::new(world, state.other_life.remove(&dim).unwrap_or_default()),
            );
        }
        Ok(Self {
            mode: state.mode,
            layers,
            tick: state.tick,
            storage: Storage {
                resumed,
                writer: Session::new(
                    lock,
                    Revision {
                        folder: folder.into(),
                        generation: state.generation,
                        root,
                    },
                ),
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
                schema: None,
                life: self.layers[&Dimension::Overworld].life.clone(),
                other_life: self
                    .layers
                    .iter()
                    .filter(|(dim, _)| **dim != Dimension::Overworld)
                    .map(|(&dim, layer)| (dim, layer.life.clone()))
                    .collect(),
                explorers: self.explorers.clone(),
                tick: self.tick,
                generation: false, // chosen by the serialized writer
                players,
            },
            writer: self.storage.writer.reserve(),
        }
    }
}

pub(crate) struct Save {
    worlds: Vec<(Dimension, Snapshot)>,
    state: Checkpoint,
    writer: Pending<Revision>,
}

impl Save {
    pub fn write(mut self) -> Result<()> {
        self.state.validate()?;
        self.writer.write(|last| {
            let path = last.folder.join(INDEX);
            let stored = match fs::read(&path) {
                Ok(bytes) => Some(Sha256::digest(&bytes).into()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e.into()),
            };
            ensure!(
                last.root == stored,
                "World index changed outside this writer. Stop and verify the world."
            );
            self.state.generation = !last.generation;
            let mut layers = Layers::new();
            for (dim, snapshot) in self.worlds {
                let file = world_file(&last.folder, self.state.generation, dim);
                layers.insert(dim, snapshot.save_checked(&file)?);
            }
            self.state.schema = Some(Schema::current(layers)?);
            let bytes = self.state.encode()?;
            let result = atomic(&path, &bytes, true);
            // A directory sync can fail after the replacement. Record the
            // visible generation, but still report a failed durability check.
            if result.is_ok() || fs::read(&path).ok().as_deref() == Some(bytes.as_slice()) {
                last.generation = self.state.generation;
                last.root = Some(Sha256::digest(&bytes).into());
            }
            result
        })
    }
}
