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
include!(concat!(env!("OUT_DIR"), "/formulas.rs"));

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
            Delivery::Drink => (373, BOTTLES[usize::from(self.0)][0]),
            Delivery::Splash => (373, BOTTLES[usize::from(self.0)][1]),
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
            373 => bottle(u16::try_from(stack.meta).ok()?),
            LINGERING => Some((Self::from_index(stack.meta)?, Delivery::Lingering)),
            TIPPED => Some((Self::from_index(stack.meta)?, Delivery::Tipped)),
            _ => None,
        }
    }
}
