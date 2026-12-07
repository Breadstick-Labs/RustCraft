//! Deterministic geology simulation and its WebAssembly host interface.
mod abi;
mod geology;
mod replay;
mod save;
mod structure;
mod thermal;
mod world;
mod worldgen;

#[cfg(test)]
mod tests;

pub use abi::{
    advance, bonds, cells, day_phase, ground, heat, height, latest, oldest, paint, reset, seek,
    spawn_x, spawn_y, tick, width,
};
