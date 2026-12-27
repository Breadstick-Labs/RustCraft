//! Native worlds are directories. A display name never becomes part of a path.
use super::*;
use std::ffi::OsStr;

pub fn save_folder(root: &Path, custom: Option<&Path>) -> io::Result<PathBuf> {
    if let Some(path) = custom {
        // Do not recreate a missing mount point on the startup drive.
        if !path.is_dir() {
            return Err(io::Error::other(
                "Save folder unavailable. Browse for another folder or use Profile.",
            ));
        }
        if path.join("player.json").try_exists()? {
            return Err(io::Error::other(
                "Choose a folder containing world folders.",
            ));
        }
        Ok(path.to_owned())
    } else {
        let folder = profile_folder(root);
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }
}

pub(super) fn world_file(name: &OsStr) -> bool {
    matches!(
        name.to_str(),
        Some("player.json" | "fallen" | "session.lock")
    ) || [None, Some(true), Some(false)]
        .into_iter()
        .any(|checkpoint| {
            name == terrain_file(checkpoint)
                || [Dimension::Overworld, Dimension::Nether, Dimension::End]
                    .into_iter()
                    .any(|dim| name == OsStr::new(&extra_file(checkpoint, dim)))
        })
}

#[derive(Debug)]
pub struct CopyPlan {
    path: PathBuf,
    name: String,
    existing: Option<WorldSummary>,
}

impl CopyPlan {
    pub fn replacement(&self) -> Option<(&Path, &WorldSummary)> {
        self.existing
            .as_ref()
            .map(|summary| (self.path.as_path(), summary))
    }
}

impl Slot {
    pub fn plan_copy(&self, folder: &Path, name: &str) -> io::Result<CopyPlan> {
        let name = name.trim();
        if name.is_empty() {
            return Err(io::Error::other("Enter a world name."));
        }
        let mut matches = list_folder(folder)?
            .into_iter()
            .filter(|(_, info)| info.name == name);
        let (path, existing) = if let Some((path, summary)) = matches.next() {
            if matches.next().is_some() {
                return Err(io::Error::other(
                    "Several worlds have that name. Choose a different name.",
                ));
            }
            let destination = path.canonicalize()?;
            if self
                .path
                .canonicalize()
                .is_ok_and(|source| source == destination)
            {
                return Err(io::Error::other(
                    "Choose another name or folder to keep the original.",
                ));
            }
            (path, Some(summary))
        } else {
            (folder.join(uuid::Uuid::new_v4().to_string()), None)
        };
        Ok(CopyPlan {
            path,
            name: name.to_owned(),
            existing,
        })
    }

    /// The UI retains replacement plans until explicitly confirmed. Acquire the
    /// new lock before releasing the old one and publish player.json last.
    pub fn save_as(&mut self, world: &World, plan: CopyPlan) -> io::Result<()> {
        let CopyPlan {
            path,
            name,
            existing,
        } = plan;
        let lock = if let Some(expected) = existing {
            if path.is_symlink() || path.join("fallen").try_exists()? {
                return Err(io::Error::other("Cannot replace a linked or fallen world."));
            }
            let (target, _) = Self::inspect(path.clone())?;
            let modified = path.join("player.json").metadata()?.modified().ok();
            if target.info.name != name || modified != expected.modified {
                return Err(io::Error::other(
                    "The destination changed. Check the world and try again.",
                ));
            }
            target.session
        } else {
            fs::create_dir(&path)?;
            Self::lock(&path)?
        };
        let mut copy = self.snapshot(world);
        copy.info.name = name;
        if let Some(sharing) = &mut copy.info.sharing {
            sharing.host_id = uuid::Uuid::new_v4().to_string();
        }
        copy.path = path;
        copy.writer = lock.reserve();
        copy.commit()?;
        self.path = copy.path;
        self.info.name = copy.info.name;
        self.info.sharing = copy.info.sharing;
        self.session = lock;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::progress::Mode;
    use rustcraft_voxel::Block;

    #[test]
    fn copying_switches_future_saves_and_preserves_the_original() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let external = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(root.path(), "First".into(), 64)?;
        let original = slot.path.clone();
        assert!(
            slot.plan_copy(&profile_folder(root.path()), "First")
                .is_err()
        );
        world.set(-17, 100, 3, Block::Glass);
        let mut life = Default::default();
        let mut actor = rustcraft_survival::life::Explorer::default();
        actor.journey.dimension = Dimension::Nether;
        slot.info.player.feet = slot.travel(
            &mut world,
            &mut life,
            &mut actor,
            Travel {
                dest: Dimension::Nether,
                from: [0, 80, 0],
                return_home: false,
            },
        );
        slot.info.explorer = actor;
        slot.info.life = life;
        let plan = slot.plan_copy(external.path(), "  Second / 二  ")?;
        assert!(plan.replacement().is_none());
        slot.save_as(&world, plan)?;
        assert_eq!(slot.path.parent(), Some(external.path()));
        assert!(Slot::open(slot.path.clone()).is_err());
        let (old, _) = Slot::open(original)?;
        assert_eq!(old.info.name, "First");
        assert!(old.parked.is_empty());
        world.set(5, 95, 3, Block::Bookshelf);
        slot.save(&world)?;
        drop(slot);
        let (path, summary) = list_folder(external.path())?.pop().unwrap();
        assert_eq!(summary.name, "Second / 二");
        let (mut copy, mut world) = Slot::open(path)?;
        assert_eq!(world.get(5, 95, 3), Block::Bookshelf);
        assert_eq!(
            copy.parked
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .get(-17, 100, 3),
            Block::Glass
        );
        Ok(())
    }

