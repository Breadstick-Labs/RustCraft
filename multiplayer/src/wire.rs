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

// Protocol 24 includes interaction state, public gestures and partially served cakes.
pub const PROTOCOL: u32 = 24;
// An optional graphical handshake. Discovery, unextended players and text
// sessions keep their protocol-24 packets byte for byte.
pub const COLLECTION_PROTOCOL: u32 = PROTOCOL | (1 << 30);
// Earlier protocol-24 clients reject unexpected trailing bytes. Only
// exchange additional scene data when the handshake opted in to it.
pub const SCENE_PROTOCOL: u32 = COLLECTION_PROTOCOL | (1 << 29);
// Resident condition, visible gear and cage variants. Never append this
// section to a frame negotiated by an earlier scene client.
pub const VILLAGE_PROTOCOL: u32 = SCENE_PROTOCOL | (1 << 28);
/// Acknowledges both new terrain generators, emerald states and Bit notes.
/// The extension appends the home market even when playing in another realm.
pub const EMERALD_PROTOCOL: u32 = VILLAGE_PROTOCOL | (1 << 27);

/// Same frame layout, with concrete and wool shapes and guitar notes.
pub const SHAPE_PROTOCOL: u32 = EMERALD_PROTOCOL | (1 << 25);

/// Genuine horse bodies and rider links require agreement on both ends.
pub const EQUESTRIAN_PROTOCOL: u32 = SHAPE_PROTOCOL | (1 << 26);

/// Acknowledges generator 13, cutter station and input-bound requests.
pub const CUTTER_PROTOCOL: u32 = EQUESTRIAN_PROTOCOL | (1 << 24);

/// A wall reaches half a cell above its base and can contain a water source.
/// No earlier block represents its collision, connections and liquid together.
pub const WALL_PROTOCOL: u32 = CUTTER_PROTOCOL | (1 << 23);

/// Opt into living fish, their items and the tropical pattern side channel.
pub const FISH_PROTOCOL: u32 = WALL_PROTOCOL | (1 << 21);

/// Woodlands and Nether groves have distinct terrain and persistent states.
/// The fish side channel is still the last field of the snapshot.
pub const TIMBER_PROTOCOL: u32 = FISH_PROTOCOL | (1 << 22);

/// Adds the quarry palettes and saved geological generation choices.
/// Only clients supporting this tier receive visible mason orders.
pub const QUARRY_PROTOCOL: u32 = TIMBER_PROTOCOL | (1 << 20);

/// Bounded clouds, coated shots and visible status effects.
pub const ELIXIR_PROTOCOL: u32 = QUARRY_PROTOCOL | (1 << 19);

/// Four-way gates, paired panels and bamboo extend only the registries,
/// device sounds and supported terrain. The snapshot tail is unchanged.
pub const JOINERY_PROTOCOL: u32 = ELIXIR_PROTOCOL | (1 << 17);

/// Adds an owner's stand fuel and nearby brewing completions.
pub const STAND_PROTOCOL: u32 = JOINERY_PROTOCOL | (1 << 16);

/// Switches add saved block poses and species sounds. Keep the brewing snapshot.
pub const SWITCH_PROTOCOL: u32 = STAND_PROTOCOL | (1 << 15);
/// Lush terrain, plants, and soil have new state IDs. The frame
/// continues to end with the current brewing data.
pub const GARDEN_PROTOCOL: u32 = SWITCH_PROTOCOL | (1 << 18);

/// Reuses the current frame tail. Only compatible readers can receive
/// the five-slot window or the new terrain and item identifiers.
pub const HOPPER_PROTOCOL: u32 = GARDEN_PROTOCOL | (1 << 14);

/// A sparse reverse face, editor side and dyes follow the brewing data.
/// An earlier peer still receives the complete packet it negotiated.
pub const INSCRIPTION_PROTOCOL: u32 = HOPPER_PROTOCOL | (1 << 13);

