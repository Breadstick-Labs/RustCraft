#[cfg(not(target_arch = "wasm32"))]
use anyhow::{Result, ensure};
#[cfg(not(target_arch = "wasm32"))]
use quinn::{RecvStream, SendStream};
use rustcraft_voxel::player::Player;
#[cfg(not(target_arch = "wasm32"))]
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use tokio::io::AsyncReadExt;

/// Discovery and the join handshake use the same game revision. Bump it for
/// incompatible changes, even when the preview's release label stays the same.
/// The palette size guards state IDs. Bits 7 and 31 select native modes only.
pub const PROTOCOL: u32 = ((rustcraft_voxel::Block::ALL.len() as u32) << 8) | 25;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const COMPACT_PROTOCOL: u32 = PROTOCOL | (1 << 7);
#[cfg(not(target_arch = "wasm32"))]
pub const AGENT_PROTOCOL: u32 = PROTOCOL | (1 << 31);

pub const SKIN_BYTES: usize = 64 * 64 * 4;
/// Per-view budget shared with the client's GPU skin arrays.
pub const MAX_PEERS: usize = 32;
pub const MAX_FRAME: usize = 2_000_000;
pub use rustcraft_survival::travel::Dimension;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Edit {
    Mine([i32; 3]),
    Place([i32; 3]),
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Input {
    pub movement: [i8; 2],
    pub jump: bool,
    pub descend: bool,
    pub sprint: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub slot: u8,
    pub edit: Option<Edit>,
    pub command: Option<rustcraft_survival::life::Command>,
}

impl Input {
    /// Release buttons and movement without changing the camera or selected slot.
    pub(crate) fn released(self) -> Self {
        Self {
            yaw: self.yaw,
            pitch: self.pitch,
            slot: self.slot,
            ..Self::default()
        }
    }
}

/// Continuous movement is sampled at the host tick. Action edges keep their original aim and slot.
#[derive(Default)]
pub struct InputBuffer {
    latest: Input,
    edges: std::collections::VecDeque<(u64, Input, bool)>,
    sequence: u64,
    pub(crate) applied: u64,
    tap: Option<[i8; 2]>,
    jump: bool,
}

impl From<Input> for InputBuffer {
    fn from(latest: Input) -> Self {
        Self {
            latest,
            ..Default::default()
        }
    }
}

impl InputBuffer {
    const LIMIT: usize = 64;

    /// One sample followed by neutral controls, even if the controller stops reading.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn pulse(&mut self, sample: Input) {
        self.enqueue(sample, true);
    }

    pub fn push(&mut self, sample: Input) {
        self.enqueue(sample, false);
    }

    /// Sequence numbers are assigned by the receiving session, never decoded
    /// from a packet. Held values coalesce. An edge retains its own aim.
    pub(crate) fn enqueue(&mut self, sample: Input, pulse: bool) -> u64 {
        self.sequence = self.sequence.wrapping_add(1);
        let mut held = sample;
        let press = matches!(sample.edit, Some(Edit::Mine(_)))
            && !matches!(self.latest.edit, Some(Edit::Mine(_)));
        if pulse
            || press
            || sample.command.is_some()
            || matches!(sample.edit, Some(Edit::Place(_)))
            || self.latest.slot != sample.slot
        {
            let edge = if self.edges.len() >= Self::LIMIT {
                self.edges.clear();
                self.tap = None;
                self.jump = false;
                held = sample.released();
                Input {
                    command: Some(rustcraft_survival::life::Command::CancelWeapon),
                    ..held
                }
            } else {
                sample
            };
            self.edges.push_back((self.sequence, edge, pulse));
        }
        if pulse {
            self.latest = held.released();
            return self.sequence;
        }
        if held.movement != [0, 0] {
            self.tap = Some(held.movement);
        }
        self.jump |= held.jump;
        self.latest = Input {
            command: None,
            edit: held.edit.filter(|e| matches!(e, Edit::Mine(_))),
            ..held
        };
        self.sequence
    }

    pub(crate) fn reset(&mut self, latest: Input) {
        *self = Self {
            latest,
            sequence: self.sequence,
            applied: self.sequence,
            ..Default::default()
        };
    }

    // Both the camera and simulation look at the same next edge. Only
    // sample() advances the queue and acknowledges the input.
    pub(crate) fn preview(&self) -> Input {
        let (_, mut input, pulse) =
            self.edges
                .front()
                .copied()
                .unwrap_or((self.sequence, self.latest, false));
        if !pulse {
            input.movement = if self.latest.movement == [0, 0] {
                self.tap.unwrap_or_default()
            } else {
                self.latest.movement
            };
            input.jump = self.jump || self.latest.jump;
            input.descend = self.latest.descend;
            input.sprint = self.latest.sprint;
        }
        input
    }

    pub fn sample(&mut self) -> Input {
        let input = self.preview();
        let (sequence, pulse) = self
            .edges
            .pop_front()
            .map_or((self.sequence, false), |(sequence, _, pulse)| {
                (sequence, pulse)
            });
        self.applied = sequence;
        if !pulse {
            self.tap = None;
            self.jump = false;
        }
        input
    }
}
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub input: Input,
    pub chat: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Arrival {
    pub seed: u64,
    pub generator: rustcraft_voxel::Generator,
    pub dimension: Dimension,
    pub tick: u64,
    pub player: Player,
}
#[derive(Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub name: String,
    pub key: [u8; 32],
    pub signature: Vec<u8>,
    pub ticket: Vec<u8>,
    pub code: String,
    pub skin: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