    #[test]
    fn replacement_requires_a_stable_unlocked_destination() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let external = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "First".into(), 64)?;
        let original = slot.path.clone();
        let folder = profile_folder(external.path());
        let (target, _) = Slot::create(external.path(), "Second".into(), 80)?;
        let path = target.path.clone();
        let before = fs::read(path.join("player.json"))?;
        let plan = slot.plan_copy(&folder, "Second")?;
        assert_eq!(plan.replacement().unwrap().0, path);
        assert_eq!(before, fs::read(path.join("player.json"))?);
        assert!(slot.save_as(&world, plan).is_err());
        assert_eq!(before, fs::read(path.join("player.json"))?);
        drop(target);

        let plan = slot.plan_copy(&folder, "Second")?;
        Slot::rename(&path, "Renamed")?;
        assert!(slot.save_as(&world, plan).is_err());
        assert_eq!(slot.path, original);
        assert_eq!(Slot::open(path.clone())?.1.seed(), 80);
        let plan = slot.plan_copy(&folder, "Renamed")?;
        assert!(plan.replacement().is_some());
        slot.save_as(&world, plan)?;
        assert_eq!(slot.path, path);
        drop(slot);
        assert_eq!(list_folder(&folder)?.len(), 1);
        assert_eq!(Slot::open(path)?.1.seed(), 64);
        Ok(())
    }

    #[test]
    fn missing_drives_and_name_collisions_do_not_redirect_a_save() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "First".into(), 64)?;
        let original = slot.path.clone();
        let drive = root.path().join("drive");
        fs::create_dir(&drive)?;
        let plan = slot.plan_copy(&drive, "Copy")?;
        fs::remove_dir(&drive)?;
        assert!(slot.save_as(&world, plan).is_err());
        assert!(save_folder(root.path(), Some(&drive)).is_err());
        assert!(list_folder(&drive).is_err());
        assert!(!drive.exists());
        assert_eq!(slot.path, original);
        slot.save(&world)?;
        assert!(Slot::open(original).is_err());

        let folder = profile_folder(root.path());
        for _ in 0..2 {
            Slot::create(root.path(), "Duplicate".into(), 22)?;
        }
        assert!(slot.plan_copy(&folder, "Duplicate").is_err());
        assert!(slot.plan_copy(&folder, " ").is_err());
        assert_eq!(list(root.path())?.len(), 3);
        Ok(())
    }

    #[test]
    fn external_hardcore_deletion_never_removes_unrelated_files() -> io::Result<()> {
        let external = tempfile::tempdir()?;
        let folder = external.path();
        let (slot, _) =
            Slot::create_with_rules(folder, "Only life".into(), 8, Mode::Hardcore, true)?;
        slot.mark_fallen()?;
        let other = slot.path.join("notes.txt");
        fs::write(&other, "keep")?;
        assert!(slot.delete_fallen(folder).is_err());
        assert!(slot.path.join("player.json").exists());
        assert_eq!(fs::read_to_string(&other)?, "keep");
        fs::remove_file(other)?;
        slot.delete_fallen(folder)?;
        assert!(!slot.path.exists());
        Ok(())
    }
}