/// Glow squid use the existing entity and aquatic cage fields. Earlier
/// clients still get a squid appearance and cannot act on a hidden cage.
/// The new scene ends with the sparse list of glowing sign faces.
pub const GLOW_SQUID_PROTOCOL: u32 = INSCRIPTION_PROTOCOL | (1 << 12);

/// Reef walls and floor fans share a stack. Their terrain state is
/// recipient-specific, while the existing inscription snapshot is unchanged.
pub const CORAL_PROTOCOL: u32 = GLOW_SQUID_PROTOCOL | (1 << 11);
/// Copper uses the same scene as coral. This tier enables additional
/// block and stack identities, trumpet voices and accepted surface actions.
pub const COPPER_PROTOCOL: u32 = CORAL_PROTOCOL | (1 << 10);

/// Bee homes and their residents reuse the existing inscription scene.
pub const APIARY_PROTOCOL: u32 = COPPER_PROTOCOL | (1 << 9);
/// Public lid positions follow the existing scene, never private slots.
pub const CHEST_PROTOCOL: u32 = APIARY_PROTOCOL | (1 << 8);

// Native transport option only. The scene is still the chest snapshot.
// An older server rejects this hello before consuming the admission ticket.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const COMPACT_PROTOCOL: u32 = CHEST_PROTOCOL | (1 << 7);

/// Same scene as chest clients. Acknowledges generator IDs 28 through 30.
pub const LANDMARK_PROTOCOL: u32 = CHEST_PROTOCOL | (1 << 6);
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const LANDMARK_COMPACT_PROTOCOL: u32 = COMPACT_PROTOCOL | (1 << 6);
/// Natural terrain uses IDs 31 and 32. Older readers still understand landmark saves.
pub const NATURAL_PROTOCOL: u32 = LANDMARK_PROTOCOL | (1 << 5);
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const NATURAL_COMPACT_PROTOCOL: u32 = LANDMARK_COMPACT_PROTOCOL | (1 << 5);

/// Configured structure cages in generators 35 and 36 reuse the chest scene.
/// Bits 4 and 3 are already part of the original protocol number (24).
pub const CAGE_PROTOCOL: u32 = NATURAL_PROTOCOL | (1 << 2);
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const CAGE_COMPACT_PROTOCOL: u32 = NATURAL_COMPACT_PROTOCOL | (1 << 2);
/// Append banners, books, campfires and shelves after chest lids. Require agreement on the
/// append-only state count before sending later block and item identities.
/// Older servers reject unknown hellos before admission, so mismatched
/// palettes can fall back to the fixed height set in either direction.
/// Bit 29 alone distinguishes this family from the original, collection
/// and text protocols. The low byte remains available for transport flags.
pub const BLOCK_PROTOCOL: u32 =
    (1 << 29) | ((rustcraft_voxel::Block::ALL.len() as u32) << 8) | PROTOCOL;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const COMPACT_BLOCK_PROTOCOL: u32 = BLOCK_PROTOCOL | (1 << 7);

/// Generators 41 through 45 add ore deposits and new landmark materials.
/// Keep the state count in bits 8..24 and the native transport bit independent.
pub const VEIN_PROTOCOL: u32 = BLOCK_PROTOCOL | (1 << 28) | (1 << 27);
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const VEIN_COMPACT_PROTOCOL: u32 = VEIN_PROTOCOL | (1 << 7);

/// Trial rooms, ocean archaeology and new terrain features change cells on 46.
/// Leave the negotiated palette and native compact flag untouched.
pub const TRIAL_PROTOCOL: u32 = VEIN_PROTOCOL | (1 << 26);
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const TRIAL_COMPACT_PROTOCOL: u32 = TRIAL_PROTOCOL | (1 << 7);

/// Signed world heights and generator-relative u32 cell indices. Postcard
/// encodes previous in-range indices with the same unsigned varint bytes.
pub const HEIGHT_PROTOCOL: u32 = CAGE_PROTOCOL | (1 << 1);
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const HEIGHT_COMPACT_PROTOCOL: u32 = CAGE_COMPACT_PROTOCOL | (1 << 1);

