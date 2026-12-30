//! Enumerate stacks by their game identity. Wear, counts and enchantments
//! change slot overlays, not the underlying model.
use super::consumable_stack;
use crate::{item_art, terrain};
use rustcraft_survival::{
    ITEMS, RECIPES, SMELTING, Stack, alchemy, creative, item, labels, placement,
};
use rustcraft_voxel::Block;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize))]
pub(super) enum Filter {
    #[default]
    All,
    Armor,
    Blocks,
    States,
    Items,
    Creative,
    Meals,
    Extra,
}

impl Filter {
    pub(super) fn includes(self, entry: &Entry) -> bool {
        match self {
            Self::All => true,
            Self::States => false, // Serialized states have their own list.
            Self::Armor => entry.wearable(),
            Self::Blocks => placement::is_block_id(entry.stack.id),
            Self::Items => !placement::is_block_id(entry.stack.id),
            Self::Creative => entry.creative,
            Self::Meals => consumable_stack(entry.stack),
            Self::Extra => !entry.creative,
        }
    }
}

#[derive(Clone)]
pub(super) struct Entry {
    pub stack: Stack,
    pub key: String,
    pub name: String,
    compact: Option<String>,
    pub creative: bool,
    pub block: Option<Block>,
    pub tiles: Tiles,
    search: String,
}

#[derive(Clone, serde::Serialize)]
pub(super) struct Tiles {
    pub sprite: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worn: Option<u32>,
    pub terrain: Option<[u32; 3]>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<&'static str, [u32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub procedural: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub water: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roles: Option<[&'static str; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<[u32; 3]>,
}

impl Tiles {
    pub fn new(stack: Option<Stack>, block: Option<Block>) -> Self {
        let block = block.map(|b| b.infested_host().unwrap_or(b));
        let faces = |b| [0, 1, 2].map(|face| terrain::source_tile(b, face) & 511);
        Self {
            sprite: stack.filter(|s| item_art::sprite_item(s.id)).map(|s| {
                let [x, y] = item_art::sprite_origin(s);
                y + x / 16
            }),
            worn: stack.and_then(|s| item_art::armor_tile(s.id)),
            terrain: block.filter(|&b| !b.is_air() && !matches!(b.launch_id(), 4389..=4391)).map(faces),
            // Only paired fabric beds use a wood frame and wool pillow.
            // The low straw roll uses the same sheaf as the mattress.
            parts: if block.is_some_and(|b| b.launch_id() == 26 && b.bed_partner([0; 3]).is_some())
            {
                BTreeMap::from([
                    ("Frame", faces(Block::Planks)),
                    ("Pillow", faces(Block::Wool)),
                ])
            } else if block == Some(Block::SmithingTable) {
                BTreeMap::from([(
                    "Underside",
                    [terrain::source_tile(Block::SmithingTable, 3); 3],
                )])
            } else if block.is_some_and(|b| b.launch_id() == 247) {
                BTreeMap::from([("Eye", faces(Block::IronBlock))])
            } else if block == Some(Block::LavaCauldron) {
                BTreeMap::from([("Lava", faces(Block::Lava))])
            } else if block.is_some_and(|b| b.powder_level().is_some()) {
                BTreeMap::from([("Powder snow", faces(Block::PowderSnow))])
            } else if let Some(plant) = block.and_then(Block::potted_plant) {
                BTreeMap::from([("Plant", faces(plant))])
            } else {
                BTreeMap::new()
            },
            procedural: block
                .map(|b| {
                    if b.is_sign() {
                        b
                    } else if let Some(slab) = b.slab()
                        && crate::textures::timber::board_selector(slab.source, 0).is_some()
                    {
                        slab.source
                    } else {
                        terrain::masonry_surface(b)
                    }
                })
                .filter(|&b| {
                    matches!(b.launch_id(), 4389..=4391) || b.is_head() || crate::machine_art::special(b)
                        || b.is_banner()
                        || b.brewing_wells().is_some_and(|wells| wells != 0)
                        || b.is_wood_shelf()
                        || matches!(b.launch_id(), 4382..=4384)
                        || b.is_campfire()
                        || matches!(b.launch_id(), 4317..=4319)
                        || matches!(b.launch_id(), 4380 | 4381)
                        || Block::is_logic_item(b.launch_id())
                        || b.brush_host().is_some()
                        || matches!(b.launch_id(), 4367..=4371)
                        || b.scaffolding().is_some()
                        || b.is_quarry()
                        || b.is_shulker_box()
                        || matches!(b.launch_id(), 4096..=4152 | 4154..=4239 | 4248..=4256 | 4273..=4277 | 75 | 76 | 4284..=4308 | 4327 | 4328 | 4373..=4378 | 4385..=4388)
                        || crate::textures::earth::selector(b).is_some()
                        || b.is_aquatic_plant()
                        || matches!(b.launch_id(), 4329..=4334)
                        || b.coral().is_some()
                        || b.is_copper_addition()
                        || b.chain_axis().is_some()
                        || b.copper_statue().is_some()
                        || crate::textures::joinery::selector(b, 0).is_some()
                        || b.is_joinery()
                        || matches!(b.launch_id(), 149 | 180 | 181 | 210 | 235..=238 | 247..=250)
                        || crate::textures::timber::selector(b, 0).is_some()
                        || crate::textures::timber::board_selector(b, 0).is_some()
                        || crate::textures::canopy::selector(b, 0).is_some()
                        || crate::textures::masonry::selector(b, 0).is_some()
                })
                .map(|b| match b {
                    b if matches!(b.launch_id(), 247 | 248) => "terrain::tripwire",
                    b if matches!(b.launch_id(), 4327 | 4328) => "textures::earthen",
                    b if b.is_shulker_box() => "textures::shulker",
                    b if b.is_flower_pot() => "terrain::pots",
                    b if b.launch_id() == 250 => "textures::flora",
                    b if matches!(b.launch_id(), 4305..=4308) => "textures::pale",
                    b if b.is_wood_shelf() => "textures::shelves",
                    b if b.is_campfire() => "textures::hearth",
                    b if matches!(b.launch_id(), 4253..=4256 | 4273 | 4274) => "textures::orchard",
                    b if b.is_aquatic_plant() => "textures::ocean",
                    b if matches!(b.launch_id(), 4284..=4287) => "textures::sensors",
                    b if matches!(b.launch_id(), 4288..=4290) => "textures::village",
                    b if matches!(b.launch_id(), 4301..=4304) => "textures::wild_growth",
                    b if matches!(b.launch_id(), 4382..=4384) => "textures::passage",
                    b if b.is_head() => "textures::heads",
                    b if matches!(b.launch_id(), 4389..=4391) => "textures::indicators",
                    b if matches!(b.launch_id(), 4367..=4371) => "textures::ancient",
                    b if matches!(b.launch_id(), 4399 | 4400) => "textures::test_blocks",
                    b if Block::is_logic_item(b.launch_id()) => "textures::logic",
                    b if b.automation().is_some() => "textures::automation",
                    b if b.scaffolding().is_some() => "textures::scaffolding",
                    b if matches!(b.launch_id(), 4385..=4388) => "textures::rime",
                    b if b.is_meadow() => "textures::meadow",
                    b if matches!(b.launch_id(), 4217..=4228) => "textures::amber",
                    b if matches!(b.launch_id(), 4229..=4233) => "textures::currents",
                    b if matches!(b.launch_id(), 4234..=4239) => "textures::geodes",
                    b if matches!(b.launch_id(), 4248..=4249) => "textures::sulfur",
                    b if matches!(b.launch_id(), 4250..=4252) => "textures::staves",
                    b if matches!(b.launch_id(), 4373..=4376) => "textures::incubation",
                    b if b.candle().is_some() || b.cake_candle().is_some() => "textures::candles",
                    b if b.is_banner() => "textures::pennants",
                    b if matches!(b.launch_id(), 75 | 76 | 4275..=4277) => "textures::power",
                    b if matches!(b.launch_id(), 4291..=4293) => "textures::crafts",
                    b if matches!(b.launch_id(), 4294 | 4295) => "textures::kilns",
                    b if matches!(b.launch_id(), 4096..=4102) => "textures::resources",
                    b if matches!(b.launch_id(), 4103..=4110) => "textures::ores",
                    b if matches!(b.launch_id(), 4111..=4121) => "textures::prism",
                    b if matches!(b.launch_id(), 4122..=4147) => "textures::volcanic",
                    b if matches!(b.launch_id(), 4148..=4152) => "textures::purpur",
                    b if matches!(b.launch_id(), 4154..=4162 | 4171 | 4172) => "textures::frost",
                    b if b.launch_id() == 117 => "terrain::brewing",
                    b if matches!(b.launch_id(), 4296..=4300) => "textures::forge",
                    b if b.launch_id() == 210 => "textures::hopper",
                    b if matches!(b.launch_id(), 4329..=4334) => "textures::sculk",
                    b if b.coral().is_some() => "textures::reef",
                    b if b.bee_home() || b == Block::HoneyBlock => "textures::apiary",
                    b if matches!(b.launch_id(), 4317..=4319) => "textures::relic",
                    b if matches!(b.launch_id(), 4380 | 4381) => "textures::channel",
                    b if b.brush_host().is_some() => "textures::sediment",
                    b if b.is_quarry() => "textures::quarry",
                    b if crate::textures::earth::selector(b).is_some() => "textures::earth",
                    b if crate::textures::joinery::selector(b, 0).is_some() || b.is_joinery() => {
                        "textures::joinery"
                    }
                    b if b.copper_statue().is_some() => "textures::effigy",
                    b if b.copper_bulb().is_some() => "textures::bulb",
                    b if b.is_straw_bed() => "textures::straw",
                    Block::PowderSnow => "textures::powder",
                    b if matches!(b.launch_id(), 4174..=4177 | 4179..=4186) => "textures::fixtures",
                    b if b.chain_axis().is_some() => "textures::chain",
                    b if b.is_copper_addition() => "textures::copper",
                    b if b.launch_id() == 149 => "terrain::stonecutter",
                    b if crate::textures::timber::selector(b, 0).is_some() || crate::textures::timber::board_selector(b, 0).is_some() => "textures::timber",
                    b if crate::textures::canopy::selector(b, 0).is_some() => "textures::canopy",
                    b if matches!(b.launch_id(), 180 | 181) => "textures::garden",
                    b if b.launch_id() == 235 => "textures::glaze",
                    b if crate::textures::masonry::selector(b, 0).is_some() => "textures::masonry",
                    b if b.is_sign() => "field_art::sign_board",
                    _ => "machine_art::device",
                }),
            water: block
                .filter(|&b| {
                    b.is_waterlogged() || rustcraft_voxel::shape::cauldron_water(b).is_some()
                })
                .map(|_| terrain::source_tile(Block::Water, 1) & 511),
            // Source slots rotate with the assigned face. For instance a
            // downward piston uses its second texture on the underside.
            roles: block.and_then(|b| match b.launch_id() {
                4288 => Some(["Bell", "Stone", "Yoke"]),
                4289 => Some(["Slats", "Rim", "Fill"]),
                4290 => Some(["Shelf", "Desk", "Base"]),
                4394..=4396 => Some(["Output", "Arrow", "Case"]),
                4397 => Some(["Socket", "Stripe", "Guide"]),
                4398 => Some(["Plate"; 3]),
                4399 => Some(["Mode", "Cap", "Base"]),
                4400 => Some(["Status", "Emitter", "Base"]),
                4380 => Some(["Glass", "Core", "Plinth"]),
                4381 => Some(["Shell", "Crown", "Foot"]),
                4317 => Some(["Side", "Crown", "Socket"]),
                4318 => Some(["Bars", "Hatch", "Base"]),
                4319 => Some(["Lock", "Hatch", "Bars"]),
                4320..=4326 => Some(["Face", "Crown", "Temple"]),
                4337..=4353 => Some(["Seam", "Lid", "Base"]),
                4379 => Some(["Cane", "Deck", "Underside"]),
                23 => Some(["Outlet", "Lid", "Shell"]),
                29 | 33 => Some(["Band", "Cap", "Back"]),
                50 | 75 | 76 | 223 | 4176 => Some(["Wood", "Light", "Band"]),
                221 | 4177 => Some(["Shaft", "Tip", "Rim"]),
                117 => Some(["Side", "Arms", "Stone"]),
                4296..=4298 => Some(["Body", "Face", "Base"]),
                4299 => Some(["Wheel", "Rim", "Frame"]),
                4300 => Some(["Hammers", "Top", "Cabinet"]),
                210 => Some(["Band", "Rim", "Outlet"]),
                4329 => Some(["Input", "Crystal", "Side"]),
                236 | 237 => Some(["Entrance", "Lid", "Side"]),
                4284 => Some(["Mode", "Deck", "Signal"]),
                4285 => Some(["Frame", "Cells", "Base"]),
                4286 => Some(["Eyes", "Arrow", "Case"]),
                4287 => Some(["Side", "Ends", "Ends"]),
                4309..=4316 => Some(["Front", "Top", "Side"]),
                149 => Some(["Blade", "Deck", "Wood"]),
                249 => Some(["Clay", "Rim", "Foot"]),
                4327 => Some(["Books", "Top", "Panel"]),
                4328 => Some(["Clay", "Rim", "Collar"]),
                4097 | 4099 | 4149 | 4307 => Some(["Side", "End", "Turned"]),
                4173 => Some(["Side", "Top", "End"]),
                4291 => Some(["Globe", "Chart", "Boards"]),
                4292 => Some(["Bow", "Tools", "Target"]),
                4293 => Some(["Front", "Warp", "Side"]),
                4096..=4152 | 4154..=4172 | 4174 | 4175 | 4178..=4186 | 4276 | 4277 => {
                    Some(["Side", "Top", "Base"])
                }
                180 | 4253 | 4255 | 4273 | 4274 => Some(["Shoots", "Shoots", "Shoots"]),
                4254 => Some(["Ribs", "Cap", "Base"]),
                181 | 238 => Some(["Side", "Top", "Base"]),
                54 | 61 | 62 | 86 | 91 | 95 | 239..=241 | 4256 | 4294 | 4295 => Some(["Front", "Top", "Body"]),
                64 | 71 | 228 if b.is_upper_door() => Some(["Upper", "Upper", "Edge"]),
                64 | 71 | 228 => Some(["Lower", "Upper", "Edge"]),
                229 | 4275 if b.is_open_trapdoor() => Some(["Top", "Base", "Edge"]),
                229 | 4275 => Some(["Edge", "Top", "Base"]),
                _ => None,
            }),
            variant: block.map(terrain::masonry_surface).and_then(|b| {
                let slot = crate::textures::variants::index(b, 0)?;
                Some(if terrain::plant(b) {
                    [slot; 3]
                } else {
                    [slot, slot + 1, slot + 2]
                })
            }),
        }
    }

    fn matches(&self, query: &str) -> bool {
        match query.split_once(':') {
            Some(("sprite", n)) => n
                .parse::<u32>()
                .is_ok_and(|i| self.sprite == Some(i) || self.worn == Some(i)),
            Some(("terrain", n)) => n.parse::<u32>().is_ok_and(|tile| {
                self.water == Some(tile)
                    || self.terrain.is_some_and(|t| t.contains(&tile))
                    || self.parts.values().any(|part| part.contains(&tile))
            }),
            Some(("variant", n)) => self
                .variant
                .is_some_and(|tiles| n.parse::<u32>().is_ok_and(|tile| tiles.contains(&tile))),
            _ => false,
        }
    }
}

fn automatic(block: Block) -> Block {
    if block == Block::Bed {
        block.facing([0., 0., -1.])
    } else {
        crate::item_art::item_pose(block).placed()
    }
}

// Keep delivery and grade visible even when the full label also lists
// every effect, amplifier and duration. Old stand outputs can share a
// formula and still have separate serialized identities.
fn formula_name(stack: Stack) -> Option<String> {
    use alchemy::{Delivery, Formula, Grade};

    let (mix, delivery) = Formula::read(stack)?;
    let form = match delivery {
        Delivery::Drink => "Drink",
        Delivery::Splash => "Splash",
        Delivery::Lingering => "Lingering",
        Delivery::Tipped => "Arrow",
    };
    let prefix = match mix.grade() {
        Grade::Base => "",
        Grade::Long => "Long ",
        Grade::Strong => "Strong ",
    };
    let kind = mix.kind().name().trim_start_matches("the ");
    let mut label = format!("{form} · {prefix}{kind}");
    if mix.stack(delivery) != stack {
        label.push_str(&format!(" #{}", stack.meta));
    }
    Some(label)
}

/// Read the selected stack in both inspectors. Some catalog rows are
/// display materials for a placed state, with no portable stack limit.
pub(super) struct StackData {
    pub limit: Option<u8>,
    pub fuel: u16,
    pub effect_ticks: Option<u16>,
}

impl Entry {
    pub fn stack_data(&self) -> StackData {
        let stack = self.stack;
        let effect_ticks = match stack.components() {
            Some(rustcraft_survival::Components::Elixir(recipe, delivery)) => {
                recipe.doses(delivery).next().map(|dose| dose.ticks)
            }
            _ => None,
        };
        StackData {
            limit: stack.stack_limit(),
            fuel: stack.fuel_ticks(),
            effect_ticks,
        }
    }

    pub fn list_name(&self) -> &str {
        self.compact.as_ref().unwrap_or(&self.name)
    }

    pub(super) fn wearable(&self) -> bool {
        self.tiles.worn.is_some() || self.stack.id == 4256
    }

    pub(super) fn has_set(&self) -> bool {
        matches!(self.stack.id, 298..=317 | 668..=671 | 725..=728)
    }

    // Preserve the damage used by existing review sheets. The last
    // surviving damage value is one less than the number of points.
    pub fn slot_sample(&self) -> Stack {
        let mut sample = self.stack;
        let def = item(sample.id).unwrap();
        sample.count = sample.stack_limit().unwrap_or(1);
        if def.wear > 0 {
            sample.meta = u64::from(def.wear / 2);
        }
        sample
    }

    pub fn placed(&self) -> Option<Block> {
        self.block.map(automatic)
    }

    pub fn matches(&self, query: &str) -> bool {
        if query.starts_with('#') {
            state_query(query)
                .is_some_and(|state| (self.stack.id, self.stack.meta) == material_key(state))
        } else if ominous_pose(query).is_some() {
            self.stack.is_ominous_banner()
        } else if query.contains(':') {
            self.key == query || self.tiles.matches(query)
        } else if let Ok(id) = query.parse::<u16>() {
            self.stack.id == id
        } else {
            query
                .split_whitespace()
                .all(|word| self.search.contains(word))
        }
    }

    pub fn model_label(&self) -> &'static str {
        if self.block.is_some() {
            "Placed"
        } else {
            "Model"
        }
    }
}

// A crafted pot is an inspection of the plain catalog row. Keep the
// component out of the palette, serialized state index and batch exports.
pub(super) fn pot_preview(items: &[Entry], key: &str) -> Option<(usize, Entry)> {
    let raw = key.strip_prefix("4328:")?;
    let stack = Stack {
        meta: raw.parse().ok()?,
        ..Stack::one(4328)
    };
    if stack.meta == 0 || !stack.valid() || raw != stack.meta.to_string() {
        return None;
    }
    let index = items.iter().position(|e| e.stack == Stack::one(4328))?;
    let mut entry = items[index].clone();
    entry.stack = stack;
    entry.key = key.to_owned();
    entry.creative = false;
    Some((index, entry))
}

// These component keys choose both a stack and a pose. A bare #state
// must still select the plain white material.
pub(super) fn ominous_pose(query: &str) -> Option<Block> {
    match query {
        "ominous_banner"
        | "white_banner@ominous"
        | "item:white_banner@ominous"
        | "block:white_banner@ominous" => Some(Block::WhiteBanner),
        "white_wall_banner@ominous" | "block:white_wall_banner@ominous" => {
            Some(Block::WhiteWallBannerS)
        }
        _ => None,
    }
}

pub(super) fn state_query(query: &str) -> Option<Block> {
    Block::from_state_id(query.strip_prefix('#')?.parse().ok()?)
        .filter(|b| !b.is_legacy_millwater())
}

// The serialized state order is unrelated to item ID order. Keep the
// exact material stack alongside each state, including its variant.
pub(super) struct State {
    pub block: Block,
    pub item: Option<usize>,
    plant: Option<usize>,
    pub name: String,
    pub caption: String,
    pub tiles: Tiles,
    search: String,
}

