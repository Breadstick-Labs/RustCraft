//! Native-only upgrade. The legacy decoder requires top-level name and
//! player fields. Nest them so it cannot silently discard the guest roster.
use super::*;
use rustcraft_net::Guests;
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Sharing {
    pub host_id: String,
    pub guests: Guests,
}

use rustcraft_survival::migration::{ProfileFields, Schema, read_json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SharedV1 {
    version: u32,
    slot: Info,
    sharing: Sharing,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<I = Info, S = Option<Sharing>, D = Schema> {
    version: u32,
    schema: D,
    slot: I,
    sharing: S,
}

#[derive(Deserialize)]
struct Header {
    #[serde(default, deserialize_with = "version")]
    version: Option<u32>,
    slot: Option<fields::Fields>,
    #[serde(default, deserialize_with = "roster")]
    sharing: Option<Option<Roster>>,
}

#[derive(Deserialize)]
struct Roster {
    guests: Members,
}

#[derive(Deserialize)]
struct Members {
    records: Vec<Member>,
}

#[derive(Deserialize)]
struct Member {
    explorer: ProfileFields,
}

fn roster<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Roster>>, D::Error> {
    Option::deserialize(d).map(Some)
}

// Explicit null is corruption. Only a genuinely absent marker is legacy.
fn version<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(d).map(Some)
}

fn header(bytes: &[u8]) -> io::Result<Header> {
    let header = serde_json::from_slice::<Header>(bytes)?;
    if !matches!(header.version, None | Some(1 | 2)) {
        return Err(io::Error::other(
            "Unsupported world version. Use a matching game build.",
        ));
    }
    if let Some(version) = header.version {
        let missing =
            || io::Error::other("Missing slot or sharing record. Restore a complete backup.");
        header
            .slot
            .as_ref()
            .ok_or_else(missing)?
            .check(fields::Container::Shared, version == 2)?;
        if let Some(sharing) = header.sharing.as_ref().ok_or_else(missing)? {
            for guest in &sharing.guests.records {
                guest.explorer.check(true, true)?;
                guest.explorer.require_ender()?;
            }
        }
    } else {
        serde_json::from_slice::<fields::Fields>(bytes)?
            .check(fields::Container::Private, false)?;
    }
    Ok(header)
}

impl Sharing {
    pub(super) fn new(tick: u64) -> Self {
        Self {
            host_id: Uuid::new_v4().to_string(),
            guests: Guests {
                tick,
                ..Default::default()
            },
        }
    }

    pub(super) fn validate(&self, info: &Info) -> io::Result<()> {
        if Uuid::parse_str(&self.host_id)
            .map(|id| id.to_string())
            .ok()
            .as_ref()
            != Some(&self.host_id)
        {
            return Err(io::Error::other("Invalid host identity"));
        }
        self.guests
            .validate(&info.explorer)
            .map_err(io::Error::other)?;
        for guest in &self.guests.records {
            let dim = guest.explorer.journey.dimension;
            if dim != info.explorer.journey.dimension && !info.other_life.contains_key(&dim) {
                return Err(io::Error::other("Missing guest dimension"));
            }
        }
        Ok(())
    }
}

pub(super) fn read(bytes: &[u8]) -> io::Result<(Info, Option<Schema>)> {
    let (mut slot, sharing, schema) = match header(bytes)?.version {
        None => (read_json::<Info>(bytes)?, None, None),
        Some(1) => {
            let old: SharedV1 = read_json(bytes)?;
            debug_assert_eq!(old.version, 1);
            (old.slot, Some(old.sharing), None)
        }
        Some(2) => {
            let current: Envelope = read_json(bytes)?;
            current.schema.validate()?;
            (current.slot, current.sharing, Some(current.schema))
        }
        _ => unreachable!(),
    };
    if let Some(sharing) = sharing {
        sharing.validate(&slot)?;
        slot.sharing = Some(Box::new(sharing));
    }
    Ok((slot, schema))
}

#[cfg(test)]
pub(super) fn decode(mut reader: impl io::Read) -> io::Result<Info> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    Ok(read(&bytes)?.0)
}