/// The compact transport is stripped by FrameProtocol before scene selection.
/// The trial tier appends visible pottery designs to the block scene.
pub fn supports_trials(protocol: u32) -> bool {
    protocol == TRIAL_PROTOCOL
}

/// All palette-capable generations carry the full block furnishing tail.
pub fn supports_blocks(protocol: u32) -> bool {
    matches!(protocol, BLOCK_PROTOCOL | VEIN_PROTOCOL | TRIAL_PROTOCOL)
}

pub fn supports_chests(protocol: u32) -> bool {
    matches!(
        protocol,
        CHEST_PROTOCOL
            | LANDMARK_PROTOCOL
            | NATURAL_PROTOCOL
            | CAGE_PROTOCOL
            | HEIGHT_PROTOCOL
            | BLOCK_PROTOCOL
            | VEIN_PROTOCOL
            | TRIAL_PROTOCOL
    )
}

pub(crate) fn item_set(protocol: u32) -> rustcraft_survival::ItemSet {
    use rustcraft_survival::ItemSet;
    match protocol {
        #[cfg(not(target_arch = "wasm32"))]
        AGENT_PROTOCOL => ItemSet::Current,
        BLOCK_PROTOCOL | VEIN_PROTOCOL | TRIAL_PROTOCOL => ItemSet::Current,
        HEIGHT_PROTOCOL | CAGE_PROTOCOL | NATURAL_PROTOCOL | LANDMARK_PROTOCOL | CHEST_PROTOCOL
        | APIARY_PROTOCOL => ItemSet::Chest,
        COPPER_PROTOCOL => ItemSet::Copper,
        CORAL_PROTOCOL => ItemSet::Coral,
        GLOW_SQUID_PROTOCOL => ItemSet::GlowSquid,
        INSCRIPTION_PROTOCOL => ItemSet::Inscriptions,
        HOPPER_PROTOCOL => ItemSet::Hoppers,
        GARDEN_PROTOCOL => ItemSet::Garden,
        SWITCH_PROTOCOL => ItemSet::Switches,
        STAND_PROTOCOL => ItemSet::Stillroom,
        JOINERY_PROTOCOL => ItemSet::Joinery,
        ELIXIR_PROTOCOL => ItemSet::Elixirs,
        QUARRY_PROTOCOL => ItemSet::Quarry,
        TIMBER_PROTOCOL => ItemSet::Timber,
        FISH_PROTOCOL => ItemSet::Fish,
        WALL_PROTOCOL => ItemSet::Walls,
        CUTTER_PROTOCOL => ItemSet::Cutters,
        EQUESTRIAN_PROTOCOL => ItemSet::Horses,
        SHAPE_PROTOCOL => ItemSet::Shapes,
        EMERALD_PROTOCOL => ItemSet::Emeralds,
        _ => ItemSet::Original,
    }
}

pub fn supports_glow_ink(protocol: u32) -> bool {
    supports_inscriptions(protocol) && item_set(protocol).supports_glow_squid()
}

pub fn supports_inscriptions(protocol: u32) -> bool {
    matches!(
        protocol,
        INSCRIPTION_PROTOCOL
            | GLOW_SQUID_PROTOCOL
            | CORAL_PROTOCOL
            | COPPER_PROTOCOL
            | APIARY_PROTOCOL
            | CHEST_PROTOCOL
            | LANDMARK_PROTOCOL
            | NATURAL_PROTOCOL
            | CAGE_PROTOCOL
            | HEIGHT_PROTOCOL
            | BLOCK_PROTOCOL
            | VEIN_PROTOCOL
            | TRIAL_PROTOCOL
    )
}

pub fn supports_stands(protocol: u32) -> bool {
    matches!(
        protocol,
        STAND_PROTOCOL
            | SWITCH_PROTOCOL
            | GARDEN_PROTOCOL
            | HOPPER_PROTOCOL
            | INSCRIPTION_PROTOCOL
            | GLOW_SQUID_PROTOCOL
            | CORAL_PROTOCOL
            | COPPER_PROTOCOL
            | APIARY_PROTOCOL
            | CHEST_PROTOCOL
            | LANDMARK_PROTOCOL
            | NATURAL_PROTOCOL
            | CAGE_PROTOCOL
            | HEIGHT_PROTOCOL
            | BLOCK_PROTOCOL
            | VEIN_PROTOCOL
            | TRIAL_PROTOCOL
    )
}

