//! Horse traits and tack belong to the animal. The ordinary creature body
//! carries age, current health and coat. Only the host handles the rider.
use crate::{Stack, environment::mix, life::Creature};
use serde::{Deserialize, Serialize};

mod care;
mod collision;
mod mounted;
pub(in crate::life) use care::load;
mod gear;
mod genetics;
mod herds;
mod riding;
mod storm;
mod view;
pub use view::{Appearance, HorseView};
#[cfg(test)]
mod tests;

pub use collision::SEAT;
pub(in crate::life) use collision::{exit, room_for_passenger, room_for_rider};
pub use gear::{Armor, Tack, TackSlot};
pub use genetics::{Coat, Color, Marking};
pub(in crate::life) use genetics::{Herd, Traits};
use riding::Controls;
pub(in crate::life) use riding::RideStep;
pub use storm::JOCKEY_SEAT;
pub(in crate::life) use storm::trap_site;

pub const fn radius(young: bool) -> f32 {
    if young { 0.48875 } else { 0.69825 }
}

pub const fn height(young: bool) -> f32 {
    if young { 1.12 } else { 1.6 }
}

// The existing birth offsets end at one block. Parent and foal
// footprints need 1.187 blocks of separation along at least one axis.
pub(in crate::life) const FOAL_SITES: [[f32; 2]; 8] = [
    [0., 1.25],
    [0., -1.25],
    [1.25, 0.],
    [-1.25, 0.],
    [1.25, 1.25],
    [1.25, -1.25],
    [-1.25, 1.25],
    [-1.25, -1.25],
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::life) struct Horse {
    pub(in crate::life) traits: Traits,
    pub(in crate::life) tack: Tack,
    pub(in crate::life) tamer: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trap_age: Option<u16>,
    /// An independent resident, never a player's owner ID or peer index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::life) jockey: Option<u64>,
    temper: u8,
    threshold: Option<u8>,
    // Preserve fractional wounds between physical hits. Entity health is
    // still the single source of whole HP for death, healing and the HUD.
    wound: f32,
    seat: Option<riding::Seat>,
    motion: riding::Motion,
    #[serde(skip)]
    controls: Controls,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::life) enum Feed {
    Refused,
    Ate,
    Court,
}

impl Creature {
    /// Uses the horse seat and its per-entity rider projection. An unsaddled
    /// mount may carry a passenger without granting steering.
    pub fn horse_mount(self) -> bool {
        use Creature::*;
        matches!(
            self,
            Horse | Donkey | Mule | ZombieHorse | SkeletonHorse | Llama | TraderLlama
        )
    }
}

fn temper_limit(kind: Creature) -> u8 {
    if matches!(kind, Creature::Llama | Creature::TraderLlama) {
        30
    } else {
        100
    }
}

fn meal(kind: Creature, item: u16) -> Option<(u16, u32, u8, bool)> {
    use Creature::*;
    // Healing, ticks of growth, temper gain and eligibility for love.
    Some(match (kind, item) {
        (Llama | TraderLlama, 296) => (2, 200, 3, false),
        (Llama | TraderLlama, 4099) => (10, 1800, 6, true),
        (ZombieHorse, 40) => (3, 0, 3, false),
        (Horse | Donkey | Mule, id) => match id {
            353 => (1, 600, 3, false),
            296 => (2, 400, 3, false),
            4099 => (20, 3_600, 0, false),
            260 | crate::alchemy::CARROT => (3, 1_200, 3, false),
            crate::alchemy::GOLDEN_CARROT => (4, 1_200, 5, true),
            322 | 701 => (10, 4_800, 10, true),
            _ => return None,
        },
        _ => return None,
    })
}

pub(in crate::life) fn food(kind: Creature, item: u16) -> bool {
    meal(kind, item).is_some()
}

pub(super) fn temptation(kind: Creature, item: u16) -> bool {
    meal(kind, item).is_some_and(|(_, _, _, court)| court)
}