impl State {
    /// Keep the full serialized name in the export. In the compact list,
    /// the caption carries direction or water state below the item name.
    pub fn list_name<'a>(&'a self, items: &'a [Entry]) -> &'a str {
        match self.block.launch_id() {
            4380 => return "Beacon",
            4382 => return "End Gateway",
            4386 => return "Frosted Ice",
            4389 => return "Barrier",
            4390 => return "Light",
            4391 => return "Structure Void",
            4392 => return "Cave Air",
            4393 => return "Void Air",
            4367 => return "Beetroots",
            4368 => return "Pitcher Crop",
            4369 => return "Pitcher Plant",
            4370 => return "Torchflower",
            4371 => return "Torchflower Crop",
            _ => {}
        }
        if let Some(plant) = self.plant {
            return &items[plant].name;
        }
        if (self.block.glaze_turn().is_some()
            || self.block.is_aquatic_plant()
            || self.block.workshop_pose().is_some()
            || self.block.is_waterlogged()
            || self.block.slab().is_some()
            || self.block.is_shulker_box()
            || self.block.is_wall()
            || self.block.is_head()
            || self.block.is_sign()
            || self.block.is_banner()
            || self.block.chain_axis().is_some()
            || self.block.is_wood_shelf()
            || self.block.anchor_charges().is_some()
            || self.block.is_campfire()
            || matches!(self.block.launch_id(), 4307 | 4308)
            || self.block.copper_statue().is_some()
            || self.block.scaffolding().is_some()
            || self.block.copper_bulb().is_some()
            || self.block.automation().is_some()
            || matches!(self.block.launch_id(), 4385 | 4387 | 4388)
            || Block::is_logic_item(self.block.launch_id())
            || self.block.lantern_hanging().is_some()
            || matches!(self.block.launch_id(), 75 | 76 | 4176 | 4177 | 4275..=4277 | 4284..=4287 | 4294 | 4295 | 4301..=4304 | 4318 | 4319 | 4327..=4336 | 4373..=4376)
            || matches!(self.block.launch_id(), 4097 | 4099 | 4149)
            || matches!(
                self.block.launch_id(),
                46 | 51 | 55 | 64 | 69 | 71 | 72 | 77 | 78 | 91 | 93 | 94 | 96 | 97 | 99 | 100 | 106 | 107 | 120 | 122 | 178 | 179 | 189 | 206..=208 | 210 | 211 | 215..=217 | 221 | 223 | 228 | 229 | 236 | 237 | 247 | 248
            )
            || self.block.stair().is_some())
            && let Some(index) = self.item
        {
            return items[index].list_name();
        }
        &self.name
    }

    pub fn matches(&self, query: &str, items: &[Entry]) -> bool {
        if self.block.is_legacy_millwater() {
            return false;
        }
        if query.starts_with('#') {
            state_query(query) == Some(self.block)
        } else if let Ok(id) = query.parse::<u16>() {
            self.block.state_id() == id
        } else if query.contains(':') {
            self.tiles.matches(query) || self.item.is_some_and(|i| items[i].key == query)
        } else {
            query.split_whitespace().all(|word| match word {
                // A substring search for lit would include UnlitCampfire.
                "conditional" => self.block.command().is_some_and(|(_, gated)| gated),
                "powered" if self.block.is_wood_shelf() => self.block.shelf_power() != 0,
                "unpowered" if self.block.is_wood_shelf() => self.block.shelf_power() == 0,
                "stable" if self.block.launch_id() == 46 => self.block == Block::Tnt,
                "powered" | "lit" if self.block.launch_id() == 55 => self.block.wire_lit(),
                "unpowered" | "unlit" if self.block.launch_id() == 55 => !self.block.wire_lit(),
                "powered" | "lit" if matches!(self.block.launch_id(), 93 | 94) => {
                    self.block.launch_id() == 94
                }
                "unpowered" | "unlit" if matches!(self.block.launch_id(), 93 | 94) => {
                    self.block.launch_id() == 93
                }
                "lit" if self.block.is_campfire() => self.block.campfire_lit(),
                "unlit" if self.block.is_campfire() => !self.block.campfire_lit(),
                _ => self.search.contains(word),
            })
        }
    }
}

fn material_key(block: Block) -> (u16, u64) {
    let stack = item_art::material_stack(block);
    (stack.id, stack.meta)
}

// Keep initials in the narrow list and all six direction names searchable.
fn face_letters(mask: u8, search: &mut String) -> String {
    let mut faces = String::new();
    for (i, offset) in Block::FACE_OFFSETS.into_iter().enumerate() {
        if mask & (1 << i) != 0 {
            let face = direction(offset);
            faces.push_str(&face[..1]);
            search.push(' ');
            search.push_str(&face.to_lowercase());
        }
    }
    faces
}

fn material_pose(block: Block, search: &mut String) -> Option<String> {
    if let Some(layers) = block.snow_layers() {
        search.push_str(&format!(" layers {layers}"));
        let unit = if layers == 1 { "layer" } else { "layers" };
        return Some(format!("{layers} {unit}"));
    }
    if let Some(age) = block.fire_age() {
        return Some(format!("Age {age}/15"));
    }
    if let Some(turn) = block.end_frame_turn() {
        let side = ["North", "East", "South", "West"][usize::from(turn)];
        return Some(format!("Facing {side}"));
    }
    Some(match block {
        Block::EndPortalFrame => "Unmarked".into(),
        Block::Vines => "Hanging".into(),
        Block::Tnt => "Stable".into(),
        Block::UnstableTnt => "Unstable".into(),
        b if b.launch_id() == 106 => format!("Faces {}", face_letters(b.vine_faces(), search)),
        b if b.launch_id() == 55 => {
            let shape = if b.is_wire_dot() { "Dot" } else { "Cross" };
            let power = if b.wire_lit() { "Lit" } else { "Unlit" };
            format!("{shape} {power}")
        }
        b if matches!(b.launch_id(), 93 | 94) => {
            let power = if b.launch_id() == 94 { "On" } else { "Off" };
            if let Some(face) = b.repeater_output_face() {
                search.push_str(" output");
                format!("Facing {} {power}", direction(face))
            } else {
                format!("Legacy {power}")
            }
        }
        _ => return None,
    })
}

fn growth_pose(block: Block, search: &mut String) -> Option<String> {
    if block.moss_fringe_mask() != 0 {
        let mut edges = String::new();
        for (i, side) in Block::MOSS_SIDES.into_iter().enumerate() {
            if block.moss_fringe_mask() & (1 << i) != 0 {
                let name = direction(side);
                edges.push_str(&name[..1]);
                search.push(' ');
                search.push_str(&name.to_lowercase());
            }
        }
        return Some(format!("Fringe {edges}"));
    }
    if let Some(age) = block.chorus_age() {
        let phase = if age == 5 { "Dead" } else { "Living" };
        return Some(format!("{phase} Age {age}"));
    }
    if let Some(pores) = block.mushroom_pores() {
        if pores == 0 {
            return Some("Intact".into());
        }
        return Some(format!("Pores {}", face_letters(pores, search)));
    }
    if let Some((turn, large)) = block.shelf() {
        let size = if large { "Large" } else { "Small" };
        let side = ["North", "East", "South", "West"][turn as usize];
        return Some(format!("{size} {side}"));
    }
    (block == Block::ChorusPlant).then(|| {
        search.push_str(" connected");
        "Branches".into()
    })
}

fn village_pose(block: Block) -> Option<String> {
    let directions = ["North", "East", "South", "West"];
    let power = |on| if on { "Powered" } else { "Idle" };
    if let Some((turn, mount, on)) = block.bell_state() {
        let mount = ["Floor", "Ceiling", "Single wall", "Double wall"][mount as usize];
        Some(format!(
            "{mount} {} {}",
            directions[turn as usize],
            power(on)
        ))
    } else if let Some((turn, book, on)) = block.lectern_state() {
        let pages = if book { "Book" } else { "Empty" };
        Some(format!(
            "{pages} {} {}",
            directions[turn as usize],
            power(on)
        ))
    } else {
        block.compost_level().map(|level| match level {
            0 => "Empty".to_owned(),
            8 => "Ready".to_owned(),
            n => format!("Compost {n}/7"),
        })
    }
}

const COMPASS: [&str; 16] = [
    "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW", "N", "NNE", "NE", "ENE", "E", "ESE", "SE",
    "SSE",
];
fn sensor_caption(block: Block, caption: &mut String, search: &mut String) {
    let power = block.sensor_power();
    if let Some(face) = block
        .observer_face()
        .or_else(|| block.comparator_output_face())
    {
        let label = match face {
            [0, 1, 0] => "Up",
            [0, -1, 0] => "Down",
            [1, 0, 0] => "East",
            [-1, 0, 0] => "West",
            [0, 0, -1] => "North",
            _ => "South",
        };
        let mode = if block.launch_id() == 4286 {
            "Watch"
        } else if block.comparator_subtracts() {
            "Subtract"
        } else {
            "Compare"
        };
        let signal = if power > 0 { "On" } else { "Off" };
        caption.push_str(&format!(" {mode} {} {signal}", &label[..1]));
        search.push_str(&format!(" {mode} {label} {signal}").to_lowercase());
        search.push_str(if power > 0 { " powered" } else { " idle" });
    } else {
        let mode = if block.launch_id() == 4287 {
            "Target"
        } else if block.daylight_inverted() {
            "Inverted"
        } else {
            "Daylight"
        };
        caption.push_str(&format!(" {mode} {power}/15"));
        search.push_str(&format!(" {mode} power {power}").to_lowercase());
    }
}

fn direction(v: [i32; 3]) -> &'static str {
    match v {
        [0, 0, -1] => "North",
        [1, 0, 0] => "East",
        [0, 0, 1] => "South",
        [-1, 0, 0] => "West",
        [0, 1, 0] => "Up",
        [0, -1, 0] => "Down",
        _ => unreachable!(),
    }
}

