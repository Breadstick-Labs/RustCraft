//! Server-side player sessions, simulation and per-client updates.
use crate::wire::{Arrival, Dimension, Edit, Frame, Input, Patch, Peer};
use anyhow::{Context, Result, ensure};
use glam::Vec2;
use rustcraft_survival::life::{Aim, Command, Explorer, Life, Station};
use rustcraft_voxel::{ChunkPos, World, player::Player};
use std::collections::{BTreeMap, HashMap};

mod checkpoint;
#[cfg(test)]
mod dimension_tests;
mod pvp;
#[cfg(test)]
mod wildlife_tests;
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
    storage: checkpoint::Storage,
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

impl Realm {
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
            let positions = layer.life.tick_players(
                &mut layer.world,
                ids.iter()
                    .map(|id| (&self.explorers[id], &self.online[id].player)),
            );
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
                let outcome =
                    layer
                        .life
                        .act_from(&mut layer.world, actor, aim, mine, cmd, Some(&p.player));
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
                swing: self.explorers[key].swing,
                weapon_pose: self.explorers[key].weapon_pose,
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
