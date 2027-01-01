//! Immutable selection codes are independent of presentation and filtering.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Category {
    Auto,
    Build,
    Nature,
    Colors,
    Devices,
    Gear,
    Food,
    Materials,
    Creatures,
}

/// Most items inherit their category from the equipment, food or placement
/// definition. Only exceptions and explicitly curated families need a row.
pub fn category(stack: crate::Stack) -> Category {
    use Category::*;
    match crate::item(stack.id).map(|def| def.category) {
        Some(Colors) if stack.matches(crate::life::BONE_MEAL) => Materials,
        Some(Auto) if crate::life::consumable(stack.id) => Food,
        Some(Auto) if crate::placement::is_block_id(stack.id) => Build,
        Some(Auto) | None => Materials,
        Some(category) => category,
    }
}

pub fn stack(index: usize) -> Option<crate::Stack> {
    let &(id, meta) = PALETTE.get(index)?;
    // Reserved menu positions have no selectable stack.
    if rustcraft_voxel::Block::is_legacy_item(id) || rustcraft_voxel::Block::is_operator_item(id) {
        return None;
    }
    let mut stack = resolve(id, meta);
    stack.count = crate::item(id)?.limit;
    Some(stack)
}

/// Every named item variant, including those outside the Creative palette.
pub fn variants() -> impl Iterator<Item = crate::Stack> {
    VARIANTS.iter().map(|&(_, (id, meta))| resolve(id, meta))
}

/// A menu variant is only sixteen bits. Expand its reserved tokens before
/// validation, placement, inventory insertion or transmission as a stack.
pub(crate) fn resolve(id: u16, meta: u16) -> crate::Stack {
    if (id, meta) == (4257, 1) {
        crate::Stack::ominous_banner()
    } else {
        crate::Stack {
            id,
            meta: meta.into(),
            count: 1,
        }
    }
}

/// Resolve a stable palette key to its public slot and complete stack.
/// Reserved entries and nonselectable variants have no selection.
pub fn selection(key: &str) -> Option<(u16, crate::Stack)> {
    let slot = KEYS.iter().position(|&name| name == key)?;
    Some((slot as u16, stack(slot)?))
}

/// Match the display name, key or numeric ID, keeping the original palette index.
pub fn search(query: &str) -> impl Iterator<Item = (u16, crate::Stack, String)> {
    let query = query.trim().to_lowercase();
    let exact = selection(&query).map(|(slot, _)| usize::from(slot));
    (0..PALETTE.len()).filter_map(move |i| {
        let stack = stack(i)?;
        let label = crate::labels::variant_name(stack);
        (label.to_lowercase().contains(&query) || exact == Some(i) || stack.id.to_string() == query)
            .then_some((i as u16, stack, label))
    })
}

/// The stable key of a selectable stack, independent of its displayed name.
pub fn key(index: usize) -> Option<&'static str> {
    stack(index)?;
    KEYS.get(index).copied()
}

/// Public selectors can appear in display hands and bundle previews. Spawn
/// eggs use their species code even when only commands can issue the egg.
pub(crate) fn valid_icon(id: u16, variant: u16) -> bool {
    if id == 383 {
        crate::eggs::valid(variant.into())
    } else {
        variant == 0 || variant_key(id, variant.into()).is_some()
    }
}

/// Reduce a visible item to its public selector. Contents, wear, ownership
/// and unregistered private component values stay on the host.
pub(crate) fn icon(item: crate::Stack) -> (u16, u16) {
    let item = item.public_cargo();
    if item.id == 383 {
        return (item.id, u16::try_from(item.meta).expect("validated egg ID"));
    }
    let variants = VARIANTS;
    item.variant_key()
        .and_then(|key| {
            variants
                .binary_search_by_key(&key.as_str(), |&(name, _)| name)
                .ok()
        })
        .map_or((item.id, 0), |index| variants[index].1)
}

