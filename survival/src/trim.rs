//! The Elder Guardian's reusable pattern. The template itself is consumed.
use crate::{Stack, equipment};

pub const TIDE: u16 = 729;

// Indices in this table are saved, with zero reserved for untrimmed gear.
const MATERIALS: [(u16, u64, &str, u32); 11] = [
    (560, 0, "Quartz", 0xeee5d9),
    (265, 0, "Iron", 0xb9c5c9),
    (644, 0, "Netherite", 0x655665),
    (331, 0, "Redstone", 0xd22726),
    (605, 0, "Copper", 0xdf885c),
    (266, 0, "Gold", 0xffd338),
    (388, 0, "Emerald", 0x29ce66),
    (264, 0, "Diamond", 0x47ede0),
    (351, 4, "Lapis Lazuli", 0x4266db),
    (655, 0, "Amethyst", 0xb68bee),
    (654, 0, "Resin", 0xff7223),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Trim(u8);

impl Trim {
    pub(crate) fn materials() -> impl Iterator<Item = Stack> {
        MATERIALS
            .iter()
            .map(|&(id, meta, _, _)| Stack { id, meta, count: 1 })
    }

    pub(crate) fn material(self) -> Stack {
        let (id, meta, _, _) = MATERIALS[usize::from(self.0 - 1)];
        Stack { id, meta, count: 1 }
    }

    pub(crate) fn ingredient(stack: Stack) -> Option<Self> {
        Self::materials()
            .position(|item| (item.id, item.meta) == (stack.id, stack.meta))
            .map(|i| Self(i as u8 + 1))
    }

    fn from_index(index: u8) -> Option<Self> {
        (1..=MATERIALS.len() as u8)
            .contains(&index)
            .then_some(Self(index))
    }

    pub fn name(self) -> &'static str {
        MATERIALS[usize::from(self.0 - 1)].2
    }

    pub fn color(self) -> u32 {
        MATERIALS[usize::from(self.0 - 1)].3
    }
}

// Parallel to the prior-work field (34..40), reserve impossible Bane VII
// followed by a material number in the melee ranks unused by worn armor.
// No changes to the wear, boot, prior work or Unbreaking fields.
const MARK: u64 = 7 << 40;
const MASK: u64 = 0x1ff << 40;

impl Stack {
    pub(crate) fn trimmable(self) -> bool {
        equipment(self.id).armor_slot().is_some()
    }

    pub(crate) const fn trim_bits(self) -> u64 {
        if self.meta & MARK == MARK
            && matches!(self.id, 298..=317 | crate::alchemy::SHELL | 668..=671 | 725..=728)
        {
            self.meta & MASK
        } else {
            0
        }
    }

    pub fn trim(self) -> Option<Trim> {
        Trim::from_index((self.trim_bits() >> 43) as u8)
    }

    pub(crate) fn with_trim(mut self, addition: Stack) -> Option<Self> {
        let trim = Trim::ingredient(addition)?;
        if !self.trimmable() || self.trim() == Some(trim) {
            return None;
        }
        self.meta = (self.meta & !MASK) | MARK | (u64::from(trim.0) << 43);
        Some(self)
    }

    // Peer and inventory portraits carry a compact appearance per slot.
    // Ordinary head blocks and undecorated armor keep their original ID.
    pub fn worn_appearance(self) -> u16 {
        self.trim()
            .map_or(self.id, |trim| 0x8000 | (u16::from(trim.0) << 10) | self.id)
    }
}

