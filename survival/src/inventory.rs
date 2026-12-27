use crate::{
    enchant::{FROST_WALKER, LUCK_OF_THE_SEA, LUNGE, LURE, SOUL_SPEED},
    item,
    life::horses::{Armor, TackSlot},
    placement::FIRST_EXTENDED_BLOCK,
};
use serde::{Deserialize, Serialize};

pub(crate) const WHITE_DYE: u16 = 721;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stack {
    pub id: u16,
    pub meta: u64,
    pub count: u8,
}

// Stored stacks use explicit tags so unknown material cannot silently
// disappear after loading. Network stacks use the three numeric fields.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
            || ((stack.horse_item() || stack.id == 329) && !stack.valid())
        {
            return Err(D::Error::custom("Invalid horse item"));
        }
        if (matches!(meta, Data::Material(_)) && !stack.guarded_material())
            || ((human && stack.guarded_material() || stack.current_material() || stack.id == 261)
                && !stack.valid())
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
        if stack.id == 346 && !stack.valid() {
            return Err(D::Error::custom("Invalid fishing rod"));
        }
        Ok(stack)
    }
}

// Keep the display fields in their legacy positions. The upper bits
// identify the host's record without exceeding JSON's exact integer range.
const POND_TICKET_FLAG: u64 = 1 << 52;
const POND_DISPLAY_BITS: u32 = 22;
const POND_DISPLAY_MASK: u64 = (1 << POND_DISPLAY_BITS) - 1;
pub(crate) const POND_TICKET_LIMIT: u64 = POND_TICKET_FLAG >> POND_DISPLAY_BITS;

impl Stack {
    pub(crate) fn is_named_pond(self) -> bool {
        matches!(
            self.id,
            crate::fish::REEF_BUCKET..=crate::fish::PUFFER_BUCKET | 524 | 525
        ) && self.meta & POND_TICKET_FLAG != 0
    }

    pub(crate) fn pond_ticket(self) -> Option<u64> {
        if !self.is_named_pond() || self.count != 1 || self.meta >= POND_TICKET_FLAG * 2 {
            return None;
        }
        let ticket = (self.meta ^ POND_TICKET_FLAG) >> POND_DISPLAY_BITS;
        (ticket >= 4 && ticket & 3 != 3).then_some(ticket)
    }

    pub(crate) fn pond_display(self) -> Self {
        Self {
            meta: self.meta & POND_DISPLAY_MASK,
            ..self
        }
    }

    pub(crate) fn with_pond_ticket(self, ticket: u64) -> Self {
        Self {
            meta: self.pond_display().meta | POND_TICKET_FLAG | ticket << POND_DISPLAY_BITS,
            ..self
        }
    }

    /// Check metadata on compound items before moving them between slots.
    /// Basic materials may arrive in bulk and split across several stacks.
    pub fn valid_for_transfer(self) -> bool {
        // Check the wear and packed ranks even on an unworked rod.
        // Inventory insertion can split a bulk grant into individual tools.
        if self.id == 346 && self.work_tag() == 0 {
            return Self { count: 1, ..self }.valid();
        }
        (self.id != 329 || self.meta == 0)
            && (!(self.current_material()
                || self.work_tag() != 0
                || self.is_named_pond()
                || self.id == 261)
                || self.valid())
    }

