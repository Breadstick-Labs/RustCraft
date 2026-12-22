//! Server-side player sessions, simulation and per-client updates.
use crate::wire::{Arrival, Dimension, Edit, Frame, Input, Peer};
use anyhow::{Context, Result, ensure};
use rustcraft_survival::life::{Aim, Command, Explorer, FieldAction, Life, Station};
use rustcraft_voxel::{ChunkPos, World, player::Player};
use std::collections::{BTreeMap, HashMap};

mod agent;
#[cfg(test)]
mod apiary_tests;
#[cfg(test)]
mod bench_tests;
#[cfg(test)]
#[path = "../tests/support/browser.rs"]
mod browser;
pub(crate) mod checkpoint;
#[cfg(test)]
mod coral_tests;
#[cfg(test)]
mod craft_tests;
#[cfg(test)]
mod descent_tests;
#[cfg(test)]
mod dimension_tests;
#[cfg(test)]
mod effort_tests;
#[cfg(test)]
mod elixir_tests;
#[cfg(test)]
mod emerald_tests;
#[cfg(test)]
mod fish_tests;
#[cfg(test)]
mod fishing_tests;
#[cfg(test)]
mod glow_tests;
#[cfg(test)]
mod gravity_tests;
#[cfg(test)]
mod growth_tests;
#[cfg(test)]
mod hopper_tests;
#[cfg(test)]
mod horse_tests;
#[cfg(test)]
mod inscription_tests;
#[cfg(test)]
mod lead_tests;
mod legacy;
#[cfg(test)]
mod millwater_tests;
#[cfg(test)]
mod note_tests;
#[cfg(test)]
mod pickup_tests;
#[cfg(test)]
mod pressure_tests;
#[cfg(test)]
mod push_tests;
mod pvp;
#[cfg(test)]
mod ranch_tests;
#[cfg(test)]
mod recovery_tests;
mod replication;
#[cfg(test)]
mod rest_tests;
#[cfg(test)]
mod shore_tests;
#[cfg(test)]
mod stand_tests;
#[cfg(test)]
mod storage_tests;
#[cfg(test)]
mod stress;
#[cfg(test)]
mod vessel_tests;
#[cfg(test)]
mod villager_tests;
#[cfg(test)]
mod wash_tests;
#[cfg(test)]
mod wildlife_tests;
#[cfg(test)]
mod workshop_tests;
type Id = [u8; 32];
#[derive(Default)]
pub(crate) struct Baseline {
    skins: [Option<[u8; 32]>; crate::MAX_PEERS],
    dim: Dimension,
    chunks: HashMap<ChunkPos, replication::SentColumn>,
}

struct Connected {
    skin: Option<([u8; 32], Vec<u8>)>,
    name: String,
    player: Player,
    input: Input,
    input_at: u64,
    placement: Option<(u64, u16)>,
    field_actions: Vec<(u64, FieldAction)>,
    pending: crate::InputBuffer,
    wake_requested: bool,
    placement_warning: Option<&'static str>,
}

impl Connected {
    /// Discard old-world commands without changing where the player is
    /// looking or which stack is equipped on the first idle tick.
    fn relocate(&mut self, feet: [f32; 3]) {
        self.player.relocate(feet);
        self.player.sneaking = false;
        self.placement = None;
        self.field_actions.clear();
        self.input = Input {
            yaw: self.player.yaw,
            pitch: self.player.pitch,
            slot: self.player.slot as u8,
            ..Default::default()
        };
        self.pending = crate::InputBuffer::from(self.input);
        self.wake_requested = false;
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
    storage: checkpoint::Storage,
    online: BTreeMap<Id, Connected>,
    offline: BTreeMap<Id, Player>,
    #[cfg(test)]
    trial: Option<stress::Trial>,
}

const VIEW: i32 = 8;
const PATCHES_PER_FRAME: usize = 12;

fn center(p: &Player) -> ChunkPos {
    ChunkPos::at(p.feet[0].floor() as i32, p.feet[2].floor() as i32)
}

fn nearby(a: ChunkPos, b: ChunkPos) -> bool {
    a.x.abs_diff(b.x) <= VIEW as u32 && a.z.abs_diff(b.z) <= VIEW as u32
}

impl Realm {
    pub fn settings(&self) -> crate::host::WorldSettings {
        let layer = &self.layers[&Dimension::Overworld];
        crate::host::WorldSettings {
            seed: layer.world.seed(),
            generator: layer.world.generator(),
            mode: self.mode,
            rules: layer.life.rules,
            resumed: self.storage.resumed,
        }
    }