impl Horse {
    // Extra records are materialized on first handling. An untouched animal
    // in an existing save retains its species, HP and coat without migration.
    fn stock(kind: Creature, id: u64) -> Self {
        let (speed, jump) = match kind {
            Creature::SkeletonHorse => (0.2, Traits::wild(id).jump),
            Creature::ZombieHorse => (
                (9. + 3. * genetics::average(id ^ 0x451a_e723)) / 42.16,
                0.5 + 0.2 * genetics::average(id ^ 0x09f7_d52a),
            ),
            _ => (0.175, 0.5),
        };
        Self::new(Traits {
            health: kind.max_hp(),
            speed,
            jump,
        })
    }
    pub(in crate::life) fn new(traits: Traits) -> Self {
        Self {
            traits,
            tamer: None,
            trap_age: None,
            jockey: None,
            temper: 0,
            threshold: None,
            wound: 0.,
            tack: Tack::default(),
            seat: None,
            motion: Default::default(),
            controls: Controls::default(),
        }
    }

    pub(in crate::life) fn valid(&self, young: bool) -> bool {
        self.traits.valid()
            && self.trap_age.is_none_or(|n| {
                n <= storm::EXPIRES && !young && self.tamer.is_none() && self.seat.is_none()
            })
            && self.jockey.is_none_or(|id| {
                id != 0
                    && !young
                    && self.tamer.is_some()
                    && self.seat.is_none()
                    && self.tack == Tack::default()
            })
            && self.tack.valid()
            && self.temper <= 100
            && self.threshold.is_none_or(|t| t < 100)
            && (self.seat.is_none() || self.tamer.is_some() || self.threshold.is_some())
            && (0.0..1.0).contains(&self.wound)
            && self.motion.valid()
            && (self.tamer.is_some() || self.tack == Tack::default())
            && (!young || (self.tamer.is_none() && self.seat.is_none()))
    }

    pub(in crate::life) fn feed(
        &mut self,
        kind: Creature,
        item: u16,
        health: &mut u16,
        age: &mut u32,
        young: bool,
        ready: bool,
    ) -> Feed {
        let Some((heal, growth, gain, fertile)) = meal(kind, item) else {
            return Feed::Refused;
        };
        if *health == 0 {
            return Feed::Refused;
        }
        let court = fertile && !young && self.tamer.is_some() && ready && self.seat.is_none();
        let grow = growth > 0 && young && *age < crate::life::DAY as u32;
        let train = gain > 0 && self.tamer.is_none() && self.temper < temper_limit(kind);
        if !(court || grow || train || *health < self.traits.health || self.wound > 0.) {
            return Feed::Refused;
        }
        self.heal(health, heal);
        if grow {
            *age = (*age + growth).min(crate::life::DAY as u32);
        }
        self.temper = (self.temper + gain).min(temper_limit(kind));
        if court { Feed::Court } else { Feed::Ate }
    }

    fn heal(&mut self, health: &mut u16, amount: u16) {
        if *health != 0 {
            if health.saturating_add(amount) > self.traits.health {
                self.wound = 0.;
            }
            *health = health.saturating_add(amount).min(self.traits.health);
        }
    }

    pub(in crate::life) fn regenerate(&mut self, health: &mut u16, roll: u64) {
        if mix(roll ^ 0x972e_3c17).is_multiple_of(900) {
            self.heal(health, 1);
        }
    }

    pub(in crate::life) fn physical_damage(&mut self, amount: u8) -> u8 {
        let hit = self
            .tack
            .material()
            .map_or(f32::from(amount), |armor| armor.damage(amount));
        let total = self.wound + hit;
        self.wound = total.fract();
        total as u8
    }

    pub(in crate::life) fn can_equip(&self, young: bool, actor: Option<u64>) -> bool {
        !young
            && self.jockey.is_none()
            && self.tamer.is_some()
            && self.seat.is_none_or(|seat| Some(seat.owner) == actor)
    }

    /// The same operation serves hand use and dispensers. The caller
    /// consumes the source only after the complete move succeeds.
    pub(in crate::life) fn equip(&mut self, stack: Stack, young: bool) -> bool {
        if !self.can_equip(young, None) {
            return false;
        }
        let Some(slot) = TackSlot::payload(stack) else {
            return false;
        };
        self.tack.exchange(slot, None, &mut Some(stack))
    }

    pub(in crate::life) fn shear(&mut self) -> Option<Stack> {
        if self.seat.is_some() {
            return None;
        }
        self.tack.armor.take().or_else(|| self.tack.saddle.take())
    }
}