pub fn worn_piece(appearance: u16) -> (u16, Option<Trim>) {
    if appearance & 0xc000 == 0x8000 {
        let id = appearance & 0x3ff;
        if let Some(trim) = Trim::from_index(((appearance >> 10) & 15) as u8)
            && Stack::one(id).trimmable()
        {
            return (id, Some(trim));
        }
    }
    (appearance, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enchant::{FROST_WALKER, SOUL_SPEED};

    #[test]
    fn tide_pattern_duplicates_only_at_the_table_with_prismarine_and_seven_diamonds() {
        let mut grid = crate::CraftGrid {
            slots: [Some(Stack::one(264)); 9],
        };
        grid.slots[1] = Some(Stack::one(TIDE));
        grid.slots[4] = Some(Stack::one(4111));
        assert_eq!(grid.result(false), None);
        let mut inventory = crate::Inventory::default();
        let expected = Stack {
            count: 2,
            ..Stack::one(TIDE)
        };
        assert_eq!(grid.collect(true, &mut inventory), Some(expected));
        assert_eq!(grid.slots, [None; 9]);
        grid.slots = [Some(Stack::one(264)); 9];
        grid.slots[1] = Some(Stack::one(TIDE));
        assert_eq!(grid.result(true), None);
        grid.slots[4] = Some(Stack::one(4111));
        grid.slots[7] = None;
        assert_eq!(grid.result(true), None);
    }

    #[test]
    fn tide_pattern_survives_workshop_repairs_but_grid_repairs_start_fresh() {
        use crate::{
            life::{Explorer, Station},
            workshop::Kind,
        };
        let mut actor = Explorer::default();
        let base = Stack {
            meta: 65,
            ..Stack::one(310)
        };
        let trim = base.with_trim(Stack::one(388)).unwrap();
        let other = base.with_trim(Stack::one(266)).unwrap();
        actor.pack.grid.slots[..2].copy_from_slice(&[Some(trim), Some(other)]);
        for kind in [Kind::Grindstone, Kind::Anvil] {
            actor.station = Station::Workshop([8, 116, 8], kind);
            let repaired = actor.workshop().unwrap().result;
            assert_eq!(repaired.trim(), trim.trim());
            assert_eq!(repaired.damage(), 0);
        }
        assert_eq!(actor.pack.grid.result(false), Some(Stack::one(310)));

        actor.station = Station::Workshop([8, 116, 8], Kind::Smithing);
        actor.pack.grid.slots[..3].copy_from_slice(&[
            Some(Stack::one(662)),
            Some(trim),
            Some(Stack::one(644)),
        ]);
        let upgraded = actor.workshop().unwrap().result;
        assert_eq!((upgraded.id, upgraded.meta), (668, trim.meta));
        actor.pack.grid.slots[2] = Some(Stack::one(266));
        assert!(actor.workshop().is_none());
        actor.pack.grid.slots[0] = Some(Stack::one(TIDE));
        assert_eq!(actor.workshop().unwrap().result, other);
        actor.pack.grid.slots[2] = Some(Stack {
            meta: 1,
            ..Stack::one(351)
        });
        assert!(actor.workshop().is_none());
    }

    #[test]
    fn tide_spent_armor_is_never_legacy_inclusive_wear() {
        for id in (298..=317).chain(725..=728) {
            let wear = u64::from(crate::item(id).unwrap().wear);
            let raw = |meta: u64| {
                serde_json::from_value::<Stack>(serde_json::json!({
                    "id": id, "count": 1, "meta": meta,
                }))
            };
            // Only old untrimmed armor had a usable point at this value.
            if id <= 317 {
                assert_eq!(u64::from(raw(wear).unwrap().damage()), wear - 1);
            } else {
                assert!(raw(wear).is_err());
            }
            let spent = Stack {
                meta: wear | MARK | (6 << 43),
                ..Stack::one(id)
            };
            let last = Stack {
                meta: spent.meta - 1,
                ..spent
            };
            assert_eq!(raw(last.meta).unwrap(), last);
            assert!(raw(spent.meta).is_err());
            let tagged = serde_json::to_value(spent).unwrap();
            assert!(serde_json::from_value::<Stack>(tagged).is_err());
        }
    }

    #[test]
    fn tide_trim_preserves_wear_work_boot_tags_and_spells_across_saves() {
        for id in (298..=317)
            .chain(668..=671)
            .chain(725..=728)
            .chain([crate::alchemy::SHELL])
        {
            let mut gear = Stack {
                meta: 9 | (23 << 34),
                ..Stack::one(id)
            };
            let mut ranks = gear.spells();
            ranks.add(0, 3);
            ranks.add(34, 2);
            if gear.armor_slot() == Some(3) {
                ranks.add(FROST_WALKER, 2);
                ranks.add(SOUL_SPEED, 3);
            }
            gear.enchant(ranks);
            for (material, meta, name, color) in MATERIALS {
                let payment = Stack {
                    meta,
                    ..Stack::one(material)
                };
                let trimmed = gear.with_trim(payment).unwrap();
                let mut saved: Stack =
                    serde_json::from_slice(&serde_json::to_vec(&trimmed).unwrap()).unwrap();
                assert_eq!(trimmed, saved);
                let style = trimmed.trim().unwrap();
                assert_eq!((style.name(), style.color()), (name, color));
                assert_eq!(worn_piece(trimmed.worn_appearance()), (id, Some(style)));
                assert_eq!(saved.spells(), ranks);
                assert_eq!(saved.damage(), 9);
                assert_eq!(saved.work_tag(), gear.work_tag());
                assert!(saved.with_trim(payment).is_none());
                saved.enchant(ranks);
                assert_eq!(trimmed, saved);
                gear = trimmed;
            }
        }
        for material in [0, 12, 63] {
            let bogus = Stack {
                meta: MARK | (material << 43),
                ..Stack::one(306)
            };
            assert!(!bogus.valid_for_transfer());
            assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&bogus).unwrap()).is_err());
        }
        for id in [276, 403, 419, 703, 4256, 4321] {
            assert!(Stack::one(id).with_trim(Stack::one(264)).is_none());
            assert_eq!(worn_piece(id), (id, None));
        }
    }
}
