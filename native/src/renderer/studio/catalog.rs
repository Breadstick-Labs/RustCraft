//! Enumerate stacks by their game identity. Wear, counts and enchantments
//! change slot overlays, not the underlying model.
use rustcraft_survival::{
    ITEMS, RECIPES, SMELTING, Stack, alchemy, creative, item, labels, placement,
};
use rustcraft_voxel::Block;
use std::collections::BTreeSet;

#[derive(Clone)]
pub(super) struct Entry {
    pub stack: Stack,
    pub key: String,
    pub name: String,
    pub creative: bool,
    pub block: Option<Block>,
    search: String,
}

impl Entry {
    pub fn matches(&self, query: &str) -> bool {
        if query.starts_with('#') {
            state_query(query).is_some_and(|state| {
                self.stack.id == state.launch_id() && self.stack.meta == u64::from(state.variant())
            })
        } else if query.contains(':') {
            self.key == query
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

pub(super) fn state_query(query: &str) -> Option<Block> {
    Block::from_state_id(query.strip_prefix('#')?.parse().ok()?)
}

pub(super) fn items() -> Vec<Entry> {
    let palette: BTreeSet<_> = creative::PALETTE
        .iter()
        .map(|&(id, m)| (id, u64::from(m)))
        .collect();
    let mut keys = palette.clone();
    keys.extend(ITEMS.iter().map(|it| (it.id, 0)));
    keys.extend(
        Block::ALL
            .iter()
            .filter(|b| **b != Block::Air)
            .map(|b| (b.launch_id(), u64::from(b.variant()))),
    );
    keys.extend(RECIPES.iter().map(|r| (r.output.id, r.output.meta)));
    keys.extend(SMELTING.iter().map(|(_, s)| (s.id, s.meta)));
    // Walk the actual stand transitions, including base, extended, strong
    // and splash bottles. The creative palette omits brewing results.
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
        .map(|(id, meta)| {
            let stack = Stack { id, meta, count: 1 };
            let def = item(id).expect("unregistered content");
            // Vehicles and framed art use actor models. Planting, pouring and
            // signing bypass the standard placement table.
            let block = placement::block(stack).or(match id {
                295 => Some(Block::Wheat0),
                323 => Some(Block::StandingSign),
                326 => Some(Block::Water),
                327 => Some(Block::Lava),
                361 => Some(Block::PumpkinStem),
                362 => Some(Block::MelonStem),
                372 => Some(Block::NetherWart),
                _ => None,
            });
            let key = format!("{id}:{meta}");
            let name = labels::name(Some(stack));
            let search = format!(
                "{name} {} {}",
                def.name,
                block.map_or(String::new(), |b| format!("{b:?}"))
            )
            .to_lowercase();
            Entry {
                stack,
                key,
                name,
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
    fn catalog_covers_definitions_variants_and_brewing_once() {
        let entries = items();
        let keys: BTreeSet<_> = entries.iter().map(|e| (e.stack.id, e.stack.meta)).collect();
        assert_eq!(entries.len(), keys.len());
        for def in ITEMS {
            assert!(keys.contains(&(def.id, 0)));
        }
        for &(id, meta) in creative::PALETTE {
            assert!(keys.contains(&(id, u64::from(meta))));
        }
        for b in &Block::ALL[1..] {
            assert!(keys.contains(&(b.launch_id(), u64::from(b.variant()))));
        }
        for meta in 0..=u16::MAX {
            if alchemy::dose(meta).is_some() {
                assert!(keys.contains(&(373, meta.into())), "missing {meta}");
            }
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
        assert_eq!(entries.iter().filter(|e| e.matches("wool blue")).count(), 2);
    }
}
