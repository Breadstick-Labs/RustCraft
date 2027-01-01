//! Private inputs for cartography and weaving. The preview never owns items.
use crate::{
    Slot, Stack,
    life::{Cell, Station},
    stonecutting::Target,
};
use serde::{Deserialize, Serialize};

mod shields;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    pub station: Cell,
    pub input: [Stack; 2],
    /// Zero for a map. Loom patterns start at one.
    pub pattern: u8,
    pub target: Target,
}

/// Append-only. Patterns requiring a separate stencil are not free choices.
pub const PATTERNS: &[&str] = &[
    "Base",
    "Chief",
    "Pale Dexter",
    "Pale Sinister",
    "Pale",
    "Fess",
    "Bend",
    "Bend Sinister",
    "Paly",
    "Saltire",
    "Cross",
    "Per Bend Sinister",
    "Per Bend",
    "Per Bend Inverted",
    "Per Bend Sinister Inverted",
    "Per Pale",
    "Per Pale Inverted",
    "Per Fess",
    "Per Fess Inverted",
    "Base Dexter Canton",
    "Base Sinister Canton",
    "Chief Dexter Canton",
    "Chief Sinister Canton",
    "Chevron",
    "Inverted Chevron",
    "Base Indented",
    "Chief Indented",
    "Roundel",
    "Lozenge",
    "Bordure",
    "Gradient",
    "Base Gradient",
];

// Appearance words 33 and 34 expand the two historical outpost tails in
// the terrain shader. Keep them invalid in saved banner layers.
const FIRST_STENCIL: u8 = 35;
pub(crate) const GLOBE: u16 = 770;
pub(crate) const FLOW: u16 = 768;
pub(crate) const GUSTER: u16 = 771;
pub(crate) const SNOUT: u16 = 773;
pub const STENCILS: &[(u16, &str)] = &[
    (765, "Bordure Indented"),
    (766, "Creeper Charge"),
    (767, "Field Masoned"),
    (FLOW, "Flow"),
    (769, "Flower Charge"),
    (GLOBE, "Globe"),
    (GUSTER, "Guster"),
    (772, "Thing"),
    (SNOUT, "Snout"),
    (774, "Skull Charge"),
];
const _: () = assert!(PATTERNS.len() == 32 && STENCILS.len() + FIRST_STENCIL as usize <= 64);

pub fn stencil_pattern(stack: Stack) -> Option<u8> {
    let i = STENCILS.iter().position(|&(id, _)| id == stack.id)?;
    stack.valid().then_some(FIRST_STENCIL + i as u8)
}

pub fn pattern_name(pattern: u8) -> Option<&'static str> {
    if let Some(i) = pattern.checked_sub(FIRST_STENCIL) {
        return STENCILS.get(usize::from(i)).map(|&(_, name)| name);
    }
    PATTERNS.get(usize::from(pattern.checked_sub(1)?)).copied()
}

fn known(pattern: u8) -> bool {
    pattern_name(pattern).is_some()
}

// The six loom slots retain their original ten-bit packing. The high nibble
// carries the white banner's item name and a count of extra, fixed layers.
// Only the complete outpost prefix can have a seventh or eighth layer.
const NAMED: u64 = 4 << 60;
const EXTRA: u64 = 1 << 60;
const LOOM_MASK: u64 = EXTRA - 1;
const OUTPOST: [(u8, u8); 8] = [
    (29, 9),  // cyan lozenge
    (1, 8),   // light gray base
    (5, 7),   // gray pale
    (30, 8),  // light gray bordure
    (6, 15),  // black fess
    (18, 8),  // light gray per fess
    (28, 8),  // light gray roundel
    (30, 15), // black bordure
];
const PREFIX: u64 = loom_layers(&OUTPOST);

const fn loom_layers(layers: &[(u8, u8)]) -> u64 {
    let mut bits = 0;
    let mut i = 0;
    while i < 6 && i < layers.len() {
        let (pattern, color) = layers[i];
        bits |= ((pattern as u64) << 4 | color as u64) << (10 * i);
        i += 1;
    }
    bits
}

impl Stack {
    pub(crate) const fn site_banner(design: rustcraft_voxel::BannerDesign) -> Self {
        use rustcraft_voxel::BannerDesign;
        match design {
            BannerDesign::Outpost => Self::ominous_banner(),
            // Black inverted chevron, then black chevron on magenta.
            BannerDesign::EndCity => Self {
                meta: loom_layers(&[(25, 15), (24, 15)]),
                ..Self::one(4259)
            },
        }
    }

    pub const fn ominous_banner() -> Self {
        Self {
            meta: NAMED | (2 * EXTRA) | PREFIX,
            ..Self::one(4257)
        }
    }

    /// The item name survives even after washing off the last layer.
    pub fn is_ominous_banner(self) -> bool {
        self.id == 4257 && self.meta & NAMED != 0 && self.valid_layers()
    }