pub enum Welcome {
    Ready(Arrival),
    Rejected(String),
    Agent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    pub gesture: rustcraft_survival::life::Gesture,
    pub armor: [u16; 4],
    pub held: Option<rustcraft_survival::Stack>,
    /// Ticks remaining in the six-tick hand animation.
    pub swing: u8,
    pub weapon_pose: Option<u8>,
    pub sneak: bool,
    pub pitch: f32,
    /// None uses the default. Empty reuses the last skin at this peer index.
    pub skin: Option<Vec<u8>>,
    pub name: String,
    pub feet: [f32; 3],
    pub yaw: f32,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Patch {
    pub x: i32,
    pub z: i32,
    /// Merge these cells into the column. First delivery includes all edits.
    pub cells: Vec<(u32, u16)>,
}

pub type Frame = ProtocolFrame<()>;
type PersonalStorage = [Option<rustcraft_survival::Stack>; 27];

/// The network view carries the owner's 27 personal slots before the explorer.
#[derive(Debug, Serialize, Deserialize)]
pub struct ProtocolFrame<P> {
    /// Sent alongside the base frame and validated before display.
    #[serde(skip)]
    pub collections: Vec<rustcraft_survival::life::Collection>,
    #[serde(skip)]
    pub leads: Vec<rustcraft_survival::life::LeadView>,
    #[serde(skip)]
    pub village: rustcraft_survival::life::recovery::VillageView,
    #[serde(skip)]
    pub horses: rustcraft_survival::life::horses::HorseView,
    #[serde(skip)]
    pub fish: rustcraft_survival::life::schools::FishView,
    #[serde(skip)]
    pub elixirs: rustcraft_survival::life::ElixirView,
    #[serde(skip)]
    pub brewing: rustcraft_survival::life::BrewingView,
    pub interaction: rustcraft_survival::life::Interaction,
    pub mining_cell: Option<[i32; 3]>,
    /// Most recent accepted placement by this client (simulation tick, block state).
    pub placement: Option<(u64, u16)>,
    /// Owner-only, oldest first, at most one per tick during SOUND_WINDOW.
    pub field_actions: Vec<(u64, rustcraft_survival::life::FieldAction)>,
    pub furnishings: rustcraft_survival::furnishings::Furnishings,
    pub encounter: rustcraft_survival::encounter::View,
    pub generator: rustcraft_voxel::Generator,
    pub chat: Vec<String>,
    pub tick: u64,
    pub player: Player,
    pub peers: Vec<Peer>,
    pub patches: Vec<Patch>,
    pub(crate) personal_storage: P,
    pub explorer: rustcraft_survival::life::Explorer,
    pub entities: Vec<rustcraft_survival::life::Entity>,
    /// Sorted entity IDs for the courtship marker. Never includes an owner ID.
    pub courting: Vec<u64>,
    pub clock: u64,
    pub simulation_clock: u64,
    pub blast_effects: Vec<(u64, [i32; 3])>,
    pub notes: Vec<rustcraft_voxel::machines::Note>,
    pub devices: Vec<rustcraft_voxel::machines::DeviceEvent>,
    pub light: Option<[i32; 3]>,
    pub furnace: Option<rustcraft_survival::Furnace>,
    #[serde(skip)]
    pub open_chests: Vec<rustcraft_survival::life::OpenChest>,
    #[serde(skip)]
    pub campfires: rustcraft_survival::life::CampfireView,
    pub chest: Option<Vec<Option<rustcraft_survival::Stack>>>,
    pub weather: rustcraft_survival::environment::Weather,
    pub lightning: Option<rustcraft_survival::environment::Lightning>,
}

type VillageSnapshot<P> = (
    ProtocolFrame<P>,
    Vec<rustcraft_survival::life::Collection>,
    Vec<rustcraft_survival::life::LeadView>,
    rustcraft_survival::life::recovery::VillageView,
);

type HorseSnapshot<P> = (
    (VillageSnapshot<P>, bool),
    rustcraft_survival::life::horses::HorseView,
);
type FishSnapshot<P> = (
    HorseSnapshot<P>,
    rustcraft_survival::life::schools::FishView,
);
type QuarrySnapshot<P> = (
    FishSnapshot<P>,
    Vec<rustcraft_survival::life::villagers::MasonOrders>,
);

type ElixirSnapshot<P> = (QuarrySnapshot<P>, rustcraft_survival::life::ElixirView);
type StandSnapshot<P> = (ElixirSnapshot<P>, rustcraft_survival::life::BrewingView);
type BlockSnapshot = (
    ChestSnapshot,
    rustcraft_survival::furnishings::BannerView,
    rustcraft_survival::life::BookView,
    rustcraft_survival::life::CampfireView,
    rustcraft_survival::furnishings::ShelfView,
);
type ChestSnapshot = (
    GlowSnapshot<PersonalStorage>,
    Vec<rustcraft_survival::life::OpenChest>,
);
type GlowSnapshot<P> = (InscriptionSnapshot<P>, Vec<([i32; 3], [bool; 2])>);
type InscriptionSnapshot<P> = (
    StandSnapshot<P>,
    rustcraft_survival::furnishings::InscriptionView,
);

impl<P> ProtocolFrame<P> {
    // Move the scene intact when adding or extracting personal storage.
    fn with_storage<T>(self, personal_storage: T) -> ProtocolFrame<T> {
        ProtocolFrame {
            personal_storage,
            collections: self.collections,
            leads: self.leads,
            village: self.village,
            horses: self.horses,
            fish: self.fish,
            elixirs: self.elixirs,
            brewing: self.brewing,
            interaction: self.interaction,
            mining_cell: self.mining_cell,
            placement: self.placement,
            field_actions: self.field_actions,
            furnishings: self.furnishings,
            encounter: self.encounter,
            generator: self.generator,
            chat: self.chat,
            tick: self.tick,
            player: self.player,
            peers: self.peers,
            patches: self.patches,
            explorer: self.explorer,
            entities: self.entities,
            courting: self.courting,
            clock: self.clock,
            simulation_clock: self.simulation_clock,
            blast_effects: self.blast_effects,
            notes: self.notes,
            devices: self.devices,
            light: self.light,
            furnace: self.furnace,
            open_chests: self.open_chests,
            campfires: self.campfires,
            chest: self.chest,
            weather: self.weather,
            lightning: self.lightning,
        }
    }
}

impl Frame {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn chest_frame(self) -> ProtocolFrame<PersonalStorage> {
        let storage = *self.explorer.ender_slots();
        self.with_storage(storage)
    }