pub fn supports_elixirs(protocol: u32) -> bool {
    matches!(protocol, ELIXIR_PROTOCOL | JOINERY_PROTOCOL) || supports_stands(protocol)
}

pub fn supports_quarry(protocol: u32) -> bool {
    protocol == QUARRY_PROTOCOL || supports_elixirs(protocol)
}

pub fn supports_horses(protocol: u32) -> bool {
    matches!(
        protocol,
        EQUESTRIAN_PROTOCOL
            | CUTTER_PROTOCOL
            | WALL_PROTOCOL
            | FISH_PROTOCOL
            | TIMBER_PROTOCOL
            | QUARRY_PROTOCOL
            | ELIXIR_PROTOCOL
            | JOINERY_PROTOCOL
            | STAND_PROTOCOL
            | SWITCH_PROTOCOL
            | GARDEN_PROTOCOL
            | HOPPER_PROTOCOL
            | INSCRIPTION_PROTOCOL
            | GLOW_SQUID_PROTOCOL
            | CORAL_PROTOCOL
            | COPPER_PROTOCOL
            | APIARY_PROTOCOL
            | CHEST_PROTOCOL
            | LANDMARK_PROTOCOL
            | NATURAL_PROTOCOL
            | CAGE_PROTOCOL
            | HEIGHT_PROTOCOL
            | BLOCK_PROTOCOL
            | VEIN_PROTOCOL
            | TRIAL_PROTOCOL
    )
}

pub fn supports_emeralds(protocol: u32) -> bool {
    matches!(
        protocol,
        EMERALD_PROTOCOL
            | SHAPE_PROTOCOL
            | EQUESTRIAN_PROTOCOL
            | CUTTER_PROTOCOL
            | WALL_PROTOCOL
            | FISH_PROTOCOL
            | TIMBER_PROTOCOL
            | QUARRY_PROTOCOL
            | ELIXIR_PROTOCOL
            | JOINERY_PROTOCOL
            | STAND_PROTOCOL
            | SWITCH_PROTOCOL
            | GARDEN_PROTOCOL
            | HOPPER_PROTOCOL
            | INSCRIPTION_PROTOCOL
            | GLOW_SQUID_PROTOCOL
            | CORAL_PROTOCOL
            | COPPER_PROTOCOL
            | APIARY_PROTOCOL
            | CHEST_PROTOCOL
            | LANDMARK_PROTOCOL
            | NATURAL_PROTOCOL
            | CAGE_PROTOCOL
            | HEIGHT_PROTOCOL
            | BLOCK_PROTOCOL
            | VEIN_PROTOCOL
            | TRIAL_PROTOCOL
    )
}

