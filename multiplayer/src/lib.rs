#[cfg(not(target_arch = "wasm32"))]
pub mod agent;
#[cfg(not(target_arch = "wasm32"))]
pub mod client;
pub mod commands;
#[cfg(not(target_arch = "wasm32"))]
pub mod host;
#[cfg(not(target_arch = "wasm32"))]
pub mod identity;
#[cfg(not(target_arch = "wasm32"))]
pub mod lan;
mod movement;
pub use movement::{TICK_DURATION, frame_ticks};
#[cfg(not(target_arch = "wasm32"))]
mod operators;
mod realm;
#[cfg(not(target_arch = "wasm32"))]
pub mod recovery;
#[cfg(not(target_arch = "wasm32"))]
pub use realm::checkpoint::{
    WorldAction,
    backup::{backup_world, restore_world},
    world_action,
};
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
    Arrival, Dimension, Edit, EditReceipt, Frame, Hello, Input, InputBuffer, MAX_ACKNOWLEDGED,
    MAX_FRAME, MAX_PEERS, MAX_WEB_PACKET, PROTOCOL, Patch, Peer, Request, Resolution, SKIN_BYTES,
    Scene, Welcome, web_proof,
};

/// Maximum admitted players. A view's peer budget is independent
/// of the number of players the world can host.
pub const MAX_PLAYERS: u32 = 1024;

/// A chat message must fit the host limit before whitespace is trimmed.
pub const MAX_CHAT_BYTES: usize = 256;
pub fn valid_chat_line(text: &str) -> bool {
    text.len() <= MAX_CHAT_BYTES && !text.chars().any(char::is_control)
}