pub(super) fn states(items: &[Entry]) -> Vec<State> {
    Block::ALL
        .iter()
        .map(|&block| {
            let name = format!("{block:?}");
            let mut caption = format!("#{}", block.state_id());
            let mut search = name.to_lowercase();
            // Keep slot numbers stable for the native and web inspectors.
            let item = (!block.is_air() && block != Block::EndGateway && !block.is_legacy_millwater()).then(|| {
                let key = material_key(block);
                let i = items
                    .binary_search_by_key(&key, |e| (e.stack.id, e.stack.meta))
                    .expect("each state has a material stack");
                let separator = if block.launch_id() >= 4301
                    || block.slab().is_some()
                    || block.stair().is_some()
                    || block.is_sign()
                    || block.is_banner()
                    || block.chain_axis().is_some()
                    || matches!(block.launch_id(), 4097 | 4099 | 4149)
                    || matches!(
                        block.launch_id(),
                        64 | 69 | 72 | 77 | 96 | 107 | 117 | 178 | 179 | 206..=208 | 211 | 215..=217 | 221 | 223 | 228 | 229 | 236 | 237 | 247 | 248
                    ) {
                    " "
                } else {
                    "  ·  "
                };
                // The item name above already identifies the finish.
                // Reserve the short line for independent state properties.
                if matches!(block.launch_id(), 59 | 104 | 105 | 180 | 4367..=4371) {
                    // Studio has no saved counters. Bare stems show the full-height model.
                    let age = match block {
                        Block::PumpkinStem | Block::MelonStem => Some(7),
                        _ => block.crop_age(),
                    };
                    if let Some(age) = age {
                        caption.push_str(&format!("  Age {age}"));
                        search.push_str(&format!(" age {age}"));
                    }
                    if let Some(upper) = block.meadow_half() {
                        let half = if upper { "Upper" } else { "Lower" };
                        caption.push_str(&format!("  {half}"));
                        search.push_str(if upper { " upper" } else { " lower" });
                    }
                }
                if block.is_shulker_box() {
                    let facing = match block.shulker_face() {
                        [0,1,0] => "Up",
                        [0,-1,0] => "Down",
                        [0,0,-1] => "North",
                        [1,0,0] => "East",
                        [0,0,1] => "South",
                        _ => "West",
                    };
                    caption.push_str(&format!("  {facing}"));
                    search.push_str(&format!(" facing {}", facing.to_lowercase()));
                } else if let Some(stage) = block.dusted() {
                    let source = if block.is_well_sand() {
                        "Well"
                    } else if block.is_warm_ruin_sand() {
                        search.push_str(" ocean ruins");
                        "Warm Ruin"
                    } else if block.is_cold_ruin_gravel() {
                        search.push_str(" ocean ruins");
                        "Cold Ruin"
                    } else if block.is_trail_gravel() {
                        "Trail Ruins"
                    } else if block.is_rare_trail_gravel() {
                        // Keep the full site searchable while leaving room for the face.
                        search.push_str(" rare trail ruins");
                        "Rare Trail"
                    } else if block.is_pyramid_sand() {
                        search.push_str(" desert pyramid");
                        "Pyramid"
                    } else {
                        "Empty"
                    };
                    let face = match block.brush_face() {
                        Some([0, 1, 0]) => " Up",
                        Some([0, -1, 0]) => " Down",
                        Some([1, 0, 0]) => " East",
                        Some([-1, 0, 0]) => " West",
                        Some([0, 0, 1]) => " South",
                        Some([0, 0, -1]) => " North",
                        _ => "",
                    };
                    caption.push_str(&format!("  {source} {stage}/3{face}"));
                    search.push_str(&format!(" dusted {stage} {source}{face}").to_lowercase());
                } else if matches!(block.launch_id(), 4327 | 4328) {
                    let side = ["North", "East", "South", "West"][usize::from(block.storage_turn())];
                    caption.push_str(&format!(" {}", &side[..1]));
                    search.push_str(&format!(" {}", side.to_lowercase()));
                    if let Some(mask) = block.shelf_mask() {
                        let slots: String = (0..6).map(|i| {
                            if mask & (1 << i) != 0 { char::from(b'1' + i) } else { '–' }
                        }).collect();
                        caption.push_str(&format!(" {slots}"));
                        search.push_str(&format!(" slots {slots} {} books", mask.count_ones()));
                        search.push_str(match mask {
                            0 => " empty",
                            63 => " full",
                            _ => " partial",
                        });
                    } else {
                        let state = if block.pot_cracked() { "Cracked" } else { "Intact" };
                        caption.push_str(&format!(" {state}"));
                        search.push_str(&format!(" {}", state.to_lowercase()));
                        if !block.is_waterlogged() {
                            search.push_str(" dry");
                        }
                    }
                } else if let Some(head) = block.head() {
                    let turn = [
                        "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW",
                        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE",
                    ][usize::from(head.rotation)];
                    let mount = if head.wall { "Wall" } else { "Floor" };
                    let power = if head.powered { "Powered" } else { "Idle" };
                    caption.push_str(&format!("  {mount} {turn} {power}"));
                    search.push_str(&format!(" {mount} {turn} {power}").to_lowercase());
                } else if let Some((turn, ominous, phase)) = block.vault_state() {
                    let face = ["North", "East", "South", "West"][turn as usize];
                    let kind = if ominous { "Ominous " } else { "" };
                    let state = ["Inactive", "Active", "Unlocking", "Ejecting"][phase as usize];
                    let label = format!("  {kind}{face} {state}");
                    caption.push_str(&label);
                    search.push_str(&label.to_lowercase());
                } else if let Some((cage, ominous, phase)) = block.trial_state() {
                    let kind = if ominous { "Ominous " } else { "" };
                    let state = [
                        "Inactive", "Waiting", "Active", "Reward", "Ejecting", "Cooldown"
                    ][phase as usize];
                    let species = match cage {
                        Block::TrialSpawner => "",
                        Block::EmptySpawner => "Custom",
                        Block::TrialSlowSkeletonSpawner => "Slow Skeleton",
                        Block::TrialSlowStraySpawner => "Slow Stray",
                        Block::TrialSlowBoggedSpawner => "Slow Bogged",
                        _ => rustcraft_survival::eggs::configured(cage).unwrap().name,
                    };
                    let short = if ominous { "Om. " } else { "" };
                    let short_species = if cage == Block::TrialSlowSkeletonSpawner { "Slow Skel." } else { species };
                    caption.push_str(&format!(" {short}{short_species} {state}"));
                    search.push_str(&format!(" {kind}{species} {state}").to_lowercase());
                } else if let Some((axis, phase, natural)) = block.heart() {
                    let axis = ["X", "Y", "Z"][axis];
                    let phase = ["Uprooted", "Dormant", "Awake"][phase as usize];
                    let origin = if natural { " Wild" } else { "" };
                    caption.push_str(&format!(" {axis} {phase}{origin}"));
                    search.push_str(&format!(" axis {axis} {phase}{origin}").to_lowercase());
                } else if block.resin_faces() != 0 {
                    caption.push(' ');
                    caption.push_str(&face_letters(block.resin_faces(), &mut search));
                }
                if let Some(pose) = growth_pose(block, &mut search) {
                    caption.push_str(&format!("  {pose}"));
                    search.push_str(&format!(" {pose}").to_lowercase());
                }
                if matches!(block.launch_id(), 4253..=4256 | 4273 | 4274) {
                    if let Some(age) = block.potato_age().or_else(|| block.cocoa_age())
                        .or_else(|| block.sweet_berry_age())
                    {
                        caption.push_str(&format!("  Age {age}"));
                        search.push_str(&format!(" age {age}"));
                    }
                    if let Some(turn) = block.plant_turn() {
                        let side = ["North", "East", "South", "West"][usize::from(turn)];
                        caption.push_str(&format!("  {side}"));
                        search.push_str(&format!(" {side}").to_lowercase());
                    }
                } else if matches!(block.launch_id(), 75 | 76 | 4277) {
                    let light = if block.emission() > 0 { "Lit" } else { "Dark" };
                    caption.push_str(&format!("  {light}"));
                    search.push_str(&format!(" {light}").to_lowercase());
                } else if block.is_aquatic_plant() {
                    let detail = if let Some(mask) = block.lichen_faces() {
                        let mut faces = String::new();
                        let sides = ["down", "up", "north", "south", "west", "east"];
                        for (i, face) in sides.into_iter().enumerate() {
                            if mask & (1 << i) != 0 {
                                search.push(' ');
                                search.push_str(face);
                                faces.push(face.as_bytes()[0].to_ascii_uppercase() as char);
                            }
                        }
                        faces
                    } else if let Some(age) = block.kelp_age() {
                        format!("Tip · Age {age}")
                    } else if let Some(n) = block.pickle_count() {
                        let state = if block.is_waterlogged() { "Lit" } else { "Dry" };
                        format!("{n}/4 {state}")
                    } else {
                        match block {
                            Block::KelpPlant => "Kelp Plant · Stem",
                            Block::TallSeagrass => "Tall · Lower",
                            Block::TallSeagrassUpper => "Tall · Upper",
                            _ => "Short",
                        }.to_owned()
                    };
                    caption.push_str(&format!("  {detail}"));
                    search.push_str(&format!(" {detail}").to_lowercase());
                    if !block.is_waterlogged() && block.lichen_faces().is_some() {
                        search.push_str(" dry");
                    }
                } else if matches!(block.launch_id(), 4284..=4287) {
                    sensor_caption(block,&mut caption,&mut search);
                } else if matches!(block.launch_id(), 4294 | 4295) {
                    let side = match block.furnace_front().unwrap() {
                        [0, 0, -1] => "North",
                        [1, 0, 0] => "East",
                        [0, 0, 1] => "South",
                        _ => "West",
                    };
                    let heat = if block.is_lit_furnace() { "Lit" } else { "Cold" };
                    caption.push_str(&format!("  {side} {heat}"));
                    search.push_str(&format!(" facing {side} {heat}").to_lowercase());
                } else if let Some(selection) = rustcraft_survival::channel::Beacon::configuration(block) {
                    let effect = ["Unset", "Speed", "Haste", "Resistance", "Jump Boost", "Strength"]
                        [usize::from(selection.primary)];
                    let extra = ["", " II", " +Regen"][usize::from(selection.secondary)];
                    caption.push_str(&format!("  {effect}{extra}"));
                    search.push_str(&format!(" {effect}{extra}").to_lowercase());
                    if selection.secondary == 2 {
                        search.push_str(" regeneration");
                    }
                } else if let Some(charges) = block.anchor_charges() {
                    caption.push_str(&format!("  Charge {charges}/4"));
                    search.push_str(&format!(" charge {charges}"));
                } else if let Some(level) = block.powder_level() {
                    caption.push_str(&format!("  Snow {level}/3"));
                    search.push_str(&format!(" powder snow cauldron {level}/3"));
                } else if block == Block::LavaCauldron {
                    caption.push_str("  Lava");
                    search.push_str(" lava cauldron full");
                } else if let Some((turn, stage, _)) = block.dried_ghast_state() {
                    let side = ["north", "east", "south", "west"][usize::from(turn)];
                    caption.push_str(&format!("  {} · {stage}/3", ["N", "E", "S", "W"][usize::from(turn)]));
                    search.push_str(&format!(" {side} hydration {stage}"));
                } else if let Some(stage) = block.sniffer_hatch() {
                    caption.push_str(&format!("  Hatch {stage}/2"));
                    search.push_str(&format!(" hatch {stage}"));
                } else if let Some((count, stage)) = block.turtle_eggs() {
                    caption.push_str(&format!("  ×{count} · Hatch {stage}/2"));
                    search.push_str(&format!(" eggs {count} hatch {stage}"));
                } else if let Some((front, gated)) = block.command() {
                    let side = direction(front);
                    let test = if gated { "Conditional" } else { "Unconditional" };
                    let kind = ["impulse", "chain", "repeat"][usize::from(block.launch_id() - 4394)];
                    caption.push_str(&format!("  {side} {test}"));
                    search.push_str(&format!(" {kind} facing {side} {test}").to_lowercase());
                } else if let Some((front, top)) = block.jigsaw() {
                    let (side, key) = (direction(front), direction(top));
                    caption.push_str(&format!("  {side} top {key}"));
                    search.push_str(&format!(" facing {side} top {key} {side}_{key}").to_lowercase());
                } else if let Some(mode) = block.test_mode() {
                    let label = ["Start", "Log", "Fail", "Accept"][usize::from(mode)];
                    caption.push_str(&format!("  {label}"));
                    search.push_str(&format!(" mode {label}").to_lowercase());
                } else if let Some(status) = block.test_status() {
                    let label = ["Idle", "Running", "Passed", "Required failure", "Optional failure"][usize::from(status)];
                    caption.push_str(&format!("  {label}"));
                    search.push_str(&format!(" status {label}").to_lowercase());
                } else if let Some(mode) = block.structure_mode() {
                    let label = ["Data", "Save", "Load", "Corner"][usize::from(mode)];
                    caption.push_str(&format!("  {label}"));
                    search.push_str(&format!(" mode {label}").to_lowercase());
                } else if let Some(pose) = block.automation() {
                    let mut text = direction(pose.front).to_owned();
                    if block.launch_id() == 4378 && pose.front[1] != 0 {
                        text.push_str(&format!(" top {}", direction(pose.top)));
                    }
                    if pose.triggered {
                        text.push_str(" Triggered");
                    }
                    if pose.crafting {
                        text.push_str(" Crafting");
                    }
                    if !pose.triggered && !pose.crafting {
                        text.push_str(" Idle");
                    }
                    search.push_str(&format!(" {}", text.to_lowercase()));
                    if pose.front[1] != 0 && block.launch_id() == 4378 {
                        text = text.replace(&format!(" top {}", direction(pose.top)),
                            &format!(" top {}", &direction(pose.top)[..1]));
                    }
                    if pose.triggered && pose.crafting {
                        text = text.replace(" Triggered Crafting", " On · Craft");
                    }
                    caption.push_str(&format!("  {text}"));
                } else if let Some(age) = block.brittle_age().or_else(|| block.frosted_age()) {
                    caption.push_str(&format!("  Age {age}/3"));
                    search.push_str(&format!(" age {age}"));
                } else if let Some(face) = block.ice_crystal_facing() {
                    let side = match face {
                        [0,1,0] => "Up",
                        [0,-1,0] => "Down",
                        [0,0,-1] => "North",
                        [1,0,0] => "East",
                        [0,0,1] => "South",
                        _ => "West",
                    };
                    caption.push_str(&format!("  {side}"));
                    search.push_str(&format!(" facing {}", side.to_lowercase()));
                } else if block.is_barrel() {
                    let side = ["North", "East", "South", "West", "Up", "Down"][block.barrel_turn() as usize];
                    let lid = if block.barrel_open() {
                        "Open"
                    } else {
                        "Closed"
                    };
                    caption.push_str(&format!("  {side} {lid}"));
                    search.push_str(&format!(" {side} {lid}").to_lowercase());
                } else if let Some((hanging, shape)) = block.spike_profile() {
                    let tip = if hanging { "Down" } else { "Up" };
                    let width = ["Tip", "Joined", "Frustum", "Middle", "Base"][shape as usize];
                    caption.push_str(&format!("  {tip} {width}"));
                    search.push_str(&format!(" {tip} {width}").to_lowercase());
                    if hanging {
                        search.push_str(" hanging");
                    }
                    if shape == 1 {
                        search.push_str(" tip_merge");
                    }
                } else if block.launch_id() == 4248 {
                    let phase = match block {
                        Block::WetPotentSulfur => "Submerged",
                        Block::DormantPotentSulfur => "Dormant",
                        Block::EruptingPotentSulfur => "Erupting",
                        Block::ContinuousPotentSulfur => "Continuous",
                        _ => "Dry",
                    };
                    caption.push_str(&format!("  {phase}"));
                    search.push(' ');
                    search.push_str(&phase.to_lowercase());
                } else if block.is_wood_shelf() {
                    let label = ["Off", "Single", "Left", "Middle", "Right"][block.shelf_power() as usize];
                    caption.push_str(&format!("  {label}"));
                    search.push_str([" unpowered off", " powered single", " powered leftmost", " powered middle center", " powered rightmost"][block.shelf_power() as usize]);
                    if !block.is_waterlogged() {
                        search.push_str(" dry");
                    }
                } else if block.is_campfire() {
                    let heat = if block.campfire_lit() { "Lit" } else { "Cold" };
                    let signal = if block.campfire_signal() { " Signal" } else { "" };
                    caption.push_str(&format!("  {heat}{signal}"));
                    search.push_str(&format!(" {heat}{signal}").to_lowercase());
                } else if let Some((distance, bottom, wet)) = block.scaffolding() {
                    let form = if bottom { "Floating" } else { "Standing" };
                    caption.push_str(&format!("  {form} {distance}"));
                    search.push_str(&format!(" {} distance {distance}", form.to_lowercase()));
                    if !wet {
                        search.push_str(" dry");
                    }
                } else if let Some(pose) = village_pose(block) {
                    // The list shares a narrow column with the state ID. Keep
                    // the full bearing and electrical state in text searches.
                    let short = pose.replace("North","N").replace("South","S")
                        .replace("East","E").replace("West","W").replace("Powered","On");
                    caption.push_str(&format!("  {short}"));
                    search.push_str(&format!(" {pose} {short}").to_lowercase());
                } else if let Some(statue) = block.copper_statue() {
                    let pose = ["Standing", "Sitting", "Running", "Star"][usize::from(statue.pose)];
                    caption.push_str(&format!("  {pose}"));
                    search.push_str(&format!(" {pose}").to_lowercase());
                } else if let Some(bulb) = block.copper_bulb() {
                    let light = if bulb.lit { "Lit" } else { "Dark" };
                    let power = if bulb.powered { "Powered" } else { "Idle" };
                    caption.push_str(&format!("  {light} {power}"));
                    search.push_str(&format!(" {light} {power}").to_lowercase());
                } else if let Some(hanging) = block.lantern_hanging() {
                    let mount = if hanging { "Hanging" } else { "Standing" };
                    caption.push_str(&format!("  {mount}"));
                    search.push_str(&format!(" {mount}").to_lowercase());
                } else if let Some(pose) = material_pose(block, &mut search) {
                    caption.push_str(&format!("  {pose}"));
                    search.push_str(&format!(" {pose}").to_lowercase());
                } else if !matches!(block.launch_id(), 71 | 91 | 4275 | 4318..=4329 | 4331..=4336 | 4389..=4391) {
                    caption.push_str(separator);
                    caption.push_str(&items[i].key);
                }
                search.push(' ');
                search.push_str(&items[i].search);
                i
            });
            if let Some((mount, _)) = block.workshop_pose().filter(|_| block.launch_id() == 4299) {
                let label = ["Floor", "Wall", "Ceiling"][usize::from(mount)];
                caption.push_str(&format!(" · {label}"));
                search.push_str(&format!(" {label}").to_lowercase());
            }
            let turn = block
                .glaze_turn()
                .map(usize::from)
                .or_else(|| block.is_wood_shelf().then(|| usize::from(block.storage_turn())))
                .or_else(|| block.is_campfire().then(|| block.campfire_turn()))
                .or_else(|| block.loom_turn().map(usize::from))
                .or_else(|| block.workshop_pose().map(|(_, turn)| usize::from(turn)))
                .or_else(|| block.copper_statue().map(|s| usize::from(s.turn)))
                .or_else(|| (block.launch_id() == 91).then(|| usize::from(block.plant_turn().unwrap())))
                .or_else(|| (block.launch_id() == 149).then(|| block.stonecutter_turn()));
            if let Some(turn) = turn {
                let side = ["North", "East", "South", "West"][turn];
                if block.is_campfire() || block.is_wood_shelf() || block.launch_id() == 4299 {
                    caption.push(' ');
                    caption.push_str(&side[..1]);
                } else {
                    caption.push_str(&format!(" · {side}"));
                }
                search.push(' ');
                search.push_str(&side.to_lowercase());
            } else if matches!(block.launch_id(), 64 | 71 | 96 | 107 | 228 | 229 | 4275) {
                let side = match block.fixture_side().unwrap() {
                    [0, 0, -1] => "North",
                    [1, 0, 0] => "East",
                    [0, 0, 1] => "South",
                    _ => "West",
                };
                let opened =
                    block.is_open_door() || block.is_open_gate() || block.is_open_trapdoor();
                let pose = if opened { "Open" } else { "Shut" };
                let state = match block.launch_id() {
                    64 | 71 | 228 => {
                        let half = if block.is_upper_door() { "Top" } else { "Low" };
                        let hinge = if block.left_hinge() { "Left" } else { "Right" };
                        search.push_str(&format!(" {half} {hinge} hinge").to_lowercase());
                        format!("{half} {} ", &hinge[..1])
                    }
                    96 | 229 | 4275 => {
                        if block.is_upper_hatch() {
                            "Top ".to_string()
                        } else {
                            "Low ".to_string()
                        }
                    }
                    _ => String::new(),
                };
                search.push_str(&format!(" {side} {state}{pose}").to_lowercase());
                if !opened {
                    search.push_str(" closed");
                }
                caption.push_str(&format!(" {state}{pose} {}", &side[..1]));
                if block.launch_id() == 4275 || block.copper_fixture().is_some() {
                    search.push_str(if block.launch_id() == 4275 { " hinge" } else { " facing" });
                    if block.iron_hatch_powered() || block.copper_fixture().is_some_and(|p| p.powered) {
                        caption.push_str(" On");
                        search.push_str(" powered");
                    } else {
                        search.push_str(" idle");
                    }
                }
            } else if matches!(block.launch_id(), 75 | 76 | 221 | 223 | 4176 | 4177) {
                let rod = block.launch_id() == 221;
                let direction = if let Some(facing) = block.end_rod_facing() {
                    facing
                } else if rod {
                    block.rod_facing().unwrap()
                } else {
                    block.support().unwrap_or([0, -1, 0]).map(|d| -d)
                };
                let (short, label) = match direction {
                    [0, 1, 0] => ("Up", "up"),
                    [0, -1, 0] => ("Dn", "down"),
                    [1, 0, 0] => ("E", "east"),
                    [-1, 0, 0] => ("W", "west"),
                    [0, 0, -1] => ("N", "north"),
                    _ => ("S", "south"),
                };
                caption.push_str(&format!(" {short}"));
                search.push_str(&format!(" facing {label}"));
                if rod {
                    if block.rod_powered() {
                        caption.push_str(" On");
                        search.push_str(" charged powered");
                    } else {
                        caption.push_str(" Off");
                        search.push_str(" idle");
                    }
                } else if block.launch_id() == 4177 {
                    search.push_str(" end rod");
                } else if direction[1] == 0 {
                    search.push_str(" wall");
                } else {
                    search.push_str(" standing");
                }
            } else if block.launch_id() == 211 {
                let (axis, label) = match block.activator_rise() {
                    Some([1, 0]) => ("+E", "ascending east"),
                    Some([-1, 0]) => ("+W", "ascending west"),
                    Some([0, 1]) => ("+S", "ascending south"),
                    Some(_) => ("+N", "ascending north"),
                    _ if block.activator_along_x() => ("EW", "east west"),
                    _ => ("NS", "north south"),
                };
                let (power, state) = if block.activator_powered() {
                    ("On", "powered")
                } else {
                    ("Off", "unpowered")
                };
                caption.push_str(&format!(" {axis} {power}"));
                search.push_str(&format!(" {label} {state}"));
            } else if matches!(block.launch_id(), 4329 | 4331..=4334) {
                for face in block.sculk_input().into_iter().chain(block.sculk_faces()) {
                    let direction = match face {
                        [0, -1, 0] => "Down",
                        [0, 1, 0] => "Up",
                        [0, 0, -1] => "North",
                        [1, 0, 0] => "East",
                        [0, 0, 1] => "South",
                        _ => "West",
                    };
                    caption.push(' ');
                    caption.push_str(&direction[..1]);
                    search.push_str(&format!(" {}", direction.to_lowercase()));
                }
                let state = match block.launch_id() {
                    4331 if block.sculk_active() => "Bloom",
                    4333 if block.sculk_active() => "Shrieking",
                    4334 => "",
                    _ if block.sculk_active() => "Active",
                    _ if block.mining_state() != block => "Cooldown",
                    _ => "Idle",
                };
                if !state.is_empty() {
                    caption.push_str(&format!(" {state}"));
                    search.push_str(&format!(" {}", state.to_lowercase()));
                }
                if block.can_waterlog() && !block.is_waterlogged() {
                    search.push_str(" dry");
                }
            } else if let Some(coral) = block.coral() {
                if block.launch_id() == 217 {
                    let (label, words) = match coral.support().unwrap() {
                        [0, -1, 0] => ("Floor", "floor fan"),
                        [0, 0, 1] => ("N", "wall fan north"),
                        [-1, 0, 0] => ("E", "wall fan east"),
                        [0, 0, -1] => ("S", "wall fan south"),
                        _ => ("W", "wall fan west"),
                    };
                    caption.push_str(&format!(" {label}"));
                    search.push_str(&format!(" {words}"));
                    // Wall fans have a separate block name but no distinct item.
                    if label != "Floor" {
                        let key = items[item.unwrap()].name.to_lowercase().replace(' ', "_");
                        search.push(' ');
                        search.push_str(&key.replace("_fan", "_wall_fan"));
                    }
                }
                search.push_str(if coral.alive() { " live" } else { " dead" });
                if !coral.wet() && block.can_waterlog() {
                    search.push_str(" dry");
                }
            } else if let Some(face) = block.hive_face() {
                let (short, label) = match face {
                    [0, 0, -1] => ("N", "north"),
                    [0, 0, 1] => ("S", "south"),
                    [-1, 0, 0] => ("W", "west"),
                    _ => ("E", "east"),
                };
                let level = block.honey().unwrap();
                caption.push_str(&format!(" {short} {level}/5"));
                search.push_str(&format!(" entrance {label} honey {level}"));
                search.push_str(match level {
                    0 => " empty",
                    5 => " full ready",
                    _ => " filling",
                });
            } else if let Some(face) = block.outlet() {
                let (short, label) = match face {
                    [0, -1, 0] => ("D", "down"),
                    [0, 0, -1] => ("N", "north"),
                    [0, 0, 1] => ("S", "south"),
                    [-1, 0, 0] => ("W", "west"),
                    _ => ("E", "east"),
                };
                let (power, description) = if block.hopper_enabled() {
                    ("On", "enabled unpowered")
                } else {
                    ("Off", "disabled powered locked")
                };
                caption.push_str(&format!(" {short} {power}"));
                search.push_str(&format!(" outlet {label} {description}"));
            } else if let Some(mask) = block.brewing_wells() {
                caption.push_str(&format!("  {}/3", mask.count_ones()));
                search.push_str(" bottle wells");
                if mask == 0 {
                    search.push_str(" empty");
                }
                for (i, labels) in [" left", " middle center", " right"]
                    .into_iter()
                    .enumerate()
                {
                    if mask & (1 << i) != 0 {
                        search.push_str(labels);
                    }
                }
            } else if matches!(block.launch_id(), 247 | 248) {
                if let Some(support) = block.support() {
                    let wall = match support {
                        [0, 0, -1] => "North",
                        [1, 0, 0] => "East",
                        [0, 0, 1] => "South",
                        _ => "West",
                    };
                    caption.push_str(&format!(" {}", &wall[..1]));
                    search.push_str(&format!(" {wall} wall").to_lowercase());
                }
                let tension = if block.tripwire_attached() { "Taut" } else { "Slack" };
                let power = if block.tripwire_powered() { "On" } else { "Off" };
                caption.push_str(&format!(" {tension} {power}"));
                search.push_str(&format!(" {tension} {power}").to_lowercase());
            } else if matches!(block.launch_id(), 72 | 178 | 179 | 206..=208) || block.control_turn().is_some() {
                if let Some(turn) = block.control_turn() {
                    let side = ["North", "East", "South", "West"][turn];
                    let mount = match block.support() {
                        Some([0, -1, 0]) => "Floor",
                        Some([0, 1, 0]) => "Ceiling",
                        _ => "Wall",
                    };
                    caption.push_str(&format!("  {mount} {}", &side[..1]));
                    search.push_str(&format!(" {mount} {side}").to_lowercase());
                }
                if block.launch_id() == 69 {
                    let power = if block.control_powered() { "On" } else { "Off" };
                    caption.push_str(&format!(" · {power}"));
                    search.push_str(&format!(" {power}").to_lowercase());
                } else if block.mining_state() == block {
                    caption.push_str(" · Up");
                    search.push_str(" released");
                } else {
                    caption.push_str(" · Down");
                    search.push_str(" pressed");
                }
                if matches!(block.launch_id(), 207 | 208) {
                    let n = block.plate_signal().unwrap();
                    caption.push_str(&format!(" {n}"));
                    search.push_str(&format!(" power {n}"));
                }
            } else if let Some(banner) = block.banner() {
                let turn = banner.rotation;
                let mount = if banner.wall { "Wall" } else { "Post" };
                let side = COMPASS[usize::from(turn)];
                caption.push_str(&format!(" {mount} {side}"));
                search.push_str(&format!(" {mount} {side} turn {turn}").to_lowercase());
                if !banner.wall {
                    search.push_str(" standing floor");
                }
                if turn % 4 == 0 {
                    search.push_str([" south", " west", " north", " east"][usize::from(turn / 4)]);
                }
            } else if let Some(board) = block.sign() {
                use rustcraft_voxel::signs::Mount;
                let (label, mount) = match board.mount {
                    Mount::Post => ("Post", "standing post"),
                    Mount::Wall => ("Wall", "wall"),
                    Mount::Parallel => ("Pair", "ceiling parallel"),
                    Mount::Converging => ("Tied", "ceiling converging"),
                    Mount::Bracket => ("Beam", "wall bracket"),
                };
                // A side beam projects out from the support. The
                // writing surface faces a quarter-turn from its axis.
                let turn = (board.rotation + 4 * u8::from(board.mount == Mount::Bracket)) % 16;
                let side = COMPASS[usize::from(turn)];
                caption.push_str(&format!(" {label} {side}"));
                search.push_str(&format!(" {mount} {label} {side} turn {turn}").to_lowercase());
                if turn % 4 == 0 {
                    search.push_str([" south", " west", " north", " east"][usize::from(turn / 4)]);
                }
            } else if let Some(axis) = block.chain_axis().or_else(|| {
                block.stone_pillar().and_then(|(base, axis)| matches!(base,Block::BoneBlock|Block::HayBlock|Block::PurpurPillar|Block::OchreFroglight|Block::PearlescentFroglight|Block::VerdantFroglight).then_some(axis))
            }) {
                let axis = ["X", "Y", "Z"][axis];
                caption.push_str(&format!(" {axis}"));
                search.push_str(&format!(" axis {axis}").to_lowercase());
            } else if let Some(stair) = block.stair() {
                let side = ["North", "East", "South", "West"][usize::from(stair.facing)];
                let half = if stair.upper { "Upper" } else { "Lower" };
                let wet = if stair.wet { "Wet " } else { "" };
                let layer = if stair.upper { "Top" } else { "Low" };
                caption.push_str(&format!("  {wet}{layer} {}", &side[..1]));
                search.push_str(&format!(" {half} {side}").to_lowercase());
            } else if block.slab().is_some() {
                let kind = if block.is_double_slab() {
                    "Double"
                } else if block.is_upper_slab() {
                    "Upper"
                } else {
                    "Lower"
                };
                let wet = if block.is_waterlogged() { "Wet " } else { "" };
                caption.push_str(&format!("  {wet}{kind}"));
                search.push(' ');
                search.push_str(&kind.to_lowercase());
            }
            if let Some(level) = block.light_level() {
                caption.push_str(&format!("  Level {level}"));
                search.push_str(&format!(" level {level}"));
            }
            if block.is_waterlogged() {
                if block.slab().is_none() && block.stair().is_none() {
                    caption.push_str(
                        if matches!(block.launch_id(), 96 | 211 | 215 | 217 | 221 | 229 | 4275)
                            || block.is_sign()
                            || block.chain_axis().is_some()
                        {
                            " Wet"
                        } else {
                            " · Wet"
                        },
                    );
                }
                search.push_str(" wet waterlogged");
            }
            // Export the vessel under its own item key. Keep the plant's
            // ordinary display name in the compact list and in text search.
            let plant = block.potted_plant().map(|plant| {
                let key = material_key(plant);
                let i = items.binary_search_by_key(&key, |e| (e.stack.id, e.stack.meta))
                    .expect("each potted plant has a portable material");
                caption.push_str(" Potted");
                search.push(' ');
                search.push_str(&items[i].search);
                i
            });
            State {
                block,
                item,
                plant,
                name,
                caption,
                search,
                tiles: Tiles::new(None, Some(block)),
            }
        })
        .collect()
}

