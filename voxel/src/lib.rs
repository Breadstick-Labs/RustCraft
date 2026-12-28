//! Headless launch-world storage. Horizontal coordinates use Euclidean division,
//! including west and north of the origin. Positive Y points up.
mod block;
pub mod climate;
mod launch_terrain;
pub mod portals;
mod quarry;
pub mod realms;
mod sites;
mod spawners;
pub mod structures;
pub mod templates;
mod uplands;
pub use launch_terrain::launch_column;
pub use sites::{ChestSource, strongholds};
mod column;
mod generation;
mod save;
mod world;

pub use block::{
    Automation, Banner, BellMount, Block, CopperBulb, CopperFixture, CopperMaterial, CopperSound,
    CopperStatue, Coral, CoralForm, GardenDrop, GardenMaterial, GardenSound, GardenTool, Head,
    Patina, Tilt, signs, wood,
};
pub use column::{ChunkPos, Column, HEIGHT, WIDTH};
pub use generation::seed_from_text;
mod fluid;
pub use fluid::{Fluid, FluidKind};
mod generator;
pub use generator::{Generator, spawn};
pub use save::Snapshot;
pub use world::{BannerDesign, World};
pub mod lighting;
pub mod machines;
pub mod maps;
pub mod millwater;
pub mod player;
pub mod shape;
pub mod trees;
pub mod vehicles;
pub mod water;

/// Keep short world sounds across a sparse reply, up to one bite interval
/// (400 ms). This limits age independently from the per-listener caps.
pub const SOUND_WINDOW: u64 = 8;
