//! Selectable stacks in the Creative inventory, in display order.
pub fn stack(index: usize) -> Option<crate::Stack> {
    let &(id, meta) = PALETTE.get(index)?;
    // Reserve old wire indices. Removing rows would turn earlier clients'
    // subsequent selections into different items.
    if rustcraft_voxel::Block::is_legacy_item(id) || rustcraft_voxel::Block::is_operator_item(id) {
        return None;
    }
    // A menu variant is only sixteen bits. Expand this reserved token
    // before validation, inventory insertion or transmission as a Stack.
    let mut stack = if (id, meta) == (4257, 1) {
        crate::Stack::ominous_banner()
    } else {
        crate::Stack {
            meta: meta.into(),
            ..crate::Stack::one(id)
        }
    };
    stack.count = crate::item(id)?.limit;
    Some(stack)
}

/// Match the display name, key or numeric ID, keeping the original palette index.
pub fn search(query: &str) -> impl Iterator<Item = (u16, crate::Stack, String)> {
    let query = query.trim().to_lowercase();
    (0..PALETTE.len()).filter_map(move |i| {
        let stack = stack(i)?;
        let label = crate::labels::variant_name(stack);
        (label.to_lowercase().contains(&query) || KEYS[i] == query || stack.id.to_string() == query)
            .then_some((i as u16, stack, label))
    })
}

/// The stable key of a selectable stack, independent of its displayed name.
pub fn key(index: usize) -> Option<&'static str> {
    stack(index)?;
    KEYS.get(index).copied()
}

include!(concat!(env!("OUT_DIR"), "/creative.rs"));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Stack, labels, stonecutting};
    use std::collections::BTreeMap;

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
                    assert!(crate::ItemSet::Current.palette(index).is_none());
                    index += 1;
                    continue;
                }
                let value = stack(index).unwrap();
                assert!(value.valid(), "{symbol}");
                assert_eq!(slot.parse::<usize>().unwrap(), index);
                assert_eq!(Stack { count: 1, ..value }, one);
                assert_eq!(key(index), Some(symbol));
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