    // Only the launch tools and armor ever had a usable point at maximum
    // damage. New equipment must not recover a point when loaded.
    pub(crate) fn restore_wear(id: u16, meta: u64, count: u8) -> u64 {
        if count == 1
            && meta != 0
            // These bow ranks did not exist in the old inclusive wear format.
            && !(id == 261 && meta & (127 << 19) != 0)
            && matches!(id, 256..=259 | 261 | 267..=279 | 283..=286 | 290..=294 | 298..=317 | 346 | 359 | 643)
            && let Some(def) = item(id)
            && def.wear > 0
            && meta & 8191 == u64::from(def.wear)
            // Armor trim was introduced after saves switched to exclusive wear.
            && (Self { id, meta, count }).trim_bits() == 0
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

    // The new ingredients share the sparse block bank's save and transfer checks.
    const fn current_material(self) -> bool {
        matches!(self.id, 385 | 386 | 403 | 411..=413 | 415 | 421 | 423 | 424 | 523..=539 | 644..=671 | 675..=705 | 707 | 708 | crate::orchard::PUMPKIN_PIE | WHITE_DYE | 722..=728 | 2267..=2269 | FIRST_EXTENDED_BLOCK..)
            // Legacy cart identity lists omit single empty buckets.
            || self.id == 325 && (self.count != 1 || self.meta != 0)
            || self.id == 344 && self.meta != 0
            || self.id == 261 && self.meta & (127 << 19) != 0
            || self.boot_tag() != 0
            || self.trim_bits() != 0
            || self.id == crate::trim::TIDE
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
        (self.is_shulker_box() || self.id == 421) && self.meta != 0
            || self.hive_bees().is_some_and(|n| n > 0)
            || self.is_named_pond()
    }

    pub(crate) fn creative_copyable(self) -> bool {
        !self.has_payload()
            && !rustcraft_voxel::Block::is_operator_item(self.id)
            && !(self.id == 383 && crate::eggs::command_only(self.meta))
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
            || self.id == 407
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
        self.id == 383 && self.meta == 100 || Armor::of(self.id).is_some()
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

    /// Pigments use the historical order from black (0) to white (15).
    /// Saved stacks of 351:15 are bone meal, including old farm supplies.
    pub const fn dye(color: u8) -> Option<Self> {
        match color {
            0..=14 => Some(Self {
                meta: color as u64,
                ..Self::one(351)
            }),
            15 => Some(Self::one(WHITE_DYE)),
            _ => None,
        }
    }

    pub fn dye_color(self) -> Option<u8> {
        match (self.id, self.meta) {
            (351, 0..=14) if self.valid() => Some(self.meta as u8),
            (WHITE_DYE, 0) if self.valid() => Some(15),
            _ => None,
        }
    }

    fn data_item(self) -> bool {
        matches!(
            self.id,
            344 | 373 | 386 | 421 | 523
                ..=525
                    | 677
                    | 682
                    | 692
                    | 704
                    | 4328
                    | crate::alchemy::LINGERING
                    | crate::alchemy::TIPPED
        ) || self.fish_item()
            || self.is_banner()
            || self.is_shulker_box()
            || self.hive_bees().is_some()
            || Armor::of(self.id).is_some()
    }

    // Every pair of boots has fewer than 512 uses. Keep all nine wear
    // bits and the old Frost Walker tags (10, 12) intact. Tags 1..9 are
    // three Soul Speed ranks, each with Frost Walker absent, I or II.
    const fn boot_tag(self) -> u8 {
        if matches!(self.id, 301 | 305 | 309 | 313 | 317 | 671 | 728) {
            ((self.meta >> 9) & 15) as u8
        } else {
            0
        }
    }

    pub const fn frost_walker_boots(self) -> u8 {
        match self.boot_tag() {
            10 => 1,
            12 => 2,
            tag @ 1..=9 => (tag - 1) % 3,
            _ => 0,
        }
    }

    pub const fn soul_speed_boots(self) -> u8 {
        match self.boot_tag() {
            tag @ 1..=9 => 1 + (tag - 1) / 3,
            _ => 0,
        }
    }

    // Wolf armor uses normal wear below bit 13. The next 25 bits hold
    // zero (undyed) or RGB + 1. Bits 38..44 are the anvil work tag.
    pub(crate) fn wolf_color_bits(self) -> u64 {
        if self.id == 703 {
            self.meta & (0x1ff_ffffu64 << 13)
        } else {
            0
        }
    }

    pub fn wolf_tint(self) -> Option<[u8; 3]> {
        if self.id != 703 || !self.valid() {
            return None;
        }
        let rgb = (self.wolf_color_bits() >> 13).checked_sub(1)?;
        let [_, r, g, b] = (rgb as u32).to_be_bytes();
        Some([r, g, b])
    }

    // A rod breaks at 64. All seven upper wear bits were zero on valid
    // rods, leaving room for two ranks and a tag distinct from wear 64.
    fn fishing_ranks(self) -> u8 {
        if self.id == 346 && (self.meta >> 10) & 7 == 5 {
            ((self.meta >> 6) & 15) as u8
        } else {
            0
        }
    }

    pub fn spells(self) -> crate::enchant::Enchantments {
        if matches!(self.id, 358 | 703) || self.data_item() {
            return Default::default();
        }
        let mut spells = crate::enchant::Enchantments::default();
        if self.id == 403 {
            spells = crate::enchant::Enchantments::from_book(self.meta ^ self.work_tag())
                .unwrap_or_default();
        } else {
            spells.0 = (self.meta ^ self.work_tag() ^ self.bolt_bits() ^ self.trim_bits()) >> 13;
            if self.id == 261 {
                let bow = (self.meta >> 19) & 127;
                spells.0 &= !(127 << 6);
                spells.add_bow_ranks(bow);
            } else if (533..=539).contains(&self.id) {
                // The three Feather Falling bits are unused on spears. Keep
                // the adjacent six prior-work bits and all wear bits intact.
                let rank = spells.level(2);
                spells.0 &= !(7 << 6);
                spells.add(LUNGE, rank);
            }
            spells.add(FROST_WALKER, self.frost_walker_boots());
            if let ranks @ 1.. = self.fishing_ranks() {
                spells.add(LUCK_OF_THE_SEA, ranks & 3);
                spells.add(LURE, ranks >> 2);
            }
            spells.add(SOUL_SPEED, self.soul_speed_boots());
        }
        spells
    }
    pub fn damage(self) -> u16 {
        if self.id == 403 || self.data_item() {
            return 0;
        }
        let mask = match self.boot_tag() {
            1..=10 | 12 => 511,
            _ if self.fishing_ranks() != 0 => 63,
            _ => 8191,
        };
        (self.meta & mask) as u16
    }
    pub fn enchant(&mut self, spells: crate::enchant::Enchantments) {
        if self.id == 703 || self.data_item() {
            return;
        }
        if self.id == 403 {
            if let Some(data) = spells.book_data() {
                self.meta = self.work_tag() | data;
            }
            return;
        }
        // Shifting the original 51 spell bits into place discards extended
        // ranks. Store them only on the appropriate item.
        self.meta = self.work_tag()
            | self.bolt_bits()
            | self.trim_bits()
            | u64::from(self.damage())
            | (spells.0 << 13);
        if self.id == 261 {
            self.meta = (self.meta & !(127 << 19)) | (spells.bow_ranks() << 19);
        } else if (533..=539).contains(&self.id) {
            self.meta = (self.meta & !(7 << 19)) | (u64::from(spells.level(LUNGE)) << 19);
        }
        if self.armor_slot() == Some(3) {
            let tag = match (spells.level(SOUL_SPEED), spells.level(FROST_WALKER)) {
                (0, frost @ 1..=2) => 8 + 2 * frost,
                (soul @ 1..=3, frost @ 0..=2) => 1 + 3 * (soul - 1) + frost,
                _ => 0,
            };
            self.meta |= u64::from(tag) << 9;
        } else if self.id == 346 {
            let ranks = spells.level(LUCK_OF_THE_SEA).min(3) | (spells.level(LURE).min(3) << 2);
            if ranks != 0 {
                self.meta |= 5 << 10 | u64::from(ranks) << 6;
            }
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

    pub fn valid(self) -> bool {
        (self.trim_bits() == 0 || self.trim().is_some())
            && item(self.id).is_some_and(|d| {
                self.count > 0 && self.count <= d.limit && (d.wear == 0 || self.damage() < d.wear)
            })
            && (Armor::of(self.id).is_none() || TackSlot::accepts(self) == Some(TackSlot::Armor))
            && match self.id {
                373 | crate::alchemy::LINGERING | crate::alchemy::TIPPED => {
                    crate::alchemy::Formula::read(self).is_some()
                }
                329 => self == Self::one(329),
                344 => self.meta <= 2,
                crate::trim::TIDE | 385 | 723 | 724 | 2267..=2269 => self.meta == 0,
                677 => self.omen_amplifier().is_some(),
                704 => self.meta < 8,
                708 => self.meta < 16,
                703 => (self.meta ^ self.work_tag()) >> 13 <= 0x100_0000,
                403 => {
                    crate::enchant::Enchantments::from_book(self.meta ^ self.work_tag()).is_some()
                }
                523 => self.sulfur_cube().is_some(),
                532 => self.valid_crossbow(),
                261 => self.spells().valid_bow(),
                533..=539 => self.spells().valid_spear(),
                725..=728 => self.spells().valid_armor(self.id - 725),
                524 | 525 => self.valid_pond_bucket(),
                692 => self.meta == 0 || self.lodestone_binding().is_some(),
                386 | 421 => {
                    self.meta == 0
                        || self.count == 1
                            && (4..(1 << 53)).contains(&self.meta)
                            && self.meta & 3 != 3
                }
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
                | 675..=676
                | 680..=681
                | 683..=691
                | 693..=699
                | 325
                | 411..=413
                | 415
                | 423
                | 424
                | crate::orchard::PUMPKIN_PIE
                | 701
                | 702
                | 705
                | WHITE_DYE
                | 620
                | crate::alchemy::SPECTRAL..=crate::alchemy::MEMBRANE
                | crate::alchemy::SCUTE..=crate::alchemy::BREEZE_ROD => self.meta == 0,
                4257..=4272 => self.valid_layers(),
                4328 => self.pot_sides().is_some(),
                682 => self.meta == 0 || self.stew_effect().is_some(),
                FIRST_EXTENDED_BLOCK.. => {
                    self.extended_block()
                        && rustcraft_voxel::Block::from_item(self.id, self.meta).is_some()
                }
                _ => true,
            }
            && (self.id != 383 || crate::eggs::valid(self.meta))
            && self.hive_bees().is_none_or(|n| {
                (n == 0 || self.count == 1)
                    && rustcraft_voxel::Block::from_item(self.id, self.meta).is_some()
            })
            && (!matches!(
                self.id,
                63 | 64 | 68 | 210 | 211 | 388 | 407 | 408 | 452 | 560 | 601 | 602 | 603..=606 | crate::fish::REEF
                    ..=crate::fish::PUFFER
            ) || self.meta == 0)
            && (!matches!(
                self.id,
                crate::fish::REEF_BUCKET..=crate::fish::PUFFER_BUCKET
            ) || crate::fish::Fish::valid_bucket(self))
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
    pub fn insert(&mut self, mut incoming: Stack) -> Option<Stack> {
        if !incoming.valid_for_transfer() {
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
                let n = incoming.count.min(def.limit.saturating_sub(held.count));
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
            let n = incoming.count.min(def.limit);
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