pub(super) fn previous(bytes: &[u8]) -> io::Result<Option<bool>> {
    let (info, schema) = read(bytes)?;
    if schema.as_ref().map(|s| s.data_version) != Some(rustcraft_survival::migration::CURRENT) {
        return Err(io::Error::other(
            "Open this older world first to create its recovery copy.",
        ));
    }
    Ok(info.checkpoint)
}

fn envelope<'a>(
    info: &'a Info,
    schema: &'a Schema,
) -> io::Result<Envelope<&'a Info, Option<&'a Sharing>, &'a Schema>> {
    if let Some(sharing) = info.sharing.as_deref() {
        sharing.validate(info)?;
    }
    Ok(Envelope {
        version: 2,
        slot: info,
        sharing: info.sharing.as_deref(),
        schema,
    })
}

pub(super) fn encode(info: &Info, schema: &Schema) -> io::Result<Vec<u8>> {
    Ok(serde_json::to_vec(&envelope(info, schema)?)?)
}

pub(super) fn publish(path: &Path, info: &Info, schema: &Schema) -> io::Result<()> {
    write_metadata(path, &envelope(info, schema)?)
}

pub(super) fn rename(path: &Path, name: &str) -> io::Result<()> {
    let bytes = fs::read(path.join("player.json"))?;
    read(&bytes)?;
    let mut raw: serde_json::Value = serde_json::from_slice(&bytes)?;
    let slot = if header(&bytes)?.version.is_some() {
        &mut raw["slot"]
    } else {
        &mut raw
    };
    slot["name"] = name.into();
    write_metadata(path, &raw)
}

