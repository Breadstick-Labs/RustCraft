use crate::{
    enchant::FROST_WALKER,
    item,
    life::horses::{Armor, TackSlot},
    placement::FIRST_EXTENDED_BLOCK,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stack {
    pub id: u16,
    pub meta: u64,
    pub count: u8,
}

// Older readers otherwise accept unknown numeric items, turn cursor stacks
// into loose drops on Close, then discard them as uncollectible. Keep their
// original horse tag and refuse unknown material tags at load time. Binary
// peers still use the three numeric fields and negotiated item set.
#[derive(Serialize, Deserialize)]
struct StoredStack<M> {
    id: u16,
    meta: M,
    count: u8,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HorseData {
    horse_item: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MaterialData {
    material: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FishData {
    aquatic_item: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ElixirData {
    elixir_item: u64,
}

impl Serialize for Stack {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self { id, meta, count } = *self;
        if serializer.is_human_readable() && self.horse_item() {
            StoredStack {
                id,
                meta: HorseData { horse_item: meta },
                count,
            }
            .serialize(serializer)
        } else if serializer.is_human_readable() && self.guarded_material() {
            StoredStack {
                id,
                meta: MaterialData { material: meta },
                count,
            }
            .serialize(serializer)
        } else if serializer.is_human_readable() && self.fish_item() {
            StoredStack {
                id,
                meta: FishData { aquatic_item: meta },
                count,
            }
            .serialize(serializer)
        } else if serializer.is_human_readable() && self.elixir_item() {
            StoredStack {
                id,
                meta: ElixirData { elixir_item: meta },
                count,
            }
            .serialize(serializer)
        } else {
            StoredStack { id, meta, count }.serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for Stack {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Data {
            Value(u64),
            Horse(HorseData),
            Material(MaterialData),
            Fish(FishData),
            Elixir(ElixirData),
        }
        let human = de.is_human_readable();
        let StoredStack { id, meta, count } = if human {
            StoredStack::<Data>::deserialize(de)?
        } else {
            let StoredStack { id, meta, count } = StoredStack::<u64>::deserialize(de)?;
            StoredStack {
                id,
                meta: Data::Value(meta),
                count,
            }
        };
        let stack = Self {
            id,
            meta: match &meta {
                Data::Value(n) => Self::restore_wear(id, *n, count),
                Data::Horse(d) => d.horse_item,
                Data::Material(d) => d.material,
                Data::Fish(d) => d.aquatic_item,
                Data::Elixir(d) => d.elixir_item,
            },
            count,
        };
        if (matches!(meta, Data::Horse(_)) && !stack.horse_item())
            || (stack.horse_item() && !stack.valid())
        {
            return Err(D::Error::custom("Invalid horse item"));
        }
        if (matches!(meta, Data::Material(_)) && !stack.guarded_material())
            || ((human && stack.guarded_material() || stack.current_material()) && !stack.valid())
        {
            return Err(D::Error::custom("Invalid material stack"));
        }
        if (matches!(meta, Data::Fish(_)) && !stack.fish_item())
            || (stack.fish_item() && !stack.valid())
        {
            return Err(D::Error::custom("Invalid aquatic item"));
        }
        if (matches!(meta, Data::Elixir(_)) && !stack.elixir_item())
            || (stack.elixir_item() && !stack.valid())
        {
            return Err(D::Error::custom("Invalid elixir item"));
        }
        Ok(stack)
    }
}

/// Item support negotiated at login. The value belongs to a connection,
/// so solo players and restored accounts always start with the full set.
/// Declaration order follows the cumulative graphical item sets, oldest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemSet {
    Original,
    Emeralds,
    Shapes,
    Horses,
    Cutters,
    Walls,
    Fish,
    Timber,
    Quarry,
    Elixirs,
    Joinery,
    Stillroom,
    Switches,
    Garden,
    Hoppers,
    Inscriptions,
    GlowSquid,
    Coral,
    Copper,
    Chest,
    #[default]
    Current,
}

impl ItemSet {
    pub fn supports_horses(self) -> bool {
        self >= Self::Horses
    }

    pub fn supports_gardens(self) -> bool {
        self >= Self::Garden
    }

    pub fn supports_hoppers(self) -> bool {
        self >= Self::Hoppers
    }

    pub fn supports_stands(self) -> bool {
        self >= Self::Stillroom
    }

    pub fn supports_elixirs(self) -> bool {
        self >= Self::Elixirs
    }

    pub fn supports_fish(self) -> bool {
        self >= Self::Fish
    }

    pub fn supports_timber(self) -> bool {
        self >= Self::Timber
    }

    pub fn supports_joinery(self) -> bool {
        self >= Self::Joinery
    }

    pub fn supports_glow_squid(self) -> bool {
        self >= Self::GlowSquid
    }

    pub fn supports_corals(self) -> bool {
        self >= Self::Coral
    }

    pub fn supports_switches(self) -> bool {
        self >= Self::Switches
    }

    pub fn supports_inscriptions(self) -> bool {
        self >= Self::Inscriptions
    }

    pub fn supports_copper(self) -> bool {
        self >= Self::Copper
    }

    pub fn supports_apiary(self) -> bool {
        self >= Self::Chest
    }

    /// Earlier visitors can move single oak doors and signs in old worlds.
    /// Bound the host's merge, pickup and palette paths to the same count.
    pub fn limit(self, def: &crate::ItemDef) -> u8 {
        if (def.id == 324 && !self.supports_joinery())
            || (def.id == 323 && !self.supports_inscriptions())
        {
            1
        } else {
            def.limit
        }
    }
    pub fn palette(self, index: usize) -> Option<Stack> {
        let mut stack = crate::creative::stack(index)?;
        if (stack.id == 324 && !self.supports_joinery())
            || (stack.id == 323 && !self.supports_inscriptions())
        {
            stack.count = 1;
        }
        self.allows(stack).then_some(stack)
    }
    pub fn allows(self, stack: Stack) -> bool {
        match self {
            _ if stack.current_material() || stack.work_tag() != 0 => {
                self == Self::Current && stack.valid()
            }
            Self::Current => true,
            _ if stack.requires_block_palette() => false,
            Self::Chest => true,
            // Chest variants, boats and tripwire hooks were added after Copper.
            _ if stack.apiary_item() || matches!(stack.id, 95 | 239..=241 | 621..=643) => false,
            Self::Copper => true,
            _ if stack.copper_item() => false,
            Self::Coral => true,
            _ if stack.is_coral() => false,
            Self::GlowSquid => true,
            _ if stack.glow_squid_item() => false,
            Self::Inscriptions => true,
            _ if stack.is_inscription_addition() => false,
            Self::Hoppers => true,
            _ if stack.is_hopper_item() => false,
            Self::Garden => true,
            _ if stack.is_garden() => false,
            Self::Switches => true,
            _ if stack.is_switch_addition() => false,
            Self::Stillroom | Self::Joinery => true,
            _ if stack.is_joinery() => false,
            Self::Elixirs => true,
            _ if stack.elixir_item() => false,
            Self::Quarry => true,
            _ if stack.is_quarry() => false,
            Self::Timber => true,
            _ if stack.timber_item() => false,
            Self::Fish => true,
            _ if stack.fish_item() => false,
            Self::Walls => true,
            _ if stack.id == 150 => false,
            Self::Cutters => true,
            _ if stack.id == 149 => false,
            Self::Horses => true,
            _ if stack.horse_item() => false,
            Self::Shapes => true,
            Self::Original if stack.is_emerald() => false,
            _ => !matches!(stack.id, 145..=148),
        }
    }
}

impl Stack {
    // Only the launch tools and armor ever had a usable point at maximum
    // damage. New equipment must not recover a point when loaded.
    pub(crate) fn restore_wear(id: u16, meta: u64, count: u8) -> u64 {
        if count == 1
            && meta != 0
            && matches!(id, 256..=259 | 261 | 267..=279 | 283..=286 | 290..=294 | 298..=317 | 346 | 359 | 643)
            && let Some(def) = item(id)
            && def.wear > 0
            && meta & 8191 == u64::from(def.wear)
        {
            meta - 1
        } else {
            meta
        }
    }

    /// A lone blank oak sign can still pass through an old inventory.
    /// Even an oak stack needs a guard once it contains multiple signs.
    pub const fn is_inscription_addition(self) -> bool {
        matches!(self.id, 214 | 452 | 600 | 601)
            || self.id == 323 && (self.meta != 0 || self.count > 1)
    }

    /// Preserve the historic oak pressure plate and guard later controls.
    pub const fn is_switch_addition(self) -> bool {
        matches!(self.id, 206..=208) || self.id == 72 && self.meta != 0
    }

    pub const fn is_coral(self) -> bool {
        matches!(self.id, 215..=217)
    }

    pub const fn is_hopper_item(self) -> bool {
        matches!(self.id, 210 | 211 | 408)
    }

    /// A single oak door still has its historic representation. Larger
    /// stacks need a guard even when their species number is zero.
    pub const fn is_joinery(self) -> bool {
        match self.id {
            203..=205 => true,
            5 | 138 | 141 => self.meta >= 12,
            64 | 85 | 96 | 107 => self.meta != 0,
            324 => self.meta != 0 || self.count > 1,
            _ => false,
        }
    }

    pub const fn is_garden(self) -> bool {
        matches!(self.id, 182..=201)
    }

    /// The sparse block bank follows all historical tools, ingredients and discs.
    pub const fn extended_block(self) -> bool {
        self.id >= FIRST_EXTENDED_BLOCK && crate::placement::is_block_id(self.id)
    }

    // The new ingredients share the sparse block bank's save and item-set guards.
    const fn current_material(self) -> bool {
        matches!(self.id, 386 | 403 | 644..=671 | 675..=695 | FIRST_EXTENDED_BLOCK..)
            || self.frost_walker_boots() != 0
    }

    pub const fn requires_block_palette(self) -> bool {
        matches!(self.id, 242..=246 | 249 | 250 | 254) || self.current_material()
    }

    pub const fn apiary_item(self) -> bool {
        matches!(self.id, 236..=238 | 620) || self.id == 383 && self.meta == 127
    }

    pub const fn is_shulker_box(self) -> bool {
        matches!(self.id, 4337..=4353)
    }

    /// A Creative template may never mint a second copy of private contents.
    pub fn has_payload(self) -> bool {
        self.is_shulker_box() && self.meta != 0 || self.hive_bees().is_some_and(|n| n > 0)
    }

    pub(crate) fn creative_copyable(self) -> bool {
        !self.has_payload() && !rustcraft_voxel::Block::is_operator_item(self.id)
    }

    pub fn hive_bees(self) -> Option<u8> {
        matches!(self.id, 236 | 237).then_some(((self.meta >> 3) & 3) as u8)
    }

    pub const fn copper_item(self) -> bool {
        matches!(self.id, 218..=229 | 603..=606)
    }

    pub const fn glow_squid_item(self) -> bool {
        self.id == 602 || self.id == 383 && self.meta == 125
    }

    pub const fn is_quarry(self) -> bool {
        matches!(self.id, 161..=170 | 173..=179 | 560)
    }

    pub fn elixir_item(self) -> bool {
        matches!(
            self.id,
            181 | crate::alchemy::LINGERING..=crate::alchemy::BREEZE_ROD
        ) || self.id == 373 && matches!(self.meta >> 12, 1 | 5)
    }

    pub fn fish_item(self) -> bool {
        matches!(self.id, crate::fish::REEF..=crate::fish::PUFFER_BUCKET)
            || self.id == 383 && matches!(self.meta, 121..=124)
            || self.id == 373 && crate::alchemy::breathing_bottle(self.meta)
    }

    pub fn timber_item(self) -> bool {
        matches!(self.id, 151..=158)
            || matches!(self.id, 5 | 6 | 17 | 18 | 138 | 141) && self.meta >= 3
    }

    // Keep the historical encoding of old species when resaving their stacks.
    fn guarded_material(self) -> bool {
        matches!(self.id, 149 | 150)
            || self.timber_item()
            || self.is_quarry()
            || self.guarded_cart_item()
    }

    // Cart cargo started carrying an identity list with joinery.
    // Keep earlier cart formats intact while sharing the newer guards.
    pub(crate) fn guarded_cart_item(self) -> bool {
        self.work_tag() != 0
            || self.is_joinery()
            || self.is_switch_addition()
            || self.is_garden()
            || self.is_hopper_item()
            || self.is_inscription_addition()
            || self.glow_squid_item()
            || self.is_coral()
            || self.copper_item()
            || self.apiary_item()
            || self.requires_block_palette()
    }

    /// Guard these item identities in dispenser storage as well as ordinary slots.
    pub(crate) fn guarded_item(self) -> bool {
        self.horse_item() || self.guarded_material() || self.fish_item() || self.elixir_item()
    }

    fn horse_item(self) -> bool {
        self.id == 383 && self.meta == 100 || Armor::from_item(self.id).is_some()
    }
    pub const fn one(id: u16) -> Self {
        Self {
            id,
            // Default stacks used by registries and inspectors need a real
            // species. Metadata zero does not identify an egg.
            meta: if id == 383 {
                crate::eggs::EGGS[0].meta as u64
            } else {
                0
            },
            count: 1,
        }
    }

    fn data_item(self) -> bool {
        matches!(
            self.id,
            373 | 386 | 682 | 692 | 4328 | crate::alchemy::LINGERING | crate::alchemy::TIPPED
        ) || self.fish_item()
            || self.is_banner()
            || self.is_shulker_box()
            || self.hive_bees().is_some()
            || Armor::from_item(self.id).is_some()
    }

    /// Even netherite boots have fewer than 512 uses. Tags 101 and 110
    /// in wear bits 10..12 were invalid for every historical pair of boots.
    /// Leave the other 51 bits (including prior work) in their old positions.
    pub const fn frost_walker_boots(self) -> u8 {
        if matches!(self.id, 301 | 305 | 309 | 313 | 317 | 671) {
            match (self.meta >> 10) & 7 {
                5 => 1,
                6 => 2,
                _ => 0,
            }
        } else {
            0
        }
    }

    pub fn spells(self) -> crate::enchant::Enchantments {
        if self.id == 358 || self.data_item() {
            return Default::default();
        }
        let mut spells = crate::enchant::Enchantments::default();
        if self.id == 403 {
            spells.add(FROST_WALKER, 1 + (self.meta & 1) as u8);
        } else {
            spells.0 = (self.meta ^ self.work_tag()) >> 13;
            spells.add(FROST_WALKER, self.frost_walker_boots());
        }
        spells
    }
    pub fn damage(self) -> u16 {
        if self.id == 403 || self.data_item() {
            return 0;
        }
        let mask = if self.frost_walker_boots() == 0 {
            8191
        } else {
            1023
        };
        (self.meta & mask) as u16
    }
    pub fn enchant(&mut self, spells: crate::enchant::Enchantments) {
        if self.data_item() {
            return;
        }
        let rank = spells.level(FROST_WALKER);
        if self.id == 403 {
            if matches!(rank, 1 | 2) {
                self.meta = self.work_tag() | u64::from(rank - 1);
            }
            return;
        }
        // Shifting the original 51 spell bits into place discards the in-memory
        // Frost Walker rank. Only boots store that rank in their wear tag.
        self.meta = self.work_tag() | u64::from(self.damage()) | (spells.0 << 13);
        if matches!(rank, 1 | 2) && self.armor_slot() == Some(3) {
            self.meta |= u64::from(4 + rank) << 10;
        }
    }

    pub(crate) fn matches(self, other: Self) -> bool {
        self.id == other.id && self.meta == other.meta
    }

    /// Historical wood shares its item ID with stone slabs.
    pub fn fuel_ticks(self) -> u16 {
        match (self.id, self.meta) {
            (44, 2) => 150,
            (FIRST_EXTENDED_BLOCK.., _) if !self.valid() => 0,
            // Species can disallow burning. Each item definition supplies the duration.
            (
                5 | 17 | 72 | 85 | 96 | 107 | 138 | 141 | 151..=153 | 203..=206 | 323 | 324 | 600,
                _,
            ) if !rustcraft_voxel::Block::from_item(self.id, self.meta)
                .and_then(|b| b.wood_kind())
                .is_some_and(|k| k.burns()) =>
            {
                0
            }
            (35 | 147 | 148 | 171, 16..) | (64, 1..) => 0,
            _ => item(self.id).map_or(0, |i| i.fuel),
        }
    }

    pub fn is_emerald(self) -> bool {
        matches!(self.id, 142..=144 | 388)
    }

    pub fn valid(self) -> bool {
        item(self.id).is_some_and(|d| {
            self.count > 0 && self.count <= d.limit && (d.wear == 0 || self.damage() < d.wear)
        }) && (Armor::from_item(self.id).is_none()
            || TackSlot::accepts(self) == Some(TackSlot::Armor))
            && match self.id {
                373 | crate::alchemy::LINGERING | crate::alchemy::TIPPED => {
                    crate::alchemy::Formula::read(self).is_some()
                }
                403 => self.meta ^ self.work_tag() <= 1,
                692 => self.meta == 0 || self.lodestone_binding().is_some(),
                386 => self.meta == 0 || (4..(1 << 53)).contains(&self.meta) && self.meta & 3 != 3,
                181
                | 238
                | 54
                | 95
                | 239
                | 240
                | 242..=246
                | 249
                | 621..=642
                | 644..=662
                | 675..=677
                | 680..=681
                | 683..=691
                | 693..=695
                | 620
                | crate::alchemy::SPECTRAL..=crate::alchemy::MEMBRANE
                | crate::alchemy::SCUTE..=crate::alchemy::BREEZE_ROD => self.meta == 0,
                4257..=4272 => self.valid_layers(),
                4328 => self.pot_sides().is_some(),
                682 => self.meta <= 5,
                FIRST_EXTENDED_BLOCK.. => {
                    self.extended_block()
                        && rustcraft_voxel::Block::from_item(self.id, self.meta).is_some()
                }
                _ => true,
            }
            && (self.id != 383 || crate::eggs::from_meta(self.meta).is_some())
            && self.hive_bees().is_none_or(|n| {
                (n == 0 || self.count == 1)
                    && rustcraft_voxel::Block::from_item(self.id, self.meta).is_some()
            })
            && (!matches!(
                self.id,
                63 | 64 | 68 | 210 | 211 | 388 | 408 | 452 | 560 | 601 | 602 | 603..=606 | crate::fish::REEF
                    ..=crate::fish::PUFFER
            ) || self.meta == 0)
            && (!matches!(
                self.id,
                crate::fish::REEF_BUCKET..=crate::fish::PUFFER_BUCKET
            ) || crate::fish::Fish::release(self, 0).is_some())
            && (!matches!(self.id, 5 | 6 | 17 | 18 | 43 | 44 | 72 | 85 | 96 | 107 | 136..=138 | 140..=158 | 161..=170 | 173..=179 | 182..=201 | 203..=208 | 214..=229 | 241 | 250 | 254 | 323 | 324 | 600)
                || rustcraft_voxel::Block::from_item(self.id, self.meta).is_some())
    }
}

#[derive(Default, Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub belt: [Option<Stack>; 9],
    pub bag: [Option<Stack>; 27],
}

impl Inventory {
    /// Returns any overflow so callers can leave it as a world pickup.
    pub fn insert(&mut self, incoming: Stack) -> Option<Stack> {
        self.insert_for(ItemSet::Current, incoming)
    }
    pub fn insert_for(&mut self, items: ItemSet, mut incoming: Stack) -> Option<Stack> {
        if !items.allows(incoming) {
            return Some(incoming);
        }
        let Some(def) = item(incoming.id) else {
            return Some(incoming);
        };
        if incoming.count == 0 {
            return None;
        }
        for held in self.belt.iter_mut().chain(&mut self.bag).flatten() {
            if held.matches(incoming) {
                let n = incoming
                    .count
                    .min(items.limit(def).saturating_sub(held.count));
                held.count += n;
                incoming.count -= n;
                if incoming.count == 0 {
                    return None;
                }
            }
        }
        for slot in self
            .belt
            .iter_mut()
            .chain(&mut self.bag)
            .filter(|s| s.is_none())
        {
            let n = incoming.count.min(items.limit(def));
            *slot = Some(Stack {
                count: n,
                ..incoming
            });
            incoming.count -= n;
            if incoming.count == 0 {
                return None;
            }
        }
        Some(incoming)
    }
}

pub(crate) fn take_one(slot: &mut Option<Stack>) -> Option<Stack> {
    let s = slot.as_mut()?;
    let result = Stack { count: 1, ..*s };
    s.count = s.count.checked_sub(1)?;
    if s.count == 0 {
        *slot = None
    }
    Some(result)
}