pub fn previous_protocol(current: u32) -> Option<u32> {
    match current {
        #[cfg(not(target_arch = "wasm32"))]
        TRIAL_COMPACT_PROTOCOL => Some(VEIN_COMPACT_PROTOCOL),
        #[cfg(not(target_arch = "wasm32"))]
        VEIN_COMPACT_PROTOCOL => Some(COMPACT_BLOCK_PROTOCOL),
        #[cfg(not(target_arch = "wasm32"))]
        COMPACT_BLOCK_PROTOCOL => Some(HEIGHT_COMPACT_PROTOCOL),
        #[cfg(not(target_arch = "wasm32"))]
        HEIGHT_COMPACT_PROTOCOL => Some(CAGE_COMPACT_PROTOCOL),
        #[cfg(not(target_arch = "wasm32"))]
        CAGE_COMPACT_PROTOCOL => Some(NATURAL_COMPACT_PROTOCOL),
        #[cfg(not(target_arch = "wasm32"))]
        NATURAL_COMPACT_PROTOCOL => Some(LANDMARK_COMPACT_PROTOCOL),
        #[cfg(not(target_arch = "wasm32"))]
        LANDMARK_COMPACT_PROTOCOL => Some(COMPACT_PROTOCOL),
        #[cfg(not(target_arch = "wasm32"))]
        COMPACT_PROTOCOL => Some(CHEST_PROTOCOL),
        HEIGHT_PROTOCOL => Some(CAGE_PROTOCOL),
        CAGE_PROTOCOL => Some(NATURAL_PROTOCOL),
        NATURAL_PROTOCOL => Some(LANDMARK_PROTOCOL),
        LANDMARK_PROTOCOL => Some(CHEST_PROTOCOL),
        TRIAL_PROTOCOL => Some(VEIN_PROTOCOL),
        VEIN_PROTOCOL => Some(BLOCK_PROTOCOL),
        BLOCK_PROTOCOL => Some(HEIGHT_PROTOCOL),
        CHEST_PROTOCOL => Some(APIARY_PROTOCOL),
        APIARY_PROTOCOL => Some(COPPER_PROTOCOL),
        COPPER_PROTOCOL => Some(CORAL_PROTOCOL),
        CORAL_PROTOCOL => Some(GLOW_SQUID_PROTOCOL),
        GLOW_SQUID_PROTOCOL => Some(INSCRIPTION_PROTOCOL),
        INSCRIPTION_PROTOCOL => Some(HOPPER_PROTOCOL),
        HOPPER_PROTOCOL => Some(GARDEN_PROTOCOL),
        GARDEN_PROTOCOL => Some(SWITCH_PROTOCOL),
        SWITCH_PROTOCOL => Some(STAND_PROTOCOL),
        STAND_PROTOCOL => Some(JOINERY_PROTOCOL),
        JOINERY_PROTOCOL => Some(ELIXIR_PROTOCOL),
        ELIXIR_PROTOCOL => Some(QUARRY_PROTOCOL),
        QUARRY_PROTOCOL => Some(TIMBER_PROTOCOL),
        TIMBER_PROTOCOL => Some(FISH_PROTOCOL),
        FISH_PROTOCOL => Some(WALL_PROTOCOL),
        WALL_PROTOCOL => Some(CUTTER_PROTOCOL),
        CUTTER_PROTOCOL => Some(EQUESTRIAN_PROTOCOL),
        EQUESTRIAN_PROTOCOL => Some(SHAPE_PROTOCOL),
        SHAPE_PROTOCOL => Some(EMERALD_PROTOCOL),
        EMERALD_PROTOCOL => Some(VILLAGE_PROTOCOL),
        VILLAGE_PROTOCOL => Some(SCENE_PROTOCOL),
        SCENE_PROTOCOL => Some(COLLECTION_PROTOCOL),
        COLLECTION_PROTOCOL => Some(PROTOCOL),
        _ => None,
    }
}
// A distinct handshake prevents an older host from sending a full world to a text client.
#[cfg(not(target_arch = "wasm32"))]
pub const AGENT_PROTOCOL: u32 = PROTOCOL | (1 << 31);
pub const SKIN_BYTES: usize = 64 * 64 * 4;
/// Per-view budget shared with older clients and their GPU skin arrays.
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

impl Welcome {
    /// Pre-extension hosts reject the handshake before consuming a ticket.
    /// Never retry a failed admission, a timeout or an authentication error.
    pub fn protocol_rejected(&self) -> bool {
        matches!(self, Self::Rejected(reason) if reason.starts_with("Incompatible game protocol."))
    }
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

/// Postcard is positional. A unit writes zero bytes for the original protocol.
/// The chest extension already shipped with 27 slots just before the explorer.
#[derive(Debug, Serialize, Deserialize)]
pub struct ProtocolFrame<P> {
    /// Sent alongside the base frame only after both ends opt in.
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
    // Change only the negotiated prefix. Move the arrays and vectors intact.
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
    /// The item set belongs to this connection. It is omitted from the
    /// serialized Explorer and must be restored after every packet.
    pub fn with_protocol(mut self, protocol: u32) -> Self {
        self.explorer.item_set = item_set(protocol);
        self
    }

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