impl Slot {
    // Caller holds the only lock and has drained any pending save. Publish
    // an independently openable private copy in the same worlds folder.
    pub(crate) fn upgrade(&mut self, world: &World, tick: u64) -> io::Result<()> {
        self.upgrade_with(world, tick, |backup| backup.commit())
    }
    fn upgrade_with(
        &mut self,
        world: &World,
        tick: u64,
        write_backup: impl FnOnce(&mut Save) -> io::Result<()>,
    ) -> io::Result<()> {
        if self.info.sharing.is_some() {
            return Ok(());
        }
        let sharing = Sharing::new(tick);
        sharing.validate(&self.info)?;
        self.save(world)?;
        let folder = self
            .path
            .parent()
            .ok_or_else(|| io::Error::other("Missing world folder"))?;
        let stage = tempfile::tempdir_in(&self.path)?;
        let mut backup = self.snapshot(world);
        backup.path = stage.path().to_owned();
        backup.info.name = format!("{} (before sharing)", self.info.name);
        write_backup(&mut backup)?;
        {
            let (verified, active) = Slot::open(backup.path.clone())?;
            if verified.info.sharing.is_some()
                || verified.parked.len() != self.parked.len()
                || active.seed() != world.seed()
                || active.generator() != world.generator()
                || verified.info.explorer.owner != self.info.explorer.owner
            {
                return Err(io::Error::other("Could not verify pre-share backup"));
            }
            for (&dim, other) in &self.parked {
                if !verified
                    .parked
                    .get(&dim)
                    .is_some_and(|w| w.seed() == other.seed() && w.generator() == other.generator())
                {
                    return Err(io::Error::other("Could not verify backup dimension"));
                }
            }
        }
        fs::rename(stage.path(), folder.join(Uuid::new_v4().to_string()))?;
        let mut upgraded = self.snapshot(world);
        upgraded.info.sharing = Some(Box::new(sharing));
        upgraded.commit()?;
        self.info.sharing = upgraded.info.sharing;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_net::Guest;
    use rustcraft_survival::Stack;
    use rustcraft_voxel::Block;

    fn legacy_slot(root: &Path) -> io::Result<(Slot, World)> {
        let (mut slot, mut world) = Slot::create(root, "Home".into(), 74)?;
        slot.info.explorer.owner = 37;
        slot.info.explorer.pack.items.belt[5] = Some(Stack::one(264));
        world.set(-17, 91, 0, Block::Stone);
        for dim in [Dimension::Nether, Dimension::End] {
            let mut w = World::with_generator(world.seed(), dim.generator_for(world.generator()));
            w.set(-17, 91, 0, Block::Glass);
            slot.parked.insert(dim, w);
            slot.info.other_life.insert(dim, Default::default());
        }
        slot.save(&world)?;
        Ok((slot, world))
    }

    #[test]
    fn mismatched_layer_never_replaces_a_readable_checkpoint() -> io::Result<()> {
        use rustcraft_voxel::Generator;
        let dir = tempfile::tempdir()?;
        for shared in [true, false] {
            let (mut slot, mut world) = legacy_slot(dir.path())?;
            if shared {
                slot.upgrade(&world, 162)?;
            }
            let path = slot.path.clone();
            let index = path.join("player.json");
            let committed = fs::read(&index)?;
            world.set(-17, 91, 0, Block::Glass);
            for (dim, wrong) in [
                (Dimension::Nether, Generator::NetherOresWilderness),
                (Dimension::End, Generator::TallEnd),
                (Dimension::Nether, Generator::NetherOres),
                (Dimension::Nether, Generator::RegionalNetherWilderness),
                (Dimension::End, Generator::FurnishedEnd),
                (Dimension::End, Generator::RegionalEndWilderness),
            ] {
                let original = slot
                    .parked
                    .insert(dim, World::with_generator(world.seed(), wrong))
                    .unwrap();
                let error = slot.save(&world).unwrap_err();
                assert!(error.to_string().contains("checkpoint"));
                assert_eq!(fs::read(&index)?, committed);
                slot.parked.insert(dim, original);
            }
            drop(slot);
            let (restored, mut active) = Slot::open(path)?;
            assert_eq!(active.get(-17, 91, 0), Block::Stone);
            assert_eq!(restored.parked.len(), 2);
            assert_eq!(restored.info.sharing.is_some(), shared);
        }
        Ok(())
    }

    #[test]
    fn private_and_shared_slots_refuse_swapped_same_seed_profiles() -> io::Result<()> {
        use rustcraft_voxel::Generator;
        let dir = tempfile::tempdir()?;
        for shared in [false, true] {
            let (mut slot, world) = legacy_slot(dir.path())?;
            if shared {
                slot.upgrade(&world, 162)?;
            }
            let path = slot.path.clone();
            drop(slot);
            let index = fs::read(path.join("player.json"))?;
            let checkpoint = decode(&index[..])?.checkpoint;
            for (dim, wrong) in [
                (Dimension::Nether, Generator::NetherOresWilderness),
                (Dimension::End, Generator::TallEnd),
                (Dimension::Nether, Generator::NetherOres),
                (Dimension::Nether, Generator::RegionalNetherWilderness),
                (Dimension::End, Generator::FurnishedEnd),
                (Dimension::End, Generator::RegionalEndWilderness),
            ] {
                let file = path.join(extra_file(checkpoint, dim));
                let saved = fs::read(&file)?;
                World::with_generator(world.seed(), wrong).save(&file)?;
                let error = Slot::open(path.clone()).err().unwrap();
                assert!(error.to_string().contains("checkpoint"));
                assert_eq!(fs::read(path.join("player.json"))?, index);
                assert_eq!(World::load(&file)?.generator(), wrong);
                fs::write(&file, saved)?;
                let (restored, _) = Slot::open(path.clone())?;
                assert_eq!(
                    restored.parked[&dim].generator(),
                    dim.generator_for(world.generator())
                );
            }
        }
        Ok(())
    }

    #[test]
    fn upgrade_round_trips_three_layers_guests_bans_and_separate_private_backup() -> io::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let (mut slot, world) = legacy_slot(dir.path())?;
        let source = slot.path.clone();
        let index = source.join("player.json");
        let old = fs::read(&index)?;
        assert!(read(&old)?.0.sharing.is_none());
        assert_eq!(header(&old)?.version, Some(2));
        slot.upgrade(&world, 162)?;
        assert!(Slot::open(source.clone()).is_err());
        let mut explorer = slot.info.explorer.clone();
        explorer.owner = 38;
        explorer.journey.dimension = Dimension::End;
        explorer.pack.items.belt[5] = Some(Stack::one(17));
        let shared = slot.info.sharing.as_mut().unwrap();
        shared.guests.records.push(Guest {
            key: [4; 32],
            player: slot.info.player,
            explorer,
        });
        shared.guests.banned.insert([8; 32]);
        let original_id = shared.host_id.clone();
        slot.save(&world)?;
        drop(slot);
        let upgraded = fs::read(&index)?;
        assert!(serde_json::from_slice::<Info>(&upgraded).is_err());
        assert_eq!(header(&upgraded)?.version, Some(2));
        Slot::rename(&source, "Renamed")?;
        let entries = list(dir.path())?;
        assert_eq!(entries.len(), 2);
        let backup = entries
            .iter()
            .find(|(_, i)| i.name == "Home (before sharing)")
            .unwrap();
        let (mut before, mut active) = Slot::open(backup.0.clone())?;
        assert!(before.info.sharing.is_none());
        assert_eq!(before.info.explorer.owner, 37);
        assert_eq!(
            before.info.explorer.pack.items.belt[5],
            Some(Stack::one(264))
        );
        assert_eq!(active.get(-17, 91, 0), Block::Stone);
        assert_eq!(before.parked.len(), 2);
        for other in before.parked.values_mut() {
            assert_eq!(other.get(-17, 91, 0), Block::Glass);
        }
        let (mut reopened, world) = Slot::open(source.clone())?;
        assert_eq!(reopened.info.name, "Renamed");
        let plan = reopened.plan_copy(&profile_folder(dir.path()), "Copy")?;
        reopened.save_as(&world, plan)?;
        let path = reopened.path.clone();
        drop(reopened);
        let (copy, _) = Slot::open(path)?;
        let copied = copy.info.sharing.unwrap();
        assert_ne!(original_id, copied.host_id);
        assert!(copied.guests.banned.contains(&[8; 32]));
        assert_eq!(copied.guests.tick, 162);
        let guest = &copied.guests.records[0];
        assert_eq!((guest.key, guest.explorer.owner), ([4; 32], 38));
        assert_eq!(guest.explorer.pack.items.belt[5], Some(Stack::one(17)));
        let (original, _) = Slot::open(source)?;
        assert_eq!(original.info.sharing.unwrap().host_id, original_id);
        Ok(())
    }

