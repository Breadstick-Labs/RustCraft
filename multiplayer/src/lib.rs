#[cfg(not(target_arch = "wasm32"))]
pub mod agent;
#[cfg(not(target_arch = "wasm32"))]
pub mod client;
#[cfg(not(target_arch = "wasm32"))]
pub mod host;
#[cfg(not(target_arch = "wasm32"))]
pub mod identity;
#[cfg(not(target_arch = "wasm32"))]
pub mod lan;
mod movement;
pub use movement::TICK_DURATION;
#[cfg(not(target_arch = "wasm32"))]
mod operators;
mod realm;
#[cfg(not(target_arch = "wasm32"))]
pub use realm::checkpoint::backup::{backup_world, restore_world};
#[cfg(not(target_arch = "wasm32"))]
pub use realm::guests::{Guest, Guests};
pub use realm::{
    Simulation,
    embedded::{Embedded, SlotState},
    session::{Cursor, LocalSession, RuleOptions, Updates},
    simulation::{ActionResult, Change, PlayerView, Tick},
};
mod wire;
pub use wire::{
    APIARY_PROTOCOL, BLOCK_PROTOCOL, CAGE_PROTOCOL, CHEST_PROTOCOL, COLLECTION_PROTOCOL,
    COPPER_PROTOCOL, CORAL_PROTOCOL, CUTTER_PROTOCOL, ELIXIR_PROTOCOL, EMERALD_PROTOCOL,
    EQUESTRIAN_PROTOCOL, FISH_PROTOCOL, GARDEN_PROTOCOL, GLOW_SQUID_PROTOCOL, HEIGHT_PROTOCOL,
    HOPPER_PROTOCOL, Hello, INSCRIPTION_PROTOCOL, JOINERY_PROTOCOL, LANDMARK_PROTOCOL, MAX_FRAME,
    NATURAL_PROTOCOL, QUARRY_PROTOCOL, Request, SCENE_PROTOCOL, SHAPE_PROTOCOL, STAND_PROTOCOL,
    SWITCH_PROTOCOL, TIMBER_PROTOCOL, TRIAL_PROTOCOL, VEIN_PROTOCOL, VILLAGE_PROTOCOL,
    WALL_PROTOCOL, Welcome, previous_protocol, supports_blocks, supports_chests, supports_elixirs,
    supports_emeralds, supports_glow_ink, supports_horses, supports_inscriptions, supports_quarry,
    supports_stands, supports_trials, web_proof,
};
pub use wire::{
    Arrival, Dimension, Edit, Frame, Input, InputBuffer, MAX_PEERS, PROTOCOL, Patch, Peer,
    SKIN_BYTES,
};

/// Admission matches the directory. A view's peer budget is independent
/// of the number of players the world can host.
pub const MAX_PLAYERS: u32 = 1024;

/// A chat message must fit the host limit before whitespace is trimmed.
pub const MAX_CHAT_BYTES: usize = 256;
pub fn valid_chat_line(text: &str) -> bool {
    text.len() <= MAX_CHAT_BYTES && !text.chars().any(char::is_control)
}
