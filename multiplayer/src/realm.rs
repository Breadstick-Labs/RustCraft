//! Server-side player sessions, simulation and per-client updates.
use crate::wire::{Arrival, Dimension, Edit, EditReceipt, Frame, Input, Peer, Resolution};
use anyhow::{Context, Result, ensure};
use rustcraft_survival::life::{
    ActorView, Aim, Command, Explorer, FieldAction, Life, Ride, Station,
};
use rustcraft_voxel::{ChunkPos, World, player::Player};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::OnceLock,
};

#[cfg(not(target_arch = "wasm32"))]
mod agent;
#[cfg(test)]
mod apiary_tests;
#[cfg(test)]
mod bench_tests;
#[cfg(test)]
#[path = "../tests/support/browser.rs"]
mod browser;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod checkpoint;
#[cfg(test)]
mod coral_tests;
#[cfg(test)]
mod craft_tests;
#[cfg(test)]
mod current_tests;
#[cfg(test)]
mod descent_tests;
#[cfg(test)]
mod dimension_tests;
#[cfg(test)]
mod effort_tests;
#[cfg(test)]
mod elixir_tests;
pub mod embedded;
#[cfg(test)]
mod emerald_tests;
#[cfg(test)]
mod fish_tests;
#[cfg(test)]
mod fishing_tests;
#[cfg(test)]
mod fluid_tests;
#[cfg(test)]
mod glow_tests;
#[cfg(test)]
mod gravity_tests;
#[cfg(test)]
mod growth_tests;
#[cfg(not(target_arch = "wasm32"))]
pub mod guests;
#[cfg(test)]
mod hopper_tests;
#[cfg(test)]
mod horse_tests;
#[cfg(test)]
mod inscription_tests;
#[cfg(test)]
mod lead_tests;
#[cfg(test)]
mod meal_tests;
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
mod raid_tests;
#[cfg(test)]
mod ranch_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod replay;
mod replication;
#[cfg(test)]
mod rest_tests;
pub mod session;
#[cfg(test)]
mod shore_tests;
pub(crate) mod simulation;
#[cfg(test)]
mod stand_tests;
#[cfg(test)]
mod storage_tests;
#[cfg(test)]
mod stress;
#[cfg(any(test, all(feature = "interaction-trace", not(target_arch = "wasm32"))))]
mod trace;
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
type SkinCache = [Option<(u64, [u8; 32])>; crate::MAX_PEERS];
#[derive(Default)]
pub struct Baseline {
    settled: Option<(ChunkPos, u64)>,
    skins: SkinCache,
    dim: Dimension,
    chunks: HashMap<ChunkPos, replication::SentColumn>,
}

// A compact snapshot for crowded servers. Build it at most once across
// all concurrent readers of a tick. Invalidate on membership changes
// and console teleports, which can also occur between steps.
struct Location {
    id: Id,
    dim: Dimension,
    chunk: ChunkPos,
    feet: [f32; 3],
}

// Only exact viewpoints in the same dimension share the entity ordering.
// A selected cart can change that ordering, so menu views always use Life
// directly. Keep the cache small even if every pair stands somewhere new.
type Viewpoint = (Dimension, [u32; 3]);
struct Population {
    locations: Vec<Location>,
    views: BTreeMap<Viewpoint, OnceLock<Vec<ActorView>>>,
}

impl Population {
    fn new(locations: Vec<Location>) -> Self {
        let mut seen = BTreeSet::new();
        let mut views = BTreeMap::new();
        for player in &locations {
            let key = (player.dim, player.feet.map(f32::to_bits));
            if !seen.insert(key) {
                views.entry(key).or_default();
                if views.len() == 32 {
                    break;
                }
            }
        }
        Self { locations, views }
    }
}

struct Connected {
    /// Process-local, never persisted and unrelated to the identity key.
    session: u64,
    // Host-owned capability. Never decoded from player input or a save.
    logic_access: bool,
    skin: Option<([u8; 32], Vec<u8>)>,
    name: String,
    player: Player,
    input: Input,
    inbox: std::sync::Mutex<Inbox>,
    placement: Option<EditReceipt>,
    mined: Option<EditReceipt>,
    // A denied placement can still depend on an occupied target.
    blocking: Option<[i32; 3]>,
    resolved: Resolution,
    mount: Option<Ride>,
    dead: bool,
    field_actions: Vec<(u64, FieldAction)>,
}

