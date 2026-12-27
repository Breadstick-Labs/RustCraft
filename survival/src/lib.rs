pub mod channel;
mod crafting;
pub mod creative;
mod crossbow;
pub mod dragon;
pub mod eggs;
pub mod encounter;
pub mod environment;
mod equipment;
pub mod eyes;
pub mod fish;
mod furnace;
pub mod furnishings;
mod interaction;
mod inventory;
pub mod labels;
pub mod life;
pub mod migration;
mod mining;
pub mod orchard;
pub mod placement;
pub mod progress;
pub mod registry;
pub use registry::wire_fingerprint;
pub mod rules;
pub mod stations;
pub mod stonecutting;
pub mod trim;
pub mod workshop;
pub(crate) use equipment::use_tool;
pub use equipment::{
    Durability, Equipment, EquipmentKind, contact_wear, equipment, wear_on_hit, wear_tool,
};
pub use mining::{Harvest, harvest};
mod vitals;
pub use interaction::{Pack, Slot};
pub use vitals::{Difficulty, Vitals};

pub use crafting::{CraftGrid, Ingredient, Recipe};
pub use furnace::Furnace;
pub use inventory::{Inventory, Stack};

pub struct ItemDef {
    pub id: u16,
    pub name: &'static str,
    /// Stable source keys at metadata zero. A missing key means the item
    /// has no form in that namespace.
    pub block_key: Option<&'static str>,
    pub item_key: Option<&'static str>,
    pub limit: u8,
    /// Total damage that breaks a fresh item. Zero means it never wears.
    pub wear: u16,
    pub equipment: Equipment,
    pub fuel: u16,
}

include!(concat!(env!("OUT_DIR"), "/launch.rs"));

pub fn item(id: u16) -> Option<&'static ItemDef> {
    ITEMS
        .binary_search_by_key(&id, |i| i.id)
        .ok()
        .map(|i| &ITEMS[i])
}

pub mod alchemy;
pub mod enchant;
pub mod travel;

#[cfg(test)]
mod validation;