    pub fn with_trials(
        (scene, pots): (BlockSnapshot, rustcraft_survival::furnishings::PotView),
    ) -> Option<Self> {
        let mut frame = Self::with_blocks(scene)?;
        frame.furnishings.receive_pots(pots)?;
        Some(frame)
    }

    pub fn with_blocks((scene, banners, books, campfires, shelves): BlockSnapshot) -> Option<Self> {
        let mut frame = Self::with_chests(scene)?;
        frame.furnishings.receive_banners(banners)?;
        frame.furnishings.receive_shelves(shelves)?;
        if !books.valid() || !rustcraft_survival::life::Life::valid_campfire_view(&campfires) {
            return None;
        }
        frame.explorer.books = books;
        frame.campfires = campfires;
        Some(frame)
    }

    pub fn with_chests((snapshot, lids): ChestSnapshot) -> Option<Self> {
        let mut frame = ProtocolFrame::with_glow_ink(snapshot)?;
        if lids.len() > MAX_PEERS + 1 || lids.len() > frame.peers.len() + 1 {
            return None;
        }
        frame.open_chests = lids;
        frame.explorer.restore_ender_slots(frame.personal_storage);
        Some(frame.with_storage(()))
    }
}

impl<P> ProtocolFrame<P> {
    pub fn with_glow_ink((snapshot, glow): GlowSnapshot<P>) -> Option<Self> {
        let mut frame = Self::with_inscriptions(snapshot)?;
        frame.furnishings.signs.receive_glow(glow).then_some(frame)
    }

