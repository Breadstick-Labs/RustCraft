//! Smithing consumes one pattern and one pigment. Preserve the original
//! Tide material numbers in equipment saves and multiplayer appearances.
use crate::{Stack, equipment};

pub const TIDE: u16 = 729;
pub(crate) const BOLT: u16 = 744;
pub(crate) const COAST: u16 = 745;
pub(crate) const DUNE: u16 = 746;
pub(crate) const EYE: u16 = 747;
pub(crate) const FLOW: u16 = 748;
pub(crate) const HOST: u16 = 749;
pub(crate) const RAISER: u16 = 750;
pub(crate) const RIB: u16 = 751;
pub(crate) const SENTRY: u16 = 752;
pub(crate) const SHAPER: u16 = 753;
pub(crate) const SILENCE: u16 = 754;
pub(crate) const SNOUT: u16 = 755;
pub(crate) const SPIRE: u16 = 756;
pub(crate) const VEX: u16 = 757;
pub(crate) const WARD: u16 = 758;
pub(crate) const WAYFINDER: u16 = 759;
pub(crate) const WILD: u16 = 760;

// Append only. Index zero keeps the Tide metadata and appearance untouched.
pub const TEMPLATES: [u16; 18] = [
    TIDE, BOLT, COAST, DUNE, EYE, FLOW, HOST, RAISER, RIB, SENTRY, SHAPER, SILENCE, SNOUT, SPIRE,
    VEX, WARD, WAYFINDER, WILD,
];

pub fn is_template(id: u16) -> bool {
    TEMPLATES.contains(&id)
}

pub fn pattern(id: u16) -> Option<&'static str> {
    is_template(id).then_some(())?;
    crate::item(id)?
        .name
        .strip_suffix(" Armor Trim Smithing Template")
}

// Dense codes for the extended peer word only. Head blocks use plain IDs.
const PIECES: [u16; 29] = [
    298,
    299,
    300,
    301,
    302,
    303,
    304,
    305,
    306,
    307,
    308,
    309,
    310,
    311,
    312,
    313,
    314,
    315,
    316,
    317,
    crate::alchemy::SHELL,
    668,
    669,
    670,
    671,
    725,
    726,
    727,
    728,
];
const _: () = assert!(PIECES.len() <= 32 && TEMPLATES.len() <= 32 && MATERIALS.len() <= 15);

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
pub struct Trim {
    pattern: u8,
    material: u8,
}

impl Trim {
    pub(crate) fn materials() -> impl Iterator<Item = Stack> {
        MATERIALS
            .iter()
            .map(|&(id, meta, _, _)| Stack { id, meta, count: 1 })
    }

    pub(crate) fn material(self) -> Stack {
        let (id, meta, _, _) = MATERIALS[usize::from(self.material - 1)];
        Stack { id, meta, count: 1 }
    }

    pub(crate) fn ingredient(stack: Stack) -> Option<u8> {
        // Lapis used to share the blue-dye stack. Both payments produce
        // the exact same historical material number on gear and peers.
        let key = match (stack.id, stack.meta) {
            (775, 0) => (351, 4),
            key => key,
        };
        Self::materials()
            .position(|item| (item.id, item.meta) == key)
            .map(|i| i as u8 + 1)
    }

    fn checked(pattern: u8, material: u8) -> Option<Self> {
        (usize::from(pattern) < TEMPLATES.len() && (1..=MATERIALS.len() as u8).contains(&material))
            .then_some(Self { pattern, material })
    }

    pub fn template(self) -> u16 {
        TEMPLATES[usize::from(self.pattern)]
    }

    pub fn pattern(self) -> &'static str {
        pattern(self.template()).expect("trim template")
    }

    pub fn name(self) -> &'static str {
        MATERIALS[usize::from(self.material - 1)].2
    }

    pub fn color(self) -> u32 {
        MATERIALS[usize::from(self.material - 1)].3
    }
}

