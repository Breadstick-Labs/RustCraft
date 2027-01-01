//! Residents keep their birthplace while moving between settlements. The
//! public form carries their outfit and sold-out
//! flag, while the host owns the exact remaining stock and workstation.
use super::*;
use rustcraft_voxel::climate::Biome;

mod gratitude;
pub(super) use gratitude::Gift;
mod homes;
mod watch;
pub(super) use homes::{bed_site, child};
mod work;

pub(in crate::life) use work::Career;
pub use work::{MarketOffer, MarketStock, MasonOrders, Offer};

// The order is the save and snapshot numbering. Append new identifiers only
// after checking the available appearance bits and historical assignments.
macro_rules! names {
    ($ty:ident, $($name:ident),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum $ty { $($name),+ }
        impl $ty {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            pub const fn name(self) -> &'static str {
                match self { $(Self::$name => stringify!($name)),+ }
            }

            pub fn named(text: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.name().eq_ignore_ascii_case(text))
            }
        }
    };
}

names!(Origin, Plains, Desert, Jungle, Savanna, Snowy, Swamp, Taiga);
names!(
    Profession,
    Unemployed,
    Nitwit,
    Armorer,
    Butcher,
    Cartographer,
    Cleric,
    Farmer,
    Fisherman,
    Fletcher,
    Leatherworker,
    Librarian,
    Mason,
    Shepherd,
    Toolsmith,
    Weaponsmith,
);

impl Origin {
    /// Older generators use wet forest and desert-edge grassland as the
    /// customary substitutes for jungle and savanna.
    /// Surface samples don't generate chunks.
    pub fn at(w: &World, at: Point) -> Self {
        let [x, _, z] = cell(at);
        match w.surface(x, z).biome {
            Biome::Desert | Biome::SandstoneBluffs => Self::Desert,
            Biome::Taiga => Self::Taiga,
            Biome::IcePlains | Biome::FrozenRiver | Biome::HighPeaks => Self::Snowy,
            Biome::Swamp | Biome::MangroveSwamp => Self::Swamp,
            Biome::Jungle => Self::Jungle,
            Biome::Savanna => Self::Savanna,
            Biome::Forest if !w.generator().has_woodlands() => Self::Jungle,
            Biome::Plains
                if !w.generator().has_woodlands()
                    && [(48, 0), (-48, 0), (0, 48), (0, -48)]
                        .into_iter()
                        .any(|(dx, dz)| w.surface(x + dx, z + dz).biome == Biome::Desert) =>
            {
                Self::Savanna
            }
            _ => Self::Plains,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Outfit {
    pub origin: Origin,
    pub profession: Profession,
}

pub(super) const EXHAUSTED: u8 = 128;
const ORIGINS: u8 = 7;
const _: () = assert!(
    Origin::ALL.len() == ORIGINS as usize
        && Origin::ALL.len() * Profession::ALL.len() < EXHAUSTED as usize
);

impl Outfit {
    pub const fn code(self) -> u8 {
        1 + self.profession as u8 * ORIGINS + self.origin as u8
    }

    pub fn from_code(code: u8, young: bool) -> Self {
        // Zero is the original unassigned resident. Invalid or future codes
        // also fall back to the default, never to a different profession.
        let index = (code & !EXHAUSTED).saturating_sub(1);
        let Some(&profession) = Profession::ALL.get((index / ORIGINS) as usize) else {
            return Self::newcomer(Origin::Plains);
        };
        let origin = Origin::ALL[(index % ORIGINS) as usize];
        if young {
            Self::newcomer(origin)
        } else {
            Self { origin, profession }
        }
    }

    pub const fn newcomer(origin: Origin) -> Self {
        Self {
            origin,
            profession: Profession::Unemployed,
        }
    }
}

impl crate::life::Actor {
    pub fn villager(&self) -> Option<Outfit> {
        let young = match self.body {
            Body::Creature(Creature::Villager) => false,
            Body::Young(Creature::Villager) => true,
            _ => return None,
        };
        let outfit = match self.form {
            Form::Natural => Outfit::newcomer(Origin::Plains),
            Form::Villager { outfit, .. } => outfit,
            _ => return None,
        };
        Some(if young {
            Outfit::newcomer(outfit.origin)
        } else {
            outfit
        })
    }

    pub fn sold_out(&self) -> bool {
        matches!(
            self.form,
            Form::Villager {
                exhausted: true,
                ..
            }
        ) && self
            .villager()
            .is_some_and(|r| r.profession.offer().is_some())
    }
}

pub(super) fn arrival(w: &World, e: &mut Entity, natural: bool) {
    let mut look = Outfit::newcomer(Origin::at(w, e.at));
    // Green coats occur among naturally generated adults, never through a
    // career change. Ordinary eggs yield unemployed residents.
    if natural && mix(w.seed() ^ e.id.rotate_left(17)).is_multiple_of(10) {
        look.profession = Profession::Nitwit;
    }
    e.form = Form::Villager {
        outfit: look,
        exhausted: false,
    };
}
