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

type Id = [u8; 32];
pub(crate) type Baseline = HashMap<ChunkPos, u64>;

struct Connected {
    name: String,
    player: Player,
    input: Input,
    input_at: u64,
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
    version: u8,
    generation: bool,
    tick: u64,
    #[serde(with = "rustcraft_survival::environment::entries")]
    players: BTreeMap<Id, Player>,
    #[serde(with = "rustcraft_survival::environment::entries")]
    explorers: BTreeMap<Id, Explorer>,
    life: Life,
}
impl Checkpoint {
    fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.first() == Some(&1) {
            let old: OldCheckpoint = postcard::from_bytes(bytes)?;
            return Ok(Self {
                version: 3,
                generation: old.generation,
                tick: old.tick,
                players: old.players,
                explorers: Default::default(),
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
                generation: old.generation,
                tick: old.tick,
                players: old.players,
                explorers: old
                    .explorers
                    .into_iter()
                    .map(|(id, a)| (id, a.into()))
                    .collect(),
                life: old.life.into(),
            });
        }
        ensure!(bytes.first() == Some(&3), "Unsupported game checkpoint");
        Ok(serde_json::from_slice(&bytes[1..])?)
    }
}
pub(crate) struct Realm {
    life: Life,
    explorers: BTreeMap<Id, Explorer>,
    world: World,
    tick: u64,
    generation: bool,
    folder: PathBuf,
    _lock: File,
    online: BTreeMap<Id, Connected>,
    offline: BTreeMap<Id, Player>,
    revisions: BTreeMap<ChunkPos, u64>,
    revision: u64,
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
impl Realm {
    pub fn open(folder: &Path, seed: &str, import: Option<&Path>) -> Result<Self> {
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
        let (world, state) = if index.try_exists()? {
            let state: Checkpoint = Checkpoint::decode(&fs::read(index)?)?;
            ensure!(
                state.version == 3 && state.players.values().all(Player::valid),
                "Invalid 3D checkpoint"
            );
            (World::load(&world_file(folder, state.generation))?, state)
        } else {
            let world = match import {
                Some(path) => World::load(path)?,
                None => World::new(seed_from_text(seed)),
            };
            (
                world,
                Checkpoint {
                    version: 3,
                    explorers: Default::default(),
                    life: Default::default(),
                    tick: 0,
                    generation: false,
                    players: BTreeMap::new(),
                },
            )
        };
        let revisions = world.edited_positions().map(|p| (p, 1)).collect();
        Ok(Self {
            world,
            tick: state.tick,
            generation: state.generation,
            folder: folder.into(),
            _lock: lock,
            online: Default::default(),
            offline: state.players,
            life: state.life,
            explorers: state.explorers,
            revisions,
            revision: 1,
        })
    }
    pub fn checkpoint(&self) -> Save {
        let mut players = self.offline.clone();
        players.extend(self.online.iter().map(|(k, p)| (*k, p.player)));
        Save {
            world: self.world.snapshot(),
            state: Checkpoint {
                version: 3,
                life: self.life.clone(),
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
        let player = self
            .offline
            .remove(&id)
            .unwrap_or_else(|| Player::in_world(&self.world));
        self.explorers.entry(id).or_default();
        self.online.insert(
            id,
            Connected {
                name,
                player,
                input: Input {
                    yaw: player.yaw,
                    pitch: player.pitch,
                    slot: player.slot as u8,
                    ..Default::default()
                },
                input_at: self.tick,
            },
        );
        Ok((
            Arrival {
                seed: self.world.seed(),
                generator: self.world.generator(),
                player,
                tick: self.tick,
                dimension: Dimension::Overworld,
            },
            HashMap::new(),
        ))
    }
    pub fn leave(&mut self, id: &Id) {
        if let Some(p) = self.online.remove(id) {
            self.life
                .close(self.explorers.entry(*id).or_default(), p.player.feet);
            self.offline.insert(*id, p.player);
        }
    }
    pub fn input(&mut self, id: &Id, input: Input) -> Result<()> {
        ensure!(
            input.yaw.is_finite() && input.pitch.is_finite() && input.slot < 9,
            "Invalid player input"
        );
        let p = self.online.get_mut(id).context("Unknown player")?;
        p.input = input;
        p.input_at = self.tick;
        Ok(())
    }
    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        for (&id, p) in &mut self.online {
            let i = &mut p.input;
            let alive = self.tick.saturating_sub(p.input_at) <= 5;
            p.player.yaw = i.yaw.rem_euclid(std::f32::consts::TAU);
            p.player.pitch = i.pitch.clamp(-1.54, 1.54);
            p.player.slot = usize::from(i.slot);
            let motion = if alive {
                Vec2::new(i.movement[0] as f32, i.movement[1] as f32)
            } else {
                Vec2::ZERO
            };
            // Three identical collision substeps per authoritative 20 Hz tick.
            if self.explorers.get(&id).is_some_and(|a| a.mount.is_some()) {
                continue;
            }
            for _ in 0..3 {
                p.player
                    .step(&mut self.world, motion, alive && i.jump, 1. / 60.);
            }
        }
        let positions: Vec<_> = self.online.values().map(|p| p.player.feet).collect();
        self.life.tick(&mut self.world, &positions);
        for (&id, p) in &mut self.online {
            let actor = self.explorers.entry(id).or_default();
            self.life.tick_actor(
                &mut self.world,
                actor,
                p.player.feet,
                p.input.movement != [0, 0],
            );
            let hit = p
                .player
                .target_with_bucket(
                    &mut self.world,
                    actor.pack.items.belt[p.player.slot].is_some_and(|s| s.id == 325),
                )
                .map(|h| (h.cell.to_array(), h.previous.to_array()));
            let edit = match p.input.edit {
                Some(Edit::Mine(_)) if self.tick.saturating_sub(p.input_at) <= 5 => p.input.edit,
                _ => p.input.edit.take(),
            };
            let mine = matches!((edit,hit),(Some(Edit::Mine(req)),Some((cell,_))) if req==cell);
            let place = matches!((edit,hit),(Some(Edit::Place(req)),Some((_,cell))) if req==cell);
            let can_place = hit.is_some_and(|(_, cell)| {
                positions.iter().all(|feet| {
                    let mut other = p.player;
                    other.feet = *feet;
                    !other.overlaps(cell.into())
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
            let outcome = self.life.act(&mut self.world, actor, aim, mine, cmd);
            if let Some(pos) = outcome.changed {
                self.revision += 1;
                self.revisions
                    .insert(ChunkPos::at(pos[0], pos[2]), self.revision);
            }
            if let Some(feet) = outcome.teleport {
                if matches!(cmd, Some(Command::Respawn)) {
                    p.player = Player::in_world(&self.world);
                }
                p.player.relocate(feet);
            }
        }
        for [x, _, z] in self.life.take_changes() {
            self.revision += 1;
            self.revisions.insert(ChunkPos::at(x, z), self.revision);
        }
        if self.tick.is_multiple_of(20) {
            let centers: Vec<_> = self.online.values().map(|p| center(&p.player)).collect();
            let stale: Vec<_> = self
                .world
                .loaded_positions()
                .filter(|p| !centers.iter().any(|&c| nearby(*p, c)))
                .collect();
            for p in stale {
                self.world.unload(p);
            }
        }
    }
    pub fn frame(&self, id: &Id, baseline: &mut Baseline) -> Result<Frame> {
        let p = self.online.get(id).context("Unknown player")?;
        let c = center(&p.player);
        baseline.retain(|pos, _| nearby(*pos, c));
        let mut dirty = Vec::new();
        for z in c.z - VIEW..=c.z + VIEW {
            for x in c.x - VIEW..=c.x + VIEW {
                let pos = ChunkPos { x, z };
                if let Some(&rev) = self.revisions.get(&pos)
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
                cells: self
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
            .filter(|(k, v)| *k != id && nearby(center(&v.player), c))
            .map(|(_, v)| Peer {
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
            self.life.furnace_at(pos).cloned()
        } else {
            None
        };
        Ok(Frame {
            clock: self.life.time,
            notes: self.life.notes.clone(),
            chest: if let Station::Chest(p) = explorer.station {
                self.life.chest_view(p)
            } else {
                None
            },
            weather: self.life.environment.weather,
            light: self.life.nearest_light(p.player.feet),
            entities: self.life.visible(p.player.feet),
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
    world: rustcraft_voxel::Snapshot,
    state: Checkpoint,
    folder: PathBuf,
}
impl Save {
    pub fn write(self) -> Result<()> {
        self.world
            .save(&world_file(&self.folder, self.state.generation))?;
        let mut bytes = vec![3];
        serde_json::to_writer(&mut bytes, &self.state)?;
        atomic(&self.folder.join("level.rcnet"), &bytes, true)
    }
}

#[cfg(test)]
mod legacy_checkpoint {
    use super::*;
    use rustcraft_survival::{Pack, Vitals};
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