// Parallel to the prior-work field (34..40), reserve impossible Bane VII
// followed by material (43..47) and pattern (47..52) in ranks unused by armor.
// No changes to the wear, boot, prior work or Unbreaking fields.
const MARK: u64 = 7 << 40;
const MASK: u64 = 0xfff << 40;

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
        let bits = self.trim_bits();
        Trim::checked((bits >> 47) as u8, ((bits >> 43) & 15) as u8)
    }

    pub(crate) fn with_trim(mut self, template: u16, addition: Stack) -> Option<Self> {
        let trim = Trim {
            pattern: TEMPLATES.iter().position(|&id| id == template)? as u8,
            material: Trim::ingredient(addition)?,
        };
        if !self.trimmable() || self.trim() == Some(trim) {
            return None;
        }
        self.meta = (self.meta & !MASK)
            | MARK
            | (u64::from(trim.material) << 43)
            | (u64::from(trim.pattern) << 47);
        Some(self)
    }

    // The original Tide format is 10 | material:4 | item:10. For other
    // patterns use 11 | pattern:5 | material:4 | piece:5.
    pub fn worn_appearance(self) -> u16 {
        if let Some(color) = self.leather_tint() {
            let style = self.trim().map_or(0, |t| {
                u16::from(t.pattern) * MATERIALS.len() as u16 + u16::from(t.material)
            });
            let nearest = (0u8..16)
                .min_by_key(|&i| {
                    let pigment = crate::crafting::horse_dye::pigment(i);
                    u32::from(pigment[0].abs_diff(color[0])).pow(2)
                        + u32::from(pigment[1].abs_diff(color[1])).pow(2)
                        + u32::from(pigment[2].abs_diff(color[2])).pow(2)
                })
                .expect("dye palette");
            return DYED | style << 6 | u16::from(nearest) << 2 | (self.id - 298);
        }
        let Some(trim) = self.trim() else {
            return self.id;
        };
        if trim.pattern == 0 {
            return 0x8000 | (u16::from(trim.material) << 10) | self.id;
        }
        let piece = PIECES
            .iter()
            .position(|&id| id == self.id)
            .expect("armor piece");
        0xc000 | (u16::from(trim.pattern) << 9) | (u16::from(trim.material) << 5) | piece as u16
    }
}

// 01 | style:8 | nearest dye:4 | leather piece:2. The 16-bit peer
// and creature words cannot carry the original RGB. The item still does.
const DYED: u16 = 0x4000;
const STYLES: u16 = (TEMPLATES.len() * MATERIALS.len() + 1) as u16;
const _: () = assert!(STYLES <= 256);

pub fn worn_dye(appearance: u16) -> Option<[u8; 3]> {
    (appearance & 0xc000 == DYED && ((appearance >> 6) & 255) < STYLES)
        .then(|| crate::crafting::horse_dye::pigment(((appearance >> 2) & 15) as u8))
}

