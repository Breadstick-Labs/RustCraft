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
/// The palette size is a quick filter. A separate registry digest checks
/// mappings, including equal-sized remaps. Bits 7 and 31 are native-only.
pub const PROTOCOL: u32 = ((rustcraft_voxel::Block::ALL.len() as u32) << 8) | 47;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const COMPACT_PROTOCOL: u32 = PROTOCOL | (1 << 7);
#[cfg(not(target_arch = "wasm32"))]
pub const AGENT_PROTOCOL: u32 = PROTOCOL | (1 << 31);

pub const SKIN_BYTES: usize = 64 * 64 * 4;
/// Per-view budget shared with the client's GPU skin arrays.
pub const MAX_PEERS: usize = 32;
pub const MAX_FRAME: usize = 2_000_000;
/// One codec tag plus a bounded snapshot, after the WebSocket login.
pub const MAX_WEB_PACKET: usize = MAX_FRAME + 1;
/// Maximum graphical inputs in flight, and thus in one ordered acknowledgement.
pub const MAX_ACKNOWLEDGED: u8 = 8;
pub use rustcraft_survival::travel::Dimension;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Edit {
    Mine([i32; 3]),
    Place([i32; 3]),
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Input {
    /// The scene in which a graphical client sampled the action. Trusted
    /// synchronous callers may submit directly against the current scene.
    pub epoch: Option<u64>,
    pub movement: [i8; 2],
    pub jump: bool,
    pub descend: bool,
    pub sprint: bool,
    /// A held spyglass follows the live camera, including ticks without
    /// a second Use press. The world checks the hand and target itself.
    #[serde(default)]
    pub scoping: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub slot: u8,
    pub edit: Option<Edit>,
    pub command: Option<rustcraft_survival::life::Command>,
}

impl Input {
    /// A bare placement hint also means Use. An explicit command wins.
    pub fn is_use(&self) -> bool {
        use rustcraft_survival::life::Command;
        matches!(self.command, Some(Command::Use | Command::RepeatUse))
            || self.command.is_none() && matches!(self.edit, Some(Edit::Place(_)))
    }

    /// Release buttons and movement without changing the camera or selected slot.
    pub(crate) fn released(self) -> Self {
        Self {
            epoch: self.epoch,
            yaw: self.yaw,
            pitch: self.pitch,
            slot: self.slot,
            ..Self::default()
        }
    }
}

/// The host samples movement once per tick. A local frame clock can also
/// supply controls for individual strides. Action edges keep their aim and slot.
#[derive(Default)]
pub struct InputBuffer {
    latest: Input,
    edges: std::collections::VecDeque<Edge>,
    sequence: u64,
    stationary_through: u64,
    pub(crate) applied: u64,
    pub(crate) use_sneak: Option<bool>,
    strides: crate::movement::Strides,
    tap: Option<Tap>,
    jump: bool,
}

#[derive(Clone, Copy)]
struct Edge {
    sequence: u64,
    input: Input,
    pulse: bool,
    approach: Option<Tap>,
    // A vertical jump can precede a press without any direction.
    jump: bool,
}

impl Edge {
    fn new(sequence: u64, input: Input, pulse: bool) -> Self {
        Self {
            sequence,
            input,
            pulse,
            approach: None,
            jump: false,
        }
    }
}

// A short step can finish while both the sender and the host are
// waiting to sample it. Releasing a modifier after stopping must not
// change the distance of that step.
#[derive(Clone, Copy)]
struct Tap {
    sequence: u64,
    slot: u8,
    yaw: f32,
    pitch: f32,
    movement: [i8; 2],
    descend: bool,
    sprint: bool,
}

impl Tap {
    fn apply(self, input: &mut Input) {
        input.movement = self.movement;
        input.descend = self.descend;
        input.sprint = self.sprint;
    }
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

    /// Preserve the start and interruption of a swing, even if the player
    /// returns to the same block before the next send.
    pub fn push_remote(&mut self, sample: Input) {
        let transition = match (self.latest.edit, sample.edit) {
            (Some(Edit::Mine(a)), Some(Edit::Mine(b))) => a != b,
            (Some(Edit::Mine(_)), _) => true,
            _ => false,
        };
        if transition || self.latest.slot != sample.slot {
            self.shorten_sweep(sample);
        }
        self.queue(sample, false, transition);
    }

    // A blocked window can see hundreds of targets or wheel steps between
    // presses. Keep the first, the switch away and the current aim. Never
    // cross a release, a tool change during mining or a completed step.
    fn shorten_sweep(&mut self, sample: Input) {
        let len = self.edges.len();
        if len < 3 || sample.command.is_some() {
            return;
        }
        // A held jump can accompany every target. A jump tap pinned
        // to an action after release must keep that action.
        let first = &self.edges[len - 3];
        if first.jump && !sample.jump {
            return;
        }
        let same_sweep = |edge: &Edge| {
            !edge.pulse
                && edge.approach.is_none()
                && edge.jump == first.jump
                && edge.input.jump == sample.jump
                && edge.input.command.is_none()
                && edge.input.epoch == sample.epoch
                && match (edge.input.edit, sample.edit) {
                    (Some(Edit::Mine(_)), Some(Edit::Mine(_))) => edge.input.slot == sample.slot,
                    (None, None) => true,
                    _ => false,
                }
        };
        if self.edges.iter().rev().take(3).all(same_sweep) {
            // A B C D becomes A B D. A B C B needs only the newer B.
            let second = self.edges[len - 2].input;
            let revisited = match (second.edit, sample.edit) {
                (Some(Edit::Mine(a)), Some(Edit::Mine(b))) => a == b,
                _ => second.slot == sample.slot,
            };
            self.edges.truncate(len - 1 - usize::from(revisited));
        }
    }

    /// Local draws and host requests have independent sequence spaces.
    /// An ordered batch acknowledges the last sample it actually covered.
    pub fn latest_sequence(&self) -> u64 {
        self.sequence
    }

    pub fn sampled_sequence(&self) -> u64 {
        self.applied
    }

    pub fn has_edges(&self) -> bool {
        !self.edges.is_empty()
    }

    /// A direction pressed and released between samples still owns one step.
    pub fn has_movement_tap(&self) -> bool {
        (self.latest.movement == [0, 0] && self.tap.is_some())
            || self.edges.iter().any(|edge| edge.approach.is_some())
    }

    pub(crate) fn control_transition(&self, input: Input) -> bool {
        let mine = |i: Input| match i.edit {
            Some(Edit::Mine(cell)) => Some(cell),
            _ => None,
        };
        mine(input) != mine(self.latest) || (input.jump && !self.latest.jump)
    }

    /// Sequence numbers are assigned by the receiving session, never decoded
    /// from a packet. Held values coalesce. An edge retains its own aim.
    pub(crate) fn enqueue(&mut self, sample: Input, pulse: bool) -> u64 {
        self.queue(sample, pulse, false)
    }

    fn queue(&mut self, sample: Input, pulse: bool, transition: bool) -> u64 {
        self.sequence = self.sequence.wrapping_add(1);
        let mut held = sample;
        let press = matches!(sample.edit, Some(Edit::Mine(_)))
            && !matches!(self.latest.edit, Some(Edit::Mine(_)));
        if pulse
            || transition
            || press
            || sample.command.is_some()
            || matches!(sample.edit, Some(Edit::Place(_)))
            || self.latest.slot != sample.slot
        {
            let edge = if self.edges.len() >= Self::LIMIT {
                self.edges.clear();
                self.strides = Default::default();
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
            self.edges.push_back(Edge::new(self.sequence, edge, pulse));
        }
        if pulse {
            self.latest = held.released();
            return self.sequence;
        }
        // Repeated redraws of a held key are not new taps. Otherwise a
        // release lingers for an extra tick on high refresh rate displays.
        if held.movement != [0, 0] && (held.movement != self.latest.movement || self.tap.is_some())
        {
            self.tap = Some(Tap {
                sequence: self.sequence,
                slot: held.slot,
                yaw: held.yaw,
                pitch: held.pitch,
                movement: held.movement,
                descend: held.descend,
                sprint: held.sprint,
            });
        }
        self.jump |= held.jump && !self.latest.jump;
        self.latest = Input {
            command: None,
            edit: held.edit.filter(|e| matches!(e, Edit::Mine(_))),
            ..held
        };
        self.sequence
    }

    pub(crate) fn suspend(&mut self) -> Input {
        let neutral = self.latest.released();
        self.reset(neutral);
        neutral
    }

    /// Clear incompatible edges without reusing any sequence numbers.
    pub fn reset(&mut self, latest: Input) {
        *self = Self {
            latest,
            sequence: self.sequence,
            applied: self.sequence,
            ..Default::default()
        };
    }

    // A single simulation step can receive several owner draws or host
    // requests. A stationary press closes its approach before later steps
    // arrive, just as it does while waiting for a send slot.
    pub(crate) fn submit(&mut self, input: Input) {
        self.push_remote(input);
        if input.movement == [0, 0]
            && (input.is_use()
                || matches!(
                    input.command,
                    Some(rustcraft_survival::life::Command::Attack)
                )
                || matches!(input.edit, Some(Edit::Mine(_))))
            && self.finish_approach([0, 0], self.jump || input.jump)
        {
            self.jump = false;
        }
    }

    fn stationary(&self) -> Option<&Edge> {
        self.edges
            .front()
            .filter(|edge| edge.sequence <= self.stationary_through)
    }

    // Both the camera and simulation look at the same next edge. Only
    // sample() advances the queue and acknowledges the input.
    pub(crate) fn preview(&self) -> Input {
        let edge = self.edges.front();
        let mut input = edge.map_or(self.latest, |edge| edge.input);
        if !edge.is_some_and(|edge| edge.pulse) {
            let tap = if let Some(press) = self.stationary() {
                input.jump = press.jump || (press.input.jump && self.latest.jump);
                press.approach
            } else {
                input.jump = self.jump || self.latest.jump;
                input.movement = self.latest.movement;
                self.tap
            };
            input.descend = self.latest.descend;
            input.sprint = self.latest.sprint;
            if let Some(tap) = tap {
                tap.apply(&mut input);
            }
        }
        input
    }

    // Only the in-process owner knows how much of the tick was drawn.
    // A press belongs to the first new stride. Holding continues via latest.
    pub(crate) fn record_strides(&mut self, count: usize) {
        for i in 0..count {
            if self.strides[i].is_none() {
                self.strides[i] = Some(self.stride_controls());
                if let Some(press) = self.edges.front_mut()
                    && press.sequence <= self.stationary_through
                {
                    press.approach = None;
                    press.jump = false;
                } else {
                    self.tap = None;
                    self.jump = false;
                }
            }
        }
    }

    // A held key follows the live camera. A completed step belongs
    // to the heading at release, even if the player has since turned.
    fn completed_tap(&self) -> Option<Tap> {
        if let Some(press) = self.stationary() {
            return press.approach;
        }
        self.tap.filter(|_| {
            self.latest.movement == [0, 0] && !self.edges.front().is_some_and(|edge| edge.pulse)
        })
    }

    fn stride_controls(&self) -> crate::movement::Controls {
        Input {
            yaw: self.completed_tap().map_or(self.latest.yaw, |tap| tap.yaw),
            ..self.preview()
        }
        .into()
    }

    pub(crate) fn strides(&self, local: bool) -> crate::movement::Strides {
        let mut strides = self.strides;
        // A later action keeps its own ray. Do not overwrite a stride
        // that the local owner has already seen.
        if self.completed_tap().is_some() || (local && !self.edges.is_empty()) {
            let controls = self.stride_controls();
            for stride in &mut strides {
                stride.get_or_insert(controls);
            }
        }
        strides
    }

    pub(crate) fn restore_owner_view(&self, player: &mut Player, restore_look: bool) {
        player.slot = usize::from(self.latest.slot);
        if restore_look {
            player.yaw = self.latest.yaw.rem_euclid(std::f32::consts::TAU);
            player.pitch = self.latest.pitch.clamp(-1.54, 1.54);
        }
    }

    /// Pin a finished step and its jump to the first applicable action.
    /// Only an actual press can close the approach. In particular, another
    /// frame of held mining must not consume a step or postpone a release.
    /// A true result means the sender can queue through this sequence and
    /// the next live sample no longer needs to carry the pending jump.
    pub fn finish_approach(&mut self, last_sent: [i8; 2], jump: bool) -> bool {
        if !self.edges.back().is_some_and(|edge| {
            edge.sequence == self.sequence
                && (edge.input.command.is_some() || edge.input.edit.is_some())
        }) {
            return false;
        }
        // When all strides are on screen, the front press cannot carry a
        // late tap. A second queued press still has its own tick to move.
        let shown = usize::from(self.strides[2].is_some());
        if self.edges.len() == shown {
            return false;
        }
        let last_stationary = std::mem::replace(&mut self.stationary_through, self.sequence);
        let tap = self
            .tap
            .take()
            .filter(|tap| tap.movement != last_sent || self.applied < last_stationary);
        // A jump alone can ride an unsent slot selection, but never an
        // older press. Close the action even when both feet stayed still.
        if (tap.is_some() || jump)
            && let Some(edge) = self.edges.iter_mut().skip(shown).find(|edge| match tap {
                Some(step) => edge.sequence >= step.sequence,
                None => {
                    edge.sequence > last_stationary
                        && (edge.sequence == self.sequence
                            || (edge.input.command.is_none() && edge.input.edit.is_none()))
                }
            })
        {
            edge.approach = tap;
            edge.jump = jump;
        }
        true
    }

    /// A menu cancels unsent movement without discarding a click or slot.
    pub fn cancel_tap(&mut self) {
        self.tap = None;
        for edge in &mut self.edges {
            edge.approach = None;
            edge.jump = false;
        }
    }

    /// Send one queued action as of a stationary press. The sequence limit
    /// includes any earlier slot changes. Leave newer taps and controls
    /// untouched for the next packet.
    pub fn take_stationary(&mut self) -> Option<Input> {
        let first = self.edges.front_mut()?;
        if first.sequence > self.stationary_through {
            return None;
        }
        if let Some(tap) = first.approach
            && tap.sequence < first.sequence
            && (tap.yaw != first.input.yaw || tap.descend != first.input.descend)
        {
            // The press still owns its original sequence and stance.
            first.approach = None;
            self.applied = tap.sequence;
            let mut step = Input {
                slot: tap.slot,
                jump: std::mem::take(&mut first.jump),
                yaw: tap.yaw,
                pitch: tap.pitch,
                ..first.input.released()
            };
            tap.apply(&mut step);
            return Some(step);
        }
        let edge = self.edges.pop_front()?;
        self.applied = edge.sequence;
        let mut sample = Input {
            movement: [0, 0],
            jump: edge.jump,
            ..edge.input
        };
        if let Some(tap) = edge.approach {
            // Matching heading and stance fit in a single packet.
            tap.apply(&mut sample);
        } else if sample.edit.is_none()
            && sample.command.is_none()
            && let Some(next) = self.edges.front_mut()
            && let Some(tap) = next.approach
            && tap.sequence < next.sequence
        {
            // Coalesce an earlier slot selection with a movement-only
            // sample. Never fold the motion of a later action into it.
            next.approach = None;
            self.applied = tap.sequence;
            sample.jump |= std::mem::take(&mut next.jump);
            sample.yaw = tap.yaw;
            sample.pitch = tap.pitch;
            tap.apply(&mut sample);
        }
        Some(sample)
    }

    /// A client sends one stance per packet, so send the stance of the
    /// queued Use with its aim. The next sample resumes live controls.
    pub fn sample(&mut self) -> Input {
        let step = self.completed_tap();
        let held = self.edges.is_empty();
        let mut input = self.sample_for_tick();
        // A held target has no new press to aim. Keep the step's heading
        // until the stop restores the current camera.
        if let Some(step) = step
            && (held || (input.command.is_none() && input.edit.is_none()))
        {
            input.yaw = step.yaw;
        }
        if let Some(sneak) = self.use_sneak {
            input.descend = sneak;
        }
        input
    }

    pub(crate) fn sample_for_tick(&mut self) -> Input {
        let input = self.preview();
        let edge = self
            .edges
            .pop_front()
            .unwrap_or_else(|| Edge::new(self.sequence, self.latest, false));
        self.applied = edge.sequence;
        // The ray belongs to the Use press, even if this step came from
        // an earlier tap with a different stance.
        self.use_sneak = edge.input.is_use().then_some(edge.input.descend);
        // If all three strides were already shown, a late tap must
        // survive into the next tick instead of being silently discarded.
        if !edge.pulse && edge.sequence > self.stationary_through && self.strides[2].is_none() {
            self.tap = None;
            self.jump = false;
        }
        self.strides = Default::default();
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
    /// Personal progress at admission. A pickup can already have changed it
    /// by the time the first simulation snapshot reaches this client.
    pub completed: rustcraft_survival::progress::Completed,
    pub learned_recipes: usize,
}
#[derive(Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub name: String,
    pub key: [u8; 32],
    pub signature: Vec<u8>,
    /// Length-prefixed in the former directory ticket slot, so both sides
    /// can still decode an incompatible hello and report a version error.
    pub registry: Vec<u8>,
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
    /// Desktop and browser clients check the spawn before entering the world.
    pub fn into_arrival(self) -> anyhow::Result<Arrival> {
        match self {
            Self::Ready(arrival) => {
                anyhow::ensure!(arrival.player.valid(), "Invalid spawn");
                Ok(arrival)
            }
            Self::Rejected(reason) => anyhow::bail!("{reason}"),
            Self::Agent => anyhow::bail!("Expected a graphical game session"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    /// Stable while a player remains connected. Zero is reserved for
    /// local previews and never sent for a remote player.
    pub session: u64,
    /// Changes on discontinuities, including short teleports.
    pub epoch: u64,
    pub gesture: rustcraft_survival::life::Gesture,
    pub armor: [u16; 4],
    pub held: Option<rustcraft_survival::Stack>,
    pub offhand: Option<rustcraft_survival::life::Offhand>,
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
impl Peer {
    pub fn valid(&self) -> bool {
        use rustcraft_survival::life::combat::{LAST_GUARD_POSE, spear};
        !self.name.is_empty()
            && self.swing <= 6
            && self
                .held
                .is_none_or(rustcraft_survival::Stack::valid_public_cargo)
            && self.gesture.bed.is_none_or(|(head, foot)| {
                head[1] == foot[1]
                    && head[0]
                        .abs_diff(foot[0])
                        .saturating_add(head[2].abs_diff(foot[2]))
                        <= 1
                    && head
                        .into_iter()
                        .zip(self.feet)
                        .all(|(cell, feet)| (cell as f32 - feet).abs() < 9.)
            })
            && self
                .gesture
                .meal_tick
                .is_none_or(|tick| u64::from(tick) <= rustcraft_survival::life::MEAL_TICKS)
            && self.weapon_pose.is_none_or(|pose| {
                pose <= LAST_GUARD_POSE
                    || (pose <= spear::EXPIRED
                        && self.held.is_some_and(|s| spear::profile(s.id).is_some()))
            })
            && self.offhand.is_none_or(|left| {
                left.valid() && (left.pose.is_none() || self.weapon_pose.is_none())
            })
            && self.pitch.is_finite()
            && self.yaw.is_finite()
            && self.feet.iter().all(|n| n.is_finite())
            && self
                .skin
                .as_ref()
                .is_none_or(|data| data.is_empty() || data.len() == SKIN_BYTES)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Patch {
    pub x: i32,
    pub z: i32,
    /// Merge these cells into the column. First delivery includes all edits.
    pub cells: Vec<(u32, u16)>,
}

/// The last control sample the simulation actually processed. The connection
/// numbers requests from one, independently of render frames and player IDs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    pub through: u64,
    pub sampled_at: u64,
    pub epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditReceipt {
    pub sequence: u64,
    pub tick: u64,
    pub state: u16,
    pub cell: [i32; 3],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Frame {
    /// Number of consecutive requests covered since the preceding frame.
    /// Each connection starts with an empty window at Welcome.
    pub acknowledged: u8,
    pub resolved: Resolution,
    pub collections: Vec<rustcraft_survival::life::Collection>,
    pub leads: Vec<rustcraft_survival::life::LeadView>,
    pub cages: Vec<rustcraft_survival::life::CageView>,
    pub village: rustcraft_survival::life::recovery::VillageView,
    pub horses: rustcraft_survival::life::horses::HorseView,
    pub fish: rustcraft_survival::life::schools::FishView,
    pub elixirs: rustcraft_survival::life::ElixirView,
    pub brewing: rustcraft_survival::life::BrewingView,
    pub interaction: rustcraft_survival::life::Interaction,
    pub mining_cell: Option<[i32; 3]>,
    /// These transient fields are absent from checkpoints.
    pub motion: rustcraft_voxel::player::Kinematics,
    pub mining_delay: u8,
    /// A recent owner cue can outlive the action that caused it. Only a
    /// sequence match can confirm a pending edit.
    pub placement: Option<EditReceipt>,
    /// Owner-only removal. The state is the block before the edit.
    pub mined: Option<EditReceipt>,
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
    pub explorer: rustcraft_survival::life::Explorer,
    pub entities: Vec<rustcraft_survival::life::ActorView>,
    /// Sorted entity IDs for the courtship marker. Never includes an owner ID.
    pub courting: Vec<u64>,
    pub clock: u64,
    pub simulation_clock: u64,
    pub blast_effects: Vec<(u64, [i32; 3])>,
    pub notes: Vec<rustcraft_voxel::machines::Note>,
    pub devices: Vec<rustcraft_voxel::machines::DeviceEvent>,
    pub light: Option<[i32; 3]>,
    pub furnace: Option<rustcraft_survival::Furnace>,
    pub open_chests: Vec<rustcraft_survival::life::OpenChest>,
    pub campfires: rustcraft_survival::life::CampfireView,
    pub chest: Option<Vec<Option<rustcraft_survival::Stack>>>,
    pub weather: rustcraft_survival::environment::Weather,
    pub lightning: Option<rustcraft_survival::environment::Lightning>,
}

/// The network view adds fields omitted by the shared checkpoint types.
/// Keep the field order in sync with `Frame::scene` below.
#[derive(Deserialize)]
pub struct Scene {
    pub(crate) frame: Frame,
    pub(crate) personal_storage: [Option<rustcraft_survival::Stack>; 27],
    home_emeralds: bool,
    pub(crate) inscriptions: rustcraft_survival::furnishings::InscriptionView,
    pub(crate) glow: Vec<([i32; 3], [bool; 2])>,
    banners: rustcraft_survival::furnishings::BannerView,
    books: rustcraft_survival::life::BookView,
    bundle_preview: rustcraft_survival::life::BundleView,
    shelves: rustcraft_survival::furnishings::ShelfView,
    pots: rustcraft_survival::furnishings::PotView,
}

impl Frame {
    /// A denied place has no matching result, even if a previous click
    /// succeeded at the very same cell with the same material.
    pub fn placed(&self) -> Option<EditReceipt> {
        self.placement
            .filter(|p| p.sequence == self.resolved.through)
    }

    /// Borrow the host's view for the duration of the write. The receiver
    /// checks ordered map entries before converting them to local state.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub(crate) fn scene(&self) -> impl Serialize + '_ {
        let signs = &self.furnishings.signs;
        (
            self,
            self.explorer.ender_slots(),
            self.explorer.journey.home_emeralds,
            signs.inscriptions(&self.explorer),
            signs.glowing_faces(),
            &self.furnishings.banners,
            &self.explorer.books,
            &self.explorer.bundle_preview,
            &self.furnishings.shelves,
            &self.furnishings.pots,
        )
    }

    pub fn from_scene(scene: Scene) -> Option<Self> {
        use rustcraft_survival::life::{Body, Collection, Creature, Life};
        let mut frame = scene.frame;
        frame.collections.truncate(Collection::LIMIT);
        frame.leads.truncate(Life::VIEW_LIMIT);
        frame.explorer.journey.home_emeralds = scene.home_emeralds;
        if !frame.furnishings.valid_display_view()
            || !(1..=MAX_ACKNOWLEDGED).contains(&frame.acknowledged)
            || frame.resolved.sampled_at > frame.tick
            || frame
                .placement
                .zip(frame.mined)
                .is_some_and(|(placed, mined)| placed.sequence == mined.sequence)
            || [frame.placement, frame.mined]
                .into_iter()
                .flatten()
                .any(|p| {
                    p.sequence == 0
                        || p.sequence > frame.resolved.through
                        || p.tick > frame.simulation_clock
                        || !(frame.generator.min_y()..frame.generator.max_y()).contains(&p.cell[1])
                        || p.cell[0].unsigned_abs().max(p.cell[2].unsigned_abs()) > 16_001_000
                        || rustcraft_voxel::Block::from_state_id(p.state)
                            .is_none_or(|b| b == rustcraft_voxel::Block::Air)
                })
            || !frame.player.valid()
            || frame.peers.len() > MAX_PEERS
            || frame.peers.iter().enumerate().any(|(i, peer)| {
                peer.session == 0
                    || !peer.valid()
                    || frame.peers[..i].iter().any(|p| p.session == peer.session)
            })
            || frame.explorer.journey.emerald_market(frame.generator) != scene.home_emeralds
            || !rustcraft_survival::life::CageView::valid(&frame.cages)
            || !frame.village.valid()
            || !frame.village.equipment_matches(&frame.entities)
            || !frame.village.names.iter().all(|(id, _)| {
                frame
                    .entities
                    .iter()
                    .take(Life::VIEW_LIMIT)
                    .any(|e| e.id == *id && e.can_be_named())
            })
            || !frame.village.fox_items.iter().all(|(id, item)| {
                frame.entities.iter().take(Life::VIEW_LIMIT).any(|e| {
                    e.id == *id
                        && e.health > 0
                        && matches!(
                            e.body,
                            Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                        )
                        && e.fox_find()
                            .is_none_or(|code| *item == rustcraft_survival::Stack::one(code))
                })
            })
            || !frame.village.allay_items.iter().all(|(id, _)| {
                frame.entities.iter().take(Life::VIEW_LIMIT).any(|e| {
                    e.id == *id
                        && e.health > 0
                        && e.allay().holding
                        && matches!(e.body, Body::Creature(Creature::Allay))
                })
            })
            || frame.entities.iter().take(Life::VIEW_LIMIT).any(|e| {
                if !e.valid_for_play() {
                    return true;
                }
                // The pose already rejects delivery without a reference item.
                e.allay().holding && frame.village.allay_item(e.id).is_none()
            })
            || !frame.village.traders.iter().all(|stock| {
                frame.entities.iter().take(Life::VIEW_LIMIT).any(|e| {
                    e.id == stock.id
                        && e.health > 0
                        && matches!(e.body, Body::Creature(Creature::WanderingTrader))
                })
            })
            || !frame
                .village
                .farmers
                .iter()
                .all(|s| s.valid(&frame.entities))
            || !frame
                .village
                .orders
                .windows(2)
                .all(|pair| pair[0].id < pair[1].id)
            || !frame
                .village
                .orders
                .iter()
                .all(|o| o.valid(&frame.entities))
            || !frame
                .horses
                .valid(&frame.entities, &frame.explorer, frame.peers.len())
            || !frame.fish.valid(&frame.entities)
            || !frame
                .elixirs
                .valid(&frame.entities, frame.peers.len(), frame.simulation_clock)
        {
            return None;
        }
        frame.explorer.gear.visible_frost(frame.elixirs.frost);
        frame.explorer.visible_blindness(frame.elixirs.blindness);
        if !frame
            .player
            .restore_kinematics(frame.motion, frame.elixirs.launch)
        {
            return None;
        }
        Life::refresh_deck(&mut frame.player, &frame.entities);
        frame.validate_station()?;
        if !frame
            .explorer
            .receive_inscriptions(&mut frame.furnishings.signs, scene.inscriptions)
            || !frame.furnishings.signs.receive_glow(scene.glow)
            || frame.open_chests.len() > MAX_PEERS + 1
            || frame.open_chests.len() > frame.peers.len() + 1
            || !scene.books.valid()
            || !scene
                .bundle_preview
                .valid_for(&frame.explorer, frame.chest.as_deref())
            || !Life::valid_campfire_view(&frame.campfires)
        {
            return None;
        }
        frame.explorer.restore_ender_slots(scene.personal_storage);
        frame.explorer.books = scene.books;
        frame.explorer.bundle_preview = scene.bundle_preview;
        frame.furnishings.receive_banners(scene.banners)?;
        frame.furnishings.receive_shelves(scene.shelves)?;
        frame.furnishings.receive_pots(scene.pots)?;
        Some(frame)
    }

    fn validate_station(&mut self) -> Option<()> {
        use rustcraft_survival::life::Station;
        if !self
            .brewing
            .apply(&mut self.explorer, self.player.feet, self.simulation_clock)
        {
            return None;
        }
        let valid_slots = |n| {
            self.chest
                .as_ref()
                .is_some_and(|slots| slots.len() == n && slots.iter().flatten().all(|s| s.valid()))
        };
        if matches!(self.explorer.station, Station::Hopper(_)) && !valid_slots(5) {
            return None;
        }
        if matches!(
            self.explorer.station,
            Station::Dropper(_) | Station::Crafter(..)
        ) && !valid_slots(9)
        {
            return None;
        }
        if let Station::Crafter(_, mask) = self.explorer.station
            && (mask > 511
                || self
                    .chest
                    .as_ref()?
                    .iter()
                    .enumerate()
                    .any(|(i, s)| s.is_some() && mask & (1 << i) != 0))
        {
            return None;
        }
        if let Station::Horse(id) = self.explorer.station {
            use rustcraft_survival::life::{Body, Ride, horses};
            let gear = self.horses.animal(id)?;
            let mount = self.entities.iter().find(|e| {
                e.id == id
                    && e.health > 0
                    && matches!(e.body, Body::Creature(k) if k.tack_station())
            })?;
            if id == 0
                || !gear.tame
                || gear.jockey.is_some()
                || !matches!(
                    (gear.rider, self.explorer.mount),
                    (None, None) | (Some(0), Some(Ride::Horse(_)))
                )
                || !horses::tack_in_reach(self.player.feet, mount.at)
                || if gear.cargo_slots == 0 {
                    self.chest.is_some()
                } else {
                    !valid_slots(usize::from(gear.cargo_slots))
                }
            {
                return None;
            }
        }
        if let Station::HopperCart(id) | Station::ChestCart(id) = self.explorer.station {
            use rustcraft_survival::life::Body;
            // Vehicle ids and creature ids are separate namespaces.
            let mut carts = self
                .entities
                .iter()
                .filter(|e| e.id == id && matches!(e.body, Body::Vehicle(..)));
            let vehicle = carts.next()?;
            if id == 0
                || carts.next().is_some()
                || !matches!(vehicle.body, Body::Vehicle(k, yaw) if self.explorer.station.accepts_vehicle(k) && yaw.is_finite() && valid_slots(if k.hopper() { 5 } else { 27 }))
                || !rustcraft_survival::life::cart_in_reach(self.player.feet, vehicle.at)
            {
                return None;
            }
        }
        Some(())
    }

    #[cfg(test)]
    pub(crate) fn decode_scene(&self) -> anyhow::Result<Scene> {
        let bytes = postcard::to_allocvec(&self.scene())?;
        let (scene, rest) = postcard::take_from_bytes(&bytes)?;
        anyhow::ensure!(rest.is_empty(), "Trailing scene data");
        Ok(scene)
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

pub(crate) mod compact;

/// Use a separate signing domain from the QUIC session exporter. Never sign
/// arbitrary bytes supplied by a server as a native player proof.
pub fn web_proof(nonce: &[u8; 32]) -> Vec<u8> {
    [b"rustcraft-web-login-v1".as_slice(), nonce].concat()
}
