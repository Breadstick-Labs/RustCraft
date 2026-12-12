use crate::{
    identity::atomic,
    wire::{Arrival, Dimension, Edit, Frame, Input, Patch, Peer},
};
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use glam::Vec2;
use rustcraft_survival::life::{Aim, Command, Explorer, Life, Station};
use rustcraft_voxel::{ChunkPos, World, player::Player, seed_from_text};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
};

mod pvp;
type Id = [u8; 32];
#[derive(Default)]
pub(crate) struct Baseline {
    skins: [Option<[u8; 32]>; crate::MAX_PEERS],
    dim: Dimension,
    chunks: HashMap<ChunkPos, u64>,
}

struct Connected {
    skin: Option<([u8; 32], Vec<u8>)>,
    name: String,
    player: Player,
    input: Input,
    input_at: u64,
    pending: crate::InputBuffer,
}

#[derive(Serialize, Deserialize)]
struct OldCheckpoint {
    version: u8,
    generation: bool,
    tick: u64,
    players: BTreeMap<Id, Player>,
}

#[derive(Deserialize)]
struct PreviousCheckpoint {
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
    mode: rustcraft_survival::progress::Mode,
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
    fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.first() == Some(&1) {
            let old: OldCheckpoint = postcard::from_bytes(bytes)?;
            return Ok(Self {
                version: 3,
                mode: Default::default(),
                generation: old.generation,
                tick: old.tick,
                players: old.players,
                explorers: Default::default(),
                other_life: Default::default(),
                life: {
                    let mut life = Life::default();
                    life.time = old.tick;
                    life
                },
            });
        }
        if bytes.first() == Some(&2) {
            let old: PreviousCheckpoint = postcard::from_bytes(bytes)?;
            ensure!(old.version == 2, "Invalid checkpoint");
            return Ok(Self {
                version: 3,
                mode: Default::default(),
                generation: old.generation,
                tick: old.tick,
                players: old.players,
                explorers: old
                    .explorers
                    .into_iter()
                    .map(|(id, actor)| (id, actor.into()))
                    .collect(),
                life: old.life.into(),
                other_life: Default::default(),
            });
        }
        ensure!(bytes.first() == Some(&3), "Unsupported game checkpoint");
        Ok(serde_json::from_slice(&bytes[1..])?)
    }
}
struct Layer {
    world: World,
    life: Life,
    revisions: BTreeMap<ChunkPos, u64>,
    revision: u64,
}
impl Layer {
    fn new(world: World, life: Life) -> Self {
        let revisions = world.edited_positions().map(|p| (p, 1)).collect();
        Self {
            world,
            life,
            revisions,
            revision: 1,
        }
    }
}
pub(crate) struct Realm {
    mode: rustcraft_survival::progress::Mode,
    layers: BTreeMap<Dimension, Layer>,
    explorers: BTreeMap<Id, Explorer>,
    tick: u64,
    generation: bool,
    folder: PathBuf,
    _lock: File,
    online: BTreeMap<Id, Connected>,
    offline: BTreeMap<Id, Player>,
}
const VIEW: i32 = 8;
fn center(p: &Player) -> ChunkPos {
    ChunkPos::at(p.feet[0].floor() as i32, p.feet[2].floor() as i32)
}
fn nearby(a: ChunkPos, b: ChunkPos) -> bool {
    a.x.abs_diff(b.x) <= VIEW as u32 && a.z.abs_diff(b.z) <= VIEW as u32
}
fn world_file(folder: &Path, generation: bool) -> PathBuf {
    folder.join(if generation {
        "level-a.rcvox"
    } else {
        "level-b.rcvox"
    })
}
fn extra_file(folder: &Path, generation: bool, dim: Dimension) -> PathBuf {
    folder.join(format!(
        "{}-{}.rcvox",
        dim.file_prefix(),
        if generation { "b" } else { "a" }
    ))
}
impl Realm {
    #[cfg(test)]
    pub fn open(folder: &Path, seed: &str, import: Option<&Path>) -> Result<Self> {
        Self::open_with_rules(folder, seed, import, Default::default(), true)
    }
    pub fn open_with_rules(
        folder: &Path,
        seed: &str,
        import: Option<&Path>,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
    ) -> Result<Self> {
        fs::create_dir_all(folder)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(folder.join("voxel.lock"))?;
        lock.try_lock_exclusive()
            .context("Another server is using this world")?;
        let index = folder.join("level.rcnet");
        let (world, mut state) = if index.try_exists()? {
            let state: Checkpoint = Checkpoint::decode(&fs::read(index)?)?;
            ensure!(
                state.version == 3 && state.players.values().all(Player::valid),
                "Invalid 3D checkpoint"
            );
            (World::load(&world_file(folder, state.generation))?, state)
        } else {
            let world = match import {
                Some(path) => World::load(path)?,
                None => World::with_generator(
                    seed_from_text(seed),
                    if structures {
                        rustcraft_voxel::Generator::Launch
                    } else {
                        rustcraft_voxel::Generator::LaunchWilderness
                    },
                ),
            };
            (
                world,
                Checkpoint {
                    mode,
                    version: 3,
                    explorers: Default::default(),
                    life: Default::default(),
                    other_life: Default::default(),
                    tick: 0,
                    generation: false,
                    players: BTreeMap::new(),
                },
            )
        };
        let seed = world.seed();
        let mut layers = BTreeMap::new();
        layers.insert(Dimension::Overworld, Layer::new(world, state.life));
        for dim in [Dimension::Nether, Dimension::End] {
            let (world, life) = if let Some(life) = state.other_life.remove(&dim) {
                (
                    World::load(&extra_file(folder, state.generation, dim))?,
                    life,
                )
            } else {
                (
                    World::with_generator(seed, dim.generator()),
                    Life::default(),
                )
            };
            layers.insert(dim, Layer::new(world, life));
        }
        Ok(Self {
            mode: state.mode,
            layers,
            tick: state.tick,
            generation: state.generation,
            folder: folder.into(),
            _lock: lock,
            online: Default::default(),
            offline: state.players,

            explorers: state.explorers,
        })
    }
    pub fn checkpoint(&self) -> Save {
        let mut players = self.offline.clone();
        players.extend(self.online.iter().map(|(k, p)| (*k, p.player)));
        Save {
            worlds: self
                .layers
                .iter()
                .map(|(d, l)| (*d, l.world.snapshot()))
                .collect(),
            state: Checkpoint {
                mode: self.mode,
                version: 3,
                life: self.layers[&Dimension::Overworld].life.clone(),
                other_life: self
                    .layers
                    .iter()
                    .filter(|(d, _)| **d != Dimension::Overworld)
                    .map(|(d, l)| (*d, l.life.clone()))
                    .collect(),
                explorers: self.explorers.clone(),
                tick: self.tick,
                generation: !self.generation,
                players,
            },
            folder: self.folder.clone(),
        }
    }
    pub fn committed(&mut self) {
        self.generation = !self.generation;
    }
    pub fn give(&mut self, id: Id, item: u16, count: u8) -> Result<String> {
        ensure!(self.online.contains_key(&id), "Player is offline");
        let pack = &mut self
            .explorers
            .get_mut(&id)
            .context("Unknown explorer")?
            .pack;
        let remaining = pack.items.insert(rustcraft_survival::Stack {
            id: item,
            meta: 0,
            count,
        });
        let given = count - remaining.map_or(0, |s| s.count);
        Ok(format!("Gave {given} of item {item}"))
    }
    pub fn teleport_to(&mut self, id: Id, target: Id) -> Result<()> {
        let destination = self
            .online
            .get(&target)
            .context("Destination player is offline")?
            .player
            .feet;
        let dest_dim = self.explorers[&target].journey.dimension;
        let session = self.online.get_mut(&id).context("Player is offline")?;
        let actor = self.explorers.get_mut(&id).context("Unknown explorer")?;
        self.layers
            .get_mut(&actor.journey.dimension)
            .expect("loaded dimension")
            .life
            .depart(actor, session.player.feet);
        actor.journey.teleported(dest_dim);
        session.player.relocate(destination);
        session.input = Input {
            yaw: session.player.yaw,
            pitch: session.player.pitch,
            slot: session.player.slot as u8,
            ..Default::default()
        };
        session.pending = crate::InputBuffer::from(session.input);
        Ok(())
    }
    pub fn configure(&mut self, patch: crate::host::RuleOptions) {
        for layer in self.layers.values_mut() {
            patch.apply(&mut layer.life.rules);
        }
    }
    pub fn set_time(&mut self, time: u64) {
        for layer in self.layers.values_mut() {
            layer.life.set_world_time(time);
        }
    }
    pub fn count(&self) -> u32 {
        self.online.len() as u32
    }
    pub fn join(&mut self, id: Id, name: String, capacity: u32) -> Result<(Arrival, Baseline)> {
        ensure!(self.count() < capacity, "Host is full");
        ensure!(!self.online.contains_key(&id), "Player already connected");
        ensure!(
            self.offline.contains_key(&id) || self.offline.len() + self.online.len() < 65536,
            "Saved player limit reached"
        );
        let actor = self.explorers.entry(id).or_default();
        if actor.owner == 0 {
            actor.owner = u64::from_le_bytes(id[..8].try_into().unwrap()).max(1);
        }
        actor.mode = self.mode;
        let dim = actor.journey.dimension;
        let layer = &self.layers[&dim];
        let player = self
            .offline
            .remove(&id)
            .unwrap_or_else(|| Player::in_world(&layer.world));

        self.online.insert(
            id,
            Connected {
                skin: None,
                name,
                player,
                input: Input {
                    yaw: player.yaw,
                    pitch: player.pitch,
                    slot: player.slot as u8,
                    ..Default::default()
                },
                pending: crate::InputBuffer::from(Input {
                    yaw: player.yaw,
                    pitch: player.pitch,
                    slot: player.slot as u8,
                    ..Default::default()
                }),
                input_at: self.tick,
            },
        );
        Ok((
            Arrival {
                seed: layer.world.seed(),
                generator: layer.world.generator(),
                player,
                tick: self.tick,
                dimension: dim,
            },
            Baseline::default(),
        ))
    }
    pub fn leave(&mut self, id: &Id) {
        if let Some(p) = self.online.remove(id) {
            let actor = self.explorers.entry(*id).or_default();
            self.layers
                .get_mut(&actor.journey.dimension)
                .unwrap()
                .life
                .close(actor, p.player.feet);
            self.offline.insert(*id, p.player);
        }
    }
    pub fn input(&mut self, id: &Id, input: Input) -> Result<()> {
        ensure!(
            input.yaw.is_finite()
                && input.pitch.is_finite()
                && input.slot < 9
                && input
                    .movement
                    .into_iter()
                    .all(|axis| (-1..=1).contains(&axis)),
            "Invalid player input"
        );
        let p = self.online.get_mut(id).context("Unknown player")?;
        p.pending.push(input);
        p.input_at = self.tick;
        Ok(())
    }
    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let mut transfers = Vec::new();
        let mut members = BTreeMap::<Dimension, std::collections::BTreeSet<Id>>::new();
        for id in self.online.keys() {
            members
                .entry(self.explorers[id].journey.dimension)
                .or_default()
                .insert(*id);
        }
        for (&dim, layer) in &mut self.layers {
            let ids: std::collections::BTreeSet<Id> =
                members.get(&dim).cloned().unwrap_or_default();
            if ids.is_empty() {
                continue;
            }
            for (&id, p) in self.online.iter_mut().filter(|(id, _)| ids.contains(*id)) {
                p.input = p.pending.sample();
                let i = &mut p.input;
                let alive = self.tick.saturating_sub(p.input_at) <= 5
                    && self.explorers[&id].journey.ending
                        != rustcraft_survival::encounter::Ending::Reading;
                p.player.yaw = i.yaw.rem_euclid(std::f32::consts::TAU);
                p.player.pitch = i.pitch.clamp(-1.54, 1.54);
                p.player.slot = usize::from(i.slot);
                let motion = if alive {
                    Vec2::new(i.movement[0] as f32, i.movement[1] as f32)
                } else {
                    Vec2::ZERO
                };
                // Three identical collision substeps per authoritative 20 Hz tick.
                if self.explorers[&id].mount.is_some() {
                    continue;
                }
                let actor = self.explorers.get_mut(&id).expect("connected explorer");
                if !alive || actor.vitals.health == 0 || !matches!(actor.station, Station::Closed) {
                    continue;
                }
                if i.jump && !actor.jump_held {
                    actor.journal.jumps += 1;
                }
                actor.jump_held = i.jump;
                p.player.sneaking = i.descend && !actor.flying;
                let sprint = actor.running(i.sprint, motion.y, i.descend);
                for _ in 0..3 {
                    if actor.mode == rustcraft_survival::progress::Mode::Creative && actor.flying {
                        p.player.fly(
                            &mut layer.world,
                            motion,
                            f32::from(i.jump) - f32::from(i.descend),
                            1. / 60.,
                        );
                        continue;
                    }
                    p.player.step_with_speed(
                        &mut layer.world,
                        motion,
                        alive && i.jump,
                        1. / 60.,
                        actor.movement_speed(sprint),
                    );
                }
                if sprint {
                    actor.vitals.exhaust(0.01);
                }
            }
            if layer.life.rules.pvp {
                crate::realm::pvp::melee(&mut self.online, &mut self.explorers, &ids, layer);
            }
            let positions: Vec<_> = self
                .online
                .iter()
                .filter(|(id, _)| ids.contains(*id))
                .map(|(_, p)| p.player.feet)
                .collect();
            layer.life.tick(&mut layer.world, &positions);
            for (&id, p) in self.online.iter_mut().filter(|(id, _)| ids.contains(*id)) {
                let actor = self.explorers.entry(id).or_default();
                layer.life.tick_actor(
                    &mut layer.world,
                    actor,
                    p.player.feet,
                    p.input.movement != [0, 0],
                );
                let target = rustcraft_survival::placement::target(
                    &mut layer.world,
                    &p.player,
                    actor.pack.items.belt[p.player.slot],
                );
                let hit = target.map(|t| t.hit);
                let edit = match p.input.edit {
                    Some(Edit::Mine(_)) if self.tick.saturating_sub(p.input_at) <= 5 => {
                        p.input.edit
                    }
                    _ => p.input.edit.take(),
                };
                let mine = matches!((edit,hit),(Some(Edit::Mine(req)),Some((cell,_))) if req==cell);
                let place =
                    matches!((edit,target),(Some(Edit::Place(req)),Some(t)) if req==t.destination);
                let can_place = target.is_some_and(|t| {
                    positions.iter().all(|feet| {
                        let mut other = p.player;
                        other.feet = *feet;
                        t.clear_of(&other)
                    })
                });
                let aim = Aim {
                    feet: p.player.feet,
                    direction: p.player.forward().to_array(),
                    slot: p.player.slot,
                    hit,
                    can_place,
                };
                let cmd = p.input.command.take().or(place.then_some(Command::Use));
                let outcome = layer.life.act(&mut layer.world, actor, aim, mine, cmd);
                if let Some(pos) = outcome.changed {
                    layer.revision += 1;
                    layer
                        .revisions
                        .insert(ChunkPos::at(pos[0], pos[2]), layer.revision);
                }
                if let Some(feet) = outcome.teleport {
                    if matches!(cmd, Some(Command::Respawn)) {
                        p.player = Player::in_world(&layer.world);
                    }
                    p.player.relocate(feet);
                }
                if actor.vitals.health > 0
                    && let Some(travel) = outcome
                        .travel
                        .or_else(|| actor.journey.contact(&mut layer.world, p.player.feet))
                {
                    layer.life.depart(actor, p.player.feet);
                    transfers.push((id, travel));
                }
            }
            for [x, _, z] in layer.life.take_changes() {
                layer.revision += 1;
                layer.revisions.insert(ChunkPos::at(x, z), layer.revision);
            }
            if self.tick.is_multiple_of(20) {
                let centers: Vec<_> = self
                    .online
                    .iter()
                    .filter(|(id, _)| ids.contains(*id))
                    .map(|(_, p)| center(&p.player))
                    .collect();
                let stale: Vec<_> = layer
                    .world
                    .loaded_positions()
                    .filter(|p| !centers.iter().any(|&c| nearby(*p, c)))
                    .collect();
                for p in stale {
                    layer.world.unload(p);
                }
            }
        }
        for (id, travel) in transfers {
            let layer = self.layers.get_mut(&travel.dest).unwrap();
            let p = self.online.get_mut(&id).unwrap();
            let actor = self.explorers.get_mut(&id).unwrap();
            p.player = Player::in_world(&layer.world);
            p.player.feet = layer.life.arrive(&mut layer.world, actor, travel);
            let center = center(&p.player);
            for dx in -1..=1 {
                for dz in -1..=1 {
                    layer.revision += 1;
                    layer.revisions.insert(
                        ChunkPos {
                            x: center.x + dx,
                            z: center.z + dz,
                        },
                        layer.revision,
                    );
                }
            }
            p.input = Default::default();
            p.pending = Default::default();
        }
    }
    pub fn set_skin(&mut self, id: Id, rgba: Vec<u8>) {
        use sha2::{Digest, Sha256};
        if let Some(peer) = self.online.get_mut(&id) {
            peer.skin =
                (rgba.len() == crate::SKIN_BYTES).then(|| (Sha256::digest(&rgba).into(), rgba));
        }
    }
    pub fn frame(&self, id: &Id, baseline: &mut Baseline) -> Result<Frame> {
        let p = self.online.get(id).context("Unknown player")?;
        let dim = self.explorers[id].journey.dimension;
        let layer = &self.layers[&dim];
        if baseline.dim != dim {
            baseline.dim = dim;
            baseline.chunks.clear();
        }
        let skins = &mut baseline.skins;
        let baseline = &mut baseline.chunks;
        let c = center(&p.player);
        baseline.retain(|pos, _| nearby(*pos, c));
        let mut dirty = Vec::new();
        for z in c.z - VIEW..=c.z + VIEW {
            for x in c.x - VIEW..=c.x + VIEW {
                let pos = ChunkPos { x, z };
                if let Some(&rev) = layer.revisions.get(&pos)
                    && baseline.get(&pos) != Some(&rev)
                {
                    dirty.push((pos, rev));
                }
            }
        }
        dirty.sort_by_key(|(p, _)| p.x.abs_diff(c.x) + p.z.abs_diff(c.z));
        let mut patches = Vec::new();
        for (pos, rev) in dirty.into_iter().take(4) {
            patches.push(Patch {
                x: pos.x,
                z: pos.z,
                cells: layer
                    .world
                    .column_edits(pos)
                    .map(|(i, b)| (i, b as u8))
                    .collect(),
            });
            baseline.insert(pos, rev);
        }
        let peers = self
            .online
            .iter()
            .filter(|(k, v)| {
                *k != id
                    && self.explorers[*k].journey.dimension == dim
                    && nearby(center(&v.player), c)
            })
            .take(crate::MAX_PEERS)
            .enumerate()
            .map(|(i, (key, v))| Peer {
                armor: self.explorers[key]
                    .gear
                    .armor
                    .map(|piece| piece.map_or(0, |s| s.id)),
                held: self.explorers[key].pack.items.belt[v.player.slot],
                sneak: v.player.sneaking,
                pitch: v.player.pitch,
                skin: v.skin.as_ref().map(|(hash, data)| {
                    if skins[i].replace(*hash) == Some(*hash) {
                        vec![]
                    } else {
                        data.clone()
                    }
                }),
                name: v.name.clone(),
                feet: v.player.feet,
                yaw: v.player.yaw,
            })
            .collect();
        let explorer = self
            .explorers
            .get(id)
            .context("Unknown survival player")?
            .clone();
        let furnace = if let Station::Furnace(pos) = explorer.station {
            layer.life.furnace_at(pos).cloned()
        } else {
            None
        };
        Ok(Frame {
            mining_cell: explorer.mining_cell(),
            chat: vec![],
            generator: layer.world.generator(),
            clock: layer.life.world_time(),
            simulation_clock: layer.life.time,
            notes: layer
                .life
                .notes
                .iter()
                .filter(|n| {
                    n.at.iter()
                        .zip(p.player.feet)
                        .map(|(a, b)| (*a as f32 + 0.5 - b).powi(2))
                        .sum::<f32>()
                        <= 32. * 32.
                })
                .copied()
                .collect(),
            chest: if let Station::Chest(p) = explorer.station {
                layer.life.chest_view(p)
            } else {
                None
            },
            weather: layer.life.environment.weather,
            lightning: layer.life.environment.lightning,
            light: layer.life.nearest_light(p.player.feet),
            furnishings: layer.life.furnishings.view(p.player.feet),
            encounter: layer.life.encounter.view(p.player.feet),
            entities: layer.life.visible(p.player.feet),
            explorer,
            furnace,
            tick: self.tick,
            player: p.player,
            peers,
            patches,
        })
    }
}

