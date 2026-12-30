//! Desktop recovery and maintenance. Play holds the session lock continuously
//! from reading the old root until the next autosave. No overlap with guests.
use super::*;
use anyhow::{Context, Result, ensure};
use rustcraft_net::recovery::{Format, Phase, Recovery};
use rustcraft_survival::migration::{Plan, Source};

struct Desktop;

impl Desktop {
    fn metadata(
        path: &Path,
        bytes: &[u8],
    ) -> io::Result<(Info, Option<rustcraft_survival::migration::Schema>)> {
        let (info, schema) = shared::read(bytes)?;
        let active = info.explorer.journey.dimension;
        rustcraft_net::recovery::check_legacy_layers(
            schema.as_ref(),
            active,
            &info.other_life,
            |dim| {
                if dim == active {
                    path.join(terrain_file(info.checkpoint))
                } else {
                    path.join(extra_file(info.checkpoint, dim))
                }
            },
        )?;
        info.check_marker(path.join("fallen").try_exists()?)?;
        Ok((info, schema))
    }
}

impl Format for Desktop {
    const ROOT: &'static str = "player.json";
    fn members(folder: &Path, root: &[u8]) -> Result<Vec<String>> {
        let (info, _) = Self::metadata(folder, root)?;
        let mut names = vec![terrain_file(info.checkpoint).to_owned()];
        for &dim in info.other_life.keys() {
            names.push(extra_file(info.checkpoint, dim));
        }
        if folder.join("fallen").try_exists()? {
            names.push("fallen".into());
        }
        Ok(names)
    }
    fn verify(folder: &Path, root: &[u8]) -> Result<()> {
        Opened::read(folder, root)?;
        Ok(())
    }
}

struct Opened {
    info: Info,
    world: World,
    parked: BTreeMap<Dimension, World>,
    plan: Plan,
}

impl Opened {
    fn read(path: &Path, bytes: &[u8]) -> io::Result<Self> {
        let (mut info, schema) = Desktop::metadata(path, bytes)?;
        let (world, sum) = World::load_checked(&path.join(terrain_file(info.checkpoint)))?;
        let mut layers = BTreeMap::from([(info.explorer.journey.dimension, sum)]);
        let mut parked = BTreeMap::new();
        for &dim in info.other_life.keys() {
            let file = path.join(extra_file(info.checkpoint, dim));
            let (layer, sum) = World::load_checked(&file).map_err(|e| {
                io::Error::new(
                    e.kind(),
                    format!("Cannot open the {dim:?} checkpoint. Restore a complete backup. {e}"),
                )
            })?;
            layers.insert(dim, sum);
            parked.insert(dim, layer);
        }
        let source = match &schema {
            Some(value) => Source::Versioned(value),
            None if info.sharing.is_some() => Source::SharedV1,
            None => Source::Private,
        };
        let plan = Slot::prepare_checkpoint(&mut info, &world, &parked, source, layers)?;
        Ok(Self {
            info,
            world,
            parked,
            plan,
        })
    }

    fn candidate(&self, path: &Path) -> Result<Vec<u8>> {
        let bytes = shared::encode(&self.info, &self.plan.schema)?;
        let test = Self::read(path, &bytes)?;
        ensure!(
            test.plan.applied.is_empty() && bytes == shared::encode(&test.info, &test.plan.schema)?,
            "World changed on readback. Keep the original and verify the checkpoint."
        );
        Ok(bytes)
    }

    fn recovery(&self, path: &Path, bytes: &[u8]) -> Result<(Recovery, PathBuf)> {
        let parent = path.parent().context("Missing worlds folder")?;
        let parent = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        let recovery = Recovery::capture::<Desktop>(path, bytes)?;
        // Outside the slot, so deleting a fallen world leaves recovery intact.
        let destination = recovery.destination(&parent.join("RustCraft Recovery"));
        Ok((recovery, destination))
    }

    fn publish(&self, path: &Path, bytes: &[u8], report: &mut impl FnMut(Phase)) -> Result<()> {
        if self.plan.applied.is_empty() {
            return Ok(());
        }
        let (recovery, destination) = self.recovery(path, bytes)?;
        let candidate = self.candidate(path)?;
        let parent = destination.parent().unwrap();
        fs::create_dir_all(parent)?;
        ensure!(
            parent.symlink_metadata()?.is_dir(),
            "Choose a regular folder for RustCraft Recovery."
        );
        #[cfg(unix)]
        File::open(parent.parent().unwrap())?.sync_all()?;
        recovery.publish_with::<Desktop>(path, &destination, &candidate, |phase| {
            report(phase);
            Ok(())
        })?;
        Ok(())
    }
}

