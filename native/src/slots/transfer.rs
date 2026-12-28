//! Portable, path-free singleplayer saves. The payload is the browser record.
//! A versioned header and digest protect both metadata and terrain in transit.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

const HEADER: &[u8] = b"RCWORLD\x01";
const LIMIT: usize = 64 * 1024 * 1024;
const TOO_LARGE: &str = "World transfers are limited to 64 MiB.";

#[derive(Serialize, Deserialize)]
pub(super) struct Record {
    pub(super) info: Info,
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
    pub(super) fn capture(save: &Save) -> io::Result<Self> {
        save.check_dimensions()?;
        let mut others = BTreeMap::new();
        for (dim, snapshot) in &save.others {
            others.insert(*dim, encode(snapshot)?);
        }
        Ok(Self {
            info: save.info.clone(),
            terrain: encode(&save.terrain)?,
            others,
        })
    }

    fn archive(mut self) -> io::Result<Vec<u8>> {
        self.info.checkpoint = None;
        let mut bytes = HEADER.to_vec();
        serde_json::to_writer(&mut bytes, &self)?;
        if bytes.len() + 32 > LIMIT {
            return Err(io::Error::other(TOO_LARGE));
        }
        bytes.extend_from_slice(&Sha256::digest(&bytes));
        Ok(bytes)
    }

    pub(super) fn unpack(self) -> io::Result<(Info, World, BTreeMap<Dimension, World>)> {
        let mut info = self.info;
        if !info.player.valid() || info.name.trim().is_empty() {
            return Err(io::Error::other("Invalid player or world name."));
        }
        let mut parked = BTreeMap::new();
        for (dim, data) in self.others {
            parked.insert(dim, decode(&data)?);
        }
        let mut world = decode(&self.terrain)?;
        Slot::resume_dimensions(&mut info, &mut world, &mut parked)?;
        Ok((info, world, parked))
    }
}

fn archive(path: &Path) -> io::Result<Vec<u8>> {
    let (slot, world) = Slot::open(path.to_owned())?;
    #[cfg(not(target_arch = "wasm32"))]
    if slot.info.sharing.is_some() {
        return Err(io::Error::other(
            "Only singleplayer worlds can be exported. Shared worlds contain guest data.",
        ));
    }
    Record::capture(&slot.snapshot(&world))?.archive()
}

fn import(folder: &Path, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > LIMIT {
        return Err(io::Error::other(TOO_LARGE));
    }
    if !bytes.starts_with(HEADER) || bytes.len() < HEADER.len() + 32 {
        return Err(io::Error::other("Choose a supported .rcworld file."));
    }
    let (body, digest) = bytes.split_at(bytes.len() - 32);
    if &Sha256::digest(body)[..] != digest {
        return Err(io::Error::other("Damaged world file. Export a fresh copy."));
    }
    let record: Record = serde_json::from_slice(&body[HEADER.len()..])?;
    record.info.check_animals()?;
    let (mut info, world, parked) = record.unpack()?;
    #[cfg(not(target_arch = "wasm32"))]
    let existing = list_folder(folder)?;
    #[cfg(target_arch = "wasm32")]
    let existing = list(folder)?;
    let name = info.name.clone();
    let mut suffix = 1;
    while existing.iter().any(|(_, entry)| entry.name == info.name) {
        info.name = format!("{name} (import {suffix})");
        suffix += 1;
    }
    let path = folder.join(uuid::Uuid::new_v4().to_string());
    #[cfg(not(target_arch = "wasm32"))]
    fs::create_dir(&path)?;
    let slot = Slot {
        #[cfg(not(target_arch = "wasm32"))]
        _lock: Slot::lock(&path)?,
        path,
        info,
        parked,
    };
    // Desktop publishes player.json last. IndexedDB commits a single record.
    slot.save(&world)
}