    pub fn with_inscriptions((snapshot, signs): InscriptionSnapshot<P>) -> Option<Self> {
        let mut frame = Self::with_stand(snapshot)?;
        if !frame
            .explorer
            .receive_inscriptions(&mut frame.furnishings.signs, signs)
        {
            return None;
        }
        Some(frame)
    }

    pub fn with_stand((snapshot, brewing): StandSnapshot<P>) -> Option<Self> {
        let mut frame = Self::with_elixirs(snapshot)?;
        if !brewing.apply(
            &mut frame.explorer,
            frame.player.feet,
            frame.simulation_clock,
        ) {
            return None;
        }
        let valid_slots = |n| {
            frame
                .chest
                .as_ref()
                .is_some_and(|slots| slots.len() == n && slots.iter().flatten().all(|s| s.valid()))
        };
        if matches!(
            frame.explorer.station,
            rustcraft_survival::life::Station::Hopper(_)
        ) && !valid_slots(5)
        {
            return None;
        }
        use rustcraft_survival::life::Station;
        if matches!(
            frame.explorer.station,
            Station::Dropper(_) | Station::Crafter(..)
        ) && !valid_slots(9)
        {
            return None;
        }
        if let Station::Crafter(_, mask) = frame.explorer.station
            && (mask > 511
                || frame
                    .chest
                    .as_ref()?
                    .iter()
                    .enumerate()
                    .any(|(i, s)| s.is_some() && mask & (1 << i) != 0))
        {
            return None;
        }
        if let rustcraft_survival::life::Station::HopperCart(id) = frame.explorer.station {
            use rustcraft_survival::life::Body;
            // Vehicle ids and creature ids are separate namespaces.
            let mut carts = frame
                .entities
                .iter()
                .filter(|e| e.id == id && matches!(e.body, Body::Vehicle(..)));
            let vehicle = carts.next()?;
            if id == 0
                || carts.next().is_some()
                || !matches!(vehicle.body, Body::Vehicle(k, yaw) if k.fixed_slots() && yaw.is_finite() && valid_slots(if k.hopper() { 5 } else { 27 }))
                || !rustcraft_survival::life::cart_in_reach(frame.player.feet, vehicle.at)
            {
                return None;
            }
        }
        frame.brewing = brewing;
        Some(frame)
    }

    pub fn with_elixirs((snapshot, elixirs): ElixirSnapshot<P>) -> Option<Self> {
        let mut frame = Self::with_quarry(snapshot)?;
        if !elixirs.valid(&frame.entities, frame.peers.len(), frame.simulation_clock) {
            return None;
        }
        frame.explorer.gear.visible_frost(elixirs.frost);
        frame.player.reconcile_launch(elixirs.launch);
        frame.elixirs = elixirs;
        Some(frame)
    }

