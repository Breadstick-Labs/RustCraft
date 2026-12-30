use crate::controller::Player;
#[cfg(not(target_arch = "wasm32"))]
use directories::ProjectDirs;
#[cfg(not(target_arch = "wasm32"))]
use rustcraft_net::recovery::{Pending, Session};
use rustcraft_survival::travel::Dimension;
#[cfg(test)]
use rustcraft_survival::travel::Travel;
use rustcraft_voxel::World;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    fs::{self, File},
    io::Write,
    sync::Arc,
};
use std::{
    io,
    path::{Path, PathBuf},
};
#[cfg(not(target_arch = "wasm32"))]
use tempfile::NamedTempFile;
#[cfg(target_arch = "wasm32")]
#[path = "web/worlds.rs"]
mod browser;
#[cfg(target_arch = "wasm32")]
pub use browser::list;
mod fields;
#[cfg(not(target_arch = "wasm32"))]
mod shared;
pub(crate) mod transfer;
#[cfg(not(target_arch = "wasm32"))]
mod upgrade;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Info {
    // Old saves inherit the original Creative owner permissions.
    #[serde(default)]
    pub(crate) cheats: Option<bool>,
    #[cfg(not(target_arch = "wasm32"))]
    #[serde(skip)]
    pub(crate) sharing: Option<Box<shared::Sharing>>,
    #[serde(default)]
    checkpoint: Option<bool>,
    #[serde(default = "rustcraft_survival::life::Life::legacy")]
    pub life: rustcraft_survival::life::Life,
    #[serde(default)]
    pub explorer: rustcraft_survival::life::Explorer,
    #[serde(
        default,
        deserialize_with = "rustcraft_survival::migration::dimensions"
    )]
    pub other_life: BTreeMap<Dimension, rustcraft_survival::life::Life>,
    pub name: String,
    pub player: Player,
}
impl Info {
    fn check_marker(&self, fallen: bool) -> io::Result<()> {
        if fallen && self.explorer.mode != rustcraft_survival::progress::Mode::Hardcore {
            return Err(io::Error::other(
                "The fallen marker conflicts with this world's mode. Restore a complete backup.",
            ));
        }
        Ok(())
    }

    pub(crate) fn allow_cheats(&self) -> bool {
        self.cheats
            .unwrap_or(self.explorer.mode == rustcraft_survival::progress::Mode::Creative)
    }

    fn explorers(&self) -> impl Iterator<Item = &rustcraft_survival::life::Explorer> + Clone {
        let players = std::iter::once(&self.explorer);
        #[cfg(not(target_arch = "wasm32"))]
        let players = players.chain(
            self.sharing
                .iter()
                .flat_map(|s| s.guests.records.iter().map(|g| &g.explorer)),
        );
        players
    }

    // All writers must satisfy the same invariants as a subsequent open,
    // including records in dimensions and inventories outside the camera.
    fn validate(&self) -> io::Result<()> {
        if !self.player.valid() || self.name.trim().is_empty() {
            return Err(io::Error::other("Invalid player or world name."));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(sharing) = &self.sharing {
            sharing.validate(self)?;
        }
        rustcraft_survival::migration::validate_world(
            self.explorer.journey.dimension,
            &self.life,
            &self.other_life,
            self.explorers(),
        )
    }
}
pub struct Slot {
    path: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    session: Arc<Session<()>>,
    pub info: Info,
    parked: BTreeMap<Dimension, World>,
}

#[cfg(not(target_arch = "wasm32"))]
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
pub fn profile_folder(root: &Path) -> PathBuf {
    root.join("voxel-worlds")
}

#[derive(Debug, PartialEq, Eq)]
pub struct WorldSummary {
    pub name: String,
    pub details: String,
    #[cfg(not(target_arch = "wasm32"))]
    modified: Option<std::time::SystemTime>,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn list(root: &Path) -> io::Result<Vec<(PathBuf, WorldSummary)>> {
    let folder = profile_folder(root);
    if !folder.try_exists()? {
        return Ok(vec![]);
    }
    list_folder(&folder)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn list_folder(folder: &Path) -> io::Result<Vec<(PathBuf, WorldSummary)>> {
    let mut entries = vec![];
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        let index = path.join("player.json");
        if !index.is_file() || path.join("rustcraft-backup.json").is_file() {
            continue;
        }
        let modified = index.metadata().and_then(|m| m.modified()).ok();
        let (name, details) = match fs::read(&index).and_then(|bytes| shared::read(&bytes)) {
            Ok((info, schema)) => {
                let older = schema.as_ref().map(|s| s.data_version)
                    != Some(rustcraft_survival::migration::CURRENT);
                let details = if older {
                    "Open to back up and upgrade".to_string()
                } else {
                    format!(
                        "{:?}  ·  Day {}",
                        info.explorer.mode,
                        info.life.world_time() / 24_000 + 1
                    )
                };
                (info.name, details)
            }
            Err(_) => (
                "Unavailable world".to_owned(),
                "Check version or restore backup".to_owned(),
            ),
        };
        entries.push((
            path,
            WorldSummary {
                name,
                details,
                modified,
            },
        ));
    }
    entries.sort_by(|a, b| {
        b.1.modified
            .cmp(&a.1.modified)
            .then(a.1.name.cmp(&b.1.name))
            .then(a.0.cmp(&b.0))
    });
    Ok(entries)
}
#[cfg(not(target_arch = "wasm32"))]
#[path = "slots/desktop.rs"]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
use desktop::world_file;
#[cfg(not(target_arch = "wasm32"))]
pub use desktop::{CopyPlan, save_folder};

impl Slot {
    /// Attach to live state. Starting from pause must never reread a
    /// checkpoint or replace unsaved edits with the last autosave.
    pub(crate) fn attach(
        &mut self,
        world: &mut World,
        life: &mut rustcraft_survival::life::Life,
        player: &mut Player,
        explorer: &mut rustcraft_survival::life::Explorer,
    ) -> anyhow::Result<Box<rustcraft_net::Embedded>> {
        let driver = self.state(world, life, player, explorer).open()?;
        #[cfg(not(target_arch = "wasm32"))]
        let driver = {
            let mut driver = driver;
            if let Some(shared) = &self.info.sharing {
                driver.restore_guests(explorer, &shared.guests)?;
            }
            driver
        };
        Ok(Box::new(driver))
    }