// The world lock fixes membership and tick while a request is admitted.
// Each player can submit independently of others building their views.
struct Inbox {
    pending: crate::InputBuffer,
    input_at: u64,
    wake_requested: bool,
}

impl Connected {
    fn new(name: String, player: Player, input_at: u64) -> Self {
        let input = Input {
            yaw: player.yaw,
            pitch: player.pitch,
            slot: player.slot as u8,
            ..Default::default()
        };
        use std::sync::atomic::{AtomicU64, Ordering};
        static SESSION: AtomicU64 = AtomicU64::new(1);
        Self {
            session: SESSION.fetch_add(1, Ordering::Relaxed),
            logic_access: false,
            name,
            player,
            input,
            inbox: std::sync::Mutex::new(Inbox {
                input_at,
                pending: input.into(),
                wake_requested: false,
            }),
            skin: None,
            placement: None,
            mined: None,
            blocking: None,
            resolved: Resolution::default(),
            mount: None,
            dead: false,
            field_actions: Vec::new(),
        }
    }

    /// Discard old-world commands without changing where the player is
    /// looking or which stack is equipped on the first idle tick.
    fn relocate(&mut self, feet: [f32; 3]) {
        self.player.relocate(feet);
        self.player.sneaking = false;
        self.reset_inputs();
    }

    fn reset_inputs(&mut self) {
        self.resolved.epoch = self.resolved.epoch.wrapping_add(1);
        self.placement = None;
        self.mined = None;
        self.blocking = None;
        self.field_actions.clear();
        self.input = Input {
            yaw: self.player.yaw,
            pitch: self.player.pitch,
            slot: self.player.slot as u8,
            ..Default::default()
        };
        let inbox = self.inbox.get_mut().expect("player inbox");
        inbox.pending.reset(self.input);
        inbox.wake_requested = false;
    }
}

struct Layer {
    world: World,
    life: Life,
    patches: replication::Columns,
    revisions: BTreeMap<ChunkPos, u64>,
    revision: u64,
}

impl Layer {
    // A hot checkpoint can restore a driver before any columns are
    // streamed. Restore just the occupied footprint for the rear
    // passenger's promotion check when the returning driver is present.
    fn prepare_camel_exit(&mut self, actor: &Explorer, player: &Player) {
        let Some(Ride::Horse(id)) = actor.mount else {
            return;
        };
        if !player.valid() || self.life.jockey_on(id).is_none() {
            return;
        }
        let Some(seat) = self.life.passenger_seat(actor) else {
            return;
        };
        if !seat
            .into_iter()
            .zip(player.feet)
            .all(|(a, b)| (a - b).abs() <= 0.01)
        {
            return;
        }
        let Some(mount) = self.life.entities.iter().find(|e| e.id == id) else {
            return;
        };
        let [x, y, z] = mount.at;
        if !(self.world.min_y() as f32..self.world.max_y() as f32).contains(&y)
            || x.abs() >= 16_000_000.
            || z.abs() >= 16_000_000.
        {
            return;
        }
        let (x, z) = (x.floor() as i32, z.floor() as i32);
        for a in [x - 1, x + 1] {
            for b in [z - 1, z + 1] {
                self.world.column(ChunkPos::at(a, b));
            }
        }
    }

    /// Standing at the exact anchor of a rider would present a second
    /// seated player. Use the normal dismount search without releasing
    /// or renewing the actual rider's ticket.
    fn standing_arrival(&mut self, player: &Player) -> Option<[f32; 3]> {
        let fleet = &self.life.fleet;
        let Some(ticket) = fleet.occupied_seat_at(player.feet) else {
            return Some(player.feet);
        };
        let exit = fleet.rider_exit(&mut self.world, ticket, player.forward().into())?;
        // An empty boat deck is a valid ordinary dismount. Here a pilot
        // remains aboard, so prefer a clear bank or adjacent water.
        if fleet.rider_kind(ticket)?.boat()
            && let Some(at) = player.landing_beside_vehicle(&mut self.world)
            && fleet.occupied_seat_at(at).is_none()
        {
            return Some(at);
        }
        fleet.occupied_seat_at(exit).is_none().then_some(exit)
    }

