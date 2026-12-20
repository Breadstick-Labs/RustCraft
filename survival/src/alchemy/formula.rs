//! An item has a formula and a delivery method. The old two bottle families
//! keep their exact metadata, including the aliases carried by existing saves.
//! Lingering bottles and tipped arrows store just the formula number.
use super::{Dose, Effect};
use crate::Stack;

pub const LINGERING: u16 = 580;
pub const TIPPED: u16 = 581;
pub const SPECTRAL: u16 = 582;
pub const BREATH: u16 = 583;
pub const GOLDEN_CARROT: u16 = 584;
pub const CARROT: u16 = 585;
pub const FOOT: u16 = 586;
pub const MEMBRANE: u16 = 587;
pub const SHELL: u16 = 588;
pub const SCUTE: u16 = 589;
pub const ICE_BALL: u16 = 590;
pub const BREEZE_ROD: u16 = 591;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Delivery {
    Drink,
    Splash,
    Lingering,
    Tipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grade {
    Base,
    Long,
    Strong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Water,
    Awkward,
    Mundane,
    Thick,
    Uncraftable,
    NightVision,
    Invisibility,
    Leaping,
    FireResistance,
    Swiftness,
    Slowness,
    WaterBreathing,
    Healing,
    Harming,
    Poison,
    Regeneration,
    Strength,
    Weakness,
    Luck,
    TurtleMaster,
    SlowFalling,
    Infestation,
    Oozing,
    Weaving,
    WindCharging,
    Freezing,
}

impl Kind {
    fn effect(self) -> Option<Effect> {
        use Kind::*;
        Some(match self {
            Water | Awkward | Mundane | Thick | Uncraftable => return None,
            NightVision => Effect::NightVision,
            Invisibility => Effect::Invisibility,
            Leaping => Effect::JumpBoost,
            FireResistance => Effect::FireResistance,
            Swiftness => Effect::Speed,
            Slowness | TurtleMaster => Effect::Slowness,
            WaterBreathing => Effect::WaterBreathing,
            Healing => Effect::Healing,
            Harming => Effect::Harming,
            Poison => Effect::Poison,
            Regeneration => Effect::Regeneration,
            Strength => Effect::Strength,
            Weakness => Effect::Weakness,
            Luck => Effect::Luck,
            SlowFalling => Effect::SlowFalling,
            Infestation => Effect::Infested,
            Oozing => Effect::Oozing,
            Weaving => Effect::Weaving,
            WindCharging => Effect::WindCharged,
            Freezing => Effect::Freezing,
        })
    }

    pub fn name(self) -> &'static str {
        use Kind::*;
        match self {
            Water => "Water",
            Awkward => "Awkward",
            Mundane => "Mundane",
            Thick => "Thick",
            Uncraftable => "Uncraftable",
            NightVision => "Night Vision",
            Invisibility => "Invisibility",
            Leaping => "Leaping",
            FireResistance => "Fire Resistance",
            Swiftness => "Swiftness",
            Slowness => "Slowness",
            WaterBreathing => "Water Breathing",
            Healing => "Healing",
            Harming => "Harming",
            Poison => "Poison",
            Regeneration => "Regeneration",
            Strength => "Strength",
            Weakness => "Weakness",
            Luck => "Luck",
            TurtleMaster => "the Turtle Master",
            SlowFalling => "Slow Falling",
            Infestation => "Infestation",
            Oozing => "Oozing",
            Weaving => "Weaving",
            WindCharging => "Wind Charging",
            Freezing => "Freezing",
        }
    }
}