#[cfg(not(target_arch = "wasm32"))]
fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("RustCraft world", &["rcworld"])
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn pick(root: &Path, custom: Option<&Path>) -> io::Result<bool> {
    use std::io::Read;
    let Some(file) = dialog().pick_file() else {
        return Ok(false);
    };
    let mut bytes = Vec::new();
    File::open(file)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    import(&save_folder(root, custom)?, &bytes)?;
    Ok(true)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn export(path: &Path) -> io::Result<()> {
    let Some(file) = dialog().set_file_name("World.rcworld").save_file() else {
        return Ok(());
    };
    let mut temp = NamedTempFile::new_in(file.parent().unwrap_or(Path::new(".")))?;
    temp.write_all(&archive(path)?)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(file).map_err(|e| {
        if e.error.kind() == io::ErrorKind::AlreadyExists {
            io::Error::other("Choose a new file name to keep the existing file.")
        } else {
            e.error
        }
    })?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(module = "/src/web/platform.js")]
extern "C" {
    fn choose_world(limit: usize);
    fn take_world_file() -> Option<Vec<u8>>;
    fn world_list_changed() -> bool;
    #[wasm_bindgen(catch)]
    fn download_world(bytes: &[u8]) -> Result<(), wasm_bindgen::JsValue>;
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn export(path: &Path) -> io::Result<()> {
    download_world(&archive(path)?).map_err(|_| io::Error::other("Allow downloads and try again."))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn poll(folder: &Path, clicked: bool) -> io::Result<bool> {
    if let Some(bytes) = take_world_file() {
        import(folder, &bytes)?;
    } else if clicked {
        choose_world(LIMIT);
    }
    Ok(world_list_changed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{
        Stack,
        life::{Aim, Command, Explorer, Life},
    };
    use rustcraft_voxel::Block;

    fn fill(world: &mut World, life: &mut Life) {
        let mut actor = Explorer::default();
        world.set(1, 111, 2, Block::Chest);
        world.set(1, 112, 2, Block::Air);
        let target = Aim {
            feet: [1., 111., 3.],
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some(([1, 111, 2], [1, 112, 2])),
            can_place: true,
        };
        life.act(world, &mut actor, target, false, Some(Command::Use));
        actor.pack.cursor = Some(Stack::one(264));
        life.act(
            world,
            &mut actor,
            target,
            false,
            Some(Command::Click(rustcraft_survival::Slot::Chest(0), false)),
        );
    }

    #[test]
    fn browser_record_and_desktop_preserve_independent_dimensions() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = profile_folder(root.path());
        let (mut source, mut world) = Slot::create(root.path(), "../Lake".into(), 22)?;
        let original = source.path.clone();
        let mut nether = World::with_generator(world.seed(), world.generator().nether());
        let mut other = Life::default();
        fill(&mut world, &mut source.info.life);
        fill(&mut nether, &mut other);
        world.set(-2, 115, 0, Block::Glass);
        nether.set(-2, 115, 0, Block::Bookshelf);
        source.parked.insert(Dimension::Nether, nether);
        source.info.other_life.insert(Dimension::Nether, other);
        source.info.explorer.pack.items.belt[0] = Some(Stack::one(267));
        source.save(&world)?;
        drop(source);

        let bytes = archive(&original)?;
        // Exercise browser decode, play, save and reopen before returning to desktop.
        let record: Record = serde_json::from_slice(&bytes[HEADER.len()..bytes.len() - 32])?;
        let (info, mut world, parked) = record.unpack()?;
        world.set(3, 120, 2, Block::Glass);
        let save = Save {
            info,
            dimensions_valid: true,
            path: PathBuf::new(),
            terrain: world.snapshot(),
            others: parked.iter().map(|(d, w)| (*d, w.snapshot())).collect(),
        };
        let browser: Record =
            serde_json::from_str(&serde_json::to_string(&Record::capture(&save)?)?)?;
        import(&folder, &browser.archive()?)?;
        let entries = list_folder(&folder)?;
        assert_eq!(entries.len(), 2);
        let (copy, _) = entries.into_iter().find(|(p, _)| *p != original).unwrap();
        let (mut slot, mut world) = Slot::open(copy.clone())?;
        assert_eq!(slot.info.name, "../Lake (import 1)");
        assert_eq!(slot.info.explorer.pack.items.belt[0], Some(Stack::one(267)));
        assert_eq!(world.seed(), 22);
        assert_eq!(world.get(-2, 115, 0), Block::Glass);
        assert_eq!(
            slot.parked
                .get_mut(&Dimension::Nether)
                .unwrap()
                .get(-2, 115, 0),
            Block::Bookshelf
        );
        for life in [&slot.info.life, &slot.info.other_life[&Dimension::Nether]] {
            assert_eq!(life.chest([1, 111, 2]).unwrap()[0], Some(Stack::one(264)));
        }
        slot.save(&world)?;
        drop(slot);
        assert_eq!(Slot::open(copy)?.1.get(3, 120, 2), Block::Glass);
        assert_ne!(Slot::open(original)?.1.get(3, 120, 2), Block::Glass);
        Ok(())
    }

    #[test]
    fn legacy_depths_are_visible_before_play_and_an_interrupted_upgrade_can_retry() -> io::Result<()>
    {
        use serde_json::json;
        let root = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(root.path(), "Falls".into(), 64)?;
        let path = slot.path.clone();
        let dim = Dimension::Nether;
        let mut nether = World::with_generator(world.seed(), world.generator().nether());
        let mut other = Life::default();
        let arm = [-1, -29, 0];
        let fall = [16, 55, 0];
        for (layer, life, p, level, due) in [
            (&mut world, &mut slot.info.life, arm, 6, 30),
            (&mut nether, &mut other, fall, 8, 10),
        ] {
            assert!(layer.set(p[0], p[1], p[2], Block::FlowingLava));
            let mut env = serde_json::to_value(&life.environment)?;
            env["flow"] = json!([[p, level]]);
            env["lava"] = json!([[due, p]]);
            life.environment = serde_json::from_value(env)?;
        }
        slot.parked.insert(dim, nether);
        slot.info.other_life.insert(dim, other);
        slot.save(&world)?;
        let raw = serde_json::to_vec(&Record::capture(&slot.snapshot(&world))?)?;
        drop(slot);

        let check =
            |info: &Info, w: &World, parked: &BTreeMap<Dimension, World>| -> io::Result<()> {
                assert_eq!(w.edited_block(arm), Some(Block::LavaFlow6));
                assert_eq!(parked[&dim].edited_block(fall), Some(Block::FallingLava));
                for (life, p, due) in [(&info.life, arm, 30), (&info.other_life[&dim], fall, 10)] {
                    let env = serde_json::to_value(&life.environment)?;
                    assert_eq!(env["lava"], json!([[due, p]]));
                    assert_eq!(env["flow"], json!([]));
                }
                Ok(())
            };
        let (info, w, parked) = serde_json::from_slice::<Record>(&raw)?.unpack()?;
        check(&info, &w, &parked)?;
        let original = fs::read(path.join("player.json"))?;
        let (slot, w) = Slot::open(path.clone())?;
        check(&slot.info, &w, &slot.parked)?;
        let mut writes = 0;
        let result = slot.snapshot(&w).commit_with(|| {
            writes += 1;
            if writes == 3 {
                return Err(io::Error::other("stop before publishing metadata"));
            }
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(writes, 3);
        drop(slot);
        assert_eq!(fs::read(path.join("player.json"))?, original);
        let (slot, w) = Slot::open(path.clone())?;
        check(&slot.info, &w, &slot.parked)?;
        slot.save(&w)?;
        drop(slot);
        let (slot, w) = Slot::open(path)?;
        check(&slot.info, &w, &slot.parked)
    }

    #[test]
    fn shared_slots_never_export_guest_records() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "Shared".into(), 11)?;
        slot.upgrade(&world, 123)?;
        let path = slot.path.clone();
        drop(slot);
        assert!(
            archive(&path)
                .unwrap_err()
                .to_string()
                .contains("guest data")
        );
        Ok(())
    }

    #[test]
    fn invalid_transfers_do_not_publish_a_world() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = profile_folder(root.path());
        let (slot, _) = Slot::create(root.path(), "First".into(), 77)?;
        let path = slot.path.clone();
        assert!(archive(&path).is_err());
        drop(slot);
        let mut bytes = archive(&path)?;
        assert!(import(&folder, &bytes[..10]).is_err());
        bytes[HEADER.len()] ^= 1;
        assert!(import(&folder, &bytes).is_err());
        bytes[HEADER.len()] ^= 1;
        bytes[HEADER.len() - 1] += 1;
        assert!(import(&folder, &bytes).is_err());
        assert_eq!(list_folder(&folder)?.len(), 1);
        assert_eq!(Slot::open(path)?.0.info.name, "First");
        Ok(())
    }
}
