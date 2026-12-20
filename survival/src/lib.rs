mod crafting;
pub mod creative;
pub mod dragon;
pub mod eggs;
pub mod encounter;
pub mod environment;
pub mod eyes;
pub mod fish;
mod furnace;
pub mod furnishings;
mod interaction;
mod inventory;
pub mod labels;
pub mod life;
mod mining;
pub mod placement;
pub mod progress;
pub mod rules;
pub mod stonecutting;
pub use mining::{Harvest, contact_wear, harvest, wear_tool};
mod vitals;
pub use interaction::{Pack, Slot};
pub use vitals::{Difficulty, Vitals};

pub use crafting::{CraftGrid, Ingredient, Recipe};
pub use furnace::Furnace;
pub use inventory::{Inventory, ItemSet, Stack};

pub struct ItemDef {
    pub id: u16,
    pub name: &'static str,
    pub limit: u8,
    pub wear: u16,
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
