//! Horse traits and tack belong to the animal. The ordinary creature body
//! carries age, current health and coat. Only the host handles the rider.
use crate::{Stack, environment::mix, life::Creature};
use serde::{Deserialize, Serialize};

mod care;
mod collision;
mod mounted;
mod strider;
pub(in crate::life) use care::load;
pub use care::tack_in_reach;
mod gear;
mod genetics;
mod herds;
mod riding;
mod storm;
mod view;
pub use view::{Appearance, HorseView};
#[cfg(test)]
mod tests;

pub use collision::{SEAT, seat};
pub(in crate::life) use collision::{clear_seat, exit, room_for_passenger, room_for_rider};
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
    // No slots means no chest. Removing a saddle never removes a chest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(in crate::life) cargo: Vec<Option<Stack>>,
    // Llamas keep a bred strength even before they carry their first chest.
    // Wild and legacy animals use the existing stable draw until handled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) strength: Option<u8>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rear: Option<riding::Seat>,
    #[serde(default, skip_serializing_if = "riding::empty")]
    extra: [Option<riding::Seat>; 2],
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
    /// Adult animals that share saddle and body-slot handling.
    pub fn tack_mount(self) -> bool {
        self.tack_station() || matches!(self, Self::Strider | Self::HappyGhast)
    }

    /// A harness and a Strider saddle are put on and removed by hand.
    pub fn tack_station(self) -> bool {
        self.horse_mount() || self.nautilus() || self.camel()
    }

    pub(in crate::life) fn inherits_horse_traits(self) -> bool {
        matches!(self, Self::Horse | Self::Donkey | Self::Mule) || self.llama()
    }

    pub(super) fn llama(self) -> bool {
        matches!(self, Self::Llama | Self::TraderLlama)
    }

    /// Maximum storage capacity. A llama has one column per strength point.
    pub fn pack_slots(self) -> u8 {
        if matches!(self, Self::Donkey | Self::Mule) || self.llama() {
            15
        } else {
            0
        }
    }

    /// Valid sizes for a visible, attached chest. Zero always means no chest.
    pub fn supports_pack(self, slots: u8) -> bool {
        slots != 0
            && (slots == self.pack_slots() || self.llama() && matches!(slots, 3 | 6 | 9 | 12))
    }

    pub fn camel(self) -> bool {
        matches!(self, Self::Camel | Self::CamelHusk)
    }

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
    meal(kind, item).is_some_and(|(_, _, _, court)| court || kind == Creature::ZombieHorse)
}

pub(super) fn llama_strength(horse: Option<&Horse>, seed: u64, id: u64) -> u8 {
    horse.and_then(|h| h.strength).unwrap_or_else(|| {
        // Keep the strength previously observed by wild wolves. Four percent
        // of rolls draw from all five strengths, the rest from one to three.
        let roll = mix(seed ^ id);
        1 + ((roll >> 8) % if roll.is_multiple_of(25) { 5 } else { 3 }) as u8
    })
}

pub(super) fn calf_strength(a: u8, b: u8, roll: u64) -> u8 {
    let base = 1 + (mix(roll ^ 0x5473_cae2) % u64::from(a.max(b))) as u8;
    (base + u8::from(mix(roll ^ 0xbac6_d80c) % 100 < 3)).min(5)
}

impl Horse {
    pub(super) fn with_stock_movement(health: u16) -> Self {
        Self::new(Traits {
            health,
            speed: 0.175,
            jump: 0.5,
        })
    }

    // Animals without a birth record retain their original maximum health.
    // Only newly spawned pack animals draw a new maximum.
    pub(super) fn stock(kind: Creature, id: u64) -> Self {
        if kind.camel() {
            return Self::new(Self::CAMEL);
        }
        if kind == Creature::Strider {
            return Self::new(Self::STRIDER);
        }
        if kind == Creature::HappyGhast {
            return Self::new(Self::HAPPY_GHAST);
        }
        let (speed, jump) = match kind {
            Creature::SkeletonHorse => (0.2, Traits::wild(id).jump),
            Creature::ZombieHorse => (
                (9. + 3. * genetics::average(id ^ 0x451a_e723)) / 42.16,
                0.5 + 0.2 * genetics::average(id ^ 0x09f7_d52a),
            ),
            _ => return Self::with_stock_movement(kind.max_hp()),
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
            cargo: Vec::new(),
            strength: None,
            seat: None,
            rear: None,
            extra: [None; 2],
            motion: Default::default(),
            controls: Controls::default(),
        }
    }

    // These traits are outside the equine breeding range. Both camels
    // are tame from birth, without an owner or taming roll.
    const CAMEL: Traits = Traits {
        health: 32,
        speed: 0.09,
        jump: 0.42,
    };

    // A Strider accepts a saddle without bonding to a player. It cannot jump.
    const STRIDER: Traits = Traits {
        health: 20,
        speed: 0.175,
        jump: 0.,
    };

    const HAPPY_GHAST: Traits = Traits {
        health: 20,
        speed: 0.05,
        jump: 0.,
    };

    fn needs_no_training(&self) -> bool {
        [Self::CAMEL, Self::STRIDER, Self::HAPPY_GHAST].contains(&self.traits)
    }

    pub(in crate::life) fn tame(&self) -> bool {
        self.tamer.is_some() || self.needs_no_training()
    }

    pub(in crate::life) fn valid(&self, young: bool) -> bool {
        (self.traits.valid() || self.needs_no_training())
            && self.valid_seats()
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
            && self.strength.is_none_or(|n| (1..=5).contains(&n))
            && (self.cargo.is_empty()
                || (!young
                    && self.tamer.is_some()
                    && self.cargo.len() <= 15
                    && self.cargo.iter().flatten().all(|s| s.valid())))
            && self.temper <= 100
            && self.threshold.is_none_or(|t| t < 100)
            && (self.seat.is_none() || self.tame() || self.threshold.is_some())
            && (0.0..1.0).contains(&self.wound)
            && self.motion.valid()
            && (self.tame() || self.tack == Tack::default())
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
        if !(court || grow || train || self.injured(*health)) {
            return Feed::Refused;
        }
        self.heal(health, heal);
        if grow {
            *age = (*age + growth).min(crate::life::DAY as u32);
        }
        self.temper = (self.temper + gain).min(temper_limit(kind));
        if court { Feed::Court } else { Feed::Ate }
    }

    pub(in crate::life::wildlife) fn injured(&self, health: u16) -> bool {
        health < self.traits.health || self.wound > 0.
    }

    pub(in crate::life::wildlife) fn heal(&mut self, health: &mut u16, amount: u16) {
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
            && self.tame()
            && self.seat.is_none_or(|seat| Some(seat.owner) == actor)
    }

    fn capacity(&self, kind: Creature) -> u8 {
        if kind.llama() {
            self.strength.map_or(0, |n| 3 * n)
        } else {
            kind.pack_slots()
        }
    }

    fn attach_chest(&mut self, kind: Creature, stack: Stack) -> bool {
        let n = self.capacity(kind);
        if n == 0
            || stack.id != 54
            || stack.meta != 0
            || !self.cargo.is_empty()
            || !self.can_equip(false, None)
        {
            return false;
        }
        self.cargo.resize(usize::from(n), None);
        true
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