    #[test]
    fn disk_full_or_unreadable_backup_prevents_upgrade_and_retry_is_safe() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut slot, world) = legacy_slot(dir.path())?;
        for write in [false, true] {
            assert!(
                slot.upgrade_with(&world, 20, |_| if write {
                    Ok(())
                } else {
                    Err(io::ErrorKind::StorageFull.into())
                })
                .is_err()
            );
            assert!(slot.info.sharing.is_none());
            assert_eq!(list(dir.path())?.len(), 1);
            assert!(
                decode(File::open(slot.path.join("player.json"))?)?
                    .sharing
                    .is_none()
            );
        }
        slot.upgrade(&world, 21)?;
        assert_eq!(list(dir.path())?.len(), 2);
        Ok(())
    }

    #[test]
    fn interrupted_stages_never_publish_and_unknown_versions_are_read_only() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut slot, mut world) = legacy_slot(dir.path())?;
        slot.upgrade(&world, 22)?;
        let path = slot.path.clone();
        let index = path.join("player.json");
        let committed = fs::read(&index)?;
        world.set(-17, 91, 0, Block::Glass);
        slot.info.explorer.pack.items.belt[5] = None;
        for stop in 0..4 {
            let mut writes = 0;
            let err = slot
                .snapshot(&world)
                .commit_with(|| {
                    if writes == stop {
                        return Err(io::ErrorKind::StorageFull.into());
                    }
                    writes += 1;
                    Ok(())
                })
                .unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::StorageFull);
            assert_eq!(fs::read(&index)?, committed);
        }
        drop(slot);
        let (slot, mut restored) = Slot::open(path.clone())?;
        assert_eq!(restored.get(-17, 91, 0), Block::Stone);
        assert_eq!(slot.info.explorer.pack.items.belt[5], Some(Stack::one(264)));
        let mut future: serde_json::Value = serde_json::from_slice(&committed)?;
        future["version"] = 99.into();
        let future = serde_json::to_vec(&future)?;
        fs::write(&index, &future)?;
        assert!(slot.save(&restored).is_err());
        drop(slot);
        assert!(Slot::rename(&path, "New").is_err());
        assert!(Slot::open(path).is_err());
        assert_eq!(fs::read(index)?, future);
        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn mining_while_two_guests_observe_a_background_save_preserves_both_generations()
