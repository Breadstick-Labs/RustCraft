//! Portable, path-free singleplayer saves. The payload is the browser record.
//! A versioned header and digest protect both metadata and terrain in transit.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use rustcraft_survival::migration::{Layers, Schema, Source};

const V1: &[u8] = b"RCWORLD\x01";
const HEADER: &[u8] = b"RCWORLD\x02";
const LIMIT: usize = 64 * 1024 * 1024;
const TOO_LARGE: &str = "World transfers are limited to 64 MiB.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    #[serde(
        default,
        deserialize_with = "rustcraft_survival::migration::schema",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) schema: Option<Schema>,
    pub(super) info: Info,
    terrain: String,
    #[serde(deserialize_with = "rustcraft_survival::migration::dimensions")]
    others: BTreeMap<Dimension, String>,
}

fn encode(
    dim: Dimension,
    snapshot: &rustcraft_voxel::Snapshot,
    layers: &mut Layers,
) -> io::Result<String> {
    let mut data = Vec::new();
    let sum = snapshot.write_checked(&mut data)?;
    if layers.insert(dim, sum).is_some() {
        return Err(io::Error::other("Duplicate terrain in checkpoint"));
    }
    Ok(STANDARD.encode(data))
}

fn decode(text: &str) -> io::Result<(World, [u8; 32])> {
    World::from_bytes_checked(&STANDARD.decode(text).map_err(io::Error::other)?)
}

pub(super) struct Prepared {
    pub(super) world: World,
    pub(super) parked: BTreeMap<Dimension, World>,
    pub(super) migrated: bool,
}

impl Record {
    pub(super) fn read(bytes: &[u8]) -> io::Result<Self> {
        #[derive(Deserialize)]
        struct Header {
            info: fields::Fields,
        }
        let record: Self = rustcraft_survival::migration::read_json(bytes)?;
        let header: Header = serde_json::from_slice(bytes)?;
        header
            .info
            .check(fields::Container::Portable, record.schema.is_some())?;
        Ok(record)
    }

    pub(super) fn capture(save: &Save) -> io::Result<Self> {
        save.check_dimensions()?;
        save.info.validate()?;
        let mut layers = Layers::new();
        let mut others = BTreeMap::new();
        for (dim, snapshot) in &save.others {
            others.insert(*dim, encode(*dim, snapshot, &mut layers)?);
        }
        let terrain = encode(
            save.info.explorer.journey.dimension,
            &save.terrain,
            &mut layers,
        )?;
        Ok(Self {
            schema: Some(Schema::current(layers)?),
            info: save.info.clone(),
            terrain,
            others,
        })
    }

    /// Validate in Rust, where every u64 is exact. Keep the original base64
    /// during conversion, including legacy widths and interleaved edits.
    pub(super) fn prepare(&mut self, origin: Source<'_>) -> io::Result<Prepared> {
        let (world, sum) = decode(&self.terrain)?;
        let mut layers = Layers::from([(self.info.explorer.journey.dimension, sum)]);
        let mut parked = BTreeMap::new();
        for (&dim, data) in &self.others {
            let (layer, sum) = decode(data)?;
            parked.insert(dim, layer);
            layers.insert(dim, sum);
        }
        let source = self.schema.as_ref().map_or(origin, Source::Versioned);
        let plan = Slot::prepare_checkpoint(&mut self.info, &world, &parked, source, layers)?;
        self.schema = Some(plan.schema);
        Ok(Prepared {
            world,
            parked,
            migrated: !plan.applied.is_empty(),
        })
    }

    pub(super) fn verified_json(&self) -> io::Result<String> {
        let data = serde_json::to_string(self)?;
        let mut round_trip = Self::read(data.as_bytes())?;
        if round_trip.prepare(Source::IndexedDb)?.migrated
            || serde_json::to_string(&round_trip)? != data
        {
            return Err(io::Error::other(
                "World changed during conversion. Keep the original archive.",
            ));
        }
        Ok(data)
    }

    fn archive(mut self) -> io::Result<Vec<u8>> {
        self.info.checkpoint = None;
        let mut bytes = HEADER.to_vec();
        serde_json::to_writer(&mut bytes, &self)?;
        seal(bytes)
    }

    pub(super) fn unpack(mut self) -> io::Result<(Info, World, BTreeMap<Dimension, World>)> {
        let prepared = self.prepare(Source::PortableV1)?;
        if prepared.migrated {
            self.verified_json()?;
        }
        Ok((self.info, prepared.world, prepared.parked))
    }
}

fn seal(mut bytes: Vec<u8>) -> io::Result<Vec<u8>> {
    if bytes.len() + 32 > LIMIT {
        return Err(io::Error::other(TOO_LARGE));
    }
    bytes.extend_from_slice(&Sha256::digest(&bytes));
    Ok(bytes)
}