pub(crate) struct Save {
    worlds: Vec<(Dimension, rustcraft_voxel::Snapshot)>,
    state: Checkpoint,
    folder: PathBuf,
}
impl Save {
    pub fn write(self) -> Result<()> {
        for (dim, snapshot) in self.worlds {
            let path = if dim == Dimension::Overworld {
                world_file(&self.folder, self.state.generation)
            } else {
                extra_file(&self.folder, self.state.generation, dim)
            };
            snapshot.save(&path)?;
        }
        let mut bytes = vec![3];
        serde_json::to_writer(&mut bytes, &self.state)?;
        atomic(&self.folder.join("level.rcnet"), &bytes, true)
    }
}

#[cfg(test)]
mod dimension_tests {
    use super::*;
    use rustcraft_voxel::{Block, Generator, portals};
    #[test]
    fn storm_time_is_shared_by_both_clients_after_the_operator_changes_sunset() -> Result<()> {
        use rustcraft_survival::environment::{Lightning, Weather};
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Stormwatch", None)?;
        let (_, mut first) = realm.join([1; 32], "First".into(), 2)?;
        let (_, mut second) = realm.join([2; 32], "Second".into(), 2)?;
        let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
        life.time = 42;
        life.set_world_time(18000);
        life.environment.weather = Weather::Thunder;
        let strike = Lightning {
            at: [2, 80, 1],
            tick: 41,
        };
        life.environment.lightning = Some(strike);
        for frame in [
            realm.frame(&[1; 32], &mut first)?,
            realm.frame(&[2; 32], &mut second)?,
        ] {
            assert_eq!(frame.clock, 18000);
            assert_eq!(frame.simulation_clock, 42);
            assert_eq!(frame.weather, Weather::Thunder);
            assert_eq!(frame.lightning, Some(strike));
        }
        Ok(())
    }
    #[test]
    fn host_swims_out_onto_a_bank() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "shore", None)?;
        let id = [8; 32];
        let (_, mut cursor) = realm.join(id, "Swimmer".into(), 1)?;
        let w = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
        for x in -1..=4 {
            for y in 115..125 {
                w.set(
                    x,
                    y,
                    0,
                    if y == 115 || (x >= 1 && y <= 119) {
                        Block::Stone
                    } else if x < 1 && y <= 118 {
                        Block::Water
                    } else {
                        Block::Air
                    },
                );
            }
        }
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.65, 117., 0.5]);
        for _ in 0..24 {
            realm.input(
                &id,
                Input {
                    jump: true,
                    movement: [0, 1],
                    yaw: std::f32::consts::FRAC_PI_2,
                    ..Default::default()
                },
            )?;
            realm.step();
        }
        let feet = realm.frame(&id, &mut cursor)?.player.feet;
        assert!(feet[0] > 1. && feet[1] >= 119.9, "{feet:?}");
        Ok(())
    }

    #[test]
    fn placed_wall_sign_is_scoped_to_nearby_peers_and_survives_host_restart() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "fieldcraft", None)?;
        let owner = [3; 32];
        let visitor = [9; 32];
        let (_, mut a) = realm.join(owner, "Maker".into(), 2)?;
        let (_, mut b) = realm.join(visitor, "Reader".into(), 2)?;
        let feet = [0.5, 119., 0.5];
        realm.online.get_mut(&owner).unwrap().player.relocate(feet);
        realm
            .online
            .get_mut(&visitor)
            .unwrap()
            .player
            .relocate([96.5, 119., 0.5]);
        let w = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
        for x in [0, 96] {
            w.set(x, 118, 0, Block::Stone);
            for y in 119..=122 {
                for z in -3..=0 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
        w.set(0, 120, -3, Block::Stone);
        realm.explorers.get_mut(&owner).unwrap().pack.items.belt[0] =
            Some(rustcraft_survival::Stack::one(323));
        realm.input(
            &owner,
            Input {
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        realm.step();
        let p = [0, 120, -2];
        let frame = realm.frame(&owner, &mut a)?;
        assert!(matches!(frame.explorer.station,Station::Sign(q) if q==p));
        assert!(frame.explorer.pack.items.belt[0].is_none());
        let mut words = ['\0'; 15];
        words[..4].copy_from_slice(&['P', 'i', 'e', 'r']);
        realm.input(
            &owner,
            Input {
                command: Some(Command::WriteSign(1, words)),
                ..Default::default()
            },
        )?;
        realm.step();
        assert_eq!(
            realm.frame(&owner, &mut a)?.furnishings.signs[&p][1],
            "Pier"
        );
        assert!(realm.frame(&visitor, &mut b)?.furnishings.signs.is_empty());
        // A visitor who cannot reach the board has no sign editor or edit authority.
        realm.input(
            &visitor,
            Input {
                command: Some(Command::WriteSign(0, words)),
                ..Default::default()
            },
        )?;
        realm.step();
        realm.checkpoint().write()?;
        drop(realm);
        let mut restored = Realm::open(dir.path(), "different seed", None)?;
        let (_, mut cursor) = restored.join(visitor, "Reader".into(), 2)?;
        restored
            .online
            .get_mut(&visitor)
            .unwrap()
            .player
            .relocate(feet);
        let marks = restored.frame(&visitor, &mut cursor)?.furnishings;
        assert_eq!(marks.signs[&p], ["", "Pier", "", ""]);
        assert_eq!(marks.attachments[&p], [0, 120, -3]);
        Ok(())
    }

    #[test]
    fn network_frame_tracks_only_the_block_being_mined() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "cracks", None)?;
        let id = [5; 32];
        let (_, mut cursor) = realm.join(id, "Miner".into(), 1)?;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 119., 0.5]);
        let world = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
        world.set(0, 118, 0, Block::Stone);
        for z in -3..=0 {
            for y in 119..=122 {
                world.set(0, y, z, Block::Air);
            }
        }
        let cell = [0, 120, -3];
        world.set(0, 120, -3, Block::Log);
        realm.input(
            &id,
            Input {
                edit: Some(crate::Edit::Mine(cell)),
                ..Default::default()
            },
        )?;
        realm.step();
        let frame = realm.frame(&id, &mut cursor)?;
        assert_eq!(frame.mining_cell, Some(cell));
        assert!(frame.explorer.progress > 0.);
        realm.input(&id, Input::default())?;
        realm.step();
        assert_eq!(realm.frame(&id, &mut cursor)?.mining_cell, None);
        Ok(())
    }

    #[test]
    fn end_fight_restarts_and_returns_each_explorer_to_the_original_world() -> Result<()> {
        use rustcraft_survival::{dragon::Phase, encounter::Ending};
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "End through the looking glass", None)?;
        let first = [4; 32];
        let second = [9; 32];
        let (_, mut a) = realm.join(first, "Aster".into(), 2)?;
        let (_, mut b) = realm.join(second, "Birch".into(), 2)?;
        let overworld = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        overworld.world.set(5, 110, 2, Block::Bookshelf);
        for x in 0..=1 {
            overworld.world.set(x, 119, 0, Block::EndPortal);
            overworld.world.set(x, 118, 0, Block::Stone);
        }
        realm.online.get_mut(&first).unwrap().player.feet = [0.5, 119., 0.5];
        realm.online.get_mut(&second).unwrap().player.feet = [1.5, 119., 0.5];
        realm.step();
        realm.step();
        assert_eq!(realm.frame(&first, &mut a)?.generator, Generator::End);
        assert_eq!(
            realm
                .frame(&second, &mut b)?
                .encounter
                .dragon
                .as_ref()
                .unwrap()
                .health,
            200
        );
        let boss = realm
            .layers
            .get_mut(&Dimension::End)
            .unwrap()
            .life
            .encounter
            .dragon
            .as_mut()
            .unwrap();
        boss.shatter(2);
        boss.hit(40, true);
        realm.checkpoint().write()?;
        drop(realm);
        let mut realm = Realm::open(dir.path(), "different", None)?;
        let (arrival, mut a) = realm.join(first, "Aster".into(), 2)?;
        let (_, mut b) = realm.join(second, "Birch".into(), 2)?;
        assert_eq!(arrival.dimension, Dimension::End);
        for id in [&first, &second] {
            let frame = realm.frame(id, &mut b)?;
            let boss = frame.encounter.dragon.unwrap();
            assert_eq!(boss.health, 160);
            assert_eq!(boss.crystals & 4, 0);
        }
        for _ in 0..12 {
            realm.step();
        }
        realm
            .layers
            .get_mut(&Dimension::End)
            .unwrap()
            .life
            .encounter
            .dragon
            .as_mut()
            .unwrap()
            .hit(200, true);
        for _ in 0..201 {
            realm.step();
        }
        let frame = realm.frame(&first, &mut a)?;
        assert_eq!(frame.encounter.dragon.unwrap().phase, Phase::Finished);
        let layer = realm.layers.get_mut(&Dimension::End).unwrap();
        let y = (1..120)
            .find(|&y| layer.world.get(1, y, 0) == Block::EndPortal)
            .unwrap();
        realm.online.get_mut(&first).unwrap().player.feet = [1.5, y as f32, 0.5];
        realm.step();
        let returned = realm.frame(&first, &mut a)?;
        assert_eq!(returned.generator, Generator::Launch);
        assert_eq!(returned.explorer.journey.ending, Ending::Reading);
        assert_eq!(realm.frame(&second, &mut b)?.generator, Generator::End);
        realm.input(
            &first,
            Input {
                command: Some(Command::DismissEnding),
                ..Default::default()
            },
        )?;
        realm.step();
        assert_eq!(
            realm.frame(&first, &mut a)?.explorer.journey.ending,
            Ending::Seen
        );
        assert_eq!(
            realm
                .layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .get(5, 110, 2),
            Block::Bookshelf
        );
        realm.checkpoint().write()?;
        drop(realm);
        let mut realm = Realm::open(dir.path(), "different", None)?;
        let (arrival, mut a) = realm.join(first, "Aster".into(), 2)?;
        assert_eq!(arrival.dimension, Dimension::Overworld);
        assert_eq!(
            realm.frame(&first, &mut a)?.explorer.journey.ending,
            Ending::Seen
        );
        assert_eq!(
            realm.layers[&Dimension::End]
                .life
                .encounter
                .dragon
                .as_ref()
                .unwrap()
                .phase,
            Phase::Finished
        );
        Ok(())
    }
    #[test]
    fn two_players_cross_seam_gate_independently_and_restart() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "paired", None)?;
        let first = [1; 32];
        let second = [2; 32];
        let (_, mut cursor) = realm.join(first, "Traveler".into(), 2)?;
        let (_, mut other) = realm.join(second, "Builder".into(), 2)?;
        let src = [-16, 99, 15];
        let feet = [-15.5, 99., 15.5];
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer
            .life
            .gates
            .push(portals::build_gate(&mut layer.world, src));
        layer.world.set(-18, 99, 15, Block::DiamondOre);
        realm.online.get_mut(&first).unwrap().player.feet = feet;
        realm.online.get_mut(&second).unwrap().player.feet = [-15.5, 99., 14.5];
        assert_eq!(realm.frame(&first, &mut cursor)?.peers.len(), 1);
        for _ in 0..80 {
            realm.step();
        }
        let frame = realm.frame(&first, &mut cursor)?;
        assert_eq!(frame.generator, Generator::Nether);
        assert!(frame.peers.is_empty());
        assert!(realm.frame(&second, &mut other)?.peers.is_empty());
        let nether_feet = frame.player.feet;
        let layer = realm.layers.get_mut(&Dimension::Nether).unwrap();
        assert_eq!(
            layer.world.get(-2, nether_feet[1] as i32, 1),
            Block::NetherPortal
        );
        layer.world.set(1, 100, -1, Block::Bookshelf);
        realm.checkpoint().write()?;
        drop(realm);
        let mut realm = Realm::open(dir.path(), "another seed", None)?;
        let (resumed, mut cursor) = realm.join(first, "Traveler".into(), 2)?;
        assert_eq!(resumed.dimension, Dimension::Nether);
        assert_eq!(resumed.player.feet, nether_feet);
        assert_eq!(
            realm
                .layers
                .get_mut(&Dimension::Nether)
                .unwrap()
                .world
                .get(1, 100, -1),
            Block::Bookshelf
        );
        let (_, mut other) = realm.join(second, "Builder".into(), 2)?;
        for _ in 0..4 {
            realm.step();
        }
        assert_eq!(
            realm.frame(&first, &mut cursor)?.generator,
            Generator::Nether
        );
        realm.explorers.get_mut(&first).unwrap().vitals.health = 0;
        realm.input(
            &first,
            Input {
                command: Some(Command::Respawn),
                ..Default::default()
            },
        )?;
        realm.step();
        let frame = realm.frame(&first, &mut cursor)?;
        assert_eq!(frame.explorer.journey.dimension, Dimension::Overworld);
        assert_eq!(frame.generator, realm.frame(&second, &mut other)?.generator);
        assert_eq!(
            realm
                .layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .get(-18, 99, 15),
            Block::DiamondOre
        );
        Ok(())
    }
}