    pub(crate) fn state<'a>(
        &'a mut self,
        world: &'a mut World,
        life: &'a mut rustcraft_survival::life::Life,
        player: &'a mut Player,
        explorer: &'a mut rustcraft_survival::life::Explorer,
    ) -> rustcraft_net::SlotState<'a> {
        rustcraft_net::SlotState {
            player,
            explorer,
            world,
            life,
            parked: &mut self.parked,
            other_life: &mut self.info.other_life,
        }
    }

    fn prepare_checkpoint(
        info: &mut Info,
        world: &World,
        parked: &BTreeMap<Dimension, World>,
        source: rustcraft_survival::migration::Source<'_>,
        layers: rustcraft_survival::migration::Layers,
    ) -> io::Result<rustcraft_survival::migration::Plan> {
        Self::resume_dimensions(info, world, parked)?;
        let members = std::iter::once((info.explorer.journey.dimension, world, &mut info.life))
            .chain(
                info.other_life
                    .iter_mut()
                    .map(|(&dim, life)| (dim, &parked[&dim], life)),
            );
        let plan = rustcraft_survival::migration::Plan::prepare(source, layers, members)?;
        plan.check_profiles(info.explorers())?;
        info.validate()?;
        Ok(plan)
    }

    fn resume_dimensions(
        info: &mut Info,
        world: &World,
        parked: &BTreeMap<Dimension, World>,
    ) -> io::Result<()> {
        let home = rustcraft_net::SlotState::checked_home(
            info.explorer.journey.dimension,
            world,
            parked,
            &info.other_life,
        )
        .map_err(io::Error::other)?;
        info.explorer.journey.set_home(home);
        Ok(())
    }
    /// Only the display name changes. Keep the directory, terrain checkpoint,
    /// and any metadata from newer versions intact.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn rename(path: &Path, name: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(io::Error::other("Enter a world name."));
        }
        let _lock = Self::lock(path)?;
        shared::rename(path, name)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lock(path: &Path) -> io::Result<Arc<Session<()>>> {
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
        Ok(Session::new(file, ()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn create(root: &Path, name: String, seed: u64) -> io::Result<(Self, World)> {
        Self::create_with_rules(
            &save_folder(root, None)?,
            name,
            seed,
            Default::default(),
            true,
        )
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn create_with_rules(
        folder: &Path,
        name: String,
        seed: u64,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
    ) -> io::Result<(Self, World)> {
        let generator = if structures {
            rustcraft_voxel::Generator::CURRENT
        } else {
            rustcraft_voxel::Generator::WILDERNESS
        };
        Self::create_with_profile(
            folder,
            name,
            seed,
            mode,
            generator,
            mode == rustcraft_survival::progress::Mode::Creative,
        )
    }

    pub(crate) fn create_with_profile(
        folder: &Path,
        name: String,
        seed: u64,
        mode: rustcraft_survival::progress::Mode,
        generator: rustcraft_voxel::Generator,
        cheats: bool,
    ) -> io::Result<(Self, World)> {
        let path = folder.join(uuid::Uuid::new_v4().to_string());
        #[cfg(not(target_arch = "wasm32"))]
        fs::create_dir(&path)?;
        #[cfg(not(target_arch = "wasm32"))]
        let session = Self::lock(&path)?;
        let mut world = World::with_generator(seed, generator);
        let mut explorer = rustcraft_survival::life::Explorer::default();
        explorer.mode = mode;
        explorer.journey.set_home(generator);
        let mut life = rustcraft_survival::life::Life::default();
        life.rules.difficulty = life.rules.difficulty.for_mode(mode);
        let slot = Self {
            parked: Default::default(),
            path,
            #[cfg(not(target_arch = "wasm32"))]
            session,
            info: Info {
                cheats: Some(cheats),
                #[cfg(not(target_arch = "wasm32"))]
                sharing: None,
                checkpoint: None,
                other_life: Default::default(),
                life,
                explorer,
                name,
                player: Player::at_spawn(&mut world),
            },
        };
        slot.save(&world)?;
        Ok((slot, world))
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn mark_fallen(&self) -> io::Result<()> {
        if self.info.explorer.mode != rustcraft_survival::progress::Mode::Hardcore {
            return Err(io::Error::other("Not a Hardcore world"));
        }
        let file = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path.join("fallen"))?;
        file.sync_all()
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn delete_fallen(&self, folder: &Path) -> io::Result<()> {
        let worlds = folder.canonicalize()?;
        let path = self.path.canonicalize()?;
        let valid_id = path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| uuid::Uuid::parse_str(s).is_ok());
        if path.parent() != Some(worlds.as_path())
            || !valid_id
            || !path.join("fallen").is_file()
            || self.info.explorer.mode != rustcraft_survival::progress::Mode::Hardcore
        {
            return Err(io::Error::other(
                "Only a fallen Hardcore world can be deleted",
            ));
        }
        // A player-selected folder may contain unrelated files. Never recursively
        // delete it, even if it has a world ID and a valid Hardcore marker.
        let files = fs::read_dir(&path)?.collect::<io::Result<Vec<_>>>()?;
        for entry in &files {
            if !entry.file_type()?.is_file() || !world_file(&entry.file_name()) {
                return Err(io::Error::other(
                    "This world contains other files. Move them before deleting it.",
                ));
            }
        }
        for entry in files {
            fs::remove_file(entry.path())?;
        }
        fs::remove_dir(path)
    }
    // Construct cross-dimension save fixtures without advancing their clocks.
    #[cfg(test)]
    fn travel(
        &mut self,
        world: &mut World,
        life: &mut rustcraft_survival::life::Life,
        actor: &mut rustcraft_survival::life::Explorer,
        mut travel: Travel,
    ) -> [f32; 3] {
        let old = Dimension::of(world);
        actor.resolve_anchor(&mut travel, self.parked.get_mut(&Dimension::Nether));
        if old == travel.dest {
            return life.arrive(world, actor, travel);
        }
        let home = self
            .parked
            .get(&Dimension::Overworld)
            .unwrap_or(world)
            .generator();
        actor.journey.set_home(home);
        let next = self.parked.remove(&travel.dest).unwrap_or_else(|| {
            World::with_generator(world.seed(), travel.dest.generator_for(home))
        });
        self.parked.insert(old, std::mem::replace(world, next));
        let mut next_life = self
            .info
            .other_life
            .remove(&travel.dest)
            .unwrap_or_default();
        next_life.bring_homes(life.take_homes(actor));
        let feet = next_life.arrive(world, actor, travel);
        // A solo landing can fall back to safe ground if no gate fits.
        if !travel.return_home
            && travel.dest != Dimension::End
            && rustcraft_voxel::portals::active_field(world, feet.map(|v| v.floor() as i32))
                .is_some()
        {
            let source = self.parked.get_mut(&old).unwrap();
            if let Some(frogs) = life.take_gate_frogs(source, actor, travel) {
                next_life.bring_gate_frogs(frogs, feet);
            }
            if let Some(group) = life.gate_guests(source, actor, travel) {
                group.arrive(life, &mut next_life, world, feet, &[feet]);
            }
        }
        self.info
            .other_life
            .insert(old, std::mem::replace(life, next_life));
        feet
    }
    pub fn save(&self, world: &World) -> io::Result<()> {
        self.snapshot(world).write()
    }
    pub fn snapshot(&self, world: &World) -> Save {
        self.capture(world, self.info.clone())
    }

    // Copy live state into the writer once. The loaded slot keeps the
    // parked layers and never needs its own second copy of the current tick.
    pub(crate) fn live_snapshot(
        &self,
        world: &World,
        player: Player,
        life: &rustcraft_survival::life::Life,
        explorer: &rustcraft_survival::life::Explorer,
        driver: Option<&rustcraft_net::Embedded>,
    ) -> Save {
        #[cfg(target_arch = "wasm32")]
        let _ = driver;
        #[cfg(not(target_arch = "wasm32"))]
        let sharing = self.info.sharing.as_ref().map(|previous| {
            let mut guests = Default::default();
            if let Some(driver) = driver {
                driver.checkpoint_guests(&mut guests);
            } else {
                guests = previous.guests.clone();
            }
            Box::new(shared::Sharing {
                host_id: previous.host_id.clone(),
                guests,
            })
        });
        self.capture(
            world,
            Info {
                cheats: self.info.cheats,
                player,
                life: life.clone(),
                explorer: explorer.clone(),
                other_life: self.info.other_life.clone(),
                checkpoint: self.info.checkpoint,
                name: self.info.name.clone(),
                #[cfg(not(target_arch = "wasm32"))]
                sharing,
            },
        )
    }

    fn capture(&self, world: &World, info: Info) -> Save {
        // Capture the check while the worlds are available. The background
        // writer only retains their sparse snapshots.
        let dimensions_valid = rustcraft_net::SlotState::checked_home(
            info.explorer.journey.dimension,
            world,
            &self.parked,
            &info.other_life,
        )
        .is_ok();
        Save {
            path: self.path.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            writer: self.session.reserve(),
            dimensions_valid,
            info,
            terrain: world.snapshot(),
            others: self
                .parked
                .iter()
                .map(|(dim, w)| (*dim, w.snapshot()))
                .collect(),
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn terrain_file(slot: Option<bool>) -> &'static str {
    match slot {
        None => "terrain.rcv",
        Some(false) => "terrain-a.rcv",
        Some(true) => "terrain-b.rcv",
    }
}

#[cfg(test)]
mod modes {
    use super::*;
    use rustcraft_survival::progress::{Goal, Mode};
    #[test]
    fn cheats_are_independent_across_worlds_and_reloads() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        for (mode, default) in [(Mode::Creative, true), (Mode::Survival, false)] {
            let (mut slot, world) =
                Slot::create_with_rules(root.path(), "Test".into(), 17, mode, true)?;
            let path = slot.path.clone();
            assert_eq!(slot.info.allow_cheats(), default);
            let mut legacy = serde_json::to_value(&slot.info)?;
            legacy.as_object_mut().unwrap().remove("cheats");
            assert_eq!(
                serde_json::from_value::<Info>(legacy)?.allow_cheats(),
                default
            );
            slot.info.cheats = Some(!default);
            slot.save(&world)?;
            drop(slot);
            let (restored, _) = Slot::open(path)?;
            assert_eq!(restored.info.allow_cheats(), !default);
        }
        Ok(())
    }
    #[test]
    fn aquatic_bodies_and_tropical_buckets_survive_a_slot_restart_and_reject_missing_markings()
    -> io::Result<()> {
        use rustcraft_survival::{
            fish::{Fish, Pattern, Tropical},
            life::{Body, Creature},
        };
        let root = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "Shoal".into(), 79)?;
        let path = slot.path.clone();
        let info = &mut slot.info;
        info.life
            .entity(info.player.feet, Body::Creature(Creature::TropicalFish), 2);
        let stored = Fish::Tropical(Tropical::new(Pattern::Betty, 15, 10).unwrap()).bucket(1);
        info.explorer.pack.items.belt[2] = stored;
        let expected = serde_json::to_value(&info.life)?;
        slot.save(&world)?;
        drop(slot);
        let (restored, _) = Slot::open(path.clone())?;
        assert_eq!(serde_json::to_value(&restored.info.life)?, expected);
        assert_eq!(restored.info.explorer.pack.items.belt[2], stored);
        drop(restored);
        let player = path.join("player.json");
        let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&player)?)?;
        data["slot"]["life"]
            .as_object_mut()
            .unwrap()
            .remove("swimmers");
        let raw = serde_json::to_vec(&data)?;
        fs::write(&player, &raw)?;
        assert!(Slot::open(path).is_err());
        assert_eq!(fs::read(player)?, raw);
        Ok(())
    }

    #[test]
    fn horse_body_traits_and_tinted_items_survive_reopening_and_refuse_incomplete_saves()
    -> io::Result<()> {
        use rustcraft_survival::{
            Stack,
            life::{Body, Creature},
        };
        let root = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "Pasture".into(), 529)?;
        let path = slot.path.clone();
        let info = &mut slot.info;
        info.life
            .entity(info.player.feet, Body::Creature(Creature::Horse), 28);
        let plate = Stack {
            meta: 0x67_12_06,
            ..Stack::one(512)
        };
        info.explorer.pack.items.belt[3] = Some(plate);
        let expected = serde_json::to_value(&info.life)?;
        slot.save(&world)?;
        drop(slot);
        let (restored, _) = Slot::open(path.clone())?;
        assert_eq!(serde_json::to_value(&restored.info.life)?, expected);
        assert_eq!(restored.info.explorer.pack.items.belt[3], Some(plate));
        drop(restored);
        let player = path.join("player.json");
        let mut incomplete: serde_json::Value = serde_json::from_slice(&fs::read(&player)?)?;
        incomplete["slot"]["life"]
            .as_object_mut()
            .unwrap()
            .remove("horses");
        let raw = serde_json::to_vec(&incomplete)?;
        fs::write(&player, &raw)?;
        assert!(Slot::open(path).is_err());
        assert_eq!(fs::read(player)?, raw);
        Ok(())
    }

    #[test]
    fn a_duplicate_manuscript_cannot_replace_the_last_good_slot() -> io::Result<()> {
        use rustcraft_survival::{
            Stack,
            life::{Aim, Command},
        };
        let root = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(root.path(), "Books".into(), 29)?;
        let path = slot.path.clone();
        let info = &mut slot.info;
        info.explorer.pack.items.belt[0] = Some(Stack::one(386));
        let aim = Aim {
            feet: info.player.feet,
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        let mut text = ['\0'; 32];
        text[0] = 'A';
        info.life.act(
            &mut world,
            &mut info.explorer,
            aim,
            false,
            Some(Command::WriteBook {
                slot: 0,
                expected: 0,
                revision: 0,
                page: 0,
                text,
            }),
        );
        let book = info.explorer.pack.items.belt[0].unwrap();
        assert_ne!(book.meta, 0);
        slot.save(&world)?;
        slot.info.explorer.pack.items.belt[1] = Some(book);
        let err = slot.save(&world).unwrap_err();
        assert_eq!(err.to_string(), "Invalid book custody");
        drop(slot);
        let (reopened, _) = Slot::open(path)?;
        assert_eq!(reopened.info.explorer.pack.items.belt[0], Some(book));
        assert_ne!(reopened.info.explorer.pack.items.belt[1], Some(book));
        Ok(())
    }

    #[test]
    fn guarded_material_cursor_is_returned_after_reopening() -> io::Result<()> {
        use rustcraft_survival::{Stack, life::Station};
        let root = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "Mason".into(), 529)?;
        let path = slot.path.clone();
        let stack = Stack {
            count: 6,
            ..Stack::one(149)
        };
        slot.info.explorer.station = Station::Pack;
        slot.info.explorer.pack.cursor = Some(stack);
        slot.info.explorer.pack.items.belt[2] = Some(stack);
        slot.save(&world)?;
        drop(slot);
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(path.join("player.json"))?)?;
        assert_eq!(
            raw["slot"]["explorer"]["pack"]["cursor"]["meta"]["material"],
            0
        );
        let (mut reopened, w) = Slot::open(path.clone())?;
        let info = &mut reopened.info;
        assert_eq!(info.explorer.pack.cursor, Some(stack));
        for _ in 0..2 {
            info.life.close(&mut info.explorer, info.player.feet);
        }
        reopened.save(&w)?;
        drop(reopened);
        let (saved, _) = Slot::open(path)?;
        assert_eq!(saved.info.explorer.pack.cursor, None);
        assert_eq!(
            saved.info.explorer.pack.items.belt[2],
            Some(Stack { count: 12, ..stack })
        );
        Ok(())
    }

    #[test]
    fn immediate_save_of_removed_storage_keeps_every_stack_on_disk() -> io::Result<()> {
        use rustcraft_survival::{
            Stack,
            life::{Aim, Body},
        };
        use rustcraft_voxel::Block;

        let root = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(root.path(), "Storage".into(), 33)?;
        let site = [15, 111, 15];
        let info = &mut slot.info;
        info.explorer.mode = Mode::Creative;
        info.life.change(&mut world, site, Block::Dispenser);
        for meta in 0..9 {
            for _ in 0..64 {
                assert!(
                    info.life
                        .machines
                        .load_dispenser(&mut world, site, 35, meta, 64)
                );
            }
        }
        let aim = Aim {
            feet: [15.5, 110., 18.5],
            slot: 0,
            hit: Some((site, [15, 111, 16])),
            direction: [0., 0., -1.],
            can_place: true,
        };
        let result = info
            .life
            .act(&mut world, &mut info.explorer, aim, true, None);
        assert_eq!(result.changed, Some(site));
        info.life.take_changes();
        let path = slot.path.clone();
        for _ in 0..2 {
            slot.save(&world)?;
            drop(slot);
            (slot, world) = Slot::open(path.clone())?;
            assert_eq!(world.get(15, 111, 15), Block::Air);
            let drops: Vec<_> = slot
                .info
                .life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) => Some(s),
                    _ => None,
                })
                .collect();
            assert_eq!(drops.len(), 9);
            for meta in 0..9 {
                assert!(drops.contains(&Stack {
                    id: 35,
                    meta,
                    count: 64
                }));
            }
        }
        Ok(())
    }

    #[test]
    fn renaming_respects_session_locks_and_preserves_checkpoint() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let (slot, mut world) = Slot::create(root.path(), "Hills".into(), 145)?;
        world.set(-10, 100, 5, rustcraft_voxel::Block::Log);
        slot.save(&world)?;
        let path = slot.path.clone();
        assert!(Slot::rename(&path, "Busy").is_err());
        drop(slot);
        assert!(Slot::rename(&path, "  ").is_err());
        Slot::rename(&path, "  Sunrise  ")?;
        let (saved_path, summary) = list(root.path())?.pop().unwrap();
        assert_eq!(saved_path, path);
        assert_eq!(summary.name, "Sunrise");
        let (slot, mut world) = Slot::open(path)?;
        assert_eq!(slot.info.name, "Sunrise");
        assert_eq!(world.get(-10, 100, 5), rustcraft_voxel::Block::Log);
        Ok(())
    }
    #[test]
    fn fallen_hardcore_world_remains_locked_after_restart_and_only_it_can_be_deleted()
    -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create_with_rules(
            &save_folder(dir.path(), None)?,
            "Hardcore".into(),
            19,
            Mode::Hardcore,
            false,
        )?;
        assert_eq!(world.generator(), rustcraft_voxel::Generator::WILDERNESS);
        assert_eq!(
            slot.info.life.rules.difficulty,
            rustcraft_survival::Difficulty::Hard
        );
        slot.info.explorer.journal.award(Goal::Pack);
        slot.save(&world)?;
        slot.mark_fallen()?;
        let path = slot.path.clone();
        drop(slot);
        let (slot, _) = Slot::open(path.clone())?;
        assert_eq!(slot.info.explorer.vitals.health, 0);
        assert!(slot.info.explorer.journal.has(Goal::Pack));
        let (other, _) = Slot::create(dir.path(), "Survival".into(), 12)?;
        assert!(other.mark_fallen().is_err());
        assert!(other.delete_fallen(&profile_folder(dir.path())).is_err());
        slot.delete_fallen(&profile_folder(dir.path()))?;
        assert!(!path.exists());
        assert!(other.path.exists());
        Ok(())
    }
    #[test]
    fn previous_named_fields_load_as_survival() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let (slot, _) = Slot::create(dir.path(), "Legacy".into(), 8)?;
        let path = slot.path.clone();
        drop(slot);
        let file = path.join("player.json");
        let mut json: serde_json::Value = serde_json::from_reader(File::open(&file)?)?;
        json = json["slot"].take(); // Historical private root, before the envelope.
        // Hosted rules and the cheats option both arrived after modes.
        json.as_object_mut().unwrap().remove("cheats");
        json["life"].as_object_mut().unwrap().remove("rules");
        let actor = json["explorer"].as_object_mut().unwrap();
        if let Some(gear) = actor
            .get_mut("gear")
            .and_then(serde_json::Value::as_object_mut)
        {
            gear.remove("lapis_required");
        }
        for name in ["mode", "journal", "flying", "rail_origin", "pig_peak"] {
            actor.remove(name);
        }
        serde_json::to_writer(File::create(&file)?, &json)?;
        let (slot, world) = Slot::open(path)?;
        assert_eq!(slot.info.explorer.mode, Mode::Survival);
        // The legacy root carried no home marker. Check the derived rule
        // before opening a station or simulating the first portal crossing.
        assert!(
            slot.info
                .explorer
                .journey
                .fields_rules(world.generator().nether())
        );
        assert!(slot.delete_fallen(&profile_folder(dir.path())).is_err());
        Ok(())
    }
}

