//! A knowledge book names one or two recipes. The two 26-bit addresses
//! fit in an exact integer across native, browser and saved worlds. They are
//! derived from permanent recipe keys, never positions in the crafting list.
use crate::{RECIPES, RecipeKey, Stack};
use std::{collections::BTreeMap, sync::LazyLock};

const BITS: u32 = 26;
const MASK: u64 = (1 << BITS) - 1;

impl RecipeKey {
    pub(crate) fn lesson(self) -> u32 {
        self.as_str().bytes().fold(0u32, |key, b| {
            key.wrapping_mul(131).wrapping_add(u32::from(b))
        }) & MASK as u32
    }
}

static LESSONS: LazyLock<BTreeMap<u32, RecipeKey>> = LazyLock::new(|| {
    let mut index = BTreeMap::new();
    for recipe in RECIPES {
        let code = recipe.key.lesson();
        assert!(
            code != 0 && index.insert(code, recipe.key).is_none(),
            "ambiguous knowledge book key"
        );
    }
    index
});

impl Stack {
    pub fn knowledge_book(names: &str) -> Option<Self> {
        let mut meta = 0;
        for (i, name) in names.split('+').enumerate() {
            if i > 1 {
                return None;
            }
            let key = crate::recipe_by_key(name)?.key;
            meta |= u64::from(key.lesson()) << (BITS as usize * i);
        }
        Self::checked(846, meta, 1)
    }

    pub fn lessons(self) -> Option<[Option<RecipeKey>; 2]> {
        if self.id != 846 || self.count != 1 || self.meta >> (BITS * 2) != 0 {
            return None;
        }
        if self.meta == 0 {
            return Some([None, None]);
        }
        let first = *LESSONS.get(&((self.meta & MASK) as u32))?;
        let second = (self.meta >> BITS) as u32;
        if second == first.lesson() {
            return None;
        }
        let other = if second == 0 {
            None
        } else {
            Some(*LESSONS.get(&second)?)
        };
        Some([Some(first), other])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lessons_survive_catalog_insertion_and_reject_unknown_or_duplicate_keys() {
        assert_eq!(LESSONS.len(), RECIPES.len());
        for recipe in RECIPES {
            let s = Stack::knowledge_book(recipe.key.as_str()).unwrap();
            assert_eq!(s.lessons(), Some([Some(recipe.key), None]));
            assert!(s.valid() && s.grantable());
        }
        assert_eq!(Stack::knowledge_book("SPYGLASS").unwrap().meta, 56229100);
        for invalid in [
            "",
            "c043",
            "C043+",
            "C043+C043",
            "C043+M003+M004",
            "M003+unknown",
        ] {
            assert!(Stack::knowledge_book(invalid).is_none());
        }
        assert!(Stack::checked(846, 1 << 52, 1).is_none());
        assert!(Stack::checked(846, 56229100 << BITS, 1).is_none());
        let s = Stack::knowledge_book("C043+SPYGLASS").unwrap();
        let saved = serde_json::to_vec(&s).unwrap();
        assert_eq!(serde_json::from_slice::<Stack>(&saved).unwrap(), s);
    }
}
