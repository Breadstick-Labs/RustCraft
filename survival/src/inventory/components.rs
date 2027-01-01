//! Component codecs are selected by the owning item definition. Slots retain
//! one compact value. Unpack its named fields only for the systems using them.
use super::{Stack, WHITE_DYE};
use crate::{
    ItemDef,
    alchemy::{Delivery, Dose, Formula},
    eggs::{self, Egg},
    enchant::Enchantments,
    fish::Fish,
    item,
    life::{Cell, horses::TackSlot},
    travel::Dimension,
    trim::Trim,
};
use rustcraft_voxel::Block;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentKind {
    Plain,
    Variant,
    Wool,
    Pigment,
    Equipment,
    Tack,
    SpawnEgg,
    Elixir,
    EnchantedBook,
    Map,
    Book,
    NameTag,
    Shulker,
    Hive,
    Pond,
    FishBucket,
    SulfurBucket,
    Banner,
    Pot,
    Omen,
    Stew,
    Compass,
    Horn,
    Harness,
    Light,
    Statue,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct VariantKey(&'static str);

impl VariantKey {
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// A world-issued reference always carries the original dimension. It can
/// move with its owner without colliding with a serial from another layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PayloadId(u64);

impl PayloadId {
    pub(crate) const MAX_SERIAL: u64 = (1 << 51) - 1;
    // Portable hives reserve five more bits for honey and residents.
    pub(crate) const MAX_HIVE_SERIAL: u64 = Self::MAX_SERIAL >> 5;

    /// Allocate before publishing any record. The stored origin is a stable
    /// code, independent of the order of Dimension in the live enum.
    pub(crate) fn issue(issued: &mut u64, origin: Dimension) -> Option<Self> {
        if *issued >= Self::MAX_SERIAL {
            return None;
        }
        *issued += 1;
        let code = match origin {
            Dimension::Overworld => 0,
            Dimension::Nether => 1,
            Dimension::End => 2,
        };
        Some(Self((*issued << 2) | code))
    }

    pub(crate) fn read(raw: u64) -> Option<Self> {
        ((4..1 << 53).contains(&raw) && raw & 3 != 3).then_some(Self(raw))
    }

    pub fn origin(self) -> Dimension {
        match self.0 & 3 {
            0 => Dimension::Overworld,
            1 => Dimension::Nether,
            _ => Dimension::End,
        }
    }

    pub const fn serial(self) -> u64 {
        self.0 >> 2
    }
    pub(crate) const fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Equipped {
    pub damage: u16,
    pub spells: Enchantments,
    pub prior_work: u8,
    pub trim: Option<Trim>,
    pub loaded_arrow: Option<Stack>,
    pub wolf_tint: Option<[u8; 3]>,
}

/// Some families carry several independent values. A blank map, an unbound
/// compass and a bucket whose inhabitant hasn't been chosen yet are distinct
/// from a malformed instance of the same item.
#[derive(Clone, Copy, Debug)]
pub enum Components {
    Plain,
    Variant(VariantKey),
    Wool(u8),
    Dye(u8),
    BoneMeal,
    Equipment(Equipped),
    Tack {
        slot: TackSlot,
        dye: Option<[u8; 3]>,
    },
    Egg(Egg),
    DragonEgg,
    Elixir(Formula, Delivery),
    EnchantedBook {
        spells: Enchantments,
        prior_work: u8,
    },
    Map {
        sheet: u16,
        dimension: Option<Dimension>,
    },
    Book(Option<PayloadId>),
    NameTag(Option<PayloadId>),
    Shulker(Option<PayloadId>),
    Hive {
        honey: u8,
        residents: u8,
        ticket: Option<PayloadId>,
    },
    Pond {
        coat: u8,
        young: bool,
        health: u16,
        ticket: Option<PayloadId>,
    },
    Fish {
        occupant: Option<(Fish, u8)>,
        ticket: Option<PayloadId>,
    },
    SulfurCube {
        health: u16,
        swallowed: Option<Stack>,
    },
    Banner {
        ominous: bool,
        layers: u8,
    },
    Pot([u16; 4]),
    Omen(u8),
    Stew(Option<Dose>),
    Compass(Option<(Cell, Dimension)>),
    Horn(u8),
    Harness(u8),
    Light(Option<u8>),
    Statue {
        pose: u8,
    },
}

/// Serial numbers are unique within an issuer. A book, a renamed tag and
/// a named fish share the library, while a hive or box can have the same
/// numeric ticket without referring to that book.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Payload {
    Library(PayloadId),
    Apiary(PayloadId),
    Shulker(PayloadId),
}

impl Components {
    pub fn payload(self) -> Option<Payload> {
        match self {
            Self::Book(Some(id))
            | Self::NameTag(Some(id))
            | Self::Pond {
                ticket: Some(id), ..
            }
            | Self::Fish {
                ticket: Some(id), ..
            } => Some(Payload::Library(id)),
            Self::Hive {
                ticket: Some(id), ..
            } => Some(Payload::Apiary(id)),
            Self::Shulker(Some(id)) => Some(Payload::Shulker(id)),
            _ => None,
        }
    }
}

impl Stack {
    pub fn payload(self) -> Option<Payload> {
        if self.meta == 0 {
            return None;
        }
        self.components()?.payload()
    }

    /// Resolve model-independent variants without using a slot or a label.
    /// Captured health, names, and alternative old formulas do not define a
    /// second catalog entry. The original data stays on the stack.
    pub fn variant_key(self) -> Option<VariantKey> {
        let meta = match item(self.id)?.components {
            ComponentKind::Banner if self.is_ominous_banner() => 1,
            ComponentKind::FishBucket if self.meta != 0 => {
                let Components::Fish {
                    occupant: Some((fish, _)),
                    ..
                } = self.components()?
                else {
                    return None;
                };
                fish.bucket(3)?.meta
            }
            ComponentKind::Elixir => {
                let (formula, delivery) = Formula::read(self)?;
                formula.stack(delivery).meta
            }
            _ => self.meta,
        };
        crate::creative::variant_key(self.id, meta).map(VariantKey)
    }

    pub fn display_key(self) -> Option<&'static str> {
        self.variant_key()
            .map(VariantKey::as_str)
            .or_else(|| crate::creative::variant_key(self.id, 0))
            .or_else(|| item(self.id).map(|def| def.key.as_str()))
    }

    /// Storage sorters group by kind. They can put different instruments
    /// side by side, but only identical stacks can share a slot.
    pub fn sorts_with(self, other: Stack) -> bool {
        if self.id != other.id {
            return false;
        }
        match (self.components(), other.components()) {
            (None, _) | (_, None) => false,
            (Some(Components::Elixir(_, a)), Some(Components::Elixir(_, b))) => a == b,
            (
                Some(
                    Components::Fish { .. }
                    | Components::Stew(_)
                    | Components::Horn(_)
                    | Components::Banner { .. }
                    | Components::Light(_)
                    | Components::Statue { .. },
                ),
                _,
            ) => true,
            _ => self.display_key() == other.display_key(),
        }
    }

    /// A request to mint a slot must already fit its own item's capacity.
    pub fn checked(id: u16, meta: u64, count: u8) -> Option<Self> {
        let stack = Self { id, meta, count };
        stack.valid().then_some(stack)
    }

    pub fn components(self) -> Option<Components> {
        let def = item(self.id)?;
        if self.count == 0 || self.count > def.limit {
            return None;
        }
        self.decode(def)
    }

    fn equipped(self, def: &ItemDef) -> Option<Equipped> {
        let trim = self.trim();
        if self.damage() >= def.wear || self.trim_bits() != 0 && trim.is_none() {
            return None;
        }
        let spells = self.spells();
        let valid = match self.id {
            532 => self.valid_crossbow(),
            703 => (self.meta ^ self.work_tag()) >> 13 <= 0x100_0000,
            _ => spells.valid_on(self.id),
        };
        valid.then(|| Equipped {
            damage: self.damage(),
            spells,
            prior_work: self.previous_work(),
            trim,
            loaded_arrow: self.loaded_arrow(),
            wolf_tint: self.wolf_color(),
        })
    }
}

impl Stack {
    fn ticket(self) -> Option<Option<PayloadId>> {
        if self.meta == 0 {
            return Some(None);
        }
        if self.count != 1 {
            return None;
        }
        Some(Some(PayloadId::read(self.meta)?))
    }

    pub(super) fn decode(self, def: &ItemDef) -> Option<Components> {
        use ComponentKind as Kind;
        use Components as Value;
        let data = self.meta;
        Some(match def.components {
            Kind::Plain if data == 0 => Value::Plain,
            Kind::Variant => {
                Value::Variant(VariantKey(crate::creative::variant_key(self.id, data)?))
            }
            Kind::Wool if data < 16 => Value::Wool(data as u8),
            Kind::Pigment if self.matches(crate::life::BONE_MEAL) => Value::BoneMeal,
            Kind::Pigment if self.id == WHITE_DYE && data == 0 => Value::Dye(15),
            Kind::Pigment if self.id != WHITE_DYE && data < 15 => Value::Dye(data as u8),
            Kind::Equipment => Value::Equipment(self.equipped(def)?),
            Kind::Tack => Value::Tack {
                slot: TackSlot::accepts(self)?,
                dye: crate::life::horses::Armor::tint(self),
            },
            Kind::SpawnEgg if data == u64::from(eggs::DRAGON) => Value::DragonEgg,
            Kind::SpawnEgg => Value::Egg(eggs::from_meta(data)?),
            Kind::Elixir => {
                let (formula, delivery) = Formula::read(self)?;
                Value::Elixir(formula, delivery)
            }
            Kind::EnchantedBook => Value::EnchantedBook {
                spells: Enchantments::from_book(data ^ self.work_tag())?,
                prior_work: self.previous_work(),
            },
            Kind::Map if data <= u64::from(u16::MAX) || self.map_dimension().is_some() => {
                Value::Map {
                    sheet: data as u16,
                    dimension: self.map_dimension(),
                }
            }
            Kind::Book => Value::Book(self.ticket()?),
            Kind::NameTag => Value::NameTag(self.ticket()?),
            Kind::Shulker => Value::Shulker(self.ticket()?),
            Kind::Hive => {
                let residents = self.hive_bees()?;
                let honey = Block::from_item(self.id, data)?.honey()?;
                if residents > 0 && self.count != 1 {
                    return None;
                }
                Value::Hive {
                    honey,
                    residents,
                    ticket: PayloadId::read(data >> 5),
                }
            }
            Kind::Pond => self.pond_component()?,
            Kind::FishBucket if Fish::valid_bucket(self) => Value::Fish {
                occupant: if data == 0 {
                    None
                } else {
                    Fish::release(self.pond_display(), 0)
                },
                ticket: self.pond_ticket().and_then(PayloadId::read),
            },
            Kind::SulfurBucket => {
                let (health, swallowed) = self.sulfur_cube()?;
                Value::SulfurCube { health, swallowed }
            }
            Kind::Banner if self.valid_layers() => Value::Banner {
                ominous: self.is_ominous_banner(),
                layers: self.banner_layers().count() as u8,
            },
            Kind::Pot => Value::Pot(self.pot_sides()?),
            Kind::Omen => Value::Omen(self.omen_amplifier()?),
            Kind::Stew => Value::Stew(if data == 0 {
                None
            } else {
                Some(self.stew_effect()?)
            }),
            Kind::Compass => Value::Compass(if data == 0 {
                None
            } else {
                Some(self.lodestone_binding()?)
            }),
            Kind::Horn if data < 8 => Value::Horn(data as u8),
            Kind::Harness if data < 16 => Value::Harness(data as u8),
            Kind::Light if data <= 16 => Value::Light((data as u8).checked_sub(1)),
            Kind::Statue => Value::Statue {
                pose: Block::from_item(self.id, data)?.copper_statue()?.pose,
            },
            _ => return None,
        })
    }
}
