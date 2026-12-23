//! Supported chamber rewards. Missing item families are excluded from the
//! common and rare pools. Preserve the independent key and heavy core rolls.
use super::*;

fn stack(id: u16, meta: u64, min: u8, max: u8, seed: u64) -> Stack {
    Stack {
        id,
        meta,
        count: min + (mix(seed) % u64::from(max - min + 1)) as u8,
    }
}

pub(super) fn trial(seed: u64, ominous: bool, player: u64) -> Stack {
    if seed % 10 < if ominous { 3 } else { 5 } {
        return Stack::one(if ominous { 676 } else { 675 });
    }
    let roll = mix(seed ^ mix(player));
    if ominous {
        match roll % 7 {
            0..=2 => stack(364, 0, 1, 2, roll),
            3..=4 => stack(584, 0, 1, 2, roll),
            5 => stack(373, 8193, 1, 1, roll),
            _ => stack(373, 8201, 1, 1, roll),
        }
    } else {
        match roll % 8 {
            0..=2 => stack(297, 0, 1, 3, roll),
            3..=5 => Stack::one(366),
            6 => stack(373, 8193, 1, 1, roll),
            _ => stack(373, 8194, 1, 1, roll),
        }
    }
}

fn common(roll: u64, ominous: bool) -> Stack {
    if ominous {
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
    }
}

pub(super) fn vault(seed: u64, ominous: bool) -> Vec<Stack> {
    let mut items = Vec::with_capacity(5);
    let rare = mix(seed.wrapping_add(1));
    items.push(if rare.is_multiple_of(5) {
        common(mix(rare), ominous)
    } else if ominous {
        Stack::one(match mix(rare) % 13 {
            0..=4 => 144,
            5..=8 => 42,
            9..=11 => 322,
            _ => 57,
        })
    } else if mix(rare).is_multiple_of(2) {
        stack(388, 0, 2, 4, rare)
    } else {
        stack(584, 0, 1, 2, rare)
    });
    for n in 0..=mix(seed.wrapping_add(2)) % 3 {
        items.push(common(mix(seed.wrapping_add(3 + n)), ominous));
    }
    // No ordinary vault can issue a core. Unsupported unique rolls stay empty.
    if ominous && seed % 40 < 3 {
        items.push(Stack::one(4317));
    } else if !ominous && seed % 48 < 4 {
        items.push(Stack::one(322));
    }
    items
}