pub fn worn_piece(appearance: u16) -> (u16, Option<Trim>) {
    if worn_dye(appearance).is_some() {
        let piece = 298 + (appearance & 3);
        let style = ((appearance >> 6) & 255) as u8;
        let count = MATERIALS.len() as u8;
        return (
            piece,
            style
                .checked_sub(1)
                .and_then(|n| Trim::checked(n / count, n % count + 1)),
        );
    }
    if appearance & 0xc000 == 0x8000 {
        let id = appearance & 0x3ff;
        if let Some(trim) = Trim::checked(0, ((appearance >> 10) & 15) as u8)
            && Stack::one(id).trimmable()
        {
            return (id, Some(trim));
        }
    } else if appearance & 0xc000 == 0xc000 {
        let pattern = ((appearance >> 9) & 31) as u8;
        if pattern != 0
            && let Some(trim) = Trim::checked(pattern, ((appearance >> 5) & 15) as u8)
            && let Some(&id) = PIECES.get(usize::from(appearance & 31))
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
        let trim = base.with_trim(TIDE, Stack::one(388)).unwrap();
        let other = base.with_trim(TIDE, Stack::one(266)).unwrap();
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
                let trimmed = gear.with_trim(TIDE, payment).unwrap();
                let mut saved: Stack =
                    serde_json::from_slice(&serde_json::to_vec(&trimmed).unwrap()).unwrap();
                assert_eq!(trimmed, saved);
                let style = trimmed.trim().unwrap();
                assert_eq!((style.name(), style.color()), (name, color));
                assert_eq!(worn_piece(trimmed.worn_appearance()), (id, Some(style)));
                assert_eq!(saved.spells(), ranks);
                assert_eq!(saved.damage(), 9);
                assert_eq!(saved.work_tag(), gear.work_tag());
                assert!(saved.with_trim(TIDE, payment).is_none());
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
            assert!(Stack::one(id).with_trim(TIDE, Stack::one(264)).is_none());
            assert_eq!(worn_piece(id), (id, None));
        }
    }
    #[test]
    fn every_template_duplicates_with_its_own_material_and_seven_diamonds() {
        use crate::{CraftGrid, Inventory, creative, labels::tooltip};
        let bases = [
            (4111, 0),
            (219, 0),
            (4, 0),
            (24, 0),
            (121, 0),
            (591, 0),
            (172, 0),
            (172, 0),
            (87, 0),
            (4, 0),
            (172, 0),
            (167, 1),
            (174, 3),
            (4148, 0),
            (4, 0),
            (167, 1),
            (172, 0),
            (48, 0),
        ];
        let mut labels = std::collections::BTreeSet::new();
        for (template, (id, meta)) in TEMPLATES.into_iter().zip(bases) {
            let mut grid = CraftGrid {
                slots: [Some(Stack::one(264)); 9],
            };
            grid.slots[1] = Some(Stack::one(template));
            assert!(grid.result(true).is_none());
            grid.slots[4] = Some(Stack { id, meta, count: 1 });
            assert!(grid.result(false).is_none());
            let minted = grid.collect(true, &mut Inventory::default()).unwrap();
            assert_eq!(
                minted,
                Stack {
                    count: 2,
                    ..Stack::one(template)
                }
            );
            assert_eq!(grid.slots, [None; 9]);
            let pattern = pattern(template).unwrap();
            assert!(labels.insert(pattern));
            let def = crate::item(template).unwrap();
            let (_, selection, label) = creative::search(def.key.as_str()).next().unwrap();
            assert_eq!(
                selection,
                Stack {
                    count: 64,
                    ..minted
                }
            );
            assert_eq!(label, def.name);
            let tooltip = tooltip::describe(minted, Default::default()).plain();
            assert!(tooltip.starts_with(&format!("{pattern} Armor Trim\nSmithing Template")));
        }
        assert_eq!(labels.len(), 18);
    }

    #[test]
    fn bolt_accepts_fresh_copper_with_or_without_wax_but_no_oxidation() {
        use crate::{CraftGrid, Inventory, recipe_by_key};
        let center = recipe_by_key("TRIM001").unwrap().example(4);
        for meta in 0..8 {
            let copper = Stack {
                id: 219,
                meta,
                count: 2,
            };
            let mut grid = CraftGrid {
                slots: [Some(Stack::one(264)); 9],
            };
            grid.slots[1] = Some(Stack::one(BOLT));
            grid.slots[4] = Some(copper);
            let before = grid.slots;
            let fresh = matches!(meta, 0 | 4);
            assert_eq!(center.accepts(copper), fresh);
            let output = grid.collect(true, &mut Inventory::default());
            if fresh {
                assert_eq!(output, Stack::checked(BOLT, 0, 2));
                assert_eq!(grid.slots[4], Some(Stack { count: 1, ..copper }));
                assert_eq!(grid.slots.iter().flatten().count(), 1);
            } else {
                assert!(output.is_none());
                assert_eq!(grid.slots, before);
            }
        }
    }

    #[test]
    fn saved_and_worn_trim_codes_agree_for_every_piece_material_and_pattern() {
        use crate::labels::tooltip;
        let mut words = std::collections::BTreeSet::new();
        for id in PIECES {
            let mut gear = Stack::one(id);
            gear.set_damage(17);
            gear.record_work(2);
            let mut ranks = gear.spells();
            ranks.add(0, 3);
            ranks.add(34, 3);
            if gear.armor_slot() == Some(3) {
                ranks.add(FROST_WALKER, 2);
                ranks.add(SOUL_SPEED, 3);
            }
            gear.enchant(ranks);
            let mut tags = std::collections::BTreeSet::new();
            for template in TEMPLATES {
                for material in Trim::materials() {
                    let result = gear.with_trim(template, material).unwrap();
                    assert!(result.valid_for_transfer());
                    let saved: Stack =
                        serde_json::from_slice(&serde_json::to_vec(&result).unwrap()).unwrap();
                    let trim = saved.trim().unwrap();
                    assert_eq!((trim.template(), trim.material()), (template, material));
                    assert_eq!(saved.with_trim(template, material), None);
                    assert!(tags.insert(saved.meta));
                    let word = saved.worn_appearance();
                    assert!(words.insert(word));
                    assert_eq!(worn_piece(word), (id, Some(trim)));
                    assert_eq!(
                        (saved.spells(), saved.damage(), saved.previous_work()),
                        (ranks, 17, 3)
                    );
                    if id == 310 {
                        let tooltip = tooltip::describe(saved, Default::default()).plain();
                        assert!(tooltip.contains(&format!(
                            " {} Armor Trim\n {} Material",
                            trim.pattern(),
                            trim.name()
                        )));
                    }
                }
            }
            assert_eq!(tags.len(), 198);
        }
        assert_eq!(words.len(), 5742);
        for id in 298..=301 {
            for base in
                std::iter::once(Stack::one(id)).chain(TEMPLATES.into_iter().flat_map(|template| {
                    Trim::materials()
                        .map(move |material| Stack::one(id).with_trim(template, material).unwrap())
                }))
            {
                for i in 0..16 {
                    let dye = crate::crafting::horse_dye::pigment(i);
                    let item = base.with_armor_tint(dye).unwrap();
                    let word = item.worn_appearance();
                    assert_eq!(worn_dye(word), Some(dye));
                    assert_eq!(worn_piece(word), (id, base.trim()));
                    if base.trim().is_some() {
                        assert!(words.insert(word));
                    }
                }
            }
        }
        assert_eq!(words.len(), 5742 + 4 * 198 * 16);
        for word in 0..=u16::MAX {
            assert_eq!(worn_dye(word).is_some(), (0x4000..0x71c0).contains(&word));
            assert_eq!(
                worn_piece(word).1.is_some(),
                words.contains(&word),
                "{word:#06x}"
            );
        }
        for code in [0, 12, 15, 16, (18 << 4) | 1, (31 << 4) | 11] {
            assert_eq!(Stack::checked(310, MARK | (code << 43), 1), None);
        }
        assert_eq!(Stack::one(310).with_trim(662, Stack::one(264)), None);
    }
}