-> anyhow::Result<()> {
    use rustcraft_net::{
        Edit, Input,
        client::{Client, Target},
    };
    use rustcraft_survival::progress::Mode;
    use rustcraft_voxel::Block;
    use std::time::Duration;
    let root = tempfile::tempdir()?;
    let seed = 64;
    let (mut slot, mut world) = Slot::create_with_rules(
        &save_folder(root.path(), None)?,
        "LAN".into(),
        seed,
        Mode::Creative,
        true,
    )?;
    let y = rustcraft_voxel::spawn(seed)[1];
    for x in -2..=2 {
        for z in -1..=1 {
            world.set(x, y - 1, z, Block::Dirt);
            for h in y..=y + 3 {
                world.set(x, h, z, Block::Air);
            }
        }
    }
    world.set(2, y, 0, Block::Glass);
    let index = ((y - world.min_y()) * 256 + 2) as u32;
    let mut player = Player::at_spawn(&mut world);
    slot.info.player = player;
    let mut life = slot.info.life.clone();
    let mut actor = slot.info.explorer.clone();
    // The private session must preserve the unsaved owner, clock and glass block.
    actor.owner = 971;
    life.time = 291;
    let before = (player.feet, actor.owner, life.time);
    let mut driver = slot.attach(&mut world, &mut life, &mut player, &mut actor)?;
    assert_eq!((player.feet, actor.owner, life.time), before);
    assert_eq!(world.get(2, y, 0), Block::Glass);
    slot.state(&mut world, &mut life, &mut player, &mut actor)
        .advance(&mut driver);
    let paused = (player.feet, actor.owner, life.time, driver.tick());
    driver.suspend();
    slot.info.life = life.clone();
    slot.info.player = player;
    slot.info.explorer = actor.clone();
    slot.upgrade(&world, driver.tick())?;
    driver.start_sharing(&root.path().join("keys"), "127.0.0.1:0".parse()?, 3, vec![])?;
    assert_eq!((player.feet, actor.owner, life.time, driver.tick()), paused);
    let invite = driver.sharing().unwrap().invitation();
    let target = Target::direct(invite.address, invite.code.clone());
    let code = invite.code.clone();
    let dir = root.path().to_path_buf();
    let users = tokio::spawn(async move {
        let (mut a, _) = Client::connect(target.clone(), "Miner", &dir.join("a")).await?;
        let (mut b, _) = Client::connect(target, "Visitor", &dir.join("b")).await?;
        let (first, second) =
            tokio::join!(a.exchange(Input::default()), b.exchange(Input::default()));
        for view in [first?, second?] {
            assert_eq!(view.peers.len(), 2);
            assert!(view.patches.iter().any(|p| {
                p.x == 0 && p.z == 0 && p.cells.contains(&(index, Block::Glass.state_id()))
            }));
        }
        use rustcraft_survival::life::Command;
        let mut view = a.exchange(Input::default()).await?;
        let identity = view.explorer.owner;
        assert_ne!(identity, 971);
        assert_eq!(view.explorer.pack.items.belt[6], None);
        for command in [
            Command::Inventory,
            Command::CreativeAssign(0, 6),
            Command::Close,
        ] {
            view = a
                .exchange(Input {
                    command: Some(command),
                    ..Default::default()
                })
                .await?;
        }
        let stack = view.explorer.pack.items.belt[6].unwrap();
        anyhow::Ok((a, b, identity, stack))
    });
    for _ in 0..300 {
        if users.is_finished() {
            break;
        }
        slot.state(&mut world, &mut life, &mut player, &mut actor)
            .advance(&mut driver);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (mut a, mut b, identity, stack) = users.await??;
    let at = driver.tick();
    let save = slot.live_snapshot(&world, player, &life, &actor, Some(&driver));
    let writer = std::thread::spawn(move || save.write());
    let aim = glam::Vec3::new(2.5, y as f32 + 0.5, 0.5) - player.eye();
    driver.submit(Input {
        yaw: aim.x.atan2(-aim.z),
        pitch: aim.y.atan2(aim.x.hypot(aim.z)),
        edit: Some(Edit::Mine([2, y, 0])),
        ..Default::default()
    })?;
    slot.state(&mut world, &mut life, &mut player, &mut actor)
        .advance(&mut driver);
    assert_eq!(world.get(2, y, 0), Block::Air);
    let views = tokio::spawn(async move {
        tokio::join!(a.exchange(Input::default()), b.exchange(Input::default()))
    });
    for _ in 0..300 {
        if views.is_finished() {
            break;
        }
        slot.state(&mut world, &mut life, &mut player, &mut actor)
            .advance(&mut driver);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (a, b) = views.await?;
    for frame in [a?, b?] {
        assert!(frame.tick > at);
        assert!(frame.patches.iter().any(|p| {
            p.x == 0 && p.z == 0 && p.cells.contains(&(index, Block::Air.state_id()))
        }));
    }
    writer.join().unwrap()?;
    let path = slot.path.clone();
    let index = fs::read(path.join("player.json"))?;
    assert!(!std::str::from_utf8(&index)?.contains(&code));
    let first = decode(&index[..])?;
    assert_eq!(first.sharing.as_ref().unwrap().guests.tick, at);
    assert_eq!(first.sharing.unwrap().guests.records.len(), 2);
    assert_eq!(
        World::load(&path.join(terrain_file(first.checkpoint)))?.get(2, y, 0),
        Block::Glass
    );
    slot.state(&mut world, &mut life, &mut player, &mut actor)
        .stop_sharing(&mut driver);
    slot.live_snapshot(&world, player, &life, &actor, Some(&driver))
        .write()?;
    drop(slot);
    let (mut reopened, mut after) = Slot::open(path)?;
    assert_eq!(after.get(2, y, 0), Block::Air);
    let guests = &reopened.info.sharing.as_ref().unwrap().guests;
    assert_eq!(guests.tick, driver.tick());
    assert_eq!(guests.records.len(), 2);
    assert_eq!(reopened.info.explorer.owner, 971);
    let mut life = reopened.info.life.clone();
    let mut player = reopened.info.player;
    let mut actor = reopened.info.explorer.clone();
    let mut resumed = reopened.attach(&mut after, &mut life, &mut player, &mut actor)?;
    assert_eq!(resumed.tick(), driver.tick());
    assert!(resumed.sharing().is_none());
    assert_eq!(actor.pack.items.belt[6], None);
    resumed.start_sharing(&root.path().join("keys"), "127.0.0.1:0".parse()?, 3, vec![])?;
    let invite = resumed.sharing().unwrap().invitation();
    let target = Target::direct(invite.address, invite.code.clone());
    let profile = root.path().join("a");
    let rejoin = tokio::spawn(async move {
        let (mut guest, _) = Client::connect(target, "Renamed", &profile).await?;
        let view = guest
            .exchange_chat(Input::default(), Some("/stop".into()))
            .await?;
        assert_eq!(view.explorer.owner, identity);
        assert_eq!(view.explorer.pack.items.belt[6], Some(stack));
        assert!(
            view.chat
                .iter()
                .any(|line| line.contains("Operator permission required"))
        );
        assert!(guest.exchange(Input::default()).await?.tick > view.tick);
        anyhow::Ok(())
    });
    for _ in 0..300 {
        if rejoin.is_finished() {
            break;
        }
        reopened
            .state(&mut after, &mut life, &mut player, &mut actor)
            .advance(&mut resumed);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    rejoin.await??;
    reopened
        .state(&mut after, &mut life, &mut player, &mut actor)
        .stop_sharing(&mut resumed);
    let mut saved = Guests::default();
    resumed.checkpoint_guests(&mut saved);
    assert_eq!(saved.records.len(), 2);
    Ok(())
}