// Persisted in this order. Each row holds the family, grade, normal dose
// duration in ticks and amplifier. Instant effects keep a one-tick sentinel.
const TABLE: &[(Kind, Grade, u16, u8)] = {
    use Grade::*;
    use Kind::*;
    &[
        (Water, Base, 0, 0),
        (Awkward, Base, 0, 0),
        (Mundane, Base, 0, 0),
        (Thick, Base, 0, 0),
        (Uncraftable, Base, 0, 0),
        (NightVision, Base, 3600, 0),
        (NightVision, Long, 9600, 0),
        (Invisibility, Base, 3600, 0),
        (Invisibility, Long, 9600, 0),
        (Leaping, Base, 3600, 0),
        (Leaping, Long, 9600, 0),
        (Leaping, Strong, 1800, 1),
        (FireResistance, Base, 3600, 0),
        (FireResistance, Long, 9600, 0),
        (Swiftness, Base, 3600, 0),
        (Swiftness, Long, 9600, 0),
        (Swiftness, Strong, 1800, 1),
        (Slowness, Base, 1800, 0),
        (Slowness, Long, 4800, 0),
        (Slowness, Strong, 432, 3),
        (WaterBreathing, Base, 3600, 0),
        (WaterBreathing, Long, 9600, 0),
        (Healing, Base, 1, 0),
        (Healing, Strong, 1, 1),
        (Harming, Base, 1, 0),
        (Harming, Strong, 1, 1),
        (Poison, Base, 900, 0),
        (Poison, Long, 1800, 0),
        (Poison, Strong, 432, 1),
        (Regeneration, Base, 900, 0),
        (Regeneration, Long, 1800, 0),
        (Regeneration, Strong, 450, 1),
        (Strength, Base, 3600, 0),
        (Strength, Long, 9600, 0),
        (Strength, Strong, 1800, 1),
        (Weakness, Base, 1800, 0),
        (Weakness, Long, 4800, 0),
        (Luck, Base, 6000, 0),
        (TurtleMaster, Base, 400, 3),
        (TurtleMaster, Long, 800, 3),
        (TurtleMaster, Strong, 400, 5),
        (SlowFalling, Base, 1800, 0),
        (SlowFalling, Long, 4800, 0),
        (Infestation, Base, 3600, 0),
        (Oozing, Base, 3600, 0),
        (Weaving, Base, 3600, 0),
        (WindCharging, Base, 3600, 0),
        (Freezing, Base, 900, 0),
        (Freezing, Long, 1800, 0),
    ]
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Formula(u8);

impl Formula {
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        (0..TABLE.len() as u8).map(Self)
    }

    pub fn find(kind: Kind, grade: Grade) -> Option<Self> {
        Self::all().find(|f| f.kind() == kind && f.grade() == grade)
    }

    pub fn index(self) -> u16 {
        u16::from(self.0)
    }

    pub fn from_index(n: u64) -> Option<Self> {
        (n < TABLE.len() as u64).then_some(Self(n as u8))
    }

    pub fn kind(self) -> Kind {
        TABLE[usize::from(self.0)].0
    }

    pub fn grade(self) -> Grade {
        TABLE[usize::from(self.0)].1
    }

    pub fn doses(self, form: Delivery) -> impl Iterator<Item = Dose> {
        let (kind, grade, duration, amplifier) = TABLE[usize::from(self.0)];
        let ticks = match form {
            Delivery::Lingering if duration > 1 => duration / 4,
            Delivery::Tipped if duration > 1 => duration / 8,
            _ => duration,
        };
        let splash = form == Delivery::Splash;
        let first = kind.effect().map(|effect| Dose {
            effect,
            ticks,
            amplifier,
            splash,
        });
        let second = (kind == Kind::TurtleMaster).then_some(Dose {
            effect: Effect::Resistance,
            ticks,
            amplifier: if grade == Grade::Strong { 3 } else { 2 },
            splash,
        });
        first.into_iter().chain(second)
    }

    pub fn stack(self, form: Delivery) -> Stack {
        let (id, meta) = match form {
            Delivery::Drink => (373, self.bottle(false)),
            Delivery::Splash => (373, self.bottle(true)),
            Delivery::Lingering => (LINGERING, self.index()),
            Delivery::Tipped => (TIPPED, self.index()),
        };
        Stack {
            id,
            meta: u64::from(meta),
            count: 1,
        }
    }

    pub fn read(stack: Stack) -> Option<(Self, Delivery)> {
        match stack.id {
            373 => {
                let meta = u16::try_from(stack.meta).ok()?;
                let form = if meta & 0x4000 != 0 {
                    Delivery::Splash
                } else {
                    Delivery::Drink
                };
                let splash = form == Delivery::Splash;
                let primary = canonical(meta);
                let formula = if matches!(primary >> 12, 1 | 5) {
                    Self::from_index(u64::from(primary & 0xfff))?
                } else {
                    Self::all().find(|f| f.bottle(splash) == primary)?
                };
                (formula.bottle(splash) == primary).then_some((formula, form))
            }
            LINGERING => Some((Self::from_index(stack.meta)?, Delivery::Lingering)),
            TIPPED => Some((Self::from_index(stack.meta)?, Delivery::Tipped)),
            _ => None,
        }
    }

    fn bottle(self, splash: bool) -> u16 {
        use Grade::*;
        use Kind::*;
        let flag = if splash { 0x4000 } else { 0x2000 };
        let code = match (self.kind(), self.grade()) {
            (Water, _) => return if splash { 16384 } else { 0 },
            (Awkward, _) if !splash => return 16,
            (Mundane, _) if !splash => return 64,
            (Thick, _) if !splash => return 32,
            (Regeneration, _) => 1,
            (Swiftness, _) => 2,
            (FireResistance, _) => 3,
            (Poison, _) => 4,
            (Healing, _) => 5,
            (Weakness, _) => 8,
            (Strength, _) => 9,
            (Slowness, Base | Long) => 10,
            (Harming, _) => 12,
            (WaterBreathing, _) => 13,
            _ => return (if splash { 0x5000 } else { 0x1000 }) + self.index(),
        };
        flag + code
            + match self.grade() {
                Base => 0,
                Long => 64,
                Strong => 32,
            }
    }
}

fn canonical(meta: u16) -> u16 {
    match meta {
        8192 => 64,
        8227 => 8195,
        8232 => 8200,
        8234 => 8202,
        8261 => 8197,
        8268 => 8204,
        16419 => 16387,
        16424 | 24584 | 24616 => 16392,
        16426 | 24586 | 24618 => 16394,
        16453 => 16389,
        16460 | 24588 | 24652 => 16396,
        24620 => 16428,
        24648 => 16456,
        24650 => 16458,
        n => n,
    }
}
