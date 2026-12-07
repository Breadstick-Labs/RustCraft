use crate::{
    identity::atomic,
    wire::{Arrival, Dimension, Edit, Frame, Input, Patch, Peer},
};
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use glam::Vec2;
use rustcraft_voxel::{
    Block, ChunkPos, World,
    player::{BUILD, Player},
    seed_from_text,
};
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
struct Checkpoint {
    version: u8,
    generation: bool,
    tick: u64,
    players: BTreeMap<Id, Player>,
}

pub(crate) struct Realm {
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
            let state: Checkpoint = postcard::from_bytes(&fs::read(index)?)?;
            ensure!(
                state.version == 1 && state.players.values().all(Player::valid),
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
                    version: 1,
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
                version: 1,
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
            .unwrap_or_else(|| Player::new(self.world.seed()));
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
                player,
                tick: self.tick,
                dimension: Dimension::Overworld,
            },
            HashMap::new(),
        ))
    }
    pub fn leave(&mut self, id: &Id) {
        if let Some(p) = self.online.remove(id) {
            self.offline.insert(*id, p.player);
        }
    }
    pub fn input(&mut self, id: &Id, input: Input) -> Result<()> {
        ensure!(
            input.yaw.is_finite()
                && input.pitch.is_finite()
                && usize::from(input.slot) < BUILD.len(),
            "Invalid player input"
        );
        let p = self.online.get_mut(id).context("Unknown player")?;
        p.input = input;
        p.input_at = self.tick;
        Ok(())
    }
    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        for p in self.online.values_mut() {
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
            for _ in 0..3 {
                p.player
                    .step(&mut self.world, motion, alive && i.jump, 1. / 60.);
            }
        }
        let mut requests = Vec::new();
        for p in self.online.values_mut() {
            if let Some(edit) = p.input.edit.take() {
                requests.push((p.player, edit));
            }
        }
        for (p, edit) in requests {
            let Some(hit) = p.target(&mut self.world) else {
                continue;
            };
            let (pos, block) = match edit {
                Edit::Mine(expected)
                    if expected == hit.cell.to_array()
                        && self.world.get(hit.cell.x, hit.cell.y, hit.cell.z) != Block::Bedrock =>
                {
                    (hit.cell, Block::Air)
                }
                Edit::Place(expected)
                    if expected == hit.previous.to_array()
                        && !self
                            .online
                            .values()
                            .any(|p| p.player.overlaps(hit.previous)) =>
                {
                    (hit.previous, BUILD[p.slot])
                }
                _ => continue,
            };
            if self.world.set(pos.x, pos.y, pos.z, block) {
                self.revision += 1;
                self.revisions
                    .insert(ChunkPos::at(pos.x, pos.z), self.revision);
            }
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
        Ok(Frame {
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
        atomic(
            &self.folder.join("level.rcnet"),
            &postcard::to_allocvec(&self.state)?,
            true,
        )
    }
}