    /// Wash one banner, retaining its name and all but the outermost pattern.
    pub fn wash_banner(self) -> Option<Self> {
        if !self.is_banner() || !self.valid() {
            return None;
        }
        let meta = match self.banner_layers().count() {
            0 => return None,
            n @ 1..=6 => self.meta & !(1023 << ((n - 1) * 10)),
            _ => self.meta - EXTRA,
        };
        Some(Self {
            count: 1,
            meta,
            ..self
        })
    }

    pub(crate) fn is_banner(self) -> bool {
        matches!(self.id, 4257..=4272)
    }

    pub(crate) fn valid_layers(self) -> bool {
        let mut bits = self.meta & LOOM_MASK;
        match (self.id, self.meta >> 60) {
            (_, 0) | (4257, 4) => {}
            (4257, 5 | 6) => return bits == PREFIX,
            _ => return false,
        }
        for _ in 0..6 {
            if bits == 0 {
                return true;
            }
            if !known(((bits >> 4) & 63) as u8) {
                return false;
            }
            bits >>= 10;
        }
        bits == 0
    }

    /// Bottom first. Each pair is a pattern number and a color in wool order.
    pub fn banner_layers(self) -> impl Iterator<Item = (u8, u8)> {
        let meta = if self.is_banner() && self.valid_layers() {
            self.meta
        } else {
            0
        };
        let mut bits = meta & LOOM_MASK;
        let tail = (meta >> 60).saturating_sub(4) as usize;
        std::iter::from_fn(move || {
            if bits == 0 {
                return None;
            }
            let layer = (((bits >> 4) & 63) as u8, (bits & 15) as u8);
            bits >>= 10;
            Some(layer)
        })
        .chain(OUTPOST[6..6 + tail].iter().copied())
    }
}

pub fn preview([banner, dye]: [Stack; 2], pattern: u8) -> Option<Stack> {
    weave([banner, dye], pattern, None)
}

/// The pattern uniquely identifies its reusable stencil. Recheck the actual
/// third slot here so an earlier quote cannot survive a stencil swap.
pub fn weave([banner, dye]: [Stack; 2], pattern: u8, stencil: Option<Stack>) -> Option<Stack> {
    if let Some(stack) = stencil {
        if stencil_pattern(stack)? != pattern {
            return None;
        }
    } else if usize::from(pattern) > PATTERNS.len() {
        return None;
    }
    let color = dye.dye_color()?;
    if !banner.is_banner() || !banner.valid() || !known(pattern) {
        return None;
    }
    let layers = banner.banner_layers().count();
    if layers >= 6 {
        return None;
    }
    let layer = (u64::from(pattern) << 4) | u64::from(15 - color);
    Some(Stack {
        count: 1,
        meta: banner.meta | (layer << (layers * 10)),
        ..banner
    })
}

impl Stack {
    /// The route stores its validated target directly. Copying it needs no
    /// atlas lookup. Its destination remains fixed.
    pub fn marked_route(self) -> bool {
        (820..=835).contains(&self.id) && self.meta != 0 && self.valid()
    }
}

impl Station {
    pub fn input_slot(&self, stack: Stack) -> Option<Slot> {
        if !stack.valid() {
            return None;
        }
        match (self, stack.id, stack.meta) {
            (Self::Beacon(_), _, _) if crate::channel::payment(stack) => Some(Slot::Grid(0)),
            (Self::Loom(_), 4257..=4272, _) => Some(Slot::Grid(0)),
            (Self::Loom(_), _, _) if stack.dye_color().is_some() => Some(Slot::Grid(1)),
            (Self::Loom(_), _, _) if stencil_pattern(stack).is_some() => Some(Slot::Grid(2)),
            (Self::Cartography(..), 358 | 339 | 102, 0) => Some(Slot::Grid(1)),
            (Self::Cartography(..), _, _) if stack.marked_route() => Some(Slot::Grid(0)),
            (Self::Cartography(..), 358, _)
                if matches!(
                    stack.components(),
                    Some(crate::Components::Map { sheet: 1.., .. })
                ) =>
            {
                Some(Slot::Grid(0))
            }
            _ => None,
        }
    }

    pub(crate) fn fits_input(&self, slot: Slot, stack: Stack) -> bool {
        if matches!(
            self,
            Self::ChestCart(_) | Self::HopperCart(_) | Self::Horse(_)
        ) && matches!(slot, Slot::Chest(_))
        {
            return stack.valid();
        }
        !matches!(
            self,
            Self::Beacon(_) | Self::Loom(_) | Self::Cartography(..)
        ) || !matches!(slot, Slot::Grid(_))
            || self.input_slot(stack) == Some(slot)
    }
}

pub fn map_action(
    info: Option<(u8, bool)>,
    source: Option<Stack>,
    material: Option<Stack>,
) -> Option<&'static str> {
    let map = source?;
    let item = material.filter(|s| s.valid() && s.meta == 0)?;
    if map.marked_route() {
        return (item.id == 358).then_some("Clone");
    }
    if map.id != 358 || map.meta == 0 || !map.valid() {
        return None;
    }
    let (level, locked) = info?;
    match item.id {
        358 => Some("Clone"),
        102 if !locked => Some("Lock"),
        339 if !locked && level < 4 => Some("Zoom out"),
        _ => None,
    }
}