#[cfg(test)]
mod legacy_checkpoint {
    use super::*;
    use rustcraft_survival::{Pack, Vitals};
    // Written with the v2 positional Postcard layout and the original first-night crate.
    #[test]
    fn v2_checkpoint_preserves_creatures_drops_and_inventory() {
        use rustcraft_survival::{
            Stack,
            life::{Body, Creature},
        };
        let cp =
            Checkpoint::decode(include_bytes!("../tests/fixtures/inhabited-v2.rcnet")).unwrap();
        assert_eq!(cp.life.time, 23000);
        assert_eq!(
            cp.explorers[&[4; 32]].pack.items.belt[0],
            Some(Stack {
                id: 5,
                meta: 0,
                count: 3
            })
        );
        let [sheep, logs] = cp.life.entities.as_slice() else {
            panic!("Expected both v2 entities");
        };
        assert!(matches!(sheep.body, Body::Creature(Creature::Sheep)));
        assert_eq!(
            (sheep.id, sheep.at, sheep.health, sheep.fleece),
            (207, [12.5, 62., -8.5], 7, 0)
        );
        assert!(matches!(
            logs.body,
            Body::Drop(Stack {
                id: 17,
                meta: 1,
                count: 4
            })
        ));
        assert_eq!(logs.id, 208);
    }

    #[test]
    fn loads_the_previous_postcard_player_and_clock_from_disk_format() {
        let id: Id = [4; 32];
        let v2_explorer = (
            Pack::default(),
            Vitals::default(),
            Station::Closed,
            None::<[i32; 3]>,
            0_f32,
        );
        let explorers = BTreeMap::from([(id, v2_explorer)]);
        let v2_life = (
            23000_u64,
            Vec::<()>::new(),
            Vec::<()>::new(),
            Vec::<()>::new(),
            0_u64,
        );
        let old = (
            2_u8,
            true,
            88_u64,
            BTreeMap::from([(id, Player::new(9))]),
            explorers,
            v2_life,
        );
        let bytes = postcard::to_allocvec(&old).unwrap();
        let cp = Checkpoint::decode(&bytes).unwrap();
        assert!(cp.players.contains_key(&id));
        assert_eq!(cp.explorers[&id].vitals.health, 20);
        assert_eq!(cp.life.time, 23000);
        assert_eq!(cp.version, 3);
    }
}
