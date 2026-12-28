use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Color {
    White,
    Creamy,
    Chestnut,
    Brown,
    Black,
    Gray,
    DarkBrown,
}

impl Color {
    pub const ALL: [Self; 7] = [
        Self::White,
        Self::Creamy,
        Self::Chestnut,
        Self::Brown,
        Self::Black,
        Self::Gray,
        Self::DarkBrown,
    ];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Marking {
    Plain,
    Stockings,
    Field,
    Spots,
    Dots,
}

impl Marking {
    pub const ALL: [Self; 5] = [
        Self::Plain,
        Self::Stockings,
        Self::Field,
        Self::Spots,
        Self::Dots,
    ];
}

/// Stable dense numbering for the appearance byte, independent of age and tack.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Coat {
    pub color: Color,
    pub marking: Marking,
}

impl Coat {
    pub const fn code(self) -> u8 {
        self.color as u8 + 7 * self.marking as u8
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Some(Self {
            color: Color::ALL[usize::from(code % 7)],
            marking: *Marking::ALL.get(usize::from(code / 7))?,
        })
    }

    pub(in crate::life) fn wild(roll: u64) -> Self {
        Self {
            color: Color::ALL[(mix(roll ^ 0x58d4_017a) % 7) as usize],
            marking: Marking::ALL[(mix(roll ^ 0x7dd3_c109) % 5) as usize],
        }
    }

    pub(in crate::life) fn foal(self, other: Self, roll: u64) -> Self {
        let random = Self::wild(roll);
        Self {
            color: match mix(roll ^ 0xa765_ae01) % 9 {
                0..=3 => self.color,
                4..=7 => other.color,
                _ => random.color,
            },
            marking: match mix(roll ^ 0xd52a_b2dd) % 5 {
                0..=1 => self.marking,
                2..=3 => other.marking,
                _ => random.marking,
            },
        }
    }
}

pub(in crate::life) struct Herd {
    pub(in crate::life) size: u8,
    color: Color,
}

impl Herd {
    pub(in crate::life) fn new(roll: u64) -> Self {
        Self {
            size: 2 + (mix(roll ^ 0xb198_7606) % 5) as u8,
            color: Coat::wild(roll).color,
        }
    }

    pub(in crate::life) fn member(&self, roll: u64) -> (Coat, bool) {
        let coat = Coat {
            color: self.color,
            ..Coat::wild(roll)
        };
        (coat, mix(roll ^ 0x54c3_d5ea).is_multiple_of(5))
    }
}

// Three independent uniforms give a concentration near the middle of
// the interval. Truncate before converting so native and wasm agree.
pub(super) fn average(roll: u64) -> f32 {
    let draw = |salt: u64| (mix(roll ^ salt) >> 40) as u32;
    let sum = draw(0xefb5_8259) + draw(0x88a4_6368) + draw(0x88e6_464c);
    sum as f32 / (3. * 16_777_216.)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(in crate::life) struct Traits {
    pub(in crate::life) health: u16,
    pub(super) speed: f32,
    pub(super) jump: f32,
}

impl Traits {
    pub(in crate::life) const MAX_HEALTH: u16 = 30;
    pub(in crate::life::wildlife) fn wild_health(roll: u64) -> u16 {
        15 + (mix(roll ^ 0xbc1a_9675) % 8) as u16 + (mix(roll ^ 0x6bf2_490a) % 9) as u16
    }

    pub(in crate::life) fn wild(roll: u64) -> Self {
        Self {
            health: Self::wild_health(roll),
            speed: 0.1125 + 0.225 * average(roll ^ 0x3566_cd34),
            jump: 0.4 + 0.6 * average(roll ^ 0x1841_217b),
        }
    }

    pub(super) fn valid(self) -> bool {
        (15..=Self::MAX_HEALTH).contains(&self.health)
            && (0.1125..=0.3375).contains(&self.speed)
            && (0.4..=1.).contains(&self.jump)
    }

    pub(in crate::life) fn speed(self) -> f32 {
        self.speed * 43.17
    }

    pub(in crate::life) fn foal(self, other: Self, roll: u64) -> Self {
        let inherit = |a: f32, b: f32, min: f32, max: f32, salt| {
            let spread = (a - b).abs() + 0.3 * (max - min);
            let base = (a + b) * 0.5 + spread * (average(roll ^ salt) - 0.5);
            if base < min {
                2. * min - base
            } else if base > max {
                2. * max - base
            } else {
                base
            }
        };
        Self {
            health: inherit(
                self.health.into(),
                other.health.into(),
                15.,
                30.,
                0xf0f1_65f4,
            )
            .round() as u16,
            speed: inherit(self.speed, other.speed, 0.1125, 0.3375, 0x2cac_6c73),
            jump: inherit(self.jump, other.jump, 0.4, 1., 0xb615_497d),
        }
    }
}