impl Slot {
    pub fn open(path: PathBuf) -> io::Result<(Self, World)> {
        Self::load(path, true, |_| {})
    }

    pub(crate) fn open_with_progress(
        path: PathBuf,
        report: impl FnMut(Phase),
    ) -> io::Result<(Self, World)> {
        Self::load(path, true, report)
    }

    pub(super) fn inspect(path: PathBuf) -> io::Result<(Self, World)> {
        Self::load(path, false, |_| {})
    }

    fn load(path: PathBuf, play: bool, mut report: impl FnMut(Phase)) -> io::Result<(Self, World)> {
        if path.join("rustcraft-backup.json").try_exists()? {
            return Err(io::Error::other(
                "Restore this backup to a fresh world before playing.",
            ));
        }
        let session = Self::lock(&path)?;
        let bytes = fs::read(path.join(Desktop::ROOT))?;
        let opened = Opened::read(&path, &bytes)?;
        if play {
            opened
                .publish(&path, &bytes, &mut report)
                .map_err(|e| io::Error::other(format!("Could not upgrade world. {e:#}")))?;
        }
        let Opened {
            mut info,
            world,
            parked,
            ..
        } = opened;
        // The marker is a separate durable fact. Never rewrite the original
        // health or clear a fallen marker as a side effect of conversion.
        if info.explorer.mode == rustcraft_survival::progress::Mode::Hardcore
            && path.join("fallen").try_exists()?
        {
            info.explorer.vitals.health = 0;
        }
        Ok((
            Self {
                path,
                session,
                info,
                parked,
            },
            world,
        ))
    }

    /// Offline CLI command, including on machines without a graphics adapter.
    pub(crate) fn maintain(
        action: &str,
        path: &Path,
        destination: Option<&Path>,
    ) -> Result<String> {
        Self::maintain_with_progress(action, path, destination, |_| {})
    }

    pub(crate) fn maintain_with_progress(
        action: &str,
        path: &Path,
        destination: Option<&Path>,
        mut report: impl FnMut(Phase),
    ) -> Result<String> {
        if action == "export" {
            transfer::export_file(path, destination.context("Choose a new .rcworld file")?)?;
            return Ok("Exported a private world archive.".into());
        }
        if action == "import" {
            transfer::import_file(
                path,
                destination.context("Choose an existing worlds folder")?,
            )?;
            return Ok("Imported a new world without changing the original archive.".into());
        }
        if action == "restore" {
            let dest = destination.context("Choose a new destination folder")?;
            Recovery::restore::<Desktop>(path, dest)?;
            return Ok(format!(
                "Restored an independent copy to {}",
                dest.display()
            ));
        }
        ensure!(
            destination.is_none(),
            "Only restore, export and import take a destination"
        );
        if path.join("rustcraft-backup.json").try_exists()? {
            ensure!(
                action == "verify",
                "Restore a backup to a new folder before opening"
            );
            Recovery::verify_backup::<Desktop>(path)?;
            return Ok("Verified the original backup.".to_owned());
        }
        let write = action == "upgrade";
        let _lock = write.then(|| Self::lock(path)).transpose()?;
        let probe = (!write)
            .then(|| rustcraft_net::recovery::Inspection::begin(path.join("session.lock")))
            .transpose()?;
        let bytes = fs::read(path.join(Desktop::ROOT))?;
        let opened = Opened::read(path, &bytes)?;
        let (recovery, backup) = opened.recovery(path, &bytes)?;
        let mut message = format!(
            "{} dimension{}. {} migration step{}. {} bytes in the committed checkpoint.",
            opened.parked.len() + 1,
            if opened.parked.is_empty() { "" } else { "s" },
            opened.plan.applied.len(),
            if opened.plan.applied.len() == 1 {
                ""
            } else {
                "s"
            },
            recovery.bytes()
        );
        if !opened.plan.applied.is_empty() {
            message.push_str(&format!(
                " Reserve that space plus a new index. Available {} bytes. Recovery location {}.",
                fs2::available_space(path)?,
                backup.display()
            ));
        }
        match action {
            "inspect" | "verify" => {}
            "dry-run" => {
                let size = opened.candidate(path)?.len();
                message.push_str(&format!(
                    " Verified a {size}-byte candidate without writing."
                ));
            }
            "upgrade" => {
                opened.publish(path, &bytes, &mut report)?;
                let after = Opened::read(path, &fs::read(path.join(Desktop::ROOT))?)?;
                ensure!(
                    after.plan.applied.is_empty(),
                    "Could not verify the published world"
                );
                message.push_str(" Current and verified.");
            }
            _ => anyhow::bail!("Expected inspect, dry-run, upgrade, verify or restore"),
        }
        if let Some(probe) = probe {
            probe.finish()?;
        }
        Ok(message)
    }
}

