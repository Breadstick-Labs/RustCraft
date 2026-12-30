//! A shield carries its own banner. Old shields store Unbreaking at bits
//! 58..59. Keep even the invalid ranks 4..7 outside the decorated range.
//! Decorated shields start at 2^61 and use nine low bits for wear, two
//! for Unbreaking and three for prior work.
//! The remaining 50 bits identify the complete design, never a texture or
//! world ticket. A design outside the supported palettes has no recipe.
use super::{FIRST_STENCIL, PATTERNS, STENCILS, Stack};
use crate::life::combat::SHIELD;
use std::sync::LazyLock;

const GEAR_BITS: u32 = 14;
const FIRST: u64 = 1 << (61 - GEAR_BITS);
const BASES: u64 = 16;
const PATTERNS_PER_DYE: u64 = 42;
const _: () = assert!(PATTERNS.len() == 32 && FIRST_STENCIL == 35 && STENCILS.len() == 10);

// The first four lengths have an unrestricted choice of dyes. Longer
// designs share a palette, with one position for each dye on every motif.
const COLORS: [u32; 7] = [16, 16, 16, 16, 16, 3, 2];
const START: [u64; 8] = {
    let mut start = [0; 8];
    let mut n = 0;
    while n < COLORS.len() {
        let sets = match COLORS[n] {
            3 => 560, // 16 choose 3
            2 => 120, // 16 choose 2
            _ => 1,
        };
        start[n + 1] = start[n] + sets * (PATTERNS_PER_DYE * COLORS[n] as u64).pow(n as u32);
        n += 1;
    }
    start
};
// Reserve the outpost banner and all eight successive washes.
const OUTPOST: u64 = FIRST + START[7] * BASES;
const _: () = assert!(OUTPOST + 9 <= 1 << (64 - GEAR_BITS));

// Palette codes follow ascending dye masks. Pad with the lowest unused
// dyes, so a one-color design has exactly one spelling even at six layers.
fn palettes(colors: u32) -> &'static [u16] {
    static PAIRS: LazyLock<Vec<u16>> =
        LazyLock::new(|| (0..=u16::MAX).filter(|n| n.count_ones() == 2).collect());
    static TRIPLES: LazyLock<Vec<u16>> =
        LazyLock::new(|| (0..=u16::MAX).filter(|n| n.count_ones() == 3).collect());
    match colors {
        2 => &PAIRS,
        3 => &TRIPLES,
        _ => &[u16::MAX],
    }
}

fn outpost(layers: usize) -> Stack {
    let mut flag = Stack::ominous_banner();
    for _ in layers..8 {
        flag = flag.wash_banner().expect("outpost layer");
    }
    flag
}

fn design(banner: Stack) -> Option<u64> {
    let layers = banner.banner_layers().count();
    if banner.is_ominous_banner() && banner == outpost(layers) {
        return Some(OUTPOST + layers as u64);
    }
    // A restyled banner transfers its base dye and layers. Its title remains
    // an attribute of the source item.
    let base = u64::from(banner.id - 4257);
    let colors = *COLORS.get(layers)?;
    let mut mask = u16::MAX;
    if colors < 16 {
        mask = banner.banner_layers().fold(0, |m, (_, dye)| m | (1 << dye));
        while mask.count_ones() < colors {
            mask |= 1 << mask.trailing_ones();
        }
    }
    let mut word = palettes(colors).binary_search(&mask).ok()? as u64;
    for (pattern, dye) in banner.banner_layers() {
        // The two terrain-only tail codes (33 and 34) are never motifs.
        let motif = match pattern {
            1..=32 => pattern - 1,
            35..=44 => pattern - 3,
            _ => return None,
        };
        let color = (mask & ((1 << dye) - 1)).count_ones();
        word = (word * PATTERNS_PER_DYE + u64::from(motif)) * u64::from(colors) + u64::from(color);
    }
    Some(FIRST + (START[layers] + word) * BASES + base)
}

fn banner(code: u64) -> Option<Stack> {
    if code >= OUTPOST {
        return (code < OUTPOST + 9).then(|| outpost((code - OUTPOST) as usize));
    }
    let value = code.checked_sub(FIRST)?;
    let mut flag = Stack::one(4257 + (value % BASES) as u16);
    let value = value / BASES;
    let layers = START.partition_point(|&start| start <= value) - 1;
    let colors = COLORS[layers];
    let radix = PATTERNS_PER_DYE * u64::from(colors);
    let mut word = value - START[layers];
    let palette = word / radix.pow(layers as u32);
    let mask = *palettes(colors).get(palette as usize)?;
    for i in (0..layers).rev() {
        let color = (word % u64::from(colors)) as usize;
        let dye = (0..16u8).filter(|&d| mask & (1 << d) != 0).nth(color)?;
        let motif = (word % radix) / u64::from(colors);
        let pattern = if motif < 32 { motif + 1 } else { motif + 3 };
        flag.meta |= ((pattern << 4) | u64::from(dye)) << (10 * i);
        word /= radix;
    }
    // Reject alternate padding for unused dye slots on the wire or disk.
    (colors == 16 || design(flag) == Some(code)).then_some(flag)
}

impl Stack {
    pub(crate) fn shield_bits(self) -> u64 {
        if self.id == SHIELD && self.meta >= FIRST << GEAR_BITS {
            self.meta >> GEAR_BITS << GEAR_BITS
        } else {
            0
        }
    }

    pub fn shield_banner(self) -> Option<Self> {
        let bits = self.shield_bits();
        if bits == 0 {
            return None;
        }
        banner(bits >> GEAR_BITS)
    }

    /// Combining a plain and painted shield keeps the one design. A repair
    /// can never silently discard a competing design from the other shield.
    pub(crate) fn repair_face(self, donor: Self) -> Option<Self> {
        match (self.shield_bits(), donor.shield_bits()) {
            (_, 0) => Some(self),
            (0, _) => self.decorate_shield(donor.shield_banner()?),
            (a, b) => (a == b).then_some(self),
        }
    }

    pub(crate) fn decorate_shield(self, source: Self) -> Option<Self> {
        if self.id != SHIELD
            || self.shield_bits() != 0
            || !source.is_banner()
            || !self.valid()
            || !source.valid()
        {
            return None;
        }
        let code = design(Self { count: 1, ..source })?;
        Some(Self {
            meta: (code << GEAR_BITS)
                | (u64::from(self.previous_work()) << 11)
                | (u64::from(self.spells().level(34)) << 9)
                | u64::from(self.damage()),
            ..self
        })
    }
}

#[cfg(test)]
mod tests;