    // Unlike an optional teleport, a returning player cannot cancel a
    // forced exit and continue riding on someone else's ticket.
    fn recover_standing(&mut self, player: &mut Player) -> bool {
        match self.standing_arrival(player) {
            None => player.recover_occupied_seat(&mut self.world),
            Some(at) if at == player.feet => false,
            Some(at) => {
                player.relocate(at);
                true
            }
        }
    }

    fn new(world: World, life: Life) -> Self {
        let revisions = world.edited_positions().map(|p| (p, 1)).collect();
        Self {
            world,
            life,
            revisions,
            patches: Default::default(),
            revision: 1,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Realm = Simulation<checkpoint::Storage>;

/// The adapter supplies storage. Offline and WASM sessions use the unit type.
pub struct Simulation<S = ()> {
    mode: rustcraft_survival::progress::Mode,
    layers: BTreeMap<Dimension, Layer>,
    explorers: BTreeMap<Id, Explorer>,
    tick: u64,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    storage: S,
    online: BTreeMap<Id, Connected>,
    locations: OnceLock<Population>,
    offline: BTreeMap<Id, Player>,
    #[cfg(test)]
    trial: Option<stress::Trial>,
    #[cfg(test)]
    palette_snapshot: bool,
}

const VIEW: i32 = 8;
const PATCHES_PER_FRAME: usize = 12;

fn center(p: &Player) -> ChunkPos {
    ChunkPos::at(p.feet[0].floor() as i32, p.feet[2].floor() as i32)
}

fn nearby(a: ChunkPos, b: ChunkPos) -> bool {
    a.x.abs_diff(b.x) <= VIEW as u32 && a.z.abs_diff(b.z) <= VIEW as u32
}

#[cfg(not(target_arch = "wasm32"))]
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
}
impl<S> Simulation<S> {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn announce_achievements(&self, chat: &mut crate::operators::Operators) {
        let announce = self.layers[&Dimension::Overworld]
            .life
            .rules
            .show_advancement_messages;
        for id in self.online.keys() {
            chat.observe_achievements(id, self.explorers[id].public_achievements(), announce);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn refresh_logic_access(&mut self, authorized: impl Fn(&Id) -> bool) {
        for (id, connection) in &mut self.online {
            connection.logic_access = authorized(id);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn edit_logic(
        &mut self,
        id: Id,
        edit: rustcraft_survival::life::logic::Edit,
    ) -> Result<String> {
        let player = &self.online.get(&id).context("Player is offline")?.player;
        let actor = &self.explorers[&id];
        let dimension = actor.journey.dimension;
        let occupants: Vec<_> = self
            .online
            .iter()
            .filter(|(key, _)| self.explorers[*key].journey.dimension == dimension)
            .map(|(_, c)| c.player.feet)
            .collect();
        let layer = self.layers.get_mut(&dimension).unwrap();
        layer
            .life
            .edit_logic(&mut layer.world, actor, player, &occupants, edit)
            .map_err(anyhow::Error::msg)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn edit_achievements(
        &mut self,
        targets: &[Id],
        change: rustcraft_survival::life::AchievementEdit,
    ) -> Result<String> {
        ensure!(!targets.is_empty(), "No online players");
        for id in targets {
            ensure!(self.online.contains_key(id), "Player is offline");
            change
                .validate(self.explorers.get(id).context("Unknown explorer")?)
                .map_err(anyhow::Error::msg)?;
        }
        let mut affected = 0;
        let mut count = 0;
        for id in targets {
            let changed = change
                .apply(self.explorers.get_mut(id).expect("validated player"))
                .map_err(anyhow::Error::msg)?;
            affected += usize::from(changed > 0);
            count += changed;
        }
        ensure!(count != 0, "No achievement progress changed");
        let players = if affected == 1 { "player" } else { "players" };
        Ok(format!(
            "Achievement changes · {count} across {affected} {players}"
        ))
    }

    pub(crate) fn give(&mut self, id: Id, item: rustcraft_survival::Stack) -> Result<String> {
        ensure!(self.online.contains_key(&id), "Player is offline");
        ensure!(
            !rustcraft_voxel::Block::requires_operator(item.id)
                || (item.valid()
                    && self.explorers[&id].mode == rustcraft_survival::progress::Mode::Creative),
            "Operator tools and logic blocks require Creative mode"
        );
        ensure!(item.grantable(), "Invalid item grant");
        let actor = self.explorers.get_mut(&id).context("Unknown explorer")?;
        let remaining = actor.pack.items.insert_bulk(item);
        let given = item.count - remaining.map_or(0, |s| s.count);
        if given != 0 {
            actor.received_item(rustcraft_survival::Stack {
                count: given,
                ..item
            });
        }
        let key = if item.is_ominous_banner() {
            "4257:ominous".to_owned()
        } else if item.id == 383 {
            format!("383:{}", item.meta)
        } else {
            item.id.to_string()
        };
        Ok(format!("Gave {given} of item {key}"))
    }

    /// The vehicle owns seat positions. Moving a promoted passenger must
    /// preserve queued input, unlike teleporting the departing driver.
    fn align_rider(life: &Life, actor: &Explorer, player: &mut Player) {
        let position = match actor.mount {
            Some(Ride::Craft(ticket)) => life.fleet.rider_position(ticket),
            Some(Ride::Horse(_)) => life.passenger_seat(actor),
            _ => None,
        };
        if let Some(at) = position
            && player.feet != at
        {
            player.relocate(at);
        }
    }

    /// A frame or checkpoint can precede the next step, or the source
    /// dimension can be parked indefinitely after its last player leaves.
    fn sync_promotions(&mut self, dim: Dimension) {
        let life = &mut self.layers.get_mut(&dim).unwrap().life;
        life.sync_passengers();
        for (id, p) in &mut self.online {
            let actor = &self.explorers[id];
            if actor.journey.dimension == dim {
                Self::align_rider(life, actor, &mut p.player);
            }
        }
    }

    pub(crate) fn teleport_to(&mut self, id: Id, target: Id) -> Result<()> {
        let destination = self
            .online
            .get(&target)
            .context("Destination player is offline")?
            .player;
        let dest_dim = self.explorers[&target].journey.dimension;
        let session = self.online.get_mut(&id).context("Player is offline")?;
        // A seated target can fit under a ceiling that blocks a visitor.
        // Resolve the destination before discarding input or leaving a ride.
        let destination = self
            .layers
            .get_mut(&dest_dim)
            .expect("loaded dimension")
            .standing_arrival(&destination)
            .context("No safe place beside the destination vehicle")?;
        let actor = self.explorers.get_mut(&id).context("Unknown explorer")?;
        let source = actor.journey.dimension;
        let seated = matches!(actor.mount, Some(Ride::Craft(_)));
        let layer = self.layers.get_mut(&source).expect("loaded dimension");
        layer
            .life
            .depart_world(&mut layer.world, actor, session.player.feet);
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
        actor.arrive_combat(self.layers[&dest_dim].life.time);
        actor.journey.teleported(dest_dim);
        session.relocate(destination);
        if seated {
            self.sync_promotions(source);
        }
        self.locations.take();
        Ok(())
    }
    pub fn configure(&mut self, patch: session::RuleOptions) {
        self.locations.take();
        for layer in self.layers.values_mut() {
            let rules = &mut layer.life.rules;
            patch.apply(rules);
            rules.difficulty = rules.difficulty.for_mode(self.mode);
        }
    }
    pub fn set_time(&mut self, time: u64) {
        self.locations.take();
        for layer in self.layers.values_mut() {
            layer.life.set_world_time(time);
        }
    }
    pub fn count(&self) -> u32 {
        self.online.len() as u32
    }
    pub fn join(&mut self, id: Id, name: String, capacity: u32) -> Result<(Arrival, Baseline)> {
        // Keep the original local owner where possible. Two different
        // player records can share a prefix, including after an import.
        let preferred = u64::from_le_bytes(id[..8].try_into().unwrap()).max(1);
        self.join_with_owner(id, name, capacity, preferred)
    }

    fn available_owner(&self, preferred: u64) -> u64 {
        let numbers = self
            .explorers
            .values()
            .flat_map(|actor| std::iter::once(actor.owner).chain(actor.reserved_owner));
        if !numbers.clone().any(|n| n == preferred) {
            return preferred;
        }
        let used: BTreeSet<_> = numbers.collect();
        (1..=used.len() as u64 + 1)
            .find(|n| !used.contains(n))
            .expect("more candidates than saved owners")
    }

    fn join_with_owner(
        &mut self,
        id: Id,
        name: String,
        capacity: u32,
        preferred: u64,
    ) -> Result<(Arrival, Baseline)> {
        ensure!(self.count() < capacity, "Host is full");
        ensure!(!self.online.contains_key(&id), "Player already connected");
        ensure!(
            self.offline.contains_key(&id) || self.offline.len() + self.online.len() < 65536,
            "Saved player limit reached"
        );
        let current = self.explorers.get(&id).map_or(0, |actor| actor.owner);
        let owner = if current != 0 {
            current
        } else {
            self.available_owner(preferred)
        };
        #[cfg(all(feature = "interaction-trace", not(target_arch = "wasm32")))]
        let trace_bridge = std::env::var_os("RUSTCRAFT_TRACE_BRIDGE").is_some()
            && !self.offline.contains_key(&id)
            && self.explorers.len() < 2;
        let actor = self.explorers.entry(id).or_default();
        actor.owner = owner;
        actor.set_book_author(&name);
        actor.mode = self.mode;
        actor
            .journey
            .set_home(self.layers[&Dimension::Overworld].world.generator());
        let dim = actor.journey.dimension;
        let layer = self.layers.get_mut(&dim).expect("loaded dimension");
        let mut player = if let Some(player) = self.offline.remove(&id) {
            // Recovery belongs to the saved history. Seed both the private
            // journal and shared announcements before any live receipts.
            actor.recover_inventory_progress();
            actor.rejoin_combat();
            player
        } else {
            Player::at_spawn(&mut layer.world)
        };
        layer.life.leave_bed(&mut layer.world, actor);
        // Horse controls belong to the previous connection. Craft tickets
        // survive hot checkpoints, but can expire while peers are online.
        if matches!(actor.mount, Some(Ride::Horse(_))) || matches!(actor.station, Station::Horse(_))
        {
            layer.prepare_camel_exit(actor, &player);
            layer.life.depart_in(&mut layer.world, actor, player.feet);
            actor.reset_fall();
        }
        layer
            .life
            .recover_rider(&mut layer.world, &mut player, actor);
        // A saved driver may have been replaced while offline. Even a
        // clear standing pose can now coincide with the promoted rider.
        if actor.mount.is_none() && actor.vitals.health > 0 && layer.recover_standing(&mut player) {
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

        #[cfg(all(feature = "interaction-trace", not(target_arch = "wasm32")))]
        if trace_bridge {
            trace::bridge(layer, &mut player, actor, self.online.is_empty());
        }
        // Disposable diagnostic worlds only. Use an identical ray, tool and support
        // for each trial. Gameplay after joining follows the normal Survival rules.
        #[cfg(all(feature = "interaction-trace", not(target_arch = "wasm32")))]
        if std::env::var_os("RUSTCRAFT_TRACE_FIXTURE").is_some() && self.online.is_empty() {
            use rustcraft_voxel::Block;
            player.relocate([8.5, 119., 8.5]);
            player.pitch = 0.;
            player.yaw = 0.;
            player.slot = 0;
            actor.pack.items.belt[0] = Some(rustcraft_survival::Stack {
                id: 3,
                meta: 0,
                count: 64,
            });
            for z in 4..=8 {
                layer.world.set(8, 118, z, Block::Stone);
                for y in 119..=122 {
                    layer.world.set(8, y, z, Block::Air);
                }
            }
            layer.world.set(8, 120, 4, Block::Stone);
            layer.revision += 1;
            layer.revisions.insert(ChunkPos::at(8, 4), layer.revision);
        }
        #[cfg(all(feature = "interaction-trace", not(target_arch = "wasm32")))]
        if std::env::var_os("RUSTCRAFT_TRACE_FIXTURE").is_some()
            && std::env::var_os("RUSTCRAFT_TRACE_PEER").is_some()
            && self.online.len() == 1
        {
            use rustcraft_voxel::Block;
            // A second player's runway, clear of the first player's ray.
            player.relocate([10.5, 119., 7.5]);
            player.pitch = 0.;
            player.yaw = 0.;
            for z in 0..16 {
                layer.world.set(10, 118, z, Block::Stone);
                for y in 119..=122 {
                    layer.world.set(10, y, z, Block::Air);
                }
            }
            layer.revision += 1;
            layer.revisions.insert(ChunkPos::at(10, 7), layer.revision);
        }
        self.locations.take();
        self.online
            .insert(id, Connected::new(name, player, self.tick));
        Ok((
            Arrival {
                seed: layer.world.seed(),
                generator: layer.world.generator(),
                player,
                tick: self.tick,
                dimension: dim,
                completed: actor.journal.completed(),
                learned_recipes: actor.journal.learned_recipes(),
            },
            Baseline::default(),
        ))
    }
    pub fn leave(&mut self, id: &Id) {
        if let Some(mut p) = self.online.remove(id) {
            self.locations.take();
            p.player.reconcile_launch(None);
            let actor = self.explorers.entry(*id).or_default();
            let dim = actor.journey.dimension;
            let layer = self.layers.get_mut(&dim).unwrap();
            let life = &mut layer.life;
            life.leave_bed(&mut layer.world, actor);
            if let Some(ride) = actor.mount {
                life.depart_in(&mut layer.world, actor, p.player.feet);
                actor.reset_fall();
                // A clean disconnect saves a standing player without the
                // ticket that would otherwise trigger recovery on rejoin.
                if matches!(ride, Ride::Craft(_)) {
                    p.player.recover_ejection(&mut layer.world);
                    layer.recover_standing(&mut p.player);
                }
                self.sync_promotions(dim);
            } else {
                life.close(actor, p.player.feet);
            }
            self.offline.insert(*id, p.player);
        }
    }
    pub fn input(&self, id: &Id, input: Input) -> Result<()> {
        self.submit(id, input).map(|_| ())
    }
    // The session must end its batch at the first action. Test the real
    // inbox under the same lock, including after relocations and resets.
    pub(crate) fn submit(&self, id: &Id, input: Input) -> Result<(u64, bool)> {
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
        let p = self.online.get(id).context("Unknown player")?;
        // Already transmitted controls can arrive after the recipient
        // has moved worlds. Maintain FIFO numbering but spend nothing.
        let input = if input.epoch.is_some_and(|epoch| epoch != p.resolved.epoch) {
            p.input.released()
        } else {
            input
        };
        let mut inbox = p.inbox.lock().expect("player inbox");
        // Keep the wake edge even if a neutral packet supersedes motion before step().
        inbox.wake_requested |=
            self.explorers[id].interaction.resting() && (input.movement != [0, 0] || input.jump);
        let transition = inbox.pending.control_transition(input);
        // A private draw can deliver multiple presses around a release
        // before a single tick. Retain that release just like the sender.
        inbox.pending.submit(input);
        let sequence = inbox.pending.latest_sequence();
        inbox.input_at = self.tick;
        Ok((sequence, transition || inbox.pending.has_edges()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_skin(&mut self, id: Id, rgba: Vec<u8>) {
        use sha2::{Digest, Sha256};
        if let Some(peer) = self.online.get_mut(&id) {
            peer.skin =
                (rgba.len() == crate::SKIN_BYTES).then(|| (Sha256::digest(&rgba).into(), rgba));
        }
    }
    fn peer_views<'a>(
        observers: impl Iterator<Item = (&'a Explorer, &'a Connected)>,
        time: u64,
        skins: &mut SkinCache,
    ) -> Vec<Peer> {
        let peers: Vec<_> = observers
            .enumerate()
            .map(|(i, (actor, v))| Peer {
                session: v.session,
                epoch: v.resolved.epoch,
                gesture: actor.interaction.gesture(time).with_mount(actor.mount),
                armor: actor
                    .gear
                    .armor
                    .map(|piece| piece.map_or(0, |s| s.worn_appearance())),
                held: actor.pack.items.belt[v.player.slot]
                    .map(rustcraft_survival::Stack::public_cargo),
                swing: actor.swing,
                weapon_pose: actor.main_pose(),
                offhand: actor.offhand_view(),
                sneak: v.player.sneaking,
                pitch: v.player.pitch,
                skin: {
                    // Every new occupant needs one full texture. The same
                    // hash can recur after a departure or a missing layer.
                    let layer = v.skin.as_ref().map(|(hash, _)| (v.session, *hash));
                    let repeated = std::mem::replace(&mut skins[i], layer) == layer;
                    v.skin
                        .as_ref()
                        .map(|(_, data)| if repeated { vec![] } else { data.clone() })
                },
                name: v.name.clone(),
                feet: v.player.feet,
                yaw: v.player.yaw,
            })
            .collect();
        skins[peers.len()..].fill(None);
        peers
    }

    // Choose by distance only when crowded. Preserve key order for stable
    // skin slots, mounts, effects and lids, including ties at spawn.
    // Resolve each visible explorer once for gear, effects, lids and mounts.
    // The references cannot outlive this view of the current simulation.
    fn visible_peers(&self, id: &Id) -> Vec<(&Explorer, &Connected)> {
        let feet = self.online[id].player.feet;
        let c = center(&self.online[id].player);
        let dim = self.explorers[id].journey.dimension;
        // A dead driver stays at the death location until respawn, but
        // must not appear as a second rider over the promoted passenger.
        // Filter before assigning peer indices to gear, effects and skins.
        let visible = |actor: &Explorer, v: &Connected| {
            actor.vitals.health > 0
                || self.layers[&actor.journey.dimension]
                    .life
                    .fleet
                    .occupied_seat_at(v.player.feet)
                    .is_none()
        };
        if self.online.len() <= crate::MAX_PEERS + 1 {
            return self
                .online
                .iter()
                .filter(|(k, v)| *k != id && nearby(center(&v.player), c))
                .map(|(k, v)| (&self.explorers[k], v))
                .filter(|(actor, v)| actor.journey.dimension == dim && visible(actor, v))
                .collect();
        }
        let locations = &self
            .locations
            .get_or_init(|| {
                Population::new(
                    self.online
                        .iter()
                        .filter_map(|(&id, v)| {
                            let actor = &self.explorers[&id];
                            visible(actor, v).then(|| Location {
                                id,
                                dim: actor.journey.dimension,
                                chunk: center(&v.player),
                                feet: v.player.feet,
                            })
                        })
                        .collect(),
                )
            })
            .locations;
        // Score each candidate once, without walking the full explorer
        // tree for every observer. Locations follow the online BTreeMap's
        // ID order, so their indices break ties and restore stable slots.
        let mut nearest = Vec::with_capacity(locations.len());
        for (index, other) in locations.iter().enumerate() {
            if other.dim == dim && other.id != *id && nearby(other.chunk, c) {
                let [x, y, z] = other.feet;
                let distance =
                    (x - feet[0]).powi(2) + (y - feet[1]).powi(2) + (z - feet[2]).powi(2);
                let mount = self.explorers[id].mount;
                let shared = matches!(mount, Some(Ride::Horse(_)))
                    && mount == self.explorers[&other.id].mount;
                nearest.push((if shared { -1. } else { distance }, index));
            }
        }
        if nearest.len() > crate::MAX_PEERS {
            nearest.select_nth_unstable_by(crate::MAX_PEERS, |a, b| {
                a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))
            });
            nearest.truncate(crate::MAX_PEERS);
            nearest.sort_unstable_by_key(|&(_, index)| index);
        }
        nearest
            .into_iter()
            .map(|(_, index)| {
                let key = &locations[index].id;
                (&self.explorers[key], &self.online[key])
            })
            .collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn local_peers(&self, id: &Id, baseline: &mut Baseline) -> Vec<Peer> {
        let dim = self.explorers[id].journey.dimension;
        baseline.enter(dim);
        Self::peer_views(
            self.visible_peers(id).into_iter(),
            self.layers[&dim].life.time,
            &mut baseline.skins,
        )
    }

    pub fn frame(&self, id: &Id, baseline: &mut Baseline) -> Result<Frame> {
        let p = self.online.get(id).context("Unknown player")?;
        let dim = self.explorers[id].journey.dimension;
        let layer = &self.layers[&dim];
        let c = center(&p.player);
        let changed = [p.placement, p.mined]
            .into_iter()
            .flatten()
            .find(|receipt| receipt.sequence == p.resolved.through)
            .map(|receipt| receipt.cell)
            .or(p.blocking);
        let patches = baseline.patches(layer, dim, c, changed);
        let skins = &mut baseline.skins;
        let visible = self.visible_peers(id);
        let peers = Self::peer_views(visible.iter().copied(), layer.life.time, skins);
        let observers = visible.iter().map(|&(actor, _)| actor);
        let mut explorer = self
            .explorers
            .get(id)
            .context("Unknown survival player")?
            .clone();
        explorer.books = layer.life.book_view(&explorer, &p.player);
        let chest = layer.life.viewer_storage(&explorer);
        explorer.bundle_preview = layer.life.bundle_view(&explorer, chest.as_deref());
        let furnace = if let Station::Furnace(pos) = explorer.station {
            layer.life.furnace_at(pos).cloned()
        } else {
            None
        };
        let feet = p.player.feet;
        let shared = self
            .locations
            .get()
            .and_then(|population| population.views.get(&(dim, feet.map(f32::to_bits))));
        let entities = match (&explorer.station, shared) {
            (Station::Closed, Some(slot)) => slot.get_or_init(|| layer.life.visible(feet)).clone(),
            _ => layer.life.visible_for(feet, &explorer.station),
        };
        let mut elixirs =
            layer
                .life
                .elixir_view(p.player.feet, &entities, &explorer, observers.clone());
        elixirs.launch = p.player.launch_velocity();
        let mut open_chests = Vec::new();
        for chest in std::iter::once(&explorer)
            .chain(observers.clone())
            .filter_map(|actor| layer.life.open_chest(actor))
        {
            if !open_chests.contains(&chest) {
                open_chests.push(chest);
            }
        }
        // A delayed reader must still learn the result of its last input,
        // even after the sound has expired. Never infer it from a patch.
        let relevant = |receipt: &EditReceipt| {
            receipt.sequence == p.resolved.through
                || layer.life.time.wrapping_sub(receipt.tick) < rustcraft_voxel::SOUND_WINDOW
        };
        Ok(Frame {
            acknowledged: 1,
            resolved: p.resolved,
            open_chests,
            campfires: layer.life.campfire_view(p.player.feet),
            elixirs,
            brewing: layer.life.brewing_view(&explorer, p.player.feet),
            cages: layer.life.cage_views(&layer.world, p.player.feet),
            fish: layer.life.fish_view(p.player.feet, &entities),
            horses: layer
                .life
                .horse_view(p.player.feet, &entities, &explorer, observers),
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
            motion: p.player.kinematics(),
            mining_delay: explorer.mining_delay(),
            field_actions: p
                .field_actions
                .iter()
                .copied()
                .filter(|(tick, _)| {
                    layer.life.time.wrapping_sub(*tick) < rustcraft_voxel::SOUND_WINDOW
                })
                .collect(),
            placement: p.placement.filter(relevant),
            mined: p.mined.filter(relevant),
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
            chest,
            weather: layer.life.environment.weather,
            lightning: layer.life.environment.lightning,
            light: layer.life.nearest_light(p.player.feet),
            furnishings: layer
                .life
                .furnishing_view(&layer.world, p.player.feet, &explorer),
            encounter: layer
                .life
                .encounter_view(&layer.world, p.player.feet, &explorer),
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