    pub fn with_quarry((snapshot, orders): QuarrySnapshot<P>) -> Option<Self> {
        let mut frame = Self::with_fish(snapshot)?;
        if orders.len() > rustcraft_survival::life::Life::VIEW_LIMIT
            || !orders.windows(2).all(|pair| pair[0].id < pair[1].id)
            || !orders.iter().all(|o| o.valid(&frame.entities))
        {
            return None;
        }
        frame.village.orders = orders;
        Some(frame)
    }

    pub fn with_fish((snapshot, fish): FishSnapshot<P>) -> Option<Self> {
        let mut frame = Self::with_horses(snapshot)?;
        if !fish.valid(&frame.entities) {
            return None;
        }
        frame.fish = fish;
        Some(frame)
    }

    pub fn with_horses((snapshot, horses): HorseSnapshot<P>) -> Option<Self> {
        let mut frame = Self::with_emeralds(snapshot)?;
        if !horses.valid(&frame.entities, &frame.explorer, frame.peers.len()) {
            return None;
        }
        frame.horses = horses;
        Some(frame)
    }

    pub fn with_emeralds((snapshot, home): (VillageSnapshot<P>, bool)) -> Option<Self> {
        let mut frame = Self::with_village(snapshot)?;
        frame.explorer.journey.home_emeralds = home;
        (frame.explorer.journey.emerald_market(frame.generator) == home).then_some(frame)
    }

    pub fn with_village((frame, events, leads, village): VillageSnapshot<P>) -> Option<Self> {
        if !village.valid() {
            return None;
        }
        let mut frame = Self::with_scene((frame, events, leads));
        frame.village = village;
        Some(frame)
    }

    pub fn with_scene(
        (frame, events, mut leads): (
            Self,
            Vec<rustcraft_survival::life::Collection>,
            Vec<rustcraft_survival::life::LeadView>,
        ),
    ) -> Self {
        let mut frame = Self::with_collections((frame, events));
        leads.truncate(rustcraft_survival::life::Life::VIEW_LIMIT);
        frame.leads = leads;
        frame
    }

    pub fn with_collections(
        (mut frame, mut events): (Self, Vec<rustcraft_survival::life::Collection>),
    ) -> Self {
        events.truncate(rustcraft_survival::life::Collection::LIMIT);
        frame.collections = events;
        frame
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub async fn send<T: Serialize>(s: &mut SendStream, v: &T) -> Result<()> {
    send_packet(s, v, false).await
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn send_packet<T: Serialize>(
    s: &mut SendStream,
    v: &T,
    compact: bool,
) -> Result<()> {
    let bytes = postcard::to_allocvec(v)?;
    ensure!(bytes.len() <= MAX_FRAME, "Frame too large");
    let packed = if compact { compact::pack(&bytes) } else { None };
    let flag = if packed.is_some() { compact::FLAG } else { 0 };
    let data = packed.as_deref().unwrap_or(&bytes);
    s.write_all(&(flag | data.len() as u32).to_be_bytes())
        .await?;
    s.write_all(data).await?;
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
pub async fn receive<T: DeserializeOwned>(r: &mut RecvStream, limit: usize) -> Result<T> {
    read_packet(r, limit, false).await
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn read_packet<T: DeserializeOwned>(
    r: &mut RecvStream,
    limit: usize,
    compact: bool,
) -> Result<T> {
    let (len, packed) = compact::header(r.read_u32().await?, limit, compact)?;
    let mut data = vec![0; len];
    r.read_exact(&mut data).await?;
    if packed {
        data = compact::expand(&data, limit)?;
    }
    let (value, rest) = postcard::take_from_bytes(&data)?;
    ensure!(rest.is_empty(), "Unexpected trailing frame bytes");
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod compact;

/// Use a separate signing domain from the QUIC session exporter. Never sign
/// arbitrary bytes supplied by a server as a native player proof.
pub fn web_proof(nonce: &[u8; 32]) -> Vec<u8> {
    [b"rustcraft-web-login-v1".as_slice(), nonce].concat()
}
