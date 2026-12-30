//! Keep prior payments reproducible while extending fresh Fields claims.
//! The key and heavy core rolls stay independent of the item pools.
use super::*;

mod gear;

fn stack(id: u16, meta: u64, min: u8, max: u8, seed: u64) -> Stack {
    Stack {
        id,
        meta,
        count: min + (mix(seed) % u64::from(max - min + 1)) as u8,
    }
}

pub(super) fn trial(seed: u64, ominous: bool, player: u64, potato_rewards: bool) -> Stack {
    if seed % 10 < if ominous { 3 } else { 5 } {
        return Stack::one(if ominous { 676 } else { 675 });
    }
    let roll = mix(seed ^ mix(player));
    consumable(roll, ominous, potato_rewards)
}

fn consumable(roll: u64, ominous: bool, potato_rewards: bool) -> Stack {
    use crate::orchard::BAKED_POTATO;

    // Keep the two potion tickets last in both versions of each pool.
    let total = if potato_rewards {
        10
    } else if ominous {
        7
    } else {
        8
    };
    let ticket = roll % total;
    if ticket == total - 2 {
        return stack(373, 8193, 1, 1, roll);
    }
    if ticket == total - 1 {
        return stack(373, if ominous { 8201 } else { 8194 }, 1, 1, roll);
    }
    match (ominous, ticket) {
        (true, 0..=2) => stack(364, 0, 1, 2, roll),
        (true, 3..=4) => stack(584, 0, 1, 2, roll),
        (true, _) => stack(BAKED_POTATO, 0, 2, 4, roll),
        (false, 0..=2) => stack(297, 0, 1, 3, roll),
        (false, 3..=5) => Stack::one(366),
        (false, _) => stack(BAKED_POTATO, 0, 1, 3, roll),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Table {
    Legacy,
    Apples,
    Fields,
    Designs,
}

impl Table {
    fn weighted(self) -> bool {
        matches!(self, Self::Fields | Self::Designs)
    }
}

fn common(roll: u64, ominous: bool, table: Table) -> Option<Stack> {
    let item = if ominous {
        match roll % 11 {
            0..=4 => stack(388, 0, 4, 10, roll),
            5..=7 => stack(581, 19, 4, 12, roll),
            8..=9 => stack(264, 0, 2, 3, roll),
            _ => Stack::one(677),
        }
    } else {
        match roll % 21 {
            0..=3 => stack(388, 0, 2, 4, roll),
            4..=7 => stack(262, 0, 2, 8, roll),
            8..=11 => stack(581, 26, 2, 8, roll),
            12..=14 => stack(265, 0, 1, 4, roll),
            15..=17 => stack(620, 0, 1, 2, roll),
            18..=19 => Stack::one(677),
            _ => stack(264, 0, 1, 2, roll),
        }
    };
    // The old weighted tables only applied the four omitted tickets
    // to food and bottles. Restore all four for fresh claims. The extra
    // regular ticket pays a larger bundle than the first three.
    if table.weighted() {
        let known = if ominous { 11 } else { 21 };
        let ticket = roll / known % (known + 4);
        if ticket >= known {
            if table == Table::Designs {
                let (min, max) = match (ominous, ticket - known) {
                    (true, _) => (8, 12),
                    (false, 3) => (4, 12),
                    _ => (1, 3),
                };
                return Some(stack(crate::life::wind::CHARGE, 0, min, max, roll));
            }
            if matches!(item.id, 620 | 677) {
                return None;
            }
        }
    }
    Some(item)
}

fn rare(seed: u64, ominous: bool, table: Table) -> Option<Stack> {
    let roll = mix(seed);
    if table == Table::Designs {
        return gear::rare(roll, ominous);
    }
    if ominous {
        let id = match roll % 13 {
            0..=4 => 144,
            5..=8 => 42,
            9..=11 => 322,
            _ => 57,
        };
        // The reduced rare pool gives apples 3/13 tickets instead of 3/29.
        if table != Table::Legacy && id == 322 && roll / 13 % 29 >= 13 {
            return None;
        }
        Some(Stack::one(id))
    } else if roll.is_multiple_of(2) {
        Some(stack(388, 0, 2, 4, seed))
    } else if !table.weighted() {
        Some(stack(584, 0, 1, 2, seed))
    } else {
        // Half the reduced pool gives carrots. Keep 4/23 of those hits
        // and split them evenly without reusing the selection parity.
        match roll / 2 % 23 {
            ticket @ 0..=3 => Some(Stack {
                id: 584,
                meta: 0,
                count: 1 + (ticket % 2) as u8,
            }),
            _ => None,
        }
    }
}

/// Roll the amplifier separately so a level never changes another reward.
pub(super) fn level_bottle(mut stack: Stack, seed: u64, index: usize, ominous: bool) -> Stack {
    if stack.id == 677 {
        let roll = mix(seed ^ 0x4f4d454e ^ index as u64);
        stack.meta = if ominous { 2 + roll % 3 } else { roll % 2 };
    }
    stack
}

// The unique pool opens on 12 of 48 regular or 30 of 40 ominous
// tickets. Keep the core (3) and apple (4 or 9) at their original offsets.
fn design(seed: u64, ominous: bool) -> Option<u16> {
    if ominous {
        match seed % 40 {
            12..=20 => Some(crate::trim::FLOW),
            21..=26 => Some(crate::stations::FLOW),
            27..=29 => Some(2272),
            _ => None,
        }
    } else {
        match seed % 48 {
            4..=6 => Some(crate::trim::BOLT),
            7..=8 => Some(crate::stations::GUSTER),
            9..=10 => Some(2277),
            11 => Some(531), // Trident
            _ => None,
        }
    }
}

/// The idle preview uses its own unversioned stream on the host and client.
pub(super) fn vault(seed: u64, ominous: bool) -> Vec<Stack> {
    payout(seed, ominous, Table::Legacy)
}

pub(super) fn payout(seed: u64, ominous: bool, table: Table) -> Vec<Stack> {
    let mut items = Vec::with_capacity(5);
    let first = mix(seed.wrapping_add(1));
    items.extend(if first.is_multiple_of(5) {
        common(mix(first), ominous, table)
    } else {
        rare(first, ominous, table)
    });
    for n in 0..=mix(seed.wrapping_add(2)) % 3 {
        items.extend(common(mix(seed.wrapping_add(3 + n)), ominous, table));
    }
    // No ordinary vault can issue a core. Preserve legacy omissions until
    // any saved opening has finished delivering every prize.
    if ominous && seed % 40 < 3 {
        items.push(Stack::one(4317));
    } else if table != Table::Legacy && ominous && seed % 40 < 12 {
        // Ominous unique pool: 3/4 chance, with 3/10 enchanted apple weight.
        items.push(Stack::one(701));
    } else if !ominous && seed % 48 < 4 {
        items.push(Stack::one(322));
    } else if table == Table::Designs
        && let Some(id) = design(seed, ominous)
    {
        items.push(Stack::one(id));
    }
    // Unsupported draws may leave no prize. Always pay a spent key
    // without rerolling food, bottles or unique rewards.
    if items.is_empty() {
        let (min, max) = if ominous { (4, 10) } else { (2, 4) };
        items.push(stack(388, 0, min, max, seed));
    }
    items
}

#[test]
fn common_food_tickets_keep_the_full_denominators() {
    for (ominous, known, total, honey, bottles) in [(false, 21, 25, 3, 2), (true, 11, 15, 0, 1)] {
        let mut counts = [0; 2];
        for roll in 0..known * total {
            let before = common(roll, ominous, Table::Legacy).unwrap();
            let after = common(roll, ominous, Table::Fields);
            if !matches!(before.id, 620 | 677) {
                assert_eq!(after, Some(before));
            } else if after.is_some() {
                assert_eq!(after, Some(before));
                counts[usize::from(before.id == 677)] += 1;
            }
        }
        assert_eq!(counts, [known * honey, known * bottles]);
    }
}

#[test]
fn vault_bottles_keep_the_reward_pool_level_range() {
    for (ominous, allowed) in [(false, 0..=1), (true, 2..=4)] {
        let mut found = std::collections::BTreeSet::new();
        for seed in 0..1024 {
            for (index, raw) in vault(seed, ominous).into_iter().enumerate() {
                let s = level_bottle(raw, seed, index, ominous);
                if s.id == 677 {
                    assert!(s.valid() && s.count == 1);
                    found.insert(s.omen_amplifier().unwrap());
                }
            }
        }
        assert_eq!(found, allowed.collect());
    }
}

#[test]
fn trial_consumables_keep_ten_tickets_and_vary_potato_counts() {
    use crate::orchard::BAKED_POTATO;
    for ominous in [false, true] {
        let ids = if ominous {
            [364, 364, 364, 584, 584, 660, 660, 660, 373, 373]
        } else {
            [297, 297, 297, 366, 366, 366, 660, 660, 373, 373]
        };
        let mut counts = std::collections::BTreeSet::new();
        for roll in 0..100 {
            let item = consumable(roll, ominous, true);
            assert!(item.valid());
            assert_eq!(item.id, ids[roll as usize % 10]);
            if item.id == BAKED_POTATO {
                counts.insert(item.count);
            }
        }
        let min = if ominous { 2 } else { 1 };
        assert_eq!(counts, (min..=min + 2).collect());
    }
}

#[test]
fn fresh_vaults_restore_all_four_wind_tickets_without_moving_food_rolls() {
    for (ominous, known, total) in [(false, 21, 25), (true, 11, 15)] {
        let mut small = 0;
        let mut large = 0;
        for roll in 0..known * total {
            let prior = common(roll, ominous, Table::Fields);
            let item = common(roll, ominous, Table::Designs).unwrap();
            assert!(item.valid());
            if item.id != 723 {
                assert_eq!(prior, Some(item));
            } else {
                assert!(prior.is_none_or(|s| !matches!(s.id, 620 | 677)));
                match (ominous, item.count) {
                    (false, 1..=3) => small += 1,
                    (false, 4..=12) | (true, 8..=12) => large += 1,
                    _ => panic!("unexpected charge quantity {item:?}"),
                }
            }
        }
        assert_eq!(small, if ominous { 0 } else { 3 * known });
        assert_eq!(large, if ominous { 4 * known } else { known });
    }
}