include!(concat!(env!("OUT_DIR"), "/creative.rs"));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Stack, labels, stonecutting};
    use std::collections::BTreeMap;

    #[test]
    fn bone_meal_keeps_its_slot_and_white_dye_has_its_own_stack() {
        for (slot, key, label, expected) in [
            (264, "bone_meal", "Bone Meal", crate::life::BONE_MEAL),
            (1671, "white_dye", "White Dye", Stack::dye(15).unwrap()),
        ] {
            for term in [key, label] {
                let (index, stack, name) = search(term).next().unwrap();
                assert_eq!((index, name.as_str()), (slot, label));
                assert_eq!(
                    stack,
                    Stack {
                        count: 64,
                        ..expected
                    }
                );
            }
        }
        assert_eq!(crate::life::BONE_MEAL.dye_color(), None);
        for color in 0..16 {
            assert_eq!(Stack::dye(color).unwrap().dye_color(), Some(color));
        }
        assert_eq!(Stack::dye(16), None);
    }

    #[test]
    fn charcoal_has_its_own_selection_and_keeps_the_smelting_variant() {
        let coal = stack(120).unwrap();
        assert_eq!((key(120), coal.id, coal.meta), (Some("coal"), 263, 0));
        let mut found = search("charcoal");
        let (slot, charcoal, name) = found.next().unwrap();
        assert!(found.next().is_none());
        assert_eq!(name, "Charcoal");
        assert_eq!(key(usize::from(slot)), Some("charcoal"));
        assert_eq!((charcoal.id, charcoal.meta, charcoal.count), (263, 1, 64));
        assert_eq!(charcoal.fuel_ticks(), 1600);
        assert!(!charcoal.matches(coal));
        let smelted = crate::Furnace::result_for(Stack::one(17)).unwrap();
        assert!(smelted.matches(charcoal));
        let mut grid = crate::CraftGrid {
            slots: [Some(charcoal); 9],
        };
        assert!(grid.result(true).is_none());
        grid.slots.fill(Some(coal));
        assert_eq!(grid.result(true), Some(Stack::one(4096)));
    }

    #[test]
    fn slices_are_distinct_from_melons() {
        let (slot, slice, name) = search("melon slice")
            .find(|(_, s, _)| s.id == 360)
            .expect("the edible part has its own name");
        assert_eq!(key(slot.into()), Some("melon_slice"));
        assert_eq!(name, "Melon Slice");
        assert_ne!(labels::name(Some(Stack::one(103))), name);
        assert!(crate::life::consumable_stack(slice));
        assert!(!crate::life::consumable(103));
    }

    #[test]
    fn palette_and_menu_use_the_exact_declared_stacks_and_order() {
        let mut by_key = BTreeMap::new();
        let mut index = 0;
        for row in include_str!("../variants.csv").lines().skip(1) {
            let [slot, id, meta, symbol, label]: [&str; 5] =
                row.split(',').collect::<Vec<_>>().try_into().unwrap();
            let one = if symbol == "ominous_banner" {
                assert_eq!((id, meta), ("4257", "1"));
                Stack::ominous_banner()
            } else {
                Stack {
                    id: id.parse().unwrap(),
                    meta: meta.parse().unwrap(),
                    count: 1,
                }
            };
            assert!(one.valid(), "{symbol}");
            if slot.is_empty() {
                assert!(!PALETTE.contains(&(one.id, one.meta as u16)));
            } else {
                if rustcraft_voxel::Block::is_legacy_item(one.id) {
                    assert_eq!(slot.parse::<usize>().unwrap(), index);
                    assert!(stack(index).is_none() && key(index).is_none());
                    index += 1;
                    continue;
                }
                let value = stack(index).unwrap();
                assert!(value.valid(), "{symbol}");
                assert_eq!(slot.parse::<usize>().unwrap(), index);
                assert_eq!(Stack { count: 1, ..value }, one);
                assert_eq!(key(index), Some(symbol));
                assert_eq!(selection(symbol), Some((index as u16, value)));
                index += 1;
            }
            if !label.is_empty() {
                assert_eq!(labels::name(Some(one)), label, "{symbol}");
            }
            assert!(by_key.insert(symbol, one).is_none());
        }
        assert_eq!(index, PALETTE.len());
        assert_eq!(key(PALETTE.len()), None);
        let mut rows = BTreeMap::<_, Vec<_>>::new();
        for row in include_str!("../stonecutting.csv").lines().skip(1) {
            let [from, to, count]: [&str; 3] =
                row.split(',').collect::<Vec<_>>().try_into().unwrap();
            let output = Stack {
                count: count.parse().unwrap(),
                ..by_key[to]
            };
            assert!(output.valid());
            rows.entry(from).or_default().push(output);
        }
        for (name, input) in by_key {
            let expected = rows.remove(name).unwrap_or_default();
            assert_eq!(
                stonecutting::choices(input).collect::<Vec<_>>(),
                expected,
                "{name}"
            );
        }
        assert!(rows.is_empty());
        let mut results = search("cobbled_deepslate_slab");
        assert_eq!(results.next().unwrap().1.id, 169);
        assert!(results.next().is_none());
    }
}
