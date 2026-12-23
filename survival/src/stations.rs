//! Private inputs for cartography and weaving. The preview never owns items.
use crate::{
    Slot, Stack,
    life::{Cell, Station},
    stonecutting::Target,
};
use serde::{Deserialize, Serialize};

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

fn known(pattern: u8) -> bool {
    pattern > 0 && usize::from(pattern) <= PATTERNS.len()
}

impl Stack {
    pub(crate) fn is_banner(self) -> bool {
        matches!(self.id, 4257..=4272)
    }

    // Six ten-bit layers. Zero marks the first unused field, so a gap,
    // an unknown pattern, or any high bits must reject the entire stack.
    pub(crate) fn valid_layers(self) -> bool {
        let mut bits = self.meta;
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
        let mut bits = if self.is_banner() && self.valid_layers() {
            self.meta
        } else {
            0
        };
        std::iter::from_fn(move || {
            if bits == 0 {
                return None;
            }
            let layer = (((bits >> 4) & 63) as u8, (bits & 15) as u8);
            bits >>= 10;
            Some(layer)
        })
    }
}

pub fn preview([banner, dye]: [Stack; 2], pattern: u8) -> Option<Stack> {
    if !banner.is_banner()
        || !banner.valid()
        || !known(pattern)
        || dye.id != 351
        || dye.meta >= 16
        || !dye.valid()
    {
        return None;
    }
    let layers = banner.banner_layers().count();
    if layers == 6 {
        return None;
    }
    let layer = (u64::from(pattern) << 4) | (15 - dye.meta);
    Some(Stack {
        count: 1,
        meta: banner.meta | (layer << (layers * 10)),
        ..banner
    })
}

impl Station {
    pub fn input_slot(&self, stack: Stack) -> Option<Slot> {
        if !stack.valid() {
            return None;
        }
        match (self, stack.id, stack.meta) {
            (Self::Beacon(_), _, _) if crate::channel::payment(stack) => Some(Slot::Grid(0)),
            (Self::Loom(_), 4257..=4272, _) => Some(Slot::Grid(0)),
            (Self::Loom(_), 351, 0..=15) => Some(Slot::Grid(1)),
            (Self::Cartography(..), 358 | 339 | 102, 0) => Some(Slot::Grid(1)),
            (Self::Cartography(..), 358, _) if stack.meta as u16 != 0 && stack.meta >> 16 <= 3 => {
                Some(Slot::Grid(0))
            }
            _ => None,
        }
    }

    pub(crate) fn fits_input(&self, slot: Slot, stack: Stack) -> bool {
        !matches!(
            self,
            Self::Beacon(_) | Self::Loom(_) | Self::Cartography(..)
        ) || !matches!(slot, Slot::Grid(_))
            || self.input_slot(stack) == Some(slot)
    }
}

pub fn map_action(info: Option<(u8, bool)>, material: Option<Stack>) -> Option<&'static str> {
    let (level, locked) = info?;
    let item = material.filter(|s| s.valid() && s.meta == 0)?;
    match item.id {
        358 => Some("Clone"),
        102 if !locked => Some("Lock"),
        339 if !locked && level < 4 => Some("Zoom out"),
        _ => None,
    }
}