/// A verified browser recovery can leave the browser in its original
/// format. Do not round a seed or run current serializers on old payloads.
#[cfg(any(test, target_arch = "wasm32"))]
pub(super) fn recovery_archive(data: &str, fallen: bool) -> io::Result<Vec<u8>> {
    let mut record = Record::read(data.as_bytes())?;
    let mut bytes = if record.schema.is_none() { V1 } else { HEADER }.to_vec();
    record.prepare(Source::IndexedDb)?;
    record.info.check_marker(fallen)?;
    if fallen {
        // Portable files have no localStorage marker. As with direct export,
        // carry death in the player's health without reviving the explorer.
        let mut document: serde_json::Value = serde_json::from_str(data)?;
        document["info"]["explorer"]["vitals"]["health"] = 0.into();
        serde_json::to_writer(&mut bytes, &document)?;
    } else {
        bytes.extend_from_slice(data.as_bytes());
    }
    seal(bytes)
}

fn archive(path: &Path) -> io::Result<Vec<u8>> {
    let (slot, world) = Slot::inspect(path.to_owned())?;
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
    if !(bytes.starts_with(HEADER) || bytes.starts_with(V1)) || bytes.len() < HEADER.len() + 32 {
        return Err(io::Error::other("Choose a supported .rcworld file."));
    }
    let (body, digest) = bytes.split_at(bytes.len() - 32);
    if &Sha256::digest(body)[..] != digest {
        return Err(io::Error::other("Damaged world file. Export a fresh copy."));
    }
    let record = Record::read(&body[HEADER.len()..])?;
    if bytes.starts_with(HEADER) != record.schema.is_some() {
        return Err(io::Error::other("World archive version markers disagree."));
    }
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
        session: Slot::lock(&path)?,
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
    let Some(file) = dialog().pick_file() else {
        return Ok(false);
    };
    import_file(&file, &save_folder(root, custom)?)?;
    Ok(true)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn import_file(file: &Path, folder: &Path) -> io::Result<()> {
    use std::io::Read;
    let mut bytes = Vec::new();
    File::open(file)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    import(folder, &bytes)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn export(path: &Path) -> io::Result<()> {
    let Some(file) = dialog().set_file_name("World.rcworld").save_file() else {
        return Ok(());
    };
    export_file(path, &file)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn export_file(path: &Path, file: &Path) -> io::Result<()> {
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(parent)?;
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
    download(&archive(path)?)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn download(bytes: &[u8]) -> io::Result<()> {
    download_world(bytes).map_err(|_| io::Error::other("Allow downloads and try again."))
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
    fn valid_digest_cannot_authorize_an_incomplete_profile_or_unknown_components() -> io::Result<()>
    {
        let tmp = tempfile::tempdir()?;
        let (slot, world) = Slot::create(tmp.path(), "Lake".into(), 77)?;
        let mut record = Record::capture(&slot.snapshot(&world))?;
        let destination = tempfile::tempdir()?;
        for header in [HEADER, V1] {
            if header == V1 {
                record.schema = None;
            }
            let valid = serde_json::to_value(&record)?;
            let duplicate = valid.to_string().replacen(
                r#""life":{"#,
                r#""life":{"names":{"1":"before","\u0031":"after"},"#,
                1,
            );
            assert!(duplicate.contains("before"));
            assert!(Record::read(duplicate.as_bytes()).is_err());
            let archive = seal([header, duplicate.as_bytes()].concat())?;
            assert!(import(destination.path(), &archive).is_err());
            assert_eq!(fs::read_dir(destination.path())?.count(), 0);
            for fault in ["explorer", "life", "mode", "unknown"] {
                let mut broken = valid.clone();
                let info = &mut broken["info"];
                match fault {
                    "unknown" => info["explorer"]["vitals"]["future"] = u64::MAX.into(),
                    "mode" => {
                        info["explorer"].as_object_mut().unwrap().remove("mode");
                    }
                    key => {
                        info.as_object_mut().unwrap().remove(key);
                    }
                }
                let data = serde_json::to_string(&broken)?;
                assert!(Record::read(data.as_bytes()).is_err(), "{fault}");
                let archive = seal([header, data.as_bytes()].concat())?;
                assert!(import(destination.path(), &archive).is_err());
                assert_eq!(fs::read_dir(destination.path())?.count(), 0);
            }
            assert!(recovery_archive(&serde_json::to_string(&valid)?, true).is_err());
        }
        Ok(())
    }

    #[test]
    fn version_three_browser_journal_upgrades_once_before_the_first_playable_tick() -> io::Result<()>
    {
        use rustcraft_survival::progress::Goal;
        let dir = tempfile::tempdir()?;
        let (slot, world) = Slot::create(dir.path(), "Journal".into(), 64)?;
        let mut old = serde_json::to_value(Record::capture(&slot.snapshot(&world))?)?;
        old["schema"]["data_version"] = 3.into();
        old["info"]["explorer"] = serde_json::from_str(include_str!(
            "../../../survival/src/migration/fixtures/journal-v3.json"
        ))?;
        for (i, id) in [264, 668, 669, 670, 671].into_iter().enumerate() {
            old["info"]["explorer"]["pack"]["items"]["bag"][i] =
                serde_json::json!({"id":id,"meta":0,"count":1});
        }
        let original = serde_json::to_vec(&old)?;
        let upgrade = || -> io::Result<String> {
            let mut record = Record::read(&original)?;
            assert!(record.prepare(Source::IndexedDb)?.migrated);
            assert_eq!(record.info.explorer.journal.bits(), 1);
            assert_eq!(record.info.explorer.gear.levels, 0);
            record.verified_json()
        };
        // Inspecting a world cannot tick the game, grant rewards or consume
        // the first-play recovery intended for an offline player.
        let mut data = upgrade()?;
        assert_eq!(data, upgrade()?);
        for _ in 0..3 {
            let mut record = Record::read(data.as_bytes())?;
            assert!(!record.prepare(Source::IndexedDb)?.migrated);
            let actor = &mut record.info.explorer;
            actor.recover_inventory_progress();
            assert!(actor.journal.has(Goal::Pack));
            assert!(actor.journal.has(Goal::Diamonds));
            assert!(actor.journal.has(Goal::NetheriteArmor));
            assert_eq!(actor.journal.ticks, 94);
            // 100 XP spans six levels (7 + 10 + 14 + 17 + 21 + 24).
            assert_eq!((actor.gear.levels, actor.gear.progress), (6, 7));
            data = record.verified_json()?;
        }
        assert_eq!(original, serde_json::to_vec(&old)?);
        Ok(())
    }

    #[test]
    fn browser_recovery_download_preserves_legacy_bytes_and_carries_hardcore_death()
    -> io::Result<()> {
        use rustcraft_survival::progress::Mode;
        let root = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(root.path(), "Camp".into(), u64::MAX - 13)?;
        slot.info.explorer.owner = u64::MAX - 16;
        slot.info.explorer.mode = Mode::Hardcore;
        let mut record = Record::capture(&slot.snapshot(&world))?;
        record.schema = None;
        let data = serde_json::to_string(&record)?;
        let archive = recovery_archive(&data, false)?;
        assert!(archive.starts_with(V1));
        assert_eq!(&archive[8..archive.len() - 32], data.as_bytes());
        let fallen = recovery_archive(&data, true)?;
        let folder = tempfile::tempdir()?;
        import(folder.path(), &fallen)?;
        let path = list_folder(folder.path())?.pop().unwrap().0;
        let (recovered, terrain) = Slot::open(path)?;
        assert_eq!(recovered.info.explorer.vitals.health, 0);
        assert_eq!(recovered.info.explorer.owner, u64::MAX - 16);
        assert_eq!(terrain.seed(), u64::MAX - 13);
        Ok(())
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
            writer: Slot::lock(root.path())?.reserve(),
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
    fn unversioned_browser_and_v1_portable_import_upgrade_without_rewriting_input() -> io::Result<()>
    {
        let root = tempfile::tempdir()?;
        let folder = profile_folder(root.path());
        let (mut slot, mut world) = Slot::create(root.path(), "Old".into(), u64::MAX - 33)?;
        slot.info.explorer.owner = u64::MAX - 17;
        slot.info.life.time = u64::MAX - 23000;
        world.set(-33, 101, 2, Block::cauldron(2));
        let mut record = Record::capture(&slot.snapshot(&world))?;
        record.schema = None;
        let original = serde_json::to_string(&record)?;
        let mut bytes = V1.to_vec();
        bytes.extend(original.as_bytes());
        bytes.extend_from_slice(&Sha256::digest(&bytes));
        let untouched = bytes.clone();
        let mut browser: Record = serde_json::from_str(&original)?;
        let checked = browser.prepare(Source::IndexedDb)?;
        assert!(checked.migrated);
        assert_eq!(checked.world.seed(), u64::MAX - 33);
        assert_eq!(browser.info.explorer.owner, u64::MAX - 17);
        let current = browser.verified_json()?;
        let mut reopened: Record = serde_json::from_str(&current)?;
        assert!(!reopened.prepare(Source::IndexedDb)?.migrated);
        assert_eq!(reopened.info.life.time, u64::MAX - 23000);
        drop(slot);
        import(&folder, &bytes)?;
        assert_eq!(bytes, untouched);
        let (path, _) = list_folder(&folder)?
            .into_iter()
            .find(|(_, s)| s.name == "Old (import 1)")
            .unwrap();
        let (copy, mut world) = Slot::open(path.clone())?;
        assert_eq!(world.get(-33, 101, 2), Block::cauldron(2));
        assert_eq!(copy.info.explorer.owner, u64::MAX - 17);
        drop(copy);
        let archive = archive(&path)?;
        assert!(archive.starts_with(HEADER));
        let record: Record = serde_json::from_slice(&archive[HEADER.len()..archive.len() - 32])?;
        let (info, world, _) = record.unpack()?;
        assert_eq!(
            (info.explorer.owner, world.seed()),
            (u64::MAX - 17, u64::MAX - 33)
        );
        // A valid digest cannot make mismatched archive and data versions valid.
        bytes[7] = 2;
        bytes.truncate(bytes.len() - 32);
        bytes.extend_from_slice(&Sha256::digest(&bytes));
        assert!(import(&folder, &bytes).is_err());
        assert_eq!(list_folder(&folder)?.len(), 2);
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
