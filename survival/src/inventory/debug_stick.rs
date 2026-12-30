//! A stick carries three recent selections. Moving a stick transfers
//! the property choices, never the permission to use it.
use super::Stack;
use rustcraft_voxel::Block;
use std::{collections::BTreeMap, sync::OnceLock};

const WIDTH: u32 = 21;
const FIELD: u64 = (1 << WIDTH) - 1;
const DEPTH: u32 = 3;

fn fields(data: u64) -> impl Iterator<Item = u64> {
    (0..DEPTH).map(move |i| (data >> (i * WIDTH)) & FIELD)
}

fn material(block: Block) -> u64 {
    let (id, variant) = block.debug_material();
    (u64::from(id) << 8) | (u64::from(variant) << 3)
}

// Submerged and dry states may expose different choices. Check against
// all actual poses, including world-only forms without a portable stack.
fn allowed_fields(key: u64) -> u8 {
    static LIMITS: OnceLock<BTreeMap<u64, u8>> = OnceLock::new();
    let table = LIMITS.get_or_init(|| {
        let mut limits = BTreeMap::new();
        for &block in Block::ALL {
            let count = block.property_edits(false).len();
            if count > 0 {
                let current = limits.entry(material(block)).or_insert(0);
                *current = (*current).max(count as u8);
            }
        }
        limits
    });
    table.get(&key).copied().unwrap_or(0)
}

/// Each 21-bit word holds a 13-bit launch ID, five variant bits and a
/// three-bit property index. Blank words terminate the list.
pub(super) fn valid(data: u64) -> bool {
    if data >> (WIDTH * DEPTH) != 0 {
        return false;
    }
    let mut prev = [0; DEPTH as usize];
    for (i, word) in fields(data).enumerate() {
        if word == 0 {
            return data >> (i as u32 * WIDTH) == 0;
        }
        let key = word & !7;
        if prev[..i].contains(&key) || allowed_fields(key) <= (word & 7) as u8 {
            return false;
        }
        prev[i] = key;
    }
    true
}

fn remember(data: u64, key: u64, index: u8) -> u64 {
    let mut next = key | u64::from(index);
    for (slot, word) in fields(data).filter(|n| n & !7 != key).take(2).enumerate() {
        next |= word << (WIDTH * (slot as u32 + 1));
    }
    next
}

impl Stack {
    pub(crate) fn debug_selection(self, block: Block) -> Option<usize> {
        let key = material(block);
        fields(self.meta)
            .find(|n| n & !7 == key)
            .map(|n| (n & 7) as usize)
    }

    pub(crate) fn with_debug_selection(self, block: Block, index: u8) -> Option<Self> {
        if self.id != 837 || index >= 8 {
            return None;
        }
        Stack::checked(self.id, remember(self.meta, material(block), index), 1)
    }
}

#[test]
fn debug_stick_accepts_each_reachable_selection_and_rejects_bad_encoding() {
    for &b in Block::ALL {
        let edits = b.property_edits(false);
        if edits.is_empty() {
            continue;
        }
        let (id, variant) = b.debug_material();
        assert!(id < 8192 && variant < 32 && edits.len() <= 8, "{b:?}");
        let key = material(b);
        for i in 0..edits.len() {
            let data = remember(0, key, i as u8);
            assert!(valid(data), "{b:?} {i} {data:x}");
        }
    }
    let first = material(Block::Log);
    let second = material(Block::SnowLayer);
    let third = material(Block::Cake);
    let fourth = material(Block::EndPortalFrame);
    let mut data = 0;
    for key in [first, second, third, second, fourth] {
        data = remember(data, key, 0);
        assert!(valid(data));
    }
    assert_eq!(fields(data).collect::<Vec<_>>(), [fourth, second, third]);
    for invalid in [
        1,
        first | 7,
        1 << 63,
        first << WIDTH,
        first | (first << WIDTH),
        first | (second << (2 * WIDTH)),
        u64::MAX,
    ] {
        assert!(!valid(invalid), "{invalid:x}");
        assert!(Stack::checked(837, invalid, 1).is_none());
    }
}
