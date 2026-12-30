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
pub mod fireworks;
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

pub use crafting::{
    CraftGrid, INGREDIENT_GROUPS, Ingredient, IngredientGroup, Recipe, RecipeKey, recipe_by_key,
};
pub use furnace::Furnace;
pub use inventory::{
    ComponentKind, Components, Equipped, Inventory, Payload, PayloadId, Stack, VariantKey,
};

/// Unique catalog identity. Distinct from historical block and item aliases,
/// the numeric protocol code and the exact variant displayed in the menu.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ItemKey(&'static str);

impl ItemKey {
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

pub fn item_by_key(key: &str) -> Option<&'static ItemDef> {
    let index = ITEM_KEYS.binary_search_by_key(&key, |p| p.0).ok()?;
    item(ITEM_KEYS[index].1)
}

pub struct ItemDef {
    pub id: u16,
    pub key: ItemKey,
    pub components: ComponentKind,
    pub(crate) category: creative::Category,
    pub name: &'static str,
    /// Historical aliases at metadata zero. Neither namespace is unique.
    pub block_key: Option<&'static str>,
    pub item_key: Option<&'static str>,
    pub limit: u8,
    /// Total damage that breaks a fresh item. Zero means it never wears.
    pub wear: u16,
    pub equipment: Equipment,
    pub fuel: u16,
}

impl ItemDef {
    /// A fresh piece is independent of the first occupied menu slot. Some
    /// families, such as eggs, have no valid zero representation.
    pub const fn fresh(&self) -> Stack {
        Stack {
            id: self.id,
            meta: match self.components {
                ComponentKind::SpawnEgg => eggs::DEFAULT.meta as u64,
                _ => 0,
            },
            count: 1,
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/launch.rs"));

// The external codes have gaps. Resolve them once to positions in the
// current table, keeping those positions out of saves and network frames.
const ITEM_RANGE: usize = ITEMS[ITEMS.len() - 1].id as usize + 1;
static ITEM_INDEX: [u16; ITEM_RANGE] = {
    let mut positions = [u16::MAX; ITEM_RANGE];
    let mut i = 0;
    while i < ITEMS.len() {
        let code = ITEMS[i].id as usize;
        assert!(i < u16::MAX as usize && positions[code] == u16::MAX);
        positions[code] = i as u16;
        i += 1;
    }
    positions
};

pub const fn item(id: u16) -> Option<&'static ItemDef> {
    if (id as usize) >= ITEM_RANGE {
        return None;
    }
    match ITEM_INDEX[id as usize] {
        u16::MAX => None,
        i => Some(&ITEMS[i as usize]),
    }
}

pub mod alchemy;
pub mod enchant;
pub mod travel;

#[cfg(test)]
mod validation;