impl Slot {
    pub(crate) fn backups(folder: &Path) -> io::Result<Vec<(PathBuf, String)>> {
        let root = folder.join("RustCraft Recovery");
        if !root.try_exists()? {
            return Ok(Vec::new());
        }
        if !root.symlink_metadata()?.is_dir() {
            return Err(io::Error::other("Recovery path is not a regular folder."));
        }
        let mut backups = Vec::new();
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir()
                || !entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("before-upgrade-")
            {
                continue;
            }
            let path = entry.path();
            let name = fs::read(path.join(Desktop::ROOT))
                .and_then(|bytes| shared::read(&bytes))
                .map(|(info, _)| {
                    format!(
                        "{}  ·  Day {}",
                        info.name,
                        info.life.world_time() / 24000 + 1
                    )
                })
                .unwrap_or_else(|_| "Unavailable backup".to_owned());
            backups.push((path, name));
        }
        backups.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        Ok(backups)
    }
}

#[cfg(test)]
mod refusal;

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{Stack, progress::Mode};
    use rustcraft_voxel::Block;

    #[test]
    fn pending_saves_keep_the_lock_and_cannot_undo_newer_play() -> Result<()> {
        let root = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "Lake".into(), 46)?;
        let path = slot.path.clone();
        let old = slot.snapshot(&world);
        slot.info.life.time = 4200;
        let latest = slot.snapshot(&world);
        drop(slot);
        assert!(Slot::open(path.clone()).is_err());
        latest.write()?;
        assert!(Slot::maintain("upgrade", &path, None).is_err());
        assert!(old.write().is_err());
        let (slot, _) = Slot::open(path)?;
        assert_eq!(slot.info.life.time, 4200);
        Ok(())
    }

    #[test]
    fn legacy_private_and_shared_roots_keep_parked_terrain_guests_and_marker() -> Result<()> {
        for checkpoint in [None, Some(true), Some(false)] {
            for share in [false, true] {
                let dir = tempfile::tempdir()?;
                let folder = profile_folder(dir.path());
                let (mut slot, mut home) =
                    Slot::create(dir.path(), "Long weekend".into(), u64::MAX - 9)?;
                let path = slot.path.clone();
                let seed = home.seed();
                let mut active = World::with_generator(seed, home.generator().end());
                active.set(-21, 96, 8, Block::Glass);
                home.set(-17, 45, 9, Block::Air);
                home.set(-17, 46, 9, Block::cake(3));
                let info = &mut slot.info;
                info.checkpoint = checkpoint;
                info.explorer.owner = 37;
                info.explorer.journey.dimension = Dimension::End;
                info.other_life
                    .insert(Dimension::Overworld, Default::default());
                info.explorer.pack.items.belt[4] = Some(Stack::one(264));
                info.life.time = 123456789;
                let mut sharing = shared::Sharing::new(23000);
                let id = sharing.host_id.clone();
                let original = if share {
                    let mut explorer = info.explorer.clone();
                    explorer.owner = 38;
                    explorer.journey.dimension = Dimension::Overworld;
                    explorer.pack.items.belt[4] = Some(Stack::one(17));
                    sharing.guests.records.push(rustcraft_net::Guest {
                        key: [6; 32],
                        player: info.player,
                        explorer,
                    });
                    sharing.guests.banned.insert([8; 32]);
                    serde_json::to_vec(
                        &serde_json::json!({"version":1,"slot":info,"sharing":sharing}),
                    )?
                } else {
                    info.explorer.mode = Mode::Hardcore;
                    fs::write(path.join("fallen"), b"")?;
                    serde_json::to_vec(&info)?
                };
                let terrain = terrain_file(checkpoint);
                let parked = extra_file(checkpoint, Dimension::Overworld);
                active.save(&path.join(terrain))?;
                home.save(&path.join(&parked))?;
                let initial = fs::read(path.join(terrain))?;
                let initial_parked = fs::read(path.join(&parked))?;
                let index = path.join(Desktop::ROOT);
                fs::write(&index, &original)?;
                drop(slot);
                for op in ["inspect", "dry-run", "verify"] {
                    Slot::maintain(op, &path, None)?;
                    assert_eq!(fs::read(&index)?, original);
                    assert!(Slot::backups(&folder)?.is_empty());
                }
                Slot::inspect(path.clone())?;
                assert!(Slot::backups(&folder)?.is_empty());
                let (slot, mut world) = Slot::open(path.clone())?;
                assert!(Slot::maintain("upgrade", &path, None).is_err());
                assert_eq!(world.seed(), seed);
                assert_eq!(world.get(-21, 96, 8), Block::Glass);
                assert_eq!(slot.info.life.time, 123456789);
                assert_eq!(slot.info.explorer.pack.items.belt[4], Some(Stack::one(264)));
                assert_eq!(slot.info.explorer.vitals.health == 0, !share);
                assert!(serde_json::from_slice::<Info>(&fs::read(&index)?).is_err());
                let stamp = index.metadata()?.modified()?;
                drop(slot);
                Slot::maintain("upgrade", &path, None)?;
                assert_eq!(index.metadata()?.modified()?, stamp);
                for _ in 0..2 {
                    let (mut slot, world) = Slot::open(path.clone())?;
                    let stored = slot.parked.get_mut(&Dimension::Overworld).unwrap();
                    assert_eq!(stored.edited_block([-17, 45, 9]), Some(Block::Air));
                    assert_eq!(stored.get(-17, 46, 9), Block::cake(3));
                    if share {
                        let record = slot.info.sharing.as_ref().unwrap();
                        assert_eq!(record.host_id, id);
                        assert_eq!(record.guests.tick, 23000);
                        assert_eq!(
                            record.guests.records[0].explorer.pack.items.belt[4],
                            Some(Stack::one(17))
                        );
                        assert!(record.guests.banned.contains(&[8; 32]));
                    }
                    slot.save(&world)?;
                }
                let backups = Slot::backups(&folder)?;
                assert_eq!(backups.len(), 1);
                let backup = &backups[0].0;
                let fresh = folder.join("restored");
                Slot::maintain("verify", backup, None)?;
                Slot::maintain("restore", backup, Some(&fresh))?;
                for action in ["inspect", "verify", "dry-run"] {
                    Slot::maintain(action, &fresh, None)?;
                    assert!(!fresh.join("session.lock").exists());
                }
                assert_eq!(fs::read(fresh.join(Desktop::ROOT))?, original);
                assert_eq!(fs::read(fresh.join(terrain))?, initial);
                assert_eq!(fs::read(fresh.join(parked))?, initial_parked);
                assert_eq!(fresh.join("fallen").is_file(), !share);
                let mut phases = Vec::new();
                let (restored, _) = Slot::open_with_progress(fresh.clone(), |p| phases.push(p))?;
                assert_eq!(restored.info.sharing.is_some(), share);
                assert_eq!(
                    phases,
                    [
                        Phase::Copy,
                        Phase::Recovered,
                        Phase::Staged,
                        Phase::Ready,
                        Phase::Published
                    ]
                );
                drop(restored);
                phases.clear();
                Slot::open_with_progress(fresh, |p| phases.push(p))?;
                assert!(phases.is_empty());
            }
        }
        Ok(())
    }

    #[test]
    fn metadata_tools_cannot_reinterpret_a_future_or_damaged_envelope() -> Result<()> {
        let root = tempfile::tempdir()?;
        let (slot, _) = Slot::create(root.path(), "Campsite".into(), 5)?;
        let path = slot.path.clone();
        drop(slot);
        let index = path.join(Desktop::ROOT);
        let original: serde_json::Value = serde_json::from_slice(&fs::read(&index)?)?;
        for (pointer, value) in [
            ("/version", serde_json::Value::Null),
            ("/version", 999.into()),
            ("/schema/data_version", 999.into()),
            ("/schema", serde_json::Value::Null),
        ] {
            let mut broken = original.clone();
            *broken.pointer_mut(pointer).unwrap() = value;
            let bytes = serde_json::to_vec(&broken)?;
            fs::write(&index, &bytes)?;
            assert_eq!(list(root.path())?.len(), 1);
            assert!(Slot::open(path.clone()).is_err());
            assert!(Slot::rename(&path, "Attempt").is_err());
            assert_eq!(fs::read(&index)?, bytes);
        }
        Ok(())
    }
}