pub struct Save {
    path: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    writer: Pending<()>,
    dimensions_valid: bool,
    info: Info,
    terrain: rustcraft_voxel::Snapshot,
    others: Vec<(Dimension, rustcraft_voxel::Snapshot)>,
}
impl Save {
    fn check_dimensions(&self) -> io::Result<()> {
        if !self.dimensions_valid {
            return Err(io::Error::other("Mismatched dimension in checkpoint"));
        }
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn write(mut self) -> io::Result<()> {
        self.commit()
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn commit(&mut self) -> io::Result<()> {
        self.commit_with(|| Ok(()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn commit_with(&mut self, mut before_write: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        self.check_dimensions()?;
        self.info.validate()?;
        self.writer.write(|_| {
            self.info
                .check_marker(self.path.join("fallen").try_exists()?)?;
            let index = self.path.join("player.json");
            let old = match fs::read(&index) {
                Ok(bytes) => shared::previous(&bytes)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            let info = &mut self.info;
            info.checkpoint = Some(!old.unwrap_or(true));
            before_write()?;
            let sum = self
                .terrain
                .save_checked(&self.path.join(terrain_file(info.checkpoint)))?;
            let mut layers = BTreeMap::from([(info.explorer.journey.dimension, sum)]);
            for (dim, terrain) in &self.others {
                before_write()?;
                let sum =
                    terrain.save_checked(&self.path.join(extra_file(info.checkpoint, *dim)))?;
                layers.insert(*dim, sum);
            }
            if info.sharing.is_some() {
                // Read the staged checksummed generation before moving the commit pointer.
                let active = World::load(&self.path.join(terrain_file(info.checkpoint)))?;
                if Dimension::of(&active) != info.explorer.journey.dimension
                    || info.other_life.len() != self.others.len()
                {
                    return Err(io::Error::other("Incomplete shared world checkpoint"));
                }
                for (dim, _) in &self.others {
                    let layer = World::load(&self.path.join(extra_file(info.checkpoint, *dim)))?;
                    if !info.other_life.contains_key(dim)
                        || layer.seed() != active.seed()
                        || Dimension::of(&layer) != *dim
                    {
                        return Err(io::Error::other("Inconsistent shared dimension"));
                    }
                }
            }
            before_write()?;
            shared::publish(
                &self.path,
                info,
                &rustcraft_survival::migration::Schema::current(layers)?,
            )
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_metadata(path: &Path, info: &impl Serialize) -> io::Result<()> {
    let mut f = NamedTempFile::new_in(path)?;
    let mut writer = io::BufWriter::new(&mut f);
    serde_json::to_writer(&mut writer, info).map_err(io::Error::other)?;
    writer.flush()?;
    drop(writer);
    f.as_file().sync_all()?;
    f.persist(path.join("player.json"))?;
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn extra_file(checkpoint: Option<bool>, dim: Dimension) -> String {
    format!("{}-{}", dim.file_prefix(), terrain_file(checkpoint))
}

#[cfg(test)]
mod dimension_tests {
    use super::*;
    use rustcraft_voxel::{Block, Generator};
    #[test]
    fn passage_return_to_a_saved_anchor_or_stay_home_if_it_is_missing() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        for available in [false, true] {
            let (mut slot, world) = Slot::create(dir.path(), format!("Anchor {available}"), 77)?;
            let path = slot.path.clone();
            let site = [512, 80, 0];
            slot.info.explorer.anchor = Some(site);
            if available {
                let mut nether = World::with_generator(world.seed(), world.generator().nether());
                nether.set(512, 80, 0, Block::RespawnAnchor1);
                nether.set(512, 79, -1, Block::Stone);
                nether.set(512, 80, -1, Block::Air);
                nether.set(512, 81, -1, Block::Air);
                slot.parked.insert(Dimension::Nether, nether);
                slot.info
                    .other_life
                    .insert(Dimension::Nether, Default::default());
            }
            slot.save(&world)?;
            drop(slot);
            let (mut slot, mut world) = Slot::open(path)?;
            let mut actor = slot.info.explorer.clone();
            let mut life = slot.info.life.clone();
            assert_eq!(actor.anchor, Some(site));
            let feet = slot.travel(
                &mut world,
                &mut life,
                &mut actor,
                Travel {
                    dest: Dimension::Nether,
                    from: [0, 90, 0],
                    return_home: true,
                },
            );
            if available {
                assert_eq!(feet, [512.5, 80., -0.5]);
                assert_eq!(world.get(512, 80, 0), Block::RespawnAnchor);
                assert_eq!(actor.journey.dimension, Dimension::Nether);
            } else {
                assert_eq!(feet, Player::at_spawn(&mut world).feet);
                assert_eq!(actor.anchor, None);
                assert_eq!(actor.journey.dimension, Dimension::Overworld);
            }
        }
        Ok(())
    }

    #[test]
    fn returning_from_a_saved_end_keeps_the_belt_and_avoids_a_blocked_spawn() -> io::Result<()> {
        use rustcraft_survival::{Stack, life::Life};
        let dir = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(dir.path(), "Return".into(), 77)?;
        let path = slot.path.clone();
        let origin = slot.info.player.feet;
        let [x, y, z] = origin.map(|v| v.floor() as i32);
        world.set(x, y, z, Block::Stone);
        world.set(x, y + 1, z, Block::Stone);
        let mut actor = slot.info.explorer.clone();
        let mut life = Life::default();
        actor.bed = Some([x, y + 1, z]);
        actor.pack.items.belt[4] = Some(Stack::one(264));
        actor.journey.dimension = Dimension::End;
        slot.info.player.feet = slot.travel(
            &mut world,
            &mut life,
            &mut actor,
            Travel {
                dest: Dimension::End,
                from: [0, 80, 0],
                return_home: false,
            },
        );
        slot.info.explorer = actor;
        slot.info.life = life;
        slot.save(&world)?;
        drop(slot);
        let (mut slot, mut world) = Slot::open(path)?;
        let mut actor = slot.info.explorer.clone();
        let mut life = slot.info.life.clone();
        actor.journey.dimension = Dimension::Overworld;
        let returned = slot.travel(
            &mut world,
            &mut life,
            &mut actor,
            Travel {
                dest: Dimension::Overworld,
                from: [0, 80, 0],
                return_home: true,
            },
        );
        assert_eq!(returned, Player::at_spawn(&mut world).feet);
        assert_ne!(returned, origin);
        assert_eq!(world.get(x, y, z), Block::Stone);
        assert_eq!(world.get(x, y + 1, z), Block::Stone);
        assert_eq!(actor.bed, None);
        assert_eq!(actor.pack.items.belt[4], Some(Stack::one(264)));
        Ok(())
    }

    #[test]
    fn frog_gate_round_trip_survives_both_checkpoints() -> io::Result<()> {
        use rustcraft_survival::life::{Body, Creature};
        use rustcraft_voxel::portals;
        let dir = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(dir.path(), "Frogs".into(), 10)?;
        slot.info
            .life
            .gates
            .push(portals::build_gate(&mut world, [-16, 99, 15]));
        slot.info.player.feet = [-15.5, 99., 15.5];
        slot.info
            .life
            .entity([-14.5, 99., 15.5], Body::Creature(Creature::Frog), 7);
        slot.info.life.entities[0].paint(2);
        for dest in [Dimension::Nether, Dimension::Overworld] {
            let source = Dimension::of(&world);
            let mut actor = slot.info.explorer.clone();
            let mut life = slot.info.life.clone();
            let feet = slot.info.player.feet;
            if source == Dimension::Nether {
                let mut outside = feet;
                outside[2] += 1.;
                for _ in 0..80 {
                    assert!(actor.journey.contact(&mut world, outside).is_none());
                }
            }
            let trip = (0..80)
                .find_map(|_| actor.journey.contact(&mut world, feet))
                .unwrap();
            assert_eq!(trip.dest, dest);
            slot.info.player.feet = slot.travel(&mut world, &mut life, &mut actor, trip);
            slot.info.explorer = actor;
            slot.info.life = life;
            slot.save(&world)?;
            let path = slot.path.clone();
            drop(slot);
            (slot, world) = Slot::open(path)?;
            assert_eq!(Dimension::of(&world), dest);
            assert!(slot.info.other_life[&source].entities.is_empty());
            let [frog] = &slot.info.life.entities[..] else {
                panic!("expected one frog")
            };
            assert!(matches!(frog.body, Body::Creature(Creature::Frog)));
            assert_eq!(
                (frog.at, frog.health, frog.form.coat()),
                (slot.info.player.feet, 7, 2)
            );
        }
        Ok(())
    }

    #[test]
    fn checkpoint_keeps_both_worlds_when_saving_inside_the_nether() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(dir.path(), "Gates".into(), 10)?;
        let path = slot.path.clone();
        let mut life = Default::default();
        let mut actor = rustcraft_survival::life::Explorer::default();
        world.set(-17, 90, 11, Block::DiamondOre);
        actor.journey.dimension = Dimension::Nether;
        slot.info.player.feet = slot.travel(
            &mut world,
            &mut life,
            &mut actor,
            Travel {
                dest: Dimension::Nether,
                from: [-17, 90, 11],
                return_home: false,
            },
        );
        world.set(1, 90, 1, Block::Bookshelf);
        slot.info.explorer = actor.clone();
        slot.info.life = life;
        slot.save(&world)?;
        drop(slot);
        let (mut slot, mut world) = Slot::open(path)?;
        assert_eq!(world.generator(), Generator::CURRENT.nether());
        assert_eq!(world.get(1, 90, 1), Block::Bookshelf);
        let mut actor = slot.info.explorer.clone();
        assert!(actor.journey.emerald_market(world.generator()));
        assert!(actor.journey.fields_rules(world.generator()));
        let mut life = slot.info.life.clone();
        slot.travel(
            &mut world,
            &mut life,
            &mut actor,
            Travel {
                dest: Dimension::Overworld,
                from: [0, 0, 0],
                return_home: true,
            },
        );
        assert_eq!(world.get(-17, 90, 11), Block::DiamondOre);
        assert!(actor.journey.emerald_market(world.generator()));
        assert!(actor.journey.fields_rules(world.generator()));
        assert!(actor.journey.fields_rules(world.generator().end()));
        Ok(())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod ride_tests;