pub(super) fn cargo(stack: Stack) -> Option<Block> {
    let kind = rustcraft_voxel::vehicles::VehicleKind::from_item(stack.id)?;
    crate::machine_art::cargo(kind).map(|(block, _)| block)
}

pub(super) fn items() -> Vec<Entry> {
    // A compact palette token can represent a full pattern component.
    let palette: BTreeSet<_> = (0..creative::PALETTE.len())
        .filter_map(creative::stack)
        .map(|stack| (stack.id, stack.meta))
        .collect();
    let mut keys = palette.clone();
    keys.extend(ITEMS.iter().map(|it| (it.id, Stack::one(it.id).meta)));
    keys.extend(
        Block::ALL
            .iter()
            .filter(|b| !b.is_air() && **b != Block::EndGateway)
            .copied()
            .map(material_key),
    );
    keys.extend(RECIPES.iter().map(|r| (r.output.id, r.output.meta)));
    keys.extend(SMELTING.iter().map(|(_, s)| (s.id, s.meta)));
    // Walk the actual stand transitions, including base, extended, strong
    // and splash bottles. The palette lists current formulas, but a save
    // can still have the original aliases.
    let mut bottles = vec![0];
    let mut seen = BTreeSet::from([0]);
    while let Some(meta) = bottles.pop() {
        for ingredient in ITEMS {
            if let Some(result) = alchemy::mix(meta, ingredient.id)
                && seen.insert(result)
            {
                keys.insert((373, u64::from(result)));
                bottles.push(result);
            }
        }
    }
    keys.into_iter()
        .filter(|&(id, _)| !Block::is_legacy_item(id))
        .map(|(id, meta)| {
            let stack = Stack { id, meta, count: 1 };
            let def = item(id).expect("unregistered content");
            // The catalog also previews machine-only piston parts and
            // items that bypass standard placement, like signs and buckets.
            let block = placement::block(stack).or(match id {
                34 | 36 | 323 | 600 | 4389..=4391 => Block::from_item(id, meta),
                326 => Some(Block::Water),
                327 => Some(Block::Lava),
                652 => Some(Block::PowderSnow),
                _ => None,
            });
            let key = format!("{id}:{meta}");
            let name = labels::name(Some(stack));
            let compact = match id {
                403 => name.strip_prefix("Enchanted ").map(str::to_owned),
                662 => Some("Netherite Upgrade Template".to_owned()),
                id if rustcraft_survival::trim::is_template(id) => {
                    Some(name.replace(" Smithing", ""))
                }
                4309..=4316 => Some(
                    name.replace(" Copper Golem Statue", " Statue")
                        .replace(" (", " · ")
                        .replace(')', ""),
                ),
                _ => formula_name(stack),
            };
            let mut search = format!(
                "{name} {} {} {}",
                compact.as_deref().unwrap_or_default(),
                def.name,
                block.map_or(String::new(), |b| format!("{b:?}"))
            )
            .to_lowercase();
            if stack.is_ominous_banner() {
                search.push_str(
                    " white_banner@ominous white_wall_banner@ominous standing post wall outpost",
                );
            }
            if stack.is_coral() {
                search.push(' ');
                search.push_str(&name.to_lowercase().replace(' ', "_"));
            }
            Entry {
                stack,
                key,
                name,
                compact,
                tiles: Tiles::new(Some(stack), block.map(automatic).or_else(|| cargo(stack))),
                creative: palette.contains(&(id, meta)),
                block,
                search,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspectors_show_live_potion_times_and_fuel_for_the_selected_stack() {
        use alchemy::{Delivery, Formula, Grade, Kind};

        let entries = items();
        let find = |id, meta| {
            entries
                .iter()
                .find(|e| (e.stack.id, e.stack.meta) == (id, meta))
                .unwrap()
        };
        assert_eq!(find(44, 2).stack_data().fuel, 150);
        assert_eq!(find(44, 0).stack_data().fuel, 0);
        assert_eq!(find(5, 0).stack_data().fuel, 300);
        assert_eq!(find(5, 10).stack_data().fuel, 0);
        assert_eq!(find(5, 11).stack_data().fuel, 0);

        // An old projectile in flight retains its historical duration.
        // Throwing a new bottle with that same item code uses the live recipe.
        assert_eq!(alchemy::dose(16386).unwrap().ticks, 2701);
        assert_eq!(find(373, 16386).stack_data().effect_ticks, Some(3600));
        assert_eq!(find(373, 0).stack_data().effect_ticks, None);
        let speed = Formula::find(Kind::Swiftness, Grade::Base).unwrap();
        for (delivery, ticks) in [
            (Delivery::Drink, 3600),
            (Delivery::Splash, 3600),
            (Delivery::Lingering, 900),
            (Delivery::Tipped, 450),
        ] {
            let stack = speed.stack(delivery);
            assert_eq!(
                find(stack.id, stack.meta).stack_data().effect_ticks,
                Some(ticks)
            );
        }
        for entry in &entries {
            let data = entry.stack_data();
            if let Some((formula, delivery)) = Formula::read(entry.stack) {
                let mut doses = formula.doses(delivery).peekable();
                assert_eq!(
                    data.effect_ticks,
                    doses.peek().map(|d| d.ticks),
                    "{}",
                    entry.key
                );
                assert!(doses.all(|d| data.effect_ticks == Some(d.ticks)));
            } else {
                assert_eq!(data.effect_ticks, None);
            }
            if entry.creative {
                assert!(data.limit.is_some(), "{}", entry.key);
                assert!(entry.slot_sample().valid(), "{}", entry.key);
            }
        }
    }

    #[test]
    fn archaeology_catalog_names_the_source_stage_and_first_brushed_face() {
        let entries = items();
        let poses = states(&entries);
        let faces = ["Up", "Down", "North", "East", "South", "West"];
        for (base, source) in [
            (Block::WarmRuinSand, "Warm Ruin"),
            (Block::ColdRuinGravel, "Cold Ruin"),
            (Block::DesertWellSand, "Well"),
            (Block::TrailGravel, "Trail Ruins"),
            (Block::RareTrailGravel, "Rare Trail"),
            (Block::DesertPyramidSand, "Pyramid"),
        ] {
            for i in 0..19 {
                let row = &poses[base as usize + i];
                let name = if base.brush_host() == Some(Block::Gravel) {
                    "Suspicious Gravel"
                } else {
                    "Suspicious Sand"
                };
                assert_eq!(row.list_name(&entries), name);
                assert_eq!(
                    entries[row.item.unwrap()].stack,
                    Stack::one(base.launch_id())
                );
                assert_eq!(row.tiles.procedural, Some("textures::sediment"));
                let stage = i.div_ceil(6);
                let mut label = format!("{source} {stage}/3");
                if i > 0 {
                    label.push(' ');
                    label.push_str(faces[(i - 1) % 6]);
                }
                assert!(row.caption.ends_with(&label), "{}", row.caption);
                assert!(!row.matches("empty", &entries));
                assert_eq!(
                    row.matches("warm ocean ruins", &entries),
                    base == Block::WarmRuinSand
                );
                assert_eq!(
                    row.matches("cold ocean ruins", &entries),
                    base == Block::ColdRuinGravel
                );
                assert_eq!(row.matches("well", &entries), base == Block::DesertWellSand);
                assert_eq!(
                    row.matches("rare trail ruins", &entries),
                    base == Block::RareTrailGravel
                );
                assert_eq!(
                    row.matches("desert pyramid", &entries),
                    base == Block::DesertPyramidSand
                );
            }
        }
        for blank in [Block::SuspiciousSand, Block::SuspiciousGravel] {
            assert!(poses[blank as usize].matches("empty", &entries));
        }
        for (id, name) in [
            (693, "Angler"),
            (694, "Shelter"),
            (695, "Snort"),
            (696, "Blade"),
            (697, "Explorer"),
            (698, "Mourner"),
            (699, "Plenty"),
        ] {
            let row = entries.iter().find(|e| e.stack == Stack::one(id)).unwrap();
            assert!(row.creative);
            assert_eq!(row.name, format!("{name} Pottery Sherd"));
            assert_eq!(row.tiles.sprite, Some(1010 + u32::from(id - 693)));
        }
    }

    #[test]
    fn beacon_selections_show_their_saved_effects_and_share_one_item() {
        let entries = items();
        let mut captions = std::collections::HashSet::new();
        for row in states(&entries)
            .iter()
            .filter(|s| s.block.launch_id() == 4380)
        {
            assert_eq!(row.list_name(&entries), "Beacon");
            assert_eq!(entries[row.item.unwrap()].stack, Stack::one(4380));
            let (_, label) = row.caption.split_once("  ").unwrap();
            assert!(!label.contains(':'));
            assert!(captions.insert(label.to_owned()));
            assert!(row.matches(&label.to_lowercase(), &entries));
            assert_eq!(
                row.matches("regeneration", &entries),
                label.ends_with("+Regen")
            );
        }
        assert_eq!(captions.len(), 16);
        assert!(captions.contains("Unset"));
        for primary in ["Speed", "Haste", "Resistance", "Jump Boost", "Strength"] {
            for secondary in ["", " II", " +Regen"] {
                assert!(captions.contains(&format!("{primary}{secondary}")));
            }
        }
    }

    #[test]
    fn sculk_state_links_preserve_masks_phases_and_wet_previews() {
        let items = items();
        let mut captions = std::collections::HashSet::new();
        for row in states(&items)
            .into_iter()
            .filter(|r| matches!(r.block.launch_id(), 4329..=4334))
        {
            let b = row.block;
            let id = b.launch_id();
            assert_eq!(items[row.item.unwrap()].stack, Stack::one(id));
            assert_eq!(row.tiles.water.is_some(), b.is_waterlogged());
            assert_eq!(row.matches("waterlogged", &items), b.is_waterlogged());
            assert_eq!(row.caption.contains("Wet"), b.is_waterlogged());
            assert!(
                captions.insert((id, row.caption.split_once(' ').unwrap().1.to_owned())),
                "{b:?}"
            );
        }
        assert_eq!(captions.len(), 163);
    }

    #[test]
    fn earthen_catalog_identifies_the_contents_turn_and_damage_of_every_pose() {
        let entries = items();
        let poses = states(&entries);
        for id in [4327, 4328] {
            let entry = entries.iter().find(|e| e.stack == Stack::one(id)).unwrap();
            assert!(entry.creative && entry.tiles.sprite.is_none());
            assert_eq!(entry.tiles.procedural, Some("textures::earthen"));
            if id == 4327 {
                assert_eq!(entry.placed(), Some(Block::chiseled_bookshelf(2, 0)));
            }
            let mut captions = std::collections::BTreeSet::new();
            for row in poses.iter().filter(|s| s.block.launch_id() == id) {
                let block = row.block;
                assert_eq!(row.list_name(&entries), &entry.name);
                assert_eq!(row.tiles.water.is_some(), block.is_waterlogged());
                let turn = usize::from(block.storage_turn());
                assert!(row.matches(["north", "east", "south", "west"][turn], &entries));
                let detail = if let Some(mask) = block.shelf_mask() {
                    format!("{} books", mask.count_ones())
                } else if block.pot_cracked() {
                    "cracked".into()
                } else {
                    "intact".into()
                };
                assert!(row.matches(&detail, &entries));
                assert!(captions.insert(row.caption.split_once(' ').unwrap().1));
            }
            assert_eq!(captions.len(), if id == 4327 { 256 } else { 16 });
        }
    }

    #[test]
    fn resource_columns_name_their_axis_and_ingredients_stay_in_their_own_slots() {
        let rows = items();
        let placed = states(&rows);
        for id in [4097, 4099, 4149] {
            let mut seen = [false; 3];
            for state in placed.iter().filter(|s| s.block.launch_id() == id) {
                let axis = state.block.stone_pillar().unwrap().1;
                let letter = ["x", "y", "z"][axis];
                assert!(state.matches(&format!("axis {letter}"), &rows));
                assert!(state.caption.ends_with(&letter.to_uppercase()));
                assert_eq!(rows[state.item.unwrap()].stack, Stack::one(id));
                assert!(!seen[axis]);
                seen[axis] = true;
            }
            assert!(seen.into_iter().all(|v| v));
        }
        for (id, tile) in [656, 644, 645, 646].into_iter().zip(941..) {
            let e = rows.iter().find(|e| e.stack == Stack::one(id)).unwrap();
            assert_eq!(e.tiles.sprite, Some(tile));
            assert_eq!(e.block, None);
            assert!(Filter::Items.includes(e) && e.creative);
        }
    }

    #[test]
    fn coal_block_has_terrain_and_stays_separate_from_coal_and_placeable_sprites() {
        let catalog = items();
        let find = |id| catalog.iter().find(|e| e.stack == Stack::one(id)).unwrap();
        let block = find(4096);
        assert!(Filter::Blocks.includes(block) && !Filter::Items.includes(block));
        assert_eq!(block.block, Some(Block::CoalBlock));
        assert!(block.creative && block.tiles.terrain.is_some());
        assert_eq!(block.tiles.sprite, None);
        for id in [263, 324, 642, 2256] {
            let entry = find(id);
            assert!(Filter::Items.includes(entry) && !Filter::Blocks.includes(entry));
            assert!(entry.tiles.sprite.is_some());
        }
        assert!(find(214).tiles.sprite.is_some());
    }

    #[test]
    fn book_rows_keep_the_spell_and_rank_visible_and_full_names_searchable() {
        let entries = items();
        let mut names = BTreeSet::new();
        for entry in entries.iter().filter(|entry| entry.stack.id == 403) {
            let name = entry.list_name();
            assert!(name.starts_with("Book · "));
            assert_eq!(format!("Enchanted {name}"), entry.name);
            assert_eq!(entry.name, labels::name(Some(entry.stack)));
            assert!(entry.matches(&entry.name.to_lowercase()));
            assert!(entry.matches(&name.to_lowercase()));
            assert!(names.insert(name), "{name}");
        }
        assert!(names.contains("Book · Projectile Protection I"));
        assert!(names.contains("Book · Projectile Protection IV"));
    }

    #[test]
    fn formula_rows_identify_both_grade_and_delivery_without_a_tooltip() {
        use alchemy::{Delivery, Formula, Grade};

        let entries = items();
        let mut names = BTreeSet::new();
        for entry in &entries {
            let Some((mix, delivery)) = Formula::read(entry.stack) else {
                continue;
            };
            let name = entry.list_name();
            let grade = match mix.grade() {
                Grade::Base => "",
                Grade::Long => "Long ",
                Grade::Strong => "Strong ",
            };
            let form = match delivery {
                Delivery::Drink => "Drink",
                Delivery::Splash => "Splash",
                Delivery::Lingering => "Lingering",
                Delivery::Tipped => "Arrow",
            };
            let kind = mix.kind().name().trim_start_matches("the ");
            let suffix = if mix.stack(delivery) == entry.stack {
                String::new()
            } else {
                format!(" #{}", entry.stack.meta)
            };
            assert_eq!(name, &format!("{form} · {grade}{kind}{suffix}"));
            assert!(entry.matches(&name.to_lowercase()));
            assert_eq!(entry.name, labels::name(Some(entry.stack)));
            assert!(names.insert(name), "{name}");
        }
        assert_eq!(names.len(), 216);
    }

    #[test]
    fn state_rows_keep_the_serialized_id_and_exact_variant_separate() {
        let entries = items();
        let rows = states(&entries);
        for (id, row) in rows.iter().enumerate() {
            assert_eq!(row.block.state_id() as usize, id);
            if row.block.is_legacy_millwater() {
                assert!(!row.matches("", &entries));
                assert!(!row.matches(&format!("#{id}"), &entries));
                assert!(row.item.is_none());
                continue;
            }
            assert!(row.matches(&format!("#{id}"), &entries));
            if row.block.is_air() || row.block == Block::EndGateway {
                assert!(row.item.is_none());
            } else {
                let item = &entries[row.item.unwrap()];
                assert!(row.matches(&item.key, &entries));
                assert!(item.matches(&format!("#{id}")));
            }
        }
        let find = |query| {
            rows.iter()
                .filter(|s| s.matches(query, &entries))
                .map(|s| s.block)
                .collect::<Vec<_>>()
        };
        assert_eq!(find("35:2"), [Block::MagentaWool]);
        assert_eq!(find("cake one"), [Block::CakeOne]);
        assert_eq!(find("301"), [Block::CakeOne]);
        assert_eq!(find("variant:3"), [Block::Fern]);
        let wet = find("terrain:28");
        assert!(wet.contains(&Block::BlueStainedGlassPaneWaterlogged));
        assert!(!wet.contains(&Block::BlueStainedGlassPane));
        assert_eq!(find("wet pane").len(), 16);
        for level in 0..=3 {
            assert_eq!(wet.contains(&Block::cauldron(level)), level != 0);
        }
        let snow = find("powder snow cauldron");
        for level in 1..=3 {
            let basin = Block::powder_cauldron(level);
            assert!(!wet.contains(&basin));
            assert!(snow.contains(&basin));
            assert!(find("terrain:241").contains(&basin));
            assert_eq!(material_key(basin), material_key(Block::Cauldron));
        }
        assert_eq!(material_key(Block::PowderSnow), (652, 0));
        let bucket = entries.iter().find(|e| e.stack.id == 652).unwrap();
        assert_eq!(bucket.block, Some(Block::PowderSnow));
        assert_eq!(placement::block(bucket.stack), None);
        assert_eq!(
            Tiles::new(None, Some(Block::PowderSnow)).procedural,
            Some("textures::powder")
        );
        for tile in ["terrain:15", "terrain:105"] {
            let matches = find(tile);
            assert!(!matches.contains(&Block::Bed));
            assert_eq!(
                matches.iter().filter(|b| b.launch_id() == 26).count(),
                16 * 8
            );
        }
        // Full wool, carpet, paired beds, slabs, stairs, banners and targets share the fleece.
        let fiber = find("terrain:105");
        assert_eq!(fiber.len(), 16 * (1 + 1 + 8 + 5 + 16 + 20 + 1) + 4 + 32);
        assert_eq!(fiber.iter().filter(|b| b.launch_id() == 4373).count(), 32);
        assert_eq!(find("banner wall").len(), 16 * 4);
        assert_eq!(find("banner standing").len(), 16 * 16);
        assert_eq!(find("black banner wall west"), [Block::BlackWallBannerW]);
        assert_eq!(fiber.iter().filter(|b| b.launch_id() == 4287).count(), 16);
        assert_eq!(fiber.iter().filter(|b| b.launch_id() == 248).count(), 4);
    }

    #[test]
    fn piston_parts_have_previews_without_allowing_placement() {
        let entries = items();
        for block in [Block::PistonHead, Block::MovingPiston] {
            let query = format!("#{}", block.state_id());
            let entry = entries.iter().find(|e| e.matches(&query)).unwrap();
            assert_eq!(entry.block, Some(block));
            assert!(entry.tiles.terrain.is_some());
            assert_eq!(placement::block(entry.stack), None);
        }
    }

    #[test]
    fn variant_slots_keep_distinct_visible_paint_in_the_assembled_atlas() {
        // A catalog row may share another row's tile (e.g. an overlay).
        // Compare distinct locations, including loads absent from Creative.
        let mut slots = BTreeMap::new();
        let entries = items();
        for e in entries.iter().filter(|e| e.tiles.sprite.is_some()) {
            slots.insert(item_art::sprite_origin(e.stack), e.stack);
        }
        for stack in entries.iter().map(|e| e.stack).filter(|s| s.is_bundle()) {
            // Keep one ticket and vary only the six low weight bits.
            for weight in 1..=64 {
                let bag = Stack {
                    meta: 4 << 6 | (weight - 1),
                    ..stack
                };
                assert!(bag.valid());
                let pos = item_art::sprite_origin(bag);
                if let Some(previous) = slots.insert(pos, bag) {
                    assert_eq!(previous.id, bag.id);
                }
            }
        }
        let atlas = item_art::sprite_sheet();
        let mut seen = std::collections::HashMap::new();
        for ([x, y], stack) in slots {
            let pixels = (0..256)
                .map(|i| atlas[(x + i % 16, y + i / 16)].0)
                .map(|p| if p[3] == 0 { [0; 4] } else { p })
                .collect::<Vec<_>>();
            assert!(pixels.iter().any(|p| p[3] != 0), "empty {stack:?}");
            if let Some(other) = seen.insert(pixels, stack) {
                panic!("identical sprite tiles for {stack:?} and {other:?}");
            }
        }
    }

    #[test]
    fn source_lookup_includes_placed_materials_and_all_variants() {
        let entries = items();
        let find = |query: &str| {
            entries
                .iter()
                .filter(|e| e.matches(query))
                .map(|e| e.key.as_str())
                .collect::<Vec<_>>()
        };
        for key in ["5:0", "5:1", "5:2"] {
            assert!(find("terrain:15").contains(&key));
        }
        assert!(find("terrain:135").contains(&"44:4"));
        assert!(find("terrain:135").contains(&"43:4"));
        assert!(find("terrain:135").contains(&"45:0"));
        assert_eq!(find("terrain:105").len(), 16 * 7 + 4);
        let ominous = Stack::ominous_banner();
        assert!(find("terrain:105").contains(&format!("{}:{}", ominous.id, ominous.meta).as_str()));
        for id in 4257..=4272 {
            assert!(find("terrain:105").contains(&format!("{id}:0").as_str()));
        }
        assert!(find("terrain:105").contains(&"4287:0"));
        assert!(find("terrain:105").contains(&"4373:0"));
        assert!(find("terrain:105").contains(&"287:0"));
        for meta in 0..16 {
            for id in [35, 147, 148, 171] {
                assert!(find("terrain:105").contains(&format!("{id}:{meta}").as_str()));
            }
        }
        for query in [
            "terrain:15",
            "terrain:16",
            "terrain:17",
            "terrain:78",
            "terrain:105",
            "terrain:106",
            "terrain:107",
        ] {
            let related = find(query);
            for meta in 0..16 {
                for id in [26, 355] {
                    assert!(related.contains(&format!("{id}:{meta}").as_str()));
                }
            }
        }
        for (tile, key) in [("terrain:162", "342:0"), ("terrain:183", "343:0")] {
            assert!(find(tile).contains(&key));
            let cart = entries.iter().find(|entry| entry.key == key).unwrap();
            assert!(cart.block.is_none());
            assert!(cart.tiles.sprite.is_some());
        }
        assert_eq!(find("sprite:22"), ["278:0"]);
        assert_eq!(find("sprite:151"), ["302:0", "303:0", "304:0", "305:0"]);
        let materials: BTreeSet<_> = entries.iter().filter_map(|e| e.tiles.worn).collect();
        assert_eq!(materials.len(), 8);
        assert_eq!(find("sprite:690"), ["725:0", "726:0", "727:0", "728:0"]);
        assert_eq!(find("sprite:984"), ["668:0", "669:0", "670:0", "671:0"]);
        assert_eq!(find("sprite:526"), ["588:0"]);
        assert!(
            entries
                .iter()
                .filter_map(|e| e.tiles.sprite)
                .all(|i| !materials.contains(&i))
        );
        assert_eq!(find("variant:3"), ["31:2"]);
        assert_eq!(find("variant:15"), ["98:2", "4242:0"]);
        for entry in entries {
            if matches!(entry.stack.id, 4389..=4391) {
                // Invisible blocks have an authored Creative guide and no terrain face.
                assert_eq!(entry.tiles.procedural, Some("textures::indicators"));
                assert_eq!(entry.tiles.terrain, None);
                let block = entry.block.expect("a guide must identify its placed state");
                assert!(crate::textures::indicators::selector(block).is_some());
            } else {
                assert!(
                    entry.tiles.sprite.is_some() || entry.tiles.terrain.is_some(),
                    "{}",
                    entry.key
                );
            }
            if let Some(tile) = entry.tiles.sprite {
                assert!((tile as usize) < item_art::SPRITE_TILES);
            }
            if let Some(tiles) = entry.tiles.terrain {
                assert!(tiles.iter().all(|&t| t < 384), "{} {tiles:?}", entry.key);
            }
        }
    }

    #[test]
    fn reef_shapes_share_items_without_hiding_the_wall_direction_or_wet_state() {
        let entries = items();
        let cases = states(&entries);
        let mut captions = std::collections::BTreeSet::new();
        let mut keys = std::collections::BTreeSet::new();
        let mut stacks = std::collections::BTreeSet::new();
        let mut walls = 0;
        for row in cases.iter().filter(|s| s.block.coral().is_some()) {
            let b = row.block;
            let item = &entries[row.item.unwrap()];
            assert_eq!(Some(item.stack), rustcraft_survival::placement::pick(b));
            assert_eq!(row.tiles.procedural, Some("textures::reef"));
            assert!(row.matches("coral", &entries));
            let item_key = item.name.to_lowercase().replace(' ', "_");
            assert!(row.matches(&item_key, &entries));
            if b.launch_id() == 217 {
                assert_eq!(
                    row.matches(&item_key.replace("_fan", "_wall_fan"), &entries),
                    b.support() != Some([0, -1, 0])
                );
            }
            assert_eq!(row.list_name(&entries), &item.name);
            assert!(row.matches(&format!("#{}", b.state_id()), &entries));
            assert!(row.matches(&item.key, &entries));
            assert_eq!(row.matches("waterlogged", &entries), b.is_waterlogged());
            assert_eq!(row.matches("dead", &entries), b.variant() >= 5);
            let expected = match b.launch_id() {
                215 => Some(752 + u32::from(b.variant())),
                217 => Some(772 + u32::from(b.variant())),
                _ => None,
            };
            assert_eq!(item.tiles.sprite, expected);
            assert!(captions.insert(row.caption.as_str()));
            keys.insert(&row.name);
            stacks.insert(&item.key);
            if row.matches("wall fan", &entries) {
                let direction = match b.support().unwrap() {
                    [0, 0, 1] => "north",
                    [-1, 0, 0] => "east",
                    [0, 0, -1] => "south",
                    [1, 0, 0] => "west",
                    _ => panic!(),
                };
                assert!(row.matches(direction, &entries));
                walls += 1;
            }
        }
        assert_eq!(
            (captions.len(), keys.len(), stacks.len(), walls),
            (130, 130, 30, 80)
        );
    }

    #[test]
    fn passage_states_keep_one_portable_anchor_and_no_gateway_item() {
        let entries = items();
        assert!(!entries.iter().any(|e| e.stack.id == 4382));
        let compass = entries.iter().find(|e| e.stack.id == 692).unwrap();
        assert_eq!(compass.tiles.sprite, Some(1008));
        let mut count = 0;
        for row in states(&entries) {
            let b = row.block;
            if !matches!(b.launch_id(), 4382..=4384) {
                continue;
            }
            count += 1;
            assert_eq!(row.tiles.procedural, Some("textures::passage"));
            if b == Block::EndGateway {
                assert!(row.item.is_none());
                assert!(row.matches("end gateway", &entries));
                continue;
            }
            assert_eq!(entries[row.item.unwrap()].stack, Stack::one(b.launch_id()));
            if let Some(charge) = b.anchor_charges() {
                assert!(row.caption.contains(&format!("Charge {charge}/4")));
            }
        }
        assert_eq!(count, 7);
    }

    #[test]
    fn honey_block_and_bottle_do_not_borrow_a_stair_or_fallback_sprite() {
        let entries = items();
        let find = |key: &str| entries.iter().find(|e| e.key == key).unwrap();
        let honey = find("238:0");
        assert_eq!(honey.block, Some(Block::HoneyBlock));
        assert_eq!(honey.tiles.terrain, Some([60, 61, 62]));
        assert_eq!(honey.tiles.sprite, None);
        assert!(honey.matches("terrain:60"));
        assert!(!honey.matches("terrain:202"));
        let bottle = find("620:0");
        assert_eq!(bottle.block, None);
        assert_eq!(bottle.tiles.sprite, Some(917));
        assert!(bottle.matches("sprite:917"));
        assert!(!bottle.matches("sprite:255"));
    }

    #[test]
    fn effigy_states_link_their_exact_portable_pose_and_finish() {
        let entries = items();
        let mut count = 0;
        for row in states(&entries) {
            let Some(s) = row.block.copper_statue() else {
                continue;
            };
            count += 1;
            let entry = &entries[row.item.unwrap()];
            assert_eq!(entry.stack.id, 4309 + u16::from(s.finish));
            assert_eq!(entry.stack.meta, u64::from(s.pose));
            let shown = entry.placed().unwrap().copper_statue().unwrap();
            assert_eq!(
                (shown.pose, shown.finish, shown.turn, shown.wet),
                (s.pose, s.finish, 2, false)
            );
            assert!(
                row.caption
                    .contains(["Standing", "Sitting", "Running", "Star"][s.pose as usize])
            );
            assert!(
                row.caption
                    .contains(["North", "East", "South", "West"][s.turn as usize])
            );
            assert_eq!(row.caption.contains("Wet"), s.wet);
            assert!(row.tiles.worn.is_none() && row.tiles.sprite.is_none());
        }
        assert_eq!(count, 256);
    }

    #[test]
    fn apiary_inventory_carried_and_default_model_face_the_viewer() {
        use crate::item_art::item_pose;
        use std::f32::consts::FRAC_PI_2;
        let entries = items();
        for &block in Block::ALL {
            if block.automation().is_some() {
                let pose = item_pose(block).automation().unwrap();
                assert_eq!(pose.front, [0, 0, 1]);
                assert!(!pose.triggered && !pose.crafting);
                continue;
            }
            if block.is_wood_shelf() {
                assert_eq!(item_pose(block).storage_turn(), 2);
                continue;
            }
            if block.launch_id() == 4329 {
                assert_eq!(item_pose(block).sculk_input(), Some([0, 0, 1]));
                continue;
            } else if block.vault_state().is_some() {
                assert_eq!(item_pose(block).vault_state().unwrap().0, 2);
                continue;
            }
            if block.copper_statue().is_some() {
                assert_eq!(item_pose(block).copper_statue().unwrap().turn, 2);
                continue;
            }
            if let Some((_, large)) = block.shelf() {
                assert_eq!(item_pose(block), Block::shelf_mushroom(2, large));
                continue;
            }
            if block.is_barrel() {
                let pose = item_pose(block);
                assert_eq!(pose.barrel_front(), [0, 0, 1]);
                assert!(!pose.barrel_open());
                continue;
            }
            if let Some((_, hydration, wet)) = block.dried_ghast_state() {
                assert_eq!(item_pose(block), Block::dried_ghast(2, hydration, wet));
                continue;
            }
            if block.launch_id() == 4256 {
                assert_eq!(item_pose(block), Block::CarvedPumpkinSouth);
                continue;
            }
            if block.lectern_state().is_some() {
                assert_eq!(item_pose(block), Block::LecternSouth);
                continue;
            }
            if matches!(block.launch_id(), 4294 | 4295) {
                let display = item_pose(block);
                let stack = Stack::one(block.launch_id());
                let item = entries.iter().find(|e| e.stack == stack).unwrap();
                assert_eq!(display.furnace_front(), Some([0, 0, 1]));
                assert_eq!(display.is_lit_furnace(), block.is_lit_furnace());
                assert_eq!(item.placed(), Some(display.furnace_state(false)));
                continue;
            }
            if !block.bee_home() {
                let expected = if let Some(mask) = block.shelf_mask() {
                    Block::chiseled_bookshelf(2, mask)
                } else if block.loom_turn().is_some() {
                    Block::LoomSouth
                } else {
                    match block.launch_id() {
                        4394 => Block::CommandBlock2,
                        4395 => Block::ChainCommandBlock2,
                        4396 => Block::RepeatingCommandBlock2,
                        4397 => Block::Jigsaw2,
                        4398 => Block::StructureBlock,
                        _ => block,
                    }
                };
                assert_eq!(item_pose(block), expected);
                continue;
            }
            let id = block.launch_id();
            let level = block.honey().unwrap();
            let item = entries.iter().find(|e| e.stack == Stack::one(id)).unwrap();
            let display = item_pose(block);
            assert_eq!(display.honey(), Some(level));
            assert_eq!(display.hive_face(), Some([0, 0, 1]));
            assert_eq!(item.placed(), display.with_honey(0));
            assert_eq!(item.block, Block::from_launch_id(id));
            assert_eq!(crate::terrain::face_index(display, 2, true), 0);
            assert_eq!(crate::terrain::face_index(display, 0, true), 2);
            // The drawn entrance follows the wrist through full turns.
            let front = crate::textures::apiary::selector(display, 0);
            for (turn, (axis, sign)) in [(2, 1.), (0, -1.), (2, -1.), (0, 1.)]
                .into_iter()
                .enumerate()
            {
                for code in [0, (4 << 5) | (1 << 3)] {
                    let stack = Stack {
                        meta: code | u64::from(level),
                        ..item.stack
                    };
                    let mut vertices = Vec::new();
                    crate::avatars::miniature(
                        &mut vertices,
                        [0.; 3],
                        turn as f32 * FRAC_PI_2,
                        stack,
                    );
                    let entrance: Vec<_> = vertices
                        .iter()
                        .filter(|v| crate::terrain::tile_index(v.tile) == front)
                        .collect();
                    // Four pieces form the rim. Honey fills one texel
                    // of the two-texel recess when the home is full.
                    let depth = if level == 5 { 1. } else { 2. };
                    let at = |z: f32| {
                        entrance
                            .iter()
                            .filter(|v| (v.pos[axis] - sign * z).abs() < 0.0001)
                            .count()
                    };
                    assert_eq!(entrance.len(), 5 * 6);
                    assert_eq!(at(0.14), 4 * 6);
                    assert_eq!(at(0.14 - depth * 0.28 / 16.), 6);
                }
            }
        }
    }

    #[test]
    fn kilns_link_every_facing_and_heat_to_one_item_each() {
        let entries = items();
        let rows = states(&entries);
        for (base, id) in [(Block::BlastFurnace, 4294), (Block::Smoker, 4295)] {
            for (side, look) in [
                ("North", [0., 0., 1.]),
                ("East", [-1., 0., 0.]),
                ("South", [0., 0., -1.]),
                ("West", [1., 0., 0.]),
            ] {
                for (lit, heat) in [(true, "Lit"), (false, "Cold")] {
                    let b = base.facing(look).furnace_state(lit);
                    let row = &rows[b.state_id() as usize];
                    let item = &entries[row.item.unwrap()];
                    assert_eq!(item.stack, Stack::one(id));
                    assert_eq!(row.list_name(&entries), &item.name);
                    assert!(row.caption.ends_with(&format!("{side} {heat}")));
                    assert!(row.matches(&format!("facing {side} {heat}").to_lowercase(), &entries));
                }
            }
        }
    }

    #[test]
    fn straight_stems_share_the_stem_material_and_pick_their_seeds() {
        let entries = items();
        let rows = states(&entries);
        for (stem, seed) in [(Block::PumpkinStem, 361), (Block::MelonStem, 362)] {
            for age in 0..=7 {
                let row = &rows[stem.stem_at(age).state_id() as usize];
                assert_eq!(row.item, rows[stem.state_id() as usize].item);
                assert_eq!(
                    entries[row.item.unwrap()].stack,
                    Stack::one(stem.launch_id())
                );
                assert_eq!(
                    rustcraft_survival::placement::pick(row.block),
                    Some(Stack::one(seed))
                );
                assert!(row.caption.contains(&format!("Age {age}")));
                assert!(row.matches(&format!("stem age {age}"), &entries));
            }
        }
    }

    #[test]
    fn field_crop_ages_are_visible_and_searchable() {
        let entries = items();
        let rows = states(&entries);
        for age in 0..=7 {
            for (block, name) in [
                (Block::wheat(age), "wheat"),
                (Block::carrots(age), "carrots"),
                (Block::potatoes(age), "potatoes"),
            ] {
                let row = &rows[block.state_id() as usize];
                assert!(row.caption.contains(&format!("Age {age}")));
                assert!(row.matches(&format!("{name} age {age}"), &entries));
            }
        }
    }

    #[test]
    fn placed_materials_keep_their_ids_and_describe_each_pose_without_the_number() {
        let entries = items();
        let rows = states(&entries);
        for (id, count) in [
            (46, 2),
            (51, 16),
            (55, 4),
            (78, 8),
            (93, 5),
            (94, 5),
            (106, 32),
            (120, 5),
        ] {
            let mut poses = BTreeSet::new();
            for row in rows.iter().filter(|row| row.block.launch_id() == id) {
                let item = &entries[row.item.unwrap()];
                assert_eq!(row.list_name(&entries), item.list_name());
                assert_eq!(row.name, format!("{:?}", row.block));
                let (key, detail) = row.caption.split_once(' ').unwrap();
                assert!(row.matches(key, &entries));
                assert!(row.matches(&item.key, &entries));
                assert!(poses.insert(detail.trim()), "{}", row.caption);
            }
            assert_eq!(poses.len(), count, "material {id}");
        }
        let matches = |b: Block, query| rows[b.state_id() as usize].matches(query, &entries);
        assert!(matches(Block::SnowLayer, "snow 1 layer"));
        assert!(matches(Block::SnowLayer6, "snow layers 6"));
        assert!(matches(Block::Fire15, "fire age 15"));
        assert!(matches(Block::EndPortalFrame, "frame unmarked"));
        assert!(matches(Block::EndPortalFrameWest, "frame facing west"));
        assert!(matches(Block::Vines, "vines hanging"));
        assert!(matches(Block::vine(25).unwrap(), "vines west up north"));
        assert!(matches(Block::LitRedstoneDot, "wire dot powered"));
        assert!(!matches(Block::RedstoneDot, "wire dot lit"));
        assert!(matches(Block::RedstoneWire, "wire cross unpowered"));
        assert!(matches(Block::Repeater, "repeater legacy unpowered"));
        assert!(matches(
            Block::RepeaterEast,
            "repeater facing east unpowered"
        ));
        assert!(matches(
            Block::PoweredRepeaterSouth,
            "repeater output south powered"
        ));
        assert!(!matches(Block::PoweredRepeaterWest, "repeater unpowered"));
        assert!(!matches(Block::UnstableTnt, "tnt stable"));
    }

    #[test]
    fn wild_growth_poses_are_searchable_and_link_to_four_stacks() {
        let entries = items();
        let rows = states(&entries);
        let mut poses = std::collections::HashSet::new();
        for row in rows
            .iter()
            .filter(|r| matches!(r.block.launch_id(), 4301..=4304))
        {
            let item = &entries[row.item.unwrap()];
            assert_eq!(item.stack, Stack::one(row.block.launch_id()));
            assert_eq!(row.list_name(&entries), &item.name);
            assert!(poses.insert(&row.caption));
        }
        assert_eq!(poses.len(), 79);
        for (block, query) in [
            (Block::DeadChorusFlower, "dead age 5"),
            (Block::ChorusPlant, "branches"),
            (Block::MushroomStem9, "west up pores"),
            (Block::RedMushroomBlock9, "west up pores"),
            (Block::FreshBrownMushroomBlock, "intact"),
            (Block::LargeShelfMushroomSouth, "large south"),
        ] {
            assert!(rows[block.state_id() as usize].matches(query, &entries));
        }
    }

    #[test]
    fn apiary_faces_and_levels_are_distinct_searchable_pose_names() {
        let entries = items();
        let rows = states(&entries);
        let mut captions = std::collections::BTreeSet::new();
        for row in rows.iter().filter(|row| row.block.bee_home()) {
            let block = row.block;
            let level = block.honey().unwrap();
            assert_eq!(
                entries[row.item.unwrap()].stack,
                Stack::one(block.launch_id())
            );
            assert!(captions.insert(row.caption.clone()));
            assert!(row.caption.ends_with(&format!(" {level}/5")));
            assert!(row.matches(&format!("honey {level}"), &entries));
            assert_eq!(row.matches("ready", &entries), level == 5);
        }
        assert_eq!(captions.len(), 48);
    }

    #[test]
    fn forge_mounts_and_wear_grades_keep_their_stack_in_the_pose_list() {
        let entries = items();
        let mut seen = BTreeSet::new();
        for row in states(&entries) {
            let block = row.block;
            let Some((mount, turn)) = block.workshop_pose() else {
                continue;
            };
            let entry = &entries[row.item.unwrap()];
            assert_eq!(entry.stack, Stack::one(block.launch_id()));
            assert_eq!(row.list_name(&entries), &entry.name);
            let side = ["north", "east", "south", "west"][usize::from(turn)];
            assert!(row.matches(side, &entries));
            if block.launch_id() == 4299 {
                assert!(row.matches(["floor", "wall", "ceiling"][usize::from(mount)], &entries));
            }
            assert!(seen.insert((entry.stack.id, row.caption)));
        }
        assert_eq!(seen.len(), 24);
    }

    #[test]
    fn every_outlet_and_power_state_has_a_distinct_caption_and_search_identity() {
        let entries = items();
        let cases = states(&entries);
        let mut seen = std::collections::BTreeSet::new();
        for row in cases
            .iter()
            .filter(|s| s.matches("hopper outlet", &entries))
        {
            let b = row.block;
            assert_eq!(b.launch_id(), 210);
            assert!(seen.insert(row.caption.clone()));
            let item = &entries[row.item.unwrap()];
            assert_eq!(item.stack, Stack::one(210));
            assert!(row.matches(&format!("#{}", b.state_id()), &entries));
            assert!(row.matches("210:0", &entries));
            assert!(row.matches(
                if b.hopper_enabled() {
                    "enabled"
                } else {
                    "disabled"
                },
                &entries
            ));
            assert_eq!(item.tiles.sprite, Some(680));
        }
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn trophy_poses_share_one_wearable_item_per_carving() {
        let items = items();
        let states = states(&items);
        let mut seen = std::collections::HashSet::new();
        for row in states.iter().filter(|e| e.block.is_head()) {
            let stack = Stack::one(row.block.launch_id());
            let item = &items[row.item.unwrap()];
            assert_eq!(item.stack, stack);
            assert_eq!(item.placed(), Some(row.block.head().unwrap().base));
            assert_eq!(row.list_name(&items), &item.name);
            assert_eq!(row.tiles.procedural, Some("textures::heads"));
            assert!(row.caption.contains(if row.block.head().unwrap().wall {
                "Wall"
            } else {
                "Floor"
            }));
            assert!(seen.insert((stack.id, row.caption.split_once(' ').unwrap().1)));
        }
        assert_eq!(seen.len(), 280);
    }

    #[test]
    fn pots_list_their_contents_while_preserving_the_vessel_key() {
        let rows = items();
        let poses = states(&rows);
        let pot = rows.iter().find(|e| e.stack == Stack::one(249)).unwrap();
        assert_eq!(pot.tiles.sprite, Some(955));
        assert_eq!(pot.placed(), Some(Block::FlowerPot));
        let mut plants = BTreeSet::new();
        for state in poses.iter().filter(|s| s.block.is_flower_pot()) {
            assert!(state.matches("249:0", &rows));
            assert_eq!(state.tiles.procedural, Some("terrain::pots"));
            if let Some(plant) = state.block.potted_plant() {
                let key = material_key(plant);
                assert!(plants.insert(key));
                let sample = &rows[state.plant.unwrap()];
                assert_eq!((sample.stack.id, sample.stack.meta), key);
                assert_eq!(state.list_name(&rows), &sample.name);
                assert!(state.matches(&format!("potted {}", sample.name.to_lowercase()), &rows));
                assert_eq!(
                    state.tiles.parts["Plant"],
                    Tiles::new(None, Some(plant)).terrain.unwrap()
                );
            } else {
                assert!(state.plant.is_none());
            }
        }
        assert_eq!(plants.len(), 23 + 13 + 2 + 1);
    }

    #[test]
    fn tripwire_poses_keep_their_portable_sprite_and_distinguish_mount_tension_and_power() {
        let rows = items();
        let poses = states(&rows);
        for (id, stack, count) in [(247, 642, 12), (248, 287, 4)] {
            let mut labels = std::collections::HashSet::new();
            for pose in poses.iter().filter(|p| p.block.launch_id() == id) {
                let row = &rows[pose.item.unwrap()];
                assert_eq!(row.stack, Stack::one(stack));
                assert_eq!(row.placed().unwrap().launch_id(), id);
                assert!(row.tiles.sprite.is_some());
                assert!(labels.insert(pose.caption.clone()));
                assert!(pose.matches(
                    if pose.block.tripwire_attached() {
                        "taut"
                    } else {
                        "slack"
                    },
                    &rows
                ));
            }
            assert_eq!(labels.len(), count);
        }
    }

    #[test]
    fn bottle_states_keep_the_placed_key_and_filter_by_every_filled_well() {
        let entries = items();
        let states = states(&entries);
        let stands: Vec<_> = states
            .iter()
            .filter(|s| s.matches("brewing stand bottle", &entries))
            .collect();
        assert_eq!(stands.len(), 8);
        for (mask, state) in stands.into_iter().enumerate() {
            assert_eq!(state.block.brewing_wells(), Some(mask as u8));
            assert!(state.matches("117:0", &entries));
            assert!(state.matches("terrain:351", &entries));
            assert!(state.matches(&format!("#{}", state.block.state_id()), &entries));
            assert_eq!(state.matches("empty", &entries), mask == 0);
            for (i, word) in ["left", "middle", "right"].into_iter().enumerate() {
                assert_eq!(state.matches(word, &entries), mask & (1 << i) != 0);
            }
            assert!(state.caption.ends_with(&format!("{}/3", mask.count_ones())));
        }
    }

    #[test]
    fn power_state_captions_link_canonical_items_and_distinguish_each_mount() {
        let entries = items();
        let mut labels = std::collections::BTreeSet::new();
        for s in states(&entries)
            .into_iter()
            .filter(|s| matches!(s.block.launch_id(), 75 | 76 | 4275..=4277))
        {
            let b = s.block;
            let stack = entries[s.item.unwrap()].stack;
            if matches!(b.launch_id(), 75 | 76) && b.support().is_some() {
                // One portable wall torch has both lit and extinguished poses.
                assert_eq!(s.list_name(&entries), "Redstone Torch");
            }
            if b == Block::UnlitRedstoneTorch {
                // Keep the old standing preview under its historical key.
                assert_eq!(stack, Stack::one(75));
            } else {
                assert_eq!(Some(stack), rustcraft_survival::placement::pick(b), "{b:?}");
            }
            let pose = s.caption.split_once(' ').unwrap().1.to_owned();
            assert!(labels.insert((stack.id, pose)), "{b:?}");
            if matches!(b.launch_id(), 75 | 76 | 4277) {
                assert!(
                    s.caption
                        .contains(if b.emission() > 0 { "Lit" } else { "Dark" })
                );
            }
        }
        assert_eq!(labels.len(), 77);
    }

    #[test]
    fn assigned_faces_are_distinct_from_model_colors() {
        for &block in Block::ALL {
            let tiles = Tiles::new(None, Some(block));
            if let Some(host) = block.infested_host() {
                let expected = Tiles::new(None, Some(host));
                assert_eq!(tiles.terrain, expected.terrain, "{block:?}");
                assert_eq!(tiles.procedural, expected.procedural, "{block:?}");
                assert_eq!(tiles.variant, expected.variant, "{block:?}");
                assert_eq!(tiles.roles, expected.roles, "{block:?}");
            } else if crate::machine_art::special(block) {
                assert!(tiles.terrain.is_some());
                assert!(tiles.procedural.is_some());
                let mut painted = 0;
                for v in crate::machine_art::portable(block) {
                    if v.tile != u32::MAX {
                        assert_eq!(
                            crate::terrain::tile_index(v.tile),
                            crate::terrain::tile_index(if let Some(board) = block.sign() {
                                crate::textures::timber::writing_tile(board.kind)
                            } else {
                                crate::terrain::face_tile(block, 1)
                            })
                        );
                        painted += 1;
                    }
                }
                assert_eq!(
                    painted,
                    if block.is_sign() {
                        12
                    } else if matches!(block.launch_id(), 70 | 77) {
                        6
                    } else {
                        0
                    },
                    "{block:?}"
                );
            } else if matches!(block.launch_id(), 4389..=4391) {
                assert_eq!(tiles.procedural, Some("textures::indicators"));
                assert!(tiles.terrain.is_none());
            } else if matches!(block.launch_id(), 4317..=4319) {
                assert_eq!(tiles.procedural, Some("textures::relic"));
                assert_eq!(
                    tiles.terrain,
                    Some([crate::textures::relic::source(block.launch_id()); 3])
                );
            } else if block.is_copper_addition() {
                // Pack indices supply the grain, distinct from the runtime selector.
                let expected = match (block.launch_id(), block.variant()) {
                    (218, 0) => [3; 3],
                    (218, 1) => [12; 3],
                    (218, 2) => [45; 3],
                    (219, _) => [127; 3],
                    (220, 8..=15) => [135; 3],
                    (220 | 224 | 225, 0..=7) => [294; 3],
                    (221, _) if block.rod_powered() => [126, 127, 127],
                    (221, _) => [126, 127, 126],
                    (222, _) => [267; 3],
                    (223, _) => [150, 151, 126],
                    (226, _) => [303, 305, 305],
                    (227, _) => [126, 127, 127],
                    (228, _) => [126, 126, 128],
                    (229, _) if block.is_open_trapdoor() => [127, 127, 128],
                    (229, _) => [128, 127, 127],
                    _ => panic!("unassigned copper source {block:?}"),
                };
                assert_eq!(tiles.procedural, Some("textures::copper"), "{block:?}");
                assert_eq!(tiles.terrain, Some(expected), "{block:?}");
            } else if matches!(block.launch_id(), 72 | 206..=208) {
                let source = Tiles::new(None, Some(terrain::masonry_surface(block)));
                assert_eq!(tiles.terrain, source.terrain);
                assert_eq!(tiles.procedural, source.procedural);
                assert_eq!(tiles.variant, source.variant);
            } else if matches!(
                block
                    .slab()
                    .map_or(terrain::masonry_surface(block), |s| s.source)
                    .launch_id(),
                128..=136 | 142..=144
            ) {
                assert_eq!(tiles.procedural, Some("textures::masonry"));
                assert!(tiles.terrain.unwrap().into_iter().all(|i| i < 384));
            } else if block.is_joinery() || crate::textures::joinery::selector(block, 0).is_some() {
                assert_eq!(tiles.procedural, Some("textures::joinery"));
                assert!(tiles.terrain.unwrap().into_iter().all(|tile| tile < 384));
            } else if matches!(block.launch_id(), 247 | 248) {
                assert_eq!(tiles.procedural, Some("terrain::tripwire"));
                if block.launch_id() == 247 {
                    assert_eq!(tiles.terrain, Some([15, 16, 17]));
                    assert_eq!(tiles.parts["Eye"], [126, 127, 128]);
                } else {
                    assert_eq!(tiles.terrain, Some([105, 106, 107]));
                }
            } else if block.is_flower_pot() {
                assert_eq!(tiles.procedural, Some("terrain::pots"));
                assert_eq!(tiles.terrain, Some([135, 136, 137]));
                assert_eq!(
                    tiles.parts.contains_key("Plant"),
                    block.potted_plant().is_some()
                );
            } else if matches!(block.launch_id(), 4174..=4177 | 4179..=4186) {
                let parent = if block.launch_id() == 4176 { 50 } else { 89 };
                assert_eq!(
                    tiles.terrain,
                    Some([0, 1, 2].map(|f| 3 * parent + f)),
                    "{block:?}"
                );
                assert_eq!(tiles.procedural, Some("textures::fixtures"));
            } else if matches!(block.launch_id(), 4380 | 4381) {
                let (slots, roles) = match block.launch_id() {
                    4380 => ([60, 171, 147], ["Glass", "Core", "Plinth"]),
                    _ => ([72, 73, 74], ["Shell", "Crown", "Foot"]),
                };
                assert_eq!(tiles.procedural, Some("textures::channel"));
                assert_eq!(tiles.terrain, Some(slots));
                assert_eq!(tiles.roles, Some(roles));
            } else if block.scaffolding().is_some() {
                assert_eq!(tiles.procedural, Some("textures::scaffolding"));
                assert_eq!(tiles.terrain, Some([15, 16, 17]));
            } else if block == Block::PowderSnow {
                assert_eq!(tiles.terrain, Some([240, 241, 240]));
                assert_eq!(tiles.procedural, Some("textures::powder"));
            } else if block.is_straw_bed() {
                assert_eq!(tiles.terrain, Some([57, 58, 57]), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::straw"));
                assert!(tiles.parts.is_empty());
            } else if block.copper_statue().is_some() {
                assert_eq!(tiles.terrain, Some([42 * 3; 3]), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::effigy"));
            } else if block.copper_bulb().is_some() {
                assert_eq!(tiles.terrain, Some([89 * 3; 3]), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::bulb"));
            } else if block.chain_axis().is_some() {
                assert_eq!(tiles.procedural, Some("textures::chain"));
                assert_eq!(
                    tiles.terrain,
                    Some([0, 1, 2].map(|face| {
                        crate::textures::chain::source(crate::textures::chain::selector(
                            block, face,
                        ))
                    }))
                );
            } else if matches!(block.launch_id(), 4154..=4162 | 4171 | 4172) {
                let parent = if matches!(block.launch_id(), 4159..=4162) {
                    80
                } else {
                    79
                };
                assert_eq!(tiles.terrain, Some([parent * 3; 3]), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::frost"));
            } else if matches!(block.launch_id(), 4148..=4152) {
                let parent = [98, 1, 98, 98, 49][usize::from(block.launch_id() - 4148)] * 3;
                assert_eq!(
                    tiles.terrain,
                    Some([parent, parent + 1, parent + 2]),
                    "{block:?}"
                );
                assert_eq!(tiles.procedural, Some("textures::purpur"));
            } else if matches!(block.launch_id(), 4122..=4147) {
                let variant = usize::from((block.launch_id() - 4122) % 13);
                let parent = if block.launch_id() < 4135 {
                    [87, 1, 45, 112]
                } else {
                    [12, 24, 98, 89]
                };
                let id = parent[if variant < 4 {
                    variant
                } else {
                    (variant - 4) % 3
                }] * 3;
                assert_eq!(tiles.terrain, Some([id, id + 1, id + 2]), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::volcanic"));
            } else if matches!(block.launch_id(), 4111..=4121) {
                let parent = [4, 98, 49, 89, 4, 98, 49, 4, 98, 49, 4]
                    [usize::from(block.launch_id() - 4111)]
                    * 3;
                assert_eq!(tiles.terrain, Some([parent; 3]), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::prism"));
            } else if matches!(block.launch_id(), 4103..=4110) {
                let parent =
                    [87, 16, 56, 14, 15, 21, 73, 87][usize::from(block.launch_id() - 4103)] * 3;
                assert_eq!(
                    tiles.terrain,
                    Some([parent, parent + 1, parent + 2]),
                    "{block:?}"
                );
                assert_eq!(tiles.procedural, Some("textures::ores"));
            } else if matches!(block.launch_id(), 4096..=4102) {
                let parent =
                    [16, 24, 103, 19, 49, 14, 15][usize::from(block.launch_id() - 4096)] * 3;
                let bottom = if block.stone_pillar().is_some() {
                    parent
                } else {
                    parent + 2
                };
                assert_eq!(
                    tiles.terrain,
                    Some([parent, parent + 1, bottom]),
                    "{block:?}"
                );
                assert_eq!(tiles.procedural, Some("textures::resources"));
            } else if matches!(block.launch_id(), 4217..=4228) {
                let sources =
                    [0, 1, 2].map(|face| crate::textures::amber::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::amber"));
            } else if matches!(block.launch_id(), 4229..=4233) {
                let sources = [0, 1, 2]
                    .map(|face| crate::textures::currents::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::currents"));
            } else if matches!(block.launch_id(), 4385..=4388) {
                assert_eq!(tiles.terrain, Some([237; 3]));
                assert_eq!(tiles.procedural, Some("textures::rime"));
            } else if matches!(block.launch_id(), 4234..=4239) {
                let sources =
                    [0, 1, 2].map(|face| crate::textures::geodes::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::geodes"));
            } else if block.is_wood_shelf() {
                assert_eq!(tiles.terrain, Some([15, 16, 17]));
                assert_eq!(tiles.procedural, Some("textures::shelves"));
            } else if block.is_campfire() {
                assert_eq!(tiles.terrain, Some([51, 52, 52]));
                assert_eq!(tiles.procedural, Some("textures::hearth"));
            } else if matches!(block.launch_id(), 4248..=4249) {
                let sources =
                    [0, 1, 2].map(|face| crate::textures::sulfur::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::sulfur"));
            } else if block.is_shulker_box() {
                assert_eq!(tiles.terrain, Some([162, 163, 164]));
                assert_eq!(tiles.procedural, Some("textures::shulker"));
            } else if block.is_wood_shelf() {
                let sources = [0, 1, 2]
                    .map(|face| crate::textures::finishes::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::shelves"));
            } else if matches!(block.launch_id(), 4367..=4371) {
                let source = crate::textures::ancient::source(block.launch_id());
                assert_eq!(tiles.terrain, Some([source; 3]));
                assert_eq!(tiles.procedural, Some("textures::ancient"));
            } else if matches!(block.launch_id(), 4399 | 4400) {
                assert_eq!(tiles.procedural, Some("textures::test_blocks"));
                assert_eq!(
                    tiles.terrain,
                    Some(if block.launch_id() == 4399 {
                        [123, 124, 125]
                    } else {
                        [126, 127, 128]
                    })
                );
            } else if Block::is_logic_item(block.launch_id()) {
                assert_eq!(tiles.procedural, Some("textures::logic"));
                assert_eq!(
                    tiles.terrain,
                    Some(match block.launch_id() {
                        4397 => [147, 148, 149],
                        4398 => [147; 3],
                        _ => [126, 128, 128],
                    })
                );
            } else if block.automation().is_some() {
                let sources = if block.launch_id() == 4377 {
                    [12, 14, 14]
                } else {
                    [126, 175, 128]
                };
                assert_eq!(tiles.terrain, Some(sources));
                assert_eq!(tiles.procedural, Some("textures::automation"));
            } else if matches!(block.launch_id(), 4250..=4252) {
                let sources =
                    [0, 1, 2].map(|face| crate::textures::staves::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::staves"));
            } else if matches!(block.launch_id(), 4382..=4384) {
                let sources =
                    [0, 1, 2].map(|face| crate::textures::passage::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::passage"));
            } else if matches!(block.launch_id(), 4373..=4376) {
                let sources = [0, 1, 2]
                    .map(|face| crate::textures::incubation::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::incubation"));
            } else if block.candle().is_some() {
                assert_eq!(tiles.terrain, Some([150, 151, 151]));
                assert_eq!(tiles.procedural, Some("textures::candles"));
            } else if matches!(block.launch_id(), 4253..=4256 | 4273 | 4274) {
                assert_eq!(tiles.procedural, Some("textures::orchard"));
                let source = match block.launch_id() {
                    4253 => [54; 3],
                    4254 => [51; 3],
                    4255 => [177; 3],
                    4256 => [258, 259, 260],
                    4273 => [315; 3],
                    _ => [312; 3],
                };
                assert_eq!(tiles.terrain, Some(source));
            } else if block.is_banner() {
                assert_eq!(tiles.terrain, Some([105; 3]));
                assert_eq!(tiles.procedural, Some("textures::pennants"));
            } else if matches!(block.launch_id(), 75 | 76 | 4275..=4277) {
                let expected = match block.launch_id() {
                    4275 if block.is_open_trapdoor() => [127, 128, 126],
                    4275 => [126, 127, 128],
                    4276 => [219, 220, 221],
                    4277 => [267, 268, 269],
                    id => [0, 1, 2].map(|i| u32::from(id) * 3 + i),
                };
                assert_eq!(tiles.terrain, Some(expected), "{block:?}");
                assert_eq!(tiles.procedural, Some("textures::power"));
            } else if matches!(block.launch_id(), 4284..=4287) {
                let parent = [93, 5, 23, 35][usize::from(block.launch_id() - 4284)];
                let faces = if parent == 35 { [0, 1, 1] } else { [0, 1, 2] };
                assert_eq!(tiles.terrain, Some(faces.map(|face| 3 * parent + face)));
                assert_eq!(tiles.procedural, Some("textures::sensors"));
            } else if matches!(block.launch_id(), 4301..=4304) {
                assert_eq!(tiles.procedural, Some("textures::wild_growth"));
                assert_eq!(
                    tiles.terrain,
                    Some([crate::textures::wild_growth::source(block.launch_id()); 3])
                );
            } else if matches!(block.launch_id(), 4305..=4308) {
                let sources =
                    [0, 1, 2].map(|face| crate::textures::pale::source(block.launch_id(), face));
                assert_eq!(tiles.terrain, Some(sources));
                assert_eq!(tiles.procedural, Some("textures::pale"));
            } else if block.is_head() {
                assert_eq!(tiles.procedural, Some("textures::heads"));
                assert_eq!(tiles.roles, Some(["Face", "Crown", "Temple"]));
            } else if block.is_meadow() {
                let parent = crate::textures::meadow::source(block.launch_id());
                assert_eq!(tiles.terrain, Some([parent; 3]));
                assert_eq!(tiles.procedural, Some("textures::meadow"));
            } else if block.launch_id() == 250 {
                assert_eq!(tiles.procedural, Some("textures::flora"));
                assert_eq!(
                    tiles.terrain,
                    Some([crate::textures::flora::source(block.variant()); 3])
                );
            } else if matches!(block.launch_id(), 242..=246) {
                assert_eq!(tiles.procedural, Some("textures::earth"));
                let surface = if block == Block::PackedMud {
                    Block::PackedMud
                } else {
                    Block::MudBricks
                };
                assert_eq!(
                    tiles.terrain,
                    Some([0, 1, 2].map(|f| crate::textures::earth::source(surface, f)))
                );
            } else if block.is_quarry() {
                assert_eq!(tiles.procedural, Some("textures::quarry"));
                assert!(tiles.terrain.unwrap().into_iter().all(|i| i < 384));
            } else if let Some(mask) = block.brewing_wells() {
                assert_eq!(tiles.procedural, (mask != 0).then_some("terrain::brewing"));
                assert_eq!(tiles.terrain, Some([351, 352, 353]));
                assert_eq!(tiles.roles, Some(["Side", "Arms", "Stone"]));
            } else if block.is_aquatic_plant() {
                let parent = crate::textures::ocean::source(block.launch_id());
                assert_eq!(tiles.terrain, Some([parent; 3]));
                assert_eq!(tiles.procedural, Some("textures::ocean"));
            } else if block.coral().is_some() {
                let source = match (block.launch_id(), block.variant()) {
                    (215, 0..=4) => 114,
                    (216, 0..=4) => 3,
                    (216, 5..=9) => 12,
                    (217, 0..=4) => 93,
                    (215 | 217, 5..=9) => 96,
                    _ => panic!("{block:?}"),
                };
                assert_eq!(tiles.procedural, Some("textures::reef"));
                assert_eq!(tiles.terrain, Some([source; 3]), "{block:?}");
            } else if matches!(block.launch_id(), 4327 | 4328) {
                assert_eq!(tiles.procedural, Some("textures::earthen"));
                assert_eq!(
                    tiles.terrain,
                    Some(if block.launch_id() == 4327 {
                        [141, 142, 143]
                    } else {
                        [135, 136, 137]
                    })
                );
            } else if matches!(block.launch_id(), 4288..=4290) {
                assert_eq!(tiles.procedural, Some("textures::village"));
                let (slots, roles) = match block.launch_id() {
                    4288 => ([123, 3, 17], ["Bell", "Stone", "Yoke"]),
                    4289 => ([15, 16, 17], ["Slats", "Rim", "Fill"]),
                    _ => ([15, 16, 17], ["Shelf", "Desk", "Base"]),
                };
                assert_eq!(tiles.terrain, Some(slots));
                assert_eq!(tiles.roles, Some(roles));
            } else if matches!(block.launch_id(), 4291..=4293) {
                assert_eq!(tiles.procedural, Some("textures::crafts"));
                assert_eq!(tiles.terrain, Some([15, 16, 15]));
                assert_eq!(
                    tiles.roles,
                    Some(match block {
                        Block::CartographyTable => ["Globe", "Chart", "Boards"],
                        Block::FletchingTable => ["Bow", "Tools", "Target"],
                        _ => ["Front", "Warp", "Side"],
                    })
                );
            } else if matches!(block.launch_id(), 4329..=4334) {
                assert_eq!(tiles.procedural, Some("textures::sculk"));
                assert_eq!(tiles.terrain, Some([crate::textures::sculk::SOURCE; 3]));
            } else if block == Block::HoneyBlock {
                assert_eq!(tiles.procedural, Some("textures::apiary"));
                assert_eq!(tiles.terrain, Some([60, 61, 62]));
                assert_eq!(tiles.roles, Some(["Side", "Top", "Base"]));
            } else if block.bee_home() {
                assert_eq!(tiles.procedural, Some("textures::apiary"));
                assert_eq!(
                    tiles.terrain,
                    Some(if block.launch_id() == 236 {
                        [51, 52, 53]
                    } else {
                        [15, 16, 17]
                    })
                );
                assert_eq!(tiles.roles, Some(["Entrance", "Lid", "Side"]));
            } else if matches!(block.launch_id(), 4296..=4300) {
                assert_eq!(tiles.procedural, Some("textures::forge"));
                assert_eq!(
                    tiles.terrain,
                    Some(match block.launch_id() {
                        4299 => [3, 4, 15],
                        4300 => [15, 127, 15],
                        _ => [126, 127, 128],
                    })
                );
            } else if let Some(host) = block.brush_host() {
                assert_eq!(tiles.procedural, Some("textures::sediment"));
                assert_eq!(tiles.terrain, Tiles::new(None, Some(host)).terrain);
            } else if block.launch_id() == 210 {
                assert_eq!(tiles.procedural, Some("textures::hopper"));
                assert_eq!(tiles.terrain, Some([126, 127, 128]));
                assert_eq!(tiles.roles, Some(["Band", "Rim", "Outlet"]));
            } else if matches!(block.launch_id(), 4294 | 4295) {
                assert_eq!(tiles.procedural, Some("textures::kilns"));
                let front = if block.is_lit_furnace() { 186 } else { 183 };
                assert_eq!(tiles.terrain, Some([front, 184, 185]));
                assert_eq!(tiles.roles, Some(["Front", "Top", "Body"]));
            } else if block.launch_id() == 149 {
                assert_eq!(tiles.procedural, Some("terrain::stonecutter"));
                assert_eq!(tiles.terrain, Some([126, 3, 15]));
                assert_eq!(tiles.roles, Some(["Blade", "Deck", "Wood"]));
            } else if crate::textures::canopy::selector(block, 0).is_some() {
                assert_eq!(tiles.procedural, Some("textures::canopy"));
                assert!(tiles.terrain.unwrap().into_iter().all(|i| i < 384));
            } else if crate::textures::timber::board_index(terrain::tile_index(terrain::face_tile(
                block, 0,
            )))
            .is_some()
            {
                assert_eq!(tiles.procedural, Some("textures::timber"));
                assert_eq!(tiles.terrain, Some([15, 16, 17]));
            } else if block.timber_axis().is_some()
                && !matches!(
                    (block.launch_id(), block.variant(), block.timber_axis()),
                    (17, 0..=2, Some(1))
                )
            {
                assert_eq!(tiles.procedural, Some("textures::timber"));
                assert_eq!(
                    tiles.terrain,
                    Some(if matches!(block.launch_id(), 17 | 151) {
                        [51, 52, 53]
                    } else {
                        [51; 3]
                    })
                );
            } else if matches!(block.launch_id(), 180 | 181) {
                assert_eq!(tiles.procedural, Some("textures::garden"));
                let source = if block.launch_id() == 180 {
                    [177; 3]
                } else {
                    [60, 61, 62]
                };
                assert_eq!(tiles.terrain, Some(source));
            } else if block.launch_id() == 235 {
                assert_eq!(tiles.procedural, Some("textures::glaze"));
                assert_eq!(tiles.terrain, Some([crate::textures::glaze::CLAY; 3]));
            } else {
                assert!(tiles.procedural.is_none(), "{block:?}");
            }
        }
    }

    #[test]
    fn masonry_icons_match_the_base_names_used_by_journals_and_text_agents() {
        let entries = items();
        for (id, name) in [
            (67, "Cobblestone Stairs"),
            (112, "Nether Bricks"),
            (405, "Nether Brick"),
            (142, "Emerald Ore"),
            (143, "Deepslate Emerald Ore"),
            (144, "Block of Emerald"),
            (388, "Emerald"),
        ] {
            let stack = Stack::one(id);
            assert_eq!(item(id).unwrap().name, name);
            let icon = entries.iter().find(|entry| entry.stack == stack).unwrap();
            assert_eq!(icon.name, name);
            assert!(creative::search(name).any(|(_, s, label)| s.id == id && label == name));
            assert_eq!(
                icon.tiles.sprite,
                match id {
                    388 => Some(247),
                    405 => Some(207),
                    _ => None,
                }
            );
        }
    }

    #[test]
    fn wall_items_link_both_physical_states_and_exact_pack_sources() {
        let entries = items();
        let states = states(&entries);
        let pieces: Vec<_> = entries.iter().filter(|e| e.stack.id == 150).collect();
        assert_eq!(pieces.len(), 9);
        for (i, entry) in pieces.into_iter().enumerate() {
            assert_eq!(entry.stack.meta, i as u64);
            let block = entry.block.unwrap();
            let parent = Tiles::new(None, block.wall_source());
            let states: Vec<_> = states
                .iter()
                .filter(|s| s.item.is_some_and(|n| entries[n].key == entry.key))
                .collect();
            assert_eq!(states.len(), 2);
            for (i, state) in states.into_iter().enumerate() {
                let wet = i == 1;
                assert_eq!(state.block, block.with_waterlogged(wet));
                assert_eq!(state.list_name(&entries), &entry.name);
                assert_eq!(state.matches("waterlogged", &entries), wet);
                assert_eq!(state.tiles.water.is_some(), wet);
                assert_eq!(state.tiles.terrain, parent.terrain);
                assert_eq!(state.tiles.variant, parent.variant);
                assert_eq!(state.tiles.procedural, parent.procedural);
                for mode in ["wall", "row-x", "row-z", "corner", "cross"] {
                    assert!(
                        super::super::Neighbors::patterns()
                            .any(|n| n.name() == mode && n.supports(state.block))
                    );
                }
            }
        }
    }

    #[test]
    fn copper_rows_keep_the_item_key_separate_from_wet_powered_and_wall_poses() {
        let entries = items();
        let mut count = 0;
        let mut directions = BTreeSet::new();
        let mut panels = BTreeSet::new();
        for row in states(&entries) {
            let b = row.block;
            if !b.is_copper_addition() {
                continue;
            }
            let e = &entries[row.item.unwrap()];
            assert_eq!(
                (e.stack.id, e.stack.meta),
                (b.launch_id(), b.variant().into())
            );
            assert_eq!(row.tiles.procedural, Some("textures::copper"));
            assert_eq!(row.tiles.water.is_some(), b.is_waterlogged());
            assert!(row.matches(&e.key, &entries));
            assert!(
                row.tiles
                    .terrain
                    .unwrap()
                    .into_iter()
                    .all(|index| index < 384)
            );
            if matches!(b.launch_id(), 221 | 223) {
                assert_eq!(row.list_name(&entries), &e.name);
                assert!(row.tiles.roles.is_some());
                let face = b
                    .rod_facing()
                    .unwrap_or_else(|| b.support().unwrap().map(|d| -d));
                let label = match face {
                    [1, 0, 0] => "east",
                    [-1, 0, 0] => "west",
                    [0, 0, 1] => "south",
                    [0, 0, -1] => "north",
                    [0, 1, 0] => "up",
                    _ => "down",
                };
                assert!(row.matches(&format!("facing {label}"), &entries));
                assert_eq!(row.matches("powered", &entries), b.rod_powered());
                assert_eq!(row.matches("waterlogged", &entries), b.is_waterlogged());
                let (_, specific) = row.caption.split_once(' ').unwrap();
                assert!(directions.insert(specific.to_owned()), "{specific:?}");
            }
            if let Some(p) = b.copper_fixture() {
                assert_eq!(row.list_name(&entries), &e.name);
                assert!(row.tiles.roles.is_some());
                assert_eq!(row.matches("powered", &entries), p.powered);
                assert_eq!(row.matches("idle", &entries), !p.powered);
                assert_eq!(row.matches("open", &entries), p.open);
                assert_eq!(row.matches("closed", &entries), !p.open);
                assert_eq!(row.matches("waterlogged", &entries), p.wet);
                let side = ["north", "east", "south", "west"][usize::from(p.turn)];
                assert!(row.matches(&format!("facing {side}"), &entries));
                assert!(panels.insert(row.caption.split_once(' ').unwrap().1.to_owned()));
            }
            count += 1;
        }
        assert_eq!(panels.len(), 1024);
        assert_eq!(count, 425 + 1024);
        assert_eq!(directions.len(), 197);
        for id in 603..=606 {
            let entry = entries.iter().find(|e| e.stack.id == id).unwrap();
            assert_eq!(entry.tiles.sprite, Some(784 + u32::from(id - 603)));
        }
    }

    #[test]
    fn sensor_state_rows_show_direction_mode_and_power() {
        let items = items();
        let rows = states(&items);
        let mut poses = std::collections::HashSet::new();
        for row in rows
            .iter()
            .filter(|r| matches!(r.block.launch_id(), 4284..=4287))
        {
            let id = row.block.launch_id();
            let entry = &items[row.item.unwrap()];
            assert_eq!(entry.stack, Stack::one(id));
            assert_eq!(row.list_name(&items), &entry.name);
            let (_, pose) = row.caption.split_once(' ').unwrap();
            assert!(poses.insert((id, pose)));
            if matches!(id, 4285 | 4287) {
                assert!(pose.ends_with(&format!(" {}/15", row.block.sensor_power())));
            } else {
                assert!(row.matches(
                    if row.block.sensor_power() > 0 {
                        "powered"
                    } else {
                        "idle"
                    },
                    &items
                ));
            }
        }
        assert_eq!(poses.len(), 76);
    }

    #[test]
    fn blackstone_controls_show_mount_direction_and_power_without_changing_export_names() {
        let items = items();
        let rows = states(&items);
        let mut poses = std::collections::HashSet::new();
        for row in rows
            .iter()
            .filter(|r| matches!(r.block.launch_id(), 178 | 179))
        {
            assert_eq!(row.name, format!("{:?}", row.block));
            assert_eq!(row.list_name(&items), &items[row.item.unwrap()].name);
            let pressed = row.name.starts_with("Down");
            assert_eq!(row.matches("pressed", &items), pressed);
            assert_eq!(row.matches("released", &items), !pressed);
            let (_, pose) = row.caption.rsplit_once(':').unwrap();
            assert!(poses.insert((row.block.launch_id(), pose)));
            assert!(pose.ends_with(if pressed { "Down" } else { "Up" }));
            if row.block.launch_id() == 178 {
                let direction = if row.block == Block::PolishedBlackstoneButton {
                    "FloorNorth"
                } else {
                    row.name.split_once("Button").unwrap().1
                };
                let mount = ["Floor", "Wall", "Ceiling"]
                    .into_iter()
                    .find(|m| direction.starts_with(m))
                    .unwrap();
                let side = &direction[mount.len()..];
                assert!(pose.contains(&format!("{mount} {}", &side[..1])));
                assert!(row.matches(&format!("{mount} {side}").to_lowercase(), &items));
            }
        }
        assert_eq!(poses.len(), 26);
    }

    #[test]
    fn switch_state_links_keep_each_material_face_mount_and_signal() {
        let items = items();
        let mut seen = std::collections::HashSet::new();
        for row in states(&items)
            .into_iter()
            .filter(|r| matches!(r.block.launch_id(), 72 | 206..=208))
        {
            let block = row.block;
            let material = &items[row.item.unwrap()];
            assert_eq!(
                material.stack,
                rustcraft_survival::placement::pick(block).unwrap()
            );
            assert_eq!(row.list_name(&items), &material.name);
            assert_eq!(row.name, format!("{block:?}"));
            let (_, pose) = row.caption.split_once(':').unwrap();
            assert!(seen.insert((material.key.clone(), pose.to_owned())));
            let down = block != block.mining_state();
            assert_eq!(row.matches("pressed", &items), down);
            assert_eq!(row.matches("released", &items), !down);
            if let Some(turn) = block.button_turn() {
                let face = match block.support().unwrap()[1] {
                    -1 => "floor",
                    1 => "ceiling",
                    _ => "wall",
                };
                let side = ["north", "east", "south", "west"][turn];
                assert!(row.matches(&format!("{face} {side}"), &items));
            } else if block.launch_id() != 72 {
                let power = block.plate_signal().unwrap();
                assert!(row.matches(&format!("power {power}"), &items));
                assert!(pose.ends_with(&format!(" {power}")));
            }
        }
        assert_eq!(seen.len(), 370);
    }

    #[test]
    fn boards_and_chains_link_every_pose_including_legacy_wall_attachments() {
        use rustcraft_voxel::signs::Mount;
        let items = items();
        let mut seen = BTreeSet::new();
        for row in states(&items)
            .into_iter()
            .filter(|r| r.block.is_sign() || r.block.chain_axis().is_some())
        {
            let material = &items[row.item.unwrap()];
            let b = row.block;
            let (_, pose) = row.caption.split_once(':').unwrap();
            assert!(
                seen.insert((material.key.clone(), pose.to_owned())),
                "{b:?}"
            );
            assert_eq!(row.matches("waterlogged", &items), b.is_waterlogged());
            assert_eq!(row.list_name(&items), &material.name);
            if b.is_inscription_addition() {
                assert_eq!(material.stack, placement::pick(b).unwrap());
            }
            if let Some(board) = b.sign() {
                assert_eq!(row.tiles.procedural, Some("field_art::sign_board"));
                let kind = match board.mount {
                    Mount::Post => "standing post",
                    Mount::Wall => "wall",
                    Mount::Parallel => "ceiling parallel",
                    Mount::Converging => "ceiling converging",
                    Mount::Bracket => "wall bracket",
                };
                assert!(row.matches(kind, &items), "{b:?}");
            } else if let Some(axis) = b.chain_axis() {
                assert!(row.matches(["axis x", "axis y", "axis z"][axis], &items));
                if b.is_copper_chain() {
                    assert_eq!(material.stack, placement::pick(b).unwrap());
                    assert_eq!(
                        material.tiles.sprite,
                        Some(945 + (material.stack.meta % 4) as u32)
                    );
                }
                assert_eq!(row.tiles.procedural, Some("textures::chain"));
                assert_eq!(
                    row.tiles.terrain,
                    Some([0, 1, 2].map(|face| {
                        crate::textures::chain::source(crate::textures::chain::selector(b, face))
                    }))
                );
            }
        }
        assert_eq!(seen.len(), 1462 + 48);
    }

    #[test]
    fn incubation_catalog_preserves_pose_labels_and_portable_keys() {
        let entries = items();
        let mut counts = [0; 4];
        for row in states(&entries) {
            let b = row.block;
            let id = b.launch_id();
            if !(4373..=4376).contains(&id) {
                continue;
            }
            counts[usize::from(id - 4373)] += 1;
            assert_eq!(row.tiles.procedural, Some("textures::incubation"));
            assert_eq!(entries[row.item.unwrap()].stack, Stack::one(id));
            assert_eq!(row.tiles.water.is_some(), b.is_waterlogged());
            if let Some((n, stage)) = b.turtle_eggs() {
                assert!(row.caption.contains(&format!("×{n} · Hatch {stage}/2")));
            } else if let Some((_, stage, _)) = b.dried_ghast_state() {
                assert!(row.caption.contains(&format!("{stage}/3")));
            } else if let Some(stage) = b.sniffer_hatch() {
                assert!(row.caption.contains(&format!("Hatch {stage}/2")));
            }
        }
        assert_eq!(counts, [32, 1, 3, 12]);
    }

    #[test]
    fn shelves_keep_their_wood_key_and_searchable_joins() {
        let entries = items();
        let mut seen = [0; 13];
        for row in states(&entries)
            .into_iter()
            .filter(|r| r.block.is_wood_shelf())
        {
            let b = row.block;
            let entry = &entries[row.item.unwrap()];
            assert!(entry.creative);
            assert_eq!(entry.stack, Stack::one(b.launch_id()));
            assert_eq!(entry.placed().unwrap().storage_turn(), 2);
            assert_eq!(row.tiles.procedural, Some("textures::shelves"));
            assert!(row.matches(
                ["north", "east", "south", "west"][usize::from(b.storage_turn())],
                &entries
            ));
            assert!(row.matches(
                ["off", "single", "leftmost", "middle", "rightmost"][usize::from(b.shelf_power())],
                &entries
            ));
            assert_eq!(row.matches("powered", &entries), b.shelf_power() != 0);
            assert_eq!(row.matches("wet", &entries), b.is_waterlogged());
            seen[usize::from(b.launch_id() - 4354)] += 1;
        }
        assert_eq!(seen, [40; 13]);
    }

    #[test]
    fn pale_materials_link_every_heart_axis_and_resin_face_to_the_portable_keys() {
        let entries = items();
        let mut counts = [0; 4];
        for row in states(&entries) {
            let b = row.block;
            if b.is_eyeblossom() {
                let flower = b.potted_plant().unwrap_or(b);
                let entry = &entries[row.plant.or(row.item).unwrap()];
                assert_eq!(entry.stack, Stack::one(flower.launch_id()));
                counts[usize::from(b.is_flower_pot())] += 1;
            } else if let Some((axis, phase, natural)) = b.heart() {
                assert_eq!(entries[row.item.unwrap()].stack, Stack::one(4307));
                assert!(row.matches(["axis x", "axis y", "axis z"][axis], &entries));
                assert!(row.matches(["uprooted", "dormant", "awake"][phase as usize], &entries));
                assert_eq!(row.matches("wild", &entries), natural);
                counts[2] += 1;
            } else if b.resin_faces() != 0 {
                let item = &entries[row.item.unwrap()];
                assert_eq!(item.stack, Stack::one(653));
                assert_eq!(item.tiles.sprite, Some(956));
                assert_eq!(row.tiles.water.is_some(), b.is_waterlogged());
                for (i, dir) in ["west", "east", "down", "up", "north", "south"]
                    .into_iter()
                    .enumerate()
                {
                    assert_eq!(row.matches(dir, &entries), b.resin_faces() & (1 << i) != 0);
                }
                counts[3] += 1;
            }
        }
        assert_eq!(counts, [2, 2, 18, 126]);
    }

    #[test]
    fn hearth_catalog_keeps_turn_heat_and_water_on_the_two_portable_keys() {
        let entries = items();
        let mut seen = [0; 2];
        for row in states(&entries)
            .into_iter()
            .filter(|r| r.block.is_campfire())
        {
            let block = row.block;
            let entry = &entries[row.item.unwrap()];
            assert_eq!(entry.stack, Stack::one(block.launch_id()));
            assert!(entry.creative);
            let heading = ["north", "east", "south", "west"][block.campfire_turn()];
            assert!(row.matches(heading, &entries));
            assert_eq!(row.matches("lit", &entries), block.campfire_lit());
            assert_eq!(row.matches("unlit", &entries), !block.campfire_lit());
            assert_eq!(row.matches("signal", &entries), block.campfire_signal());
            assert_eq!(row.matches("wet", &entries), block.is_waterlogged());
            seen[usize::from(block.launch_id() == 4247)] += 1;
        }
        assert_eq!(seen, [24, 24]);
    }
    #[test]
    fn craft_station_states_link_one_creative_stack_per_workstation() {
        let catalog = items();
        let mut counts = [0; 3];
        for row in states(&catalog) {
            let id = row.block.launch_id();
            if !(4291..=4293).contains(&id) {
                continue;
            }
            let i = usize::from(id - 4291);
            counts[i] += 1;
            let entry = &catalog[row.item.unwrap()];
            assert_eq!(entry.stack, Stack::one(id));
            assert!(entry.creative);
            assert_eq!(
                entry.name,
                ["Cartography Table", "Fletching Table", "Loom"][i]
            );
            if let Some(turn) = row.block.loom_turn() {
                let heading = ["North", "East", "South", "West"][usize::from(turn)];
                assert!(row.caption.ends_with(heading));
                assert!(row.matches(&heading.to_lowercase(), &catalog));
                assert_eq!(crate::item_art::item_pose(row.block), Block::LoomSouth);
            }
        }
        assert_eq!(counts, [1, 1, 4]);
    }

    #[test]
    fn automation_links_the_output_grid_and_power_states_to_two_stacks() {
        let entries = items();
        let mut seen = [0, 0];
        for row in states(&entries) {
            let Some(pose) = row.block.automation() else {
                continue;
            };
            let id = row.block.launch_id();
            let item = &entries[row.item.unwrap()];
            assert_eq!(item.stack, Stack::one(id));
            assert_eq!(
                item.placed().unwrap().automation().unwrap().front,
                [0, 0, 1]
            );
            assert_eq!(row.matches("triggered", &entries), pose.triggered);
            assert_eq!(row.matches("crafting", &entries), pose.crafting);
            assert_eq!(
                row.matches("idle", &entries),
                !pose.crafting && !pose.triggered
            );
            if id == 4378 && pose.front[1] != 0 {
                assert_eq!(row.matches("top east", &entries), pose.top == [1, 0, 0]);
            }
            seen[usize::from(id - 4377)] += 1;
        }
        assert_eq!(seen, [12, 48]);
    }

    #[test]
    fn single_cutter_stack_links_four_searchable_orientations_and_pack_faces() {
        let catalog = items();
        let key = Stack::one(149);
        let entry = catalog.iter().find(|e| e.stack == key).unwrap();
        assert_eq!(entry.name, "Stonecutter");
        assert!(entry.creative);
        let mut count = 0;
        for row in states(&catalog)
            .into_iter()
            .filter(|s| s.block.launch_id() == 149)
        {
            assert_eq!(catalog[row.item.unwrap()].stack, key);
            let heading = ["North", "East", "South", "West"][row.block.stonecutter_turn()];
            assert!(row.caption.ends_with(heading));
            assert!(row.matches(&heading.to_lowercase(), &catalog));
            for material in [126, 3, 15] {
                let q = format!("terrain:{material}");
                assert!(row.matches(&q, &catalog));
                assert!(entry.matches(&q));
            }
            count += 1;
        }
        assert_eq!(count, 4);
    }

    #[test]
    fn fertilizer_and_white_pigment_have_their_own_search_and_tile() {
        let entries = items();
        for (id, meta, name, sprite) in [(351, 15, "bone meal", 272), (721, 0, "white dye", 175)] {
            let entry = entries
                .iter()
                .find(|e| (e.stack.id, e.stack.meta) == (id, meta))
                .unwrap();
            assert!(entry.creative && entry.matches(name), "{}", entry.name);
            assert_eq!(entry.tiles.sprite, Some(sprite));
        }
    }

    #[test]
    fn catalog_covers_definitions_variants_and_brewing_once() {
        let entries = items();
        for entry in &entries {
            assert!(entry.stack.valid(), "Invalid catalog stack {}", entry.key);
        }
        let keys: BTreeSet<_> = entries.iter().map(|e| (e.stack.id, e.stack.meta)).collect();
        assert_eq!(entries.len(), keys.len());
        for def in ITEMS {
            assert_eq!(
                keys.contains(&(def.id, Stack::one(def.id).meta)),
                !Block::is_legacy_item(def.id)
            );
        }
        for (i, &(id, _)) in creative::PALETTE.iter().enumerate() {
            if let Some(stack) = creative::stack(i) {
                assert!(keys.contains(&(id, stack.meta)));
            } else {
                assert!(Block::is_legacy_item(id));
                assert!(!keys.iter().any(|k| k.0 == id));
            }
        }
        assert!(!keys.iter().any(|(id, _)| *id == 180));
        let mut carrots = 0;
        for b in &Block::ALL[1..] {
            if b.is_air() || b.is_legacy_millwater() {
                continue;
            }
            if *b == Block::EndGateway {
                assert!(!keys.contains(&(4382, 0)));
            } else if b.launch_id() == 180 {
                let entry = entries
                    .iter()
                    .find(|e| e.matches(&format!("#{}", b.state_id())))
                    .unwrap();
                assert_eq!((entry.stack.id, entry.stack.meta), (585, 0));
                carrots += 1;
            } else if matches!(b.launch_id(), 4367 | 4368 | 4371) {
                let key = match b.launch_id() {
                    4367 => 684,
                    4368 => 687,
                    _ => 688,
                };
                assert_eq!(material_key(*b), (key, 0));
                assert!(keys.contains(&(key, 0)));
                assert!(!keys.contains(&(b.launch_id(), 0)));
            } else if matches!(b.launch_id(), 4253..=4255 | 4273 | 4274) {
                let key = match b.launch_id() {
                    4253 => 657,
                    4254 => 658,
                    4255 => 659,
                    4273 => 362,
                    _ => 361,
                };
                assert_eq!(material_key(*b), (key, 0));
                assert!(keys.contains(&(key, 0)));
            } else if matches!(b.launch_id(), 4280 | 4283) {
                let key = (b.launch_id() - 1, 0);
                assert_eq!(material_key(*b), key);
                assert!(keys.contains(&key));
                assert!(!keys.contains(&(b.launch_id(), 0)));
            } else if b.resin_faces() != 0 {
                assert!(keys.contains(&(653, 0)));
                assert_eq!(material_key(*b), (653, 0));
                assert!(!keys.contains(&(4308, 0)));
            } else if *b == Block::PowderSnow {
                assert!(keys.contains(&(652, 0)));
                assert_eq!(material_key(*b), (652, 0));
                assert!(!keys.contains(&(4178, 0)));
            } else if b.frosted_age().is_some() {
                assert_eq!(material_key(*b), (79, 0));
                assert!(!keys.contains(&(4386, 0)));
            } else if matches!(b.launch_id(), 4229 | 4233) {
                let key = (if b.launch_id() == 4229 { 9 } else { 51 }, 0);
                assert!(keys.contains(&key));
                assert_eq!(material_key(*b), key);
                assert!(placement::pick(*b).is_none());
            } else if matches!(b.launch_id(), 247 | 248) {
                let key = (if b.launch_id() == 247 { 642 } else { 287 }, 0);
                assert!(keys.contains(&key));
                assert_eq!(material_key(*b), key);
            } else if b.is_inscription_addition()
                && let Some(board) = b.sign()
            {
                let key = (board.item(), u64::from(board.kind));
                assert!(keys.contains(&key));
                assert_eq!(material_key(*b), key);
            } else if b.launch_id() == 64 && b.variant() != 0 {
                // A placed door uses a state family distinct from the
                // portable wooden door. The old oak item has no variants.
                let kind = u64::from(b.variant());
                assert_eq!(material_key(*b), (324, kind));
                assert!(keys.contains(&(324, kind)));
                assert!(!keys.contains(&(64, kind)));
                let held = placement::pick(*b).unwrap();
                assert_eq!(item_art::material_stack(*b), held);
                assert_eq!(placement::block(held).unwrap().variant(), b.variant());
            } else {
                assert!(
                    keys.contains(&(b.launch_id(), u64::from(b.variant()))),
                    "{b:?}"
                );
            }
        }
        assert_eq!(carrots, 8);
        for meta in 0..=u16::MAX {
            if alchemy::dose(meta).is_some() {
                assert!(keys.contains(&(373, meta.into())), "missing {meta}");
            }
        }
        assert!(!keys.contains(&(383, 0)));
        for egg in rustcraft_survival::eggs::EGGS {
            let entry = entries
                .iter()
                .find(|it| it.stack.id == 383 && it.stack.meta == u64::from(egg.meta))
                .unwrap();
            assert!(entry.creative && entry.tiles.sprite.is_some());
            assert!(entry.matches(&format!("{} spawn egg", egg.name).to_lowercase()));
        }
        assert!(keys.contains(&(263, 1)));
        assert!(keys.contains(&(373, 16)));
        assert!(
            entries
                .iter()
                .all(|e| e.matches(&e.key) && !e.name.contains('?'))
        );
        assert_eq!(entries.iter().filter(|e| e.matches("35")).count(), 16);
        assert_eq!(entries.iter().filter(|e| e.matches("35:7")).count(), 1);
        assert_eq!(
            entries
                .iter()
                .filter(|e| e.matches("wool blue"))
                .map(|e| (e.stack.id, e.stack.meta))
                .collect::<Vec<_>>(),
            [(35, 3), (35, 11), (147, 3), (147, 11), (148, 3), (148, 11)]
        );
    }

    #[test]
    fn ocean_search_keeps_pose_and_item_independent() {
        let entries = items();
        let rows = states(&entries);
        let mut count = 0;
        for row in rows.iter().filter(|r| r.block.is_aquatic_plant()) {
            let b = row.block;
            count += 1;
            let item = &entries[row.item.unwrap()];
            assert!(item.creative);
            assert_eq!(Some(item.stack), placement::pick(b));
            assert_eq!(
                item.tiles.sprite,
                Some(match item.stack.id {
                    4279 => 964,
                    4278 => 965,
                    4281 => 966,
                    4282 => 967,
                    _ => unreachable!(),
                })
            );
            assert_eq!(row.tiles.water.is_some(), b.is_waterlogged());
            assert_eq!(row.matches("waterlogged", &entries), b.is_waterlogged());
            if let Some(mask) = b.lichen_faces() {
                assert_eq!(row.matches("north", &entries), mask & 4 != 0);
            }
            if let Some(n) = b.pickle_count() {
                assert!(row.matches(&format!("{n}/4"), &entries));
                assert_eq!(row.matches("lit", &entries), b.is_waterlogged());
            }
        }
        assert_eq!(count, 164);
    }
}

#[test]
fn relic_catalog_links_all_phases_and_four_unique_equipment_sprites() {
    let items = items();
    for id in 675..=678 {
        let entry = items.iter().find(|e| e.stack == Stack::one(id)).unwrap();
        assert_eq!(entry.tiles.sprite, Some(985 + u32::from(id - 675)));
        assert!(!entry.matches("sprite:255"));
    }
    let mut count = 0;
    for row in states(&items)
        .iter()
        .filter(|row| matches!(row.block.launch_id(), 4317..=4319))
    {
        count += 1;
        assert_eq!(
            items[row.item.unwrap()].stack,
            Stack::one(row.block.launch_id())
        );
        assert_eq!(row.tiles.procedural, Some("textures::relic"));
        if let Some((_, omen, phase)) = row.block.vault_state() {
            assert_eq!(row.matches("ominous", &items), omen);
            assert!(
                row.caption
                    .contains(["Inactive", "Active", "Unlocking", "Ejecting"][phase as usize])
            );
        }
        if let Some((_, omen, phase)) = row.block.trial_state() {
            assert_eq!(row.matches("ominous", &items), omen);
            assert!(row.caption.contains(
                [
                    "Inactive", "Waiting", "Active", "Reward", "Ejecting", "Cooldown"
                ][phase as usize]
            ));
        }
    }
    assert_eq!(count, 186);
}

#[cfg(test)]
#[test]
fn scaffold_states_link_the_same_stack_and_describe_the_lower_deck() {
    let entries = items();
    let mut seen = std::collections::HashSet::new();
    for row in states(&entries)
        .into_iter()
        .filter(|r| r.block.scaffolding().is_some())
    {
        let (_, bottom, wet) = row.block.scaffolding().unwrap();
        assert_eq!(entries[row.item.unwrap()].stack, Stack::one(4379));
        assert_eq!(row.tiles.procedural, Some("textures::scaffolding"));
        assert_eq!(row.tiles.sprite, None);
        assert_eq!(row.tiles.water.is_some(), wet);
        assert_eq!(row.matches("floating", &entries), bottom);
        assert_eq!(row.matches("waterlogged", &entries), wet);
        assert!(seen.insert(row.caption.split_once(' ').unwrap().1.to_owned()));
    }
    assert_eq!(seen.len(), 32);
}

#[test]
fn logic_states_are_searchable_without_advertising_operator_items_in_creative() {
    let entries = items();
    let mut seen = [0; 5];
    for row in states(&entries) {
        let id = row.block.launch_id();
        if !matches!(id, 4394..=4398) {
            continue;
        }
        let entry = &entries[row.item.unwrap()];
        assert_eq!(entry.stack, Stack::one(id));
        assert!(!entry.creative);
        assert_eq!(row.list_name(&entries), entry.list_name());
        assert_eq!(row.tiles.procedural, Some("textures::logic"));
        assert_eq!(
            row.tiles.terrain,
            Some([0, 1, 2].map(|f| crate::textures::logic::source(id, f)))
        );
        if let Some((front, conditional)) = row.block.command() {
            assert!(row.caption.contains(direction(front)));
            assert_eq!(row.matches("conditional", &entries), conditional);
            assert_eq!(row.matches("unconditional", &entries), !conditional);
            assert_eq!(entry.placed().unwrap().command(), Some(([0, 0, 1], false)));
        } else if let Some((front, top)) = row.block.jigsaw() {
            assert!(row.matches(
                &format!("{}_{}", direction(front), direction(top)).to_lowercase(),
                &entries
            ));
            assert_eq!(
                entry.placed().unwrap().jigsaw(),
                Some(([0, 0, 1], [0, 1, 0]))
            );
        } else {
            let label = ["Data", "Save", "Load", "Corner"]
                [usize::from(row.block.structure_mode().unwrap())];
            assert!(row.caption.contains(label));
            assert!(row.matches(&label.to_lowercase(), &entries));
        }
        seen[usize::from(id - 4394)] += 1;
    }
    assert_eq!(seen, [12, 12, 12, 12, 4]);
}

#[test]
fn test_blocks_list_modes_and_statuses_under_two_operator_stacks() {
    use Block::*;
    let items = items();
    let rows = states(&items);
    for (block, label) in [
        (TestBlock, "Start"),
        (TestLog, "Log"),
        (TestFail, "Fail"),
        (TestAccept, "Accept"),
        (TestInstanceBlock, "Idle"),
        (TestRunning, "Running"),
        (TestPassed, "Passed"),
        (TestFailed, "Required failure"),
        (TestOptionalFailed, "Optional failure"),
    ] {
        let kind = if block.launch_id() == 4399 {
            "mode"
        } else {
            "status"
        };
        let query = format!("test block {kind} {label}").to_lowercase();
        let found = rows
            .iter()
            .filter(|row| row.matches(&query, &items))
            .collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "{query}");
        let row = found[0];
        assert_eq!(row.block, block);
        assert!(row.caption.ends_with(label));
        assert_eq!(row.tiles.procedural, Some("textures::test_blocks"));
        let entry = &items[row.item.unwrap()];
        assert_eq!(entry.stack, Stack::one(block.launch_id()));
        assert_eq!(
            entry.placed(),
            Some(if kind == "mode" {
                TestBlock
            } else {
                TestInstanceBlock
            })
        );
        assert!(!entry.creative);
    }
}

#[test]
fn indicator_state_rows_distinguish_wet_levels_and_omit_air_stacks() {
    let entries = items();
    let rows = states(&entries);
    let mut count = 0;
    for row in rows
        .iter()
        .filter(|r| matches!(r.block.launch_id(), 4389..=4393))
    {
        count += 1;
        let b = row.block;
        assert!(row.matches(&format!("#{}", b.state_id()), &entries));
        assert_eq!(row.tiles.water.is_some(), b.is_waterlogged());
        assert_eq!(row.tiles.terrain, None);
        if b.is_air() {
            assert!(row.item.is_none());
            assert!(row.list_name(&entries).ends_with(" Air"));
        } else {
            let entry = &entries[row.item.unwrap()];
            assert!(!entry.creative);
            assert_eq!(entry.stack.id, b.launch_id());
            assert_eq!(entry.placed().unwrap().light_level(), b.light_level());
            if let Some(level) = b.light_level() {
                assert!(row.caption.contains(&format!("Level {level}")));
                assert_eq!(entry.stack.meta, u64::from(level) + 1);
            }
        }
    }
    assert_eq!(count, 37);
}
