//! Living fish, their stored forms and the fish catch table.
use crate::{Stack, life::Creature};

mod tropical;
pub use tropical::{COLORS, PRESETS, Pattern, Tropical};

pub const REEF: u16 = 515;
pub const RAW_SALMON: u16 = 516;
pub const COOKED_SALMON: u16 = 517;
pub const PUFFER: u16 = 518;
pub const REEF_BUCKET: u16 = 519;
pub const COD_BUCKET: u16 = 520;
pub const SALMON_BUCKET: u16 = 521;
pub const PUFFER_BUCKET: u16 = 522;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[repr(u8)]
pub enum Size {
    #[default]
    Medium,
    Small,
    Large,
}

impl Size {
    pub const ALL: [Self; 3] = [Self::Medium, Self::Small, Self::Large];

    pub fn scale(self) -> f32 {
        match self {
            Self::Small => 0.5,
            Self::Medium => 1.,
            Self::Large => 1.5,
        }
    }

    fn draw(roll: u64) -> Self {
        match roll % 19 {
            0..=5 => Self::Small,
            6..=15 => Self::Medium,
            _ => Self::Large,
        }
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[repr(u8)]
pub enum Puff {
    #[default]
    Calm,
    Warning,
    Full,
}

impl Puff {
    pub const ALL: [Self; 3] = [Self::Calm, Self::Warning, Self::Full];
    pub fn width(self) -> f32 {
        [0.35, 0.49, 0.7][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fish {
    Cod,
    Salmon(Size),
    Pufferfish(Puff),
    Tropical(Tropical),
}

impl Creature {
    pub fn fish(self) -> bool {
        matches!(
            self,
            Self::TropicalFish | Self::Cod | Self::Salmon | Self::Pufferfish
        )
    }
}

impl Fish {
    pub fn kind(self) -> Creature {
        match self {
            Self::Cod => Creature::Cod,
            Self::Salmon(_) => Creature::Salmon,
            Self::Pufferfish(_) => Creature::Pufferfish,
            Self::Tropical(_) => Creature::TropicalFish,
        }
    }

    pub fn appearance(self) -> u8 {
        match self {
            Self::Cod => 0,
            Self::Salmon(size) => size as u8,
            Self::Pufferfish(puff) => puff as u8,
            Self::Tropical(t) => t.colors,
        }
    }

    pub fn from_parts(kind: Creature, palette: u8, pattern: Pattern) -> Option<Self> {
        Some(match kind {
            Creature::Cod if palette == 0 => Self::Cod,
            Creature::Salmon => Self::Salmon(*Size::ALL.get(palette as usize)?),
            Creature::Pufferfish => Self::Pufferfish(*Puff::ALL.get(palette as usize)?),
            Creature::TropicalFish => Self::Tropical(Tropical {
                pattern,
                colors: palette,
            }),
            _ => return None,
        })
    }

    pub fn draw(kind: Creature, roll: u64) -> Option<Self> {
        Some(match kind {
            Creature::TropicalFish => Self::Tropical(Tropical::school(roll)),
            Creature::Cod => Self::Cod,
            Creature::Salmon => Self::Salmon(Size::draw(roll)),
            Creature::Pufferfish => Self::Pufferfish(Puff::Calm),
            _ => return None,
        })
    }

    /// Capture stores health and the exact markings. Puffing is a reaction
    /// to nearby danger, so a pufferfish leaves its bucket calm.
    pub fn bucket(self, health: u8) -> Option<Stack> {
        if !(1..=3).contains(&health) {
            return None;
        }
        let (id, code) = match self {
            Self::Tropical(t) => (REEF_BUCKET, t.code()),
            Self::Cod => (COD_BUCKET, 1),
            Self::Salmon(s) => (SALMON_BUCKET, s as u16 + 1),
            Self::Pufferfish(_) => (PUFFER_BUCKET, 1),
        };
        Some(Stack {
            id,
            meta: u64::from(code) | (u64::from(3 - health) << 12),
            count: 1,
        })
    }

    /// All twelve-bit assignments at full health. Zero means that the
    /// inhabitant will be chosen on release.
    pub(crate) fn assigned_buckets(base: Stack) -> impl Iterator<Item = Stack> {
        (1..=4095)
            .map(move |meta| Stack { meta, ..base })
            .filter(|stack| Self::release(*stack, 0).is_some())
    }

    pub fn release(bucket: Stack, roll: u64) -> Option<(Self, u8)> {
        if bucket.count != 1 || bucket.meta >> 12 > 2 {
            return None;
        }
        let code = (bucket.meta & 4095) as u16;
        let health = 3 - (bucket.meta >> 12) as u8;
        let fish = match (bucket.id, code) {
            (REEF_BUCKET, 0) if bucket.meta == 0 => Self::Tropical(Tropical::school(roll)),
            (SALMON_BUCKET, 0) if bucket.meta == 0 => Self::Salmon(Size::draw(roll)),
            (COD_BUCKET, 0) if bucket.meta == 0 => Self::Cod,
            (PUFFER_BUCKET, 0) if bucket.meta == 0 => Self::Pufferfish(Puff::Calm),
            (REEF_BUCKET, _) => Self::Tropical(Tropical::from_code(code)?),
            (SALMON_BUCKET, 1..=3) => Self::Salmon(Size::ALL[usize::from(code - 1)]),
            (COD_BUCKET, 1) => Self::Cod,
            (PUFFER_BUCKET, 1) => Self::Pufferfish(Puff::Calm),
            _ => return None,
        };
        Some((fish, health))
    }

    pub(crate) fn valid_bucket(stack: Stack) -> bool {
        if stack.is_named_pond() {
            let display = stack.pond_display();
            stack.pond_ticket().is_some()
                && display.meta != 0
                && Self::release(display, 0).is_some()
        } else {
            Self::release(stack, 0).is_some()
        }
    }

    pub(crate) fn bucket_detail(stack: Stack) -> Option<String> {
        let stack = if stack.is_named_pond() {
            stack.pond_ticket()?;
            stack.pond_display()
        } else {
            stack
        };
        if stack.meta == 0 {
            return None;
        }
        Some(match Self::release(stack, 0)?.0 {
            Self::Tropical(t) => t.label(),
            Self::Salmon(size) => format!("{size:?}"),
            _ => return None,
        })
    }
}

pub(crate) fn catch(roll: u64) -> Stack {
    Stack::one(match roll % 100 {
        0..=59 => 349,
        60..=84 => RAW_SALMON,
        85..=97 => PUFFER,
        _ => REEF,
    })
}

#[cfg(test)]
mod tests;
