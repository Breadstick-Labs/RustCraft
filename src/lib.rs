//! Deterministic geology and survival simulation for the offline game.
mod abi;
mod game;
mod geology;
mod player;
#[cfg(test)]
mod replay;
mod save;
mod structure;
#[cfg(test)]
mod tests;
mod thermal;
mod world;
mod worldgen;
pub use abi::*;

#[cfg(not(target_arch = "wasm32"))]
pub mod crew;
#[cfg(not(target_arch = "wasm32"))]
pub mod expedition;