    pub fn give(&mut self, id: Id, item: rustcraft_survival::Stack) -> Result<String> {
        ensure!(self.online.contains_key(&id), "Player is offline");
        ensure!(
            item.hive_bees().is_none_or(|n| n == 0 && item.valid()),
            "Cannot create an occupied home by id"
        );
        ensure!(
            self.explorers[&id].item_set.allows(item),
            "Player needs {} client",
            if item.is_emerald() {
                "an emerald-capable"
            } else {
                "an updated"
            }
        );
        let actor = self.explorers.get_mut(&id).context("Unknown explorer")?;
        let remaining = actor.pack.items.insert_for(actor.item_set, item);
        let given = item.count - remaining.map_or(0, |s| s.count);
        let key = if item.id == 383 {
            format!("383:{}", item.meta)
        } else {
            item.id.to_string()
        };
        Ok(format!("Gave {given} of item {key}"))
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
        let layer = self
            .layers
            .get_mut(&actor.journey.dimension)
            .expect("loaded dimension");
        layer
            .life
            .depart_world(&layer.world, actor, session.player.feet);
        if actor.journey.dimension != dest_dim {
            let homes = layer.life.take_homes(actor);
            let target = &mut self
                .layers
                .get_mut(&dest_dim)
                .expect("loaded dimension")
                .life;
            target.bring_homes(homes);
            target.cancel_pearls(actor.owner);
        }
        actor.reset_fall();
        actor.journey.teleported(dest_dim);
        session.relocate(destination);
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
        actor.journey.home_emeralds = self.layers[&Dimension::Overworld]
            .world
            .generator()
            .has_emeralds();
        let dim = actor.journey.dimension;
        let layer = self.layers.get_mut(&dim).expect("loaded dimension");
        let mut player = self
            .offline
            .remove(&id)
            .unwrap_or_else(|| Player::at_spawn(&mut layer.world));
        // A saved hot checkpoint may still show the previous connection's
        // passenger. Never let the replacement session inherit controls.
        if matches!(actor.mount, Some(rustcraft_survival::life::Ride::Horse(_)))
            || matches!(actor.station, Station::Horse(_))
        {
            layer.life.depart(actor, player.feet);
            actor.reset_fall();
        }
        if layer.life.recover_player(&mut layer.world, &mut player) {
            actor.reset_fall();
        }
        // A restored menu can straddle a column boundary. Reattach the
        // nearby stand before the first world step so a paid batch or its
        // cancellation advances on exactly the same step as a live session.
        if matches!(actor.station, Station::Brew(_)) {
            layer
                .life
                .validate_station(&mut layer.world, actor, player.feet);
        }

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
                wake_requested: false,
                placement_warning: None,
                placement: None,
                field_actions: Vec::new(),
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
        if let Some(mut p) = self.online.remove(id) {
            p.player.reconcile_launch(None);
            let actor = self.explorers.entry(*id).or_default();
            let life = &mut self.layers.get_mut(&actor.journey.dimension).unwrap().life;
            if let Some(rustcraft_survival::life::Ride::Craft(ticket)) = actor.mount
                && life.fleet.rider_kind(ticket)
                    == Some(rustcraft_voxel::vehicles::VehicleKind::Boat)
            {
                life.fleet.dismount(ticket);
                actor.mount = None;
            }
            if matches!(actor.mount, Some(rustcraft_survival::life::Ride::Horse(_))) {
                life.depart(actor, p.player.feet);
                actor.reset_fall();
            } else {
                life.close(actor, p.player.feet);
            }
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
        // Keep the wake edge even if a neutral packet supersedes motion before step().
        p.wake_requested |=
            self.explorers[id].interaction.resting() && (input.movement != [0, 0] || input.jump);
        p.pending.push(input);
        p.input_at = self.tick;
        Ok(())
    }
    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let mut transfers = Vec::new();
        let mut members = BTreeMap::<Dimension, std::collections::BTreeSet<Id>>::new();
        let mut walls_supported = true;
        let mut quarry_supported = true;
        for id in self.online.keys() {
            quarry_supported &= self.explorers[id]
                .item_set
                .allows(rustcraft_survival::Stack::one(161));
            walls_supported &= self.explorers[id]
                .item_set
                .allows(rustcraft_survival::Stack::one(150));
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
                // Expire held controls, but keep simulating gravity between requests.
                if self.tick.saturating_sub(p.input_at) > 5 {
                    p.input = p.input.released();
                    if self.explorers[&id].interaction.eating() {
                        p.input.command = Some(Command::EndMeal);
                    }
                }
                let actor = self.explorers.get_mut(&id).expect("connected explorer");
                if let Some(steps) = p
                    .input
                    .player_strides(&mut layer.world, &mut p.player, actor)
                {
                    // Match the solo controller's rounding and save boundaries.
                    for step in steps {
                        step.apply(actor);
                    }
                }
                if matches!(actor.mount, Some(rustcraft_survival::life::Ride::Horse(_))) {
                    if p.input.descend && actor.station == Station::Closed {
                        p.input.command = Some(Command::Dismount);
                    }
                    let live = self.tick.saturating_sub(p.input_at) <= 5
                        && !matches!(
                            p.input.command,
                            Some(Command::Dismount | Command::Inventory | Command::CancelWeapon)
                        );
                    layer.life.control_horse(
                        actor,
                        &p.player,
                        live.then_some((p.input.movement.map(f32::from), p.input.jump)),
                    );
                }
                layer
                    .life
                    .control_carts(actor, &p.player, p.input.movement.map(f32::from));
            }
            if layer.life.rules.pvp {
                crate::realm::pvp::melee(&mut self.online, &mut self.explorers, &ids, layer);
            }
            layer
                .life
                .begin_sleep_tick(ids.iter().map(|id| &self.explorers[id]));
            let positions = layer.life.tick_players(
                &mut layer.world,
                ids.iter()
                    .map(|id| (&self.explorers[id], &self.online[id].player)),
            );
            for (&id, p) in self.online.iter_mut().filter(|(id, _)| ids.contains(*id)) {
                p.player.apply_push(&layer.world);
                let actor = self.explorers.entry(id).or_default();
                let wake = std::mem::take(&mut p.wake_requested);
                let moving = matches!(actor.station, Station::Closed)
                    && (p.input.movement != [0, 0]
                        || (p.input.jump || wake) && actor.interaction.resting());
                layer
                    .life
                    .tick_avatar(&mut layer.world, actor, &mut p.player, moving);
                let target = rustcraft_survival::placement::target(
                    &mut layer.world,
                    &p.player,
                    actor.pack.items.belt[p.player.slot],
                );
                let hit = target.map(|t| t.hit);
                let edit = p.input.edit.take();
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
                // Check membership again at the authoritative tick. A command
                // can be queued just before an older client joins. Keep Use
                // available for stations and animals while preventing new
                // geometry which an admitted reader could not decode.
                let blocked = actor.pack.items.belt[p.player.slot].and_then(|s| match s.id {
                    150 | 166 | 173 | 177 if !walls_supported => Some("Wall"),
                    178 if !quarry_supported => Some("Blackstone button"),
                    206 if !quarry_supported => Some("Wooden button"),
                    _ => None,
                });
                if blocked.is_some()
                    && can_place
                    && (place || matches!(p.input.command, Some(Command::Use | Command::RepeatUse)))
                {
                    p.placement_warning = blocked;
                }
                let aim = Aim {
                    feet: p.player.feet,
                    direction: p.player.forward().to_array(),
                    slot: p.player.slot,
                    hit,
                    can_place: can_place && blocked.is_none(),
                };
                let cmd = p.input.command.take().or(place.then_some(Command::Use));
                let (mine, cmd) = if actor.item_set != rustcraft_survival::ItemSet::Current {
                    legacy::action(&layer.life, actor, &layer.world, &aim, mine, cmd)
                } else {
                    (mine, cmd)
                };
                let outcome =
                    layer
                        .life
                        .act_from(&mut layer.world, actor, aim, mine, cmd, Some(&p.player));
                // A successful use, including a change to sign ink, need not
                // alter a terrain cell. Any edit hint must still match the ray.
                if let Some(action) = outcome.field_action
                    && (edit.is_none() || mine || place)
                {
                    let now = layer.life.time;
                    p.field_actions.retain(|(tick, _)| {
                        now.wrapping_sub(*tick) < rustcraft_voxel::SOUND_WINDOW
                    });
                    p.field_actions.push((now, action));
                }
                if let Some(pos) = outcome.changed {
                    if outcome.field_action.is_none()
                        && matches!(cmd, Some(Command::Use | Command::RepeatUse))
                        && target.is_some_and(|t| t.destination == pos)
                        && !actor.interaction.sounded_use(layer.life.time)
                    {
                        let block = layer.world.get(pos[0], pos[1], pos[2]);
                        if block != rustcraft_voxel::Block::Air {
                            p.placement = Some((layer.life.time, block.state_id()));
                        }
                    }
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
                    // A Nether crossing needs an available return gate. Keep
                    // the source session intact until all layers have stepped.
                    let gate = !travel.return_home && travel.dest != Dimension::End;
                    if !gate {
                        layer.life.depart_world(&layer.world, actor, p.player.feet);
                    }
                    transfers.push((
                        id,
                        dim,
                        travel,
                        gate,
                        outcome.travel.is_some() && matches!(cmd, Some(Command::Respawn)),
                    ));
                }
            }
            layer.life.finish_sleep_tick(
                &mut layer.world,
                self.explorers
                    .iter_mut()
                    .filter_map(|(id, a)| ids.contains(id).then_some(a)),
            );
            for id in &ids {
                let actor = self.explorers.get_mut(id).expect("connected explorer");
                let player = &mut self.online.get_mut(id).unwrap().player;
                if let Some(feet) = actor.take_wake_position() {
                    player.relocate(feet);
                }
                layer.life.validate_ride(actor);
                // A later player can seal a lid or remove another player's
                // station in this tick. Close that view before sending frames.
                layer
                    .life
                    .validate_station(&mut layer.world, actor, player.feet);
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
        for (id, source, travel, gate, respawn) in transfers {
            if gate {
                let residents = members
                    .get(&travel.dest)
                    .into_iter()
                    .flatten()
                    .map(|peer| self.online[peer].player.feet);
                let dest = self.layers.get_mut(&travel.dest).unwrap();
                let actor = self.explorers.get_mut(&id).unwrap();
                if !dest.life.ensure_gate(&mut dest.world, travel, residents) {
                    // Keep the contact cooldown so standing still doesn't
                    // repeat an exhausted search every tick.
                    actor.journey.dimension = source;
                    continue;
                }
                let old = self.layers.get_mut(&source).unwrap();
                old.life
                    .depart_world(&old.world, actor, self.online[&id].player.feet);
            }
            members.get_mut(&source).unwrap().remove(&id);
            members.entry(travel.dest).or_default().insert(id);
            let homes = self
                .layers
                .get_mut(&source)
                .unwrap()
                .life
                .take_homes(&self.explorers[&id]);
            let layer = self.layers.get_mut(&travel.dest).unwrap();
            layer.life.bring_homes(homes);
            let p = self.online.get_mut(&id).unwrap();
            let actor = self.explorers.get_mut(&id).unwrap();
            if respawn {
                p.player = Player::in_world(&layer.world);
            }
            p.relocate(layer.life.arrive(&mut layer.world, actor, travel));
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
        let c = center(&p.player);
        let patches = baseline.patches(layer, dim, c);
        let skins = &mut baseline.skins;
        let observers = self
            .online
            .iter()
            .filter(|(k, v)| {
                *k != id
                    && self.explorers[*k].journey.dimension == dim
                    && nearby(center(&v.player), c)
            })
            .take(crate::MAX_PEERS);
        let peers = observers
            .clone()
            .enumerate()
            .map(|(i, (key, v))| Peer {
                gesture: self.explorers[key].interaction.gesture(layer.life.time),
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
        let entities = layer.life.visible_for(p.player.feet, &explorer.station);
        let mut elixirs = layer.life.elixir_view(
            p.player.feet,
            &entities,
            &explorer,
            observers.clone().map(|(key, _)| &self.explorers[key]),
        );
        elixirs.launch = p.player.launch_velocity();
        Ok(Frame {
            elixirs,
            brewing: layer.life.brewing_view(&explorer, p.player.feet),
            fish: layer.life.fish_view(p.player.feet, &entities),
            horses: layer.life.horse_view(
                p.player.feet,
                &entities,
                &explorer,
                observers.map(|(key, _)| &self.explorers[key]),
            ),
            collections: layer.life.collections(&explorer, p.player.feet),
            village: layer
                .life
                .village_view(p.player.feet, explorer.owner, &entities),
            leads: layer.life.lead_views(
                &entities,
                &explorer,
                p.player.feet,
                self.online.iter().filter_map(|(key, peer)| {
                    let other = &self.explorers[key];
                    (key != id && other.journey.dimension == dim && nearby(center(&peer.player), c))
                        .then_some((other.owner, peer.player.feet))
                }),
            ),
            courting: layer.life.courting_animals(&entities),
            interaction: explorer.interaction,
            mining_cell: explorer.mining_cell(),
            field_actions: p
                .field_actions
                .iter()
                .copied()
                .filter(|(tick, _)| {
                    layer.life.time.wrapping_sub(*tick) < rustcraft_voxel::SOUND_WINDOW
                })
                .collect(),
            placement: p.placement.filter(|(tick, _)| {
                layer.life.time.wrapping_sub(*tick) < rustcraft_voxel::SOUND_WINDOW
            }),
            chat: vec![],
            generator: layer.world.generator(),
            clock: layer.life.world_time(),
            simulation_clock: layer.life.time,
            blast_effects: layer.life.blast_effects(p.player.feet),
            devices: layer
                .life
                .machines
                .audible_devices(layer.life.time, p.player.feet)
                .collect(),
            notes: {
                let mut notes: Vec<_> = rustcraft_voxel::machines::Note::audible(
                    &layer.life.notes,
                    layer.life.time,
                    p.player.feet,
                )
                .map(|(note, _)| note)
                .collect();
                notes.reverse();
                notes
            },
            chest: layer.life.storage_view(&explorer.station),
            weather: layer.life.environment.weather,
            lightning: layer.life.environment.lightning,
            light: layer.life.nearest_light(p.player.feet),
            furnishings: layer.life.furnishings.view_for(p.player.feet, &explorer),
            encounter: layer.life.encounter.view(p.player.feet),
            entities,
            explorer,
            furnace,
            tick: self.tick,
            player: p.player,
            peers,
            patches,
        })
    }
}
