use serde::{Deserialize, Serialize};

pub(crate) enum Hazard {
    Contact,
    Burn,
    Drown,
}

/// Water extinguishes an existing burn. Temporary immunity only suppresses
/// damage while the remaining time continues to count down.
pub(crate) enum Burn {
    Exposed,
    Protected,
    Quench,
}

/// Resolved damage after mitigation and temporary hearts.
#[derive(Default)]
pub(crate) struct Impact {
    pub damage: f32,
    pub physical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Vitals {
    /// Java's rounded-up HUD value. Use exact_health for simulation.
    pub health: u8,
    pub food: u8,
    pub saturation: f32,
    exhaustion: f32,
    pub air: i16,
    pub fire_ticks: u16,
    food_timer: u8,
    #[serde(default)]
    health_gap: f32,
    #[serde(default)]
    peaceful_ticks: u8,
    hurt_ticks: u8,
    last_hit: u8,
    // Only the host resolves hurt immunity. Preserve the legacy whole-point
    // field and positional peer layout even after a half-point hit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    half_hit: bool,
    // Reset on bed entry. Healing later in the same tick must not erase a hit.
    #[serde(skip)]
    pub(crate) damaged_since_rest: bool,
}

// Saves and web JSON retain fractional HP. Postcard peers and older
// positional checkpoints use the original nine fields in this order.
impl Serialize for Vitals {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            return Self::serialize(self, s);
        }
        (
            self.health,
            self.food,
            self.saturation,
            self.exhaustion,
            self.air,
            self.fire_ticks,
            self.food_timer,
            self.hurt_ticks,
            self.last_hit,
        )
            .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Vitals {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if d.is_human_readable() {
            let saved = Self::deserialize(d)?;
            if !(0.0..1.0).contains(&saved.health_gap) {
                return Err(serde::de::Error::custom("invalid fractional health"));
            }
            return Ok(saved);
        }
        Ok(Self::from(PositionalVitals::deserialize(d)?))
    }
}

// Both Postcard v2 and the compact network view carry these nine values.
// The save adapter keeps the tuple even if live vitals later grow.
pub(crate) type PositionalVitals = (u8, u8, f32, f32, i16, u16, u8, u8, u8);
impl From<PositionalVitals> for Vitals {
    fn from(values: PositionalVitals) -> Self {
        let (
            health,
            food,
            saturation,
            exhaustion,
            air,
            fire_ticks,
            food_timer,
            hurt_ticks,
            last_hit,
        ) = values;
        Self {
            health,
            food,
            saturation,
            exhaustion,
            air,
            fire_ticks,
            food_timer,
            hurt_ticks,
            last_hit,
            ..Self::default()
        }
    }
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: 20,
            food: 20,
            saturation: 5.0,
            exhaustion: 0.0,
            air: 300,
            fire_ticks: 0,
            food_timer: 0,
            health_gap: 0.0,
            peaceful_ticks: 0,
            hurt_ticks: 0,
            last_hit: 0,
            half_hit: false,
            damaged_since_rest: false,
        }
    }
}

// The recovery counter is idle while dead. Reserve values above its
// 0..=20 live range for terminal causes so existing peers and saves keep
// the same layout. Respawn replaces the entire Vitals record.
#[derive(Clone, Copy)]
pub(crate) enum FatalHit {
    Mob(crate::life::Creature),
    Arrow,
    Blast,
    Stalactite,
    Stalagmite,
    Anvil,
    Harming,
    WitchPotion,
    Fall,
}

impl Vitals {
    pub fn hurt_phase(&self) -> f32 {
        if self.health == 0 {
            return 0.;
        }
        f32::from(self.hurt_ticks.min(20).saturating_sub(10)) / 10.
    }

    pub(crate) fn fatal(&mut self, source: FatalHit) {
        if self.health != 0 {
            return;
        }
        use crate::life::Creature::*;
        self.hurt_ticks = match source {
            FatalHit::Arrow => 21,
            FatalHit::Blast => 22,
            FatalHit::Stalactite => 36,
            FatalHit::Stalagmite => 37,
            FatalHit::Anvil => 38,
            FatalHit::Harming => 44,
            FatalHit::WitchPotion => 46,
            FatalHit::Fall => 45,
            FatalHit::Mob(kind) => match kind {
                Zombie => 23,
                Spider => 24,
                CaveSpider => 25,
                Wolf => 26,
                Slime => 27,
                MagmaCube => 28,
                Silverfish => 29,
                Enderman => 30,
                Blaze => 31,
                Pigman => 32,
                Bee => 33,
                Pufferfish => 34,
                Husk => 39,
                Drowned => 40,
                Frostbite => 41,
                Endermite => 42,
                WitherSkeleton => 43,
                _ => 35,
            },
        };
    }

    pub fn death_message(&self) -> &'static str {
        match self.hurt_ticks {
            21 => "Struck by an arrow",
            22 => "Caught in an explosion",
            23 => "Slain by a zombie",
            24 => "Slain by a spider",
            25 => "Bitten by a cave spider",
            26 => "Mauled by a wolf",
            27 => "Slain by a slime",
            28 => "Slain by a magma cube",
            29 => "Slain by a silverfish",
            30 => "Slain by an enderman",
            31 => "Slain by a blaze",
            32 => "Slain by a zombified piglin",
            33 => "Stung by a bee",
            34 => "Stung by a pufferfish",
            35 => "Slain by a creature",
            36 => "Skewered by a falling stalactite",
            37 => "Impaled on a stalagmite",
            38 => "Squashed by a falling anvil",
            39 => "Slain by a husk",
            40 => "Slain by a drowned",
            41 => "Slain by a frostbite",
            42 => "Bitten by an endermite",
            43 => "Slain by a wither skeleton",
            44 => "Killed by a Potion of Harming",
            45 => "Fell from a height",
            46 => "Killed by a witch's potion",
            _ if self.air <= 0 => "Ran out of air",
            _ if self.fire_ticks > 0 => "Died while burning",
            _ if self.food == 0 => "Died while starving",
            _ => "You died",
        }
    }

    pub fn sprint_allowed(&self) -> bool {
        self.food > 6 && self.health > 0
    }
    pub fn exhaust(&mut self, amount: f32) {
        if amount.is_finite() && amount > 0.0 {
            self.exhaustion = (self.exhaustion + amount).min(40.0)
        }
    }
    pub fn eat(&mut self, points: u8, modifier: f32) -> bool {
        self.eat_meal(points, modifier, false)
    }
    pub(crate) fn eat_meal(&mut self, points: u8, modifier: f32, allow_full: bool) -> bool {
        if (self.food >= 20 && !allow_full) || self.health == 0 {
            return false;
        }
        self.food = self.food.saturating_add(points).min(20);
        self.saturation =
            (self.saturation + f32::from(points) * modifier * 2.0).min(f32::from(self.food));
        true
    }
    pub fn exact_health(&self) -> f32 {
        (f32::from(self.health) - self.health_gap).max(0.)
    }

    fn set_health(&mut self, hp: f32) {
        let hp = hp.clamp(0., 20.);
        self.health = hp.ceil() as u8;
        self.health_gap = f32::from(self.health) - hp;
    }

    pub(crate) fn heal(&mut self, points: u8) {
        if self.health > 0 {
            self.set_health(self.exact_health() + f32::from(points));
        }
    }
    pub fn hit(&mut self, damage: u8) {
        let applied = self.accept_hit(f32::from(damage));
        self.lose_health(applied);
    }

    fn lose_health(&mut self, damage: f32) {
        if damage > 0. && self.health > 0 {
            self.damaged_since_rest = true;
            self.set_health(self.exact_health() - damage);
        }
    }

    pub(crate) fn apply_impact(&mut self, hit: Impact) {
        if hit.physical && hit.damage > 0. {
            self.exhaust(0.1);
        }
        self.lose_health(hit.damage);
    }

    pub(crate) fn accept_hit(&mut self, damage: f32) -> f32 {
        if damage == 0. || self.health == 0 {
            return 0.;
        }
        let applied = if self.hurt_ticks > 10 {
            let previous = f32::from(self.last_hit) + if self.half_hit { 0.5 } else { 0. };
            (damage - previous).max(0.)
        } else {
            self.hurt_ticks = 20;
            damage
        };
        if applied > 0. {
            self.last_hit = damage as u8;
            self.half_hit = damage.fract() != 0.;
        }
        applied
    }

    /// One 20 Hz survival tick. The caller supplies actual contact with water, fire and lava.
    pub fn tick(
        &mut self,
        difficulty: Difficulty,
        submerged: bool,
        wet: bool,
        fire: bool,
        lava: bool,
    ) {
        self.tick_hazards(
            submerged,
            if wet { Burn::Quench } else { Burn::Exposed },
            u8::from(fire),
            lava,
            |damage, source| Impact {
                damage,
                physical: matches!(source, Hazard::Contact),
            },
        );
        self.tick_food(
            crate::rules::ServerRules {
                difficulty,
                ..Default::default()
            },
            |damage| damage,
        );
    }
    pub(crate) fn tick_hazards(
        &mut self,
        submerged: bool,
        burn: Burn,
        fire: u8,
        lava: bool,
        mut reduce: impl FnMut(f32, Hazard) -> Impact,
    ) {
        if self.health == 0 {
            return;
        }
        self.hurt_ticks = self.hurt_ticks.saturating_sub(1);
        if submerged {
            self.air -= 1;
            if self.air <= -20 {
                self.air = 0;
                let d = self.accept_hit(2.);
                self.apply_impact(reduce(d, Hazard::Drown));
            }
        } else {
            self.air = 300
        }
        let heat = if lava {
            self.fire_ticks = 300;
            4
        } else if fire > 0 {
            self.fire_ticks = 160;
            fire
        } else if matches!(burn, Burn::Quench) {
            self.fire_ticks = 0;
            0
        } else if self.fire_ticks > 0 {
            let burning = matches!(burn, Burn::Exposed) && self.fire_ticks.is_multiple_of(20);
            self.fire_ticks -= 1;
            u8::from(burning)
        } else {
            0
        };
        let accepted = self.accept_hit(f32::from(heat));
        let source = if fire > 0 || lava {
            Hazard::Contact
        } else {
            Hazard::Burn
        };
        self.apply_impact(reduce(accepted, source));
    }

    pub(crate) fn tick_food(
        &mut self,
        rules: crate::rules::ServerRules,
        spend_absorption: impl FnOnce(f32) -> f32,
    ) {
        // A lethal contact wins even when natural recovery is due on this tick.
        if self.health == 0 {
            return;
        }
        let difficulty = rules.difficulty;
        // Peaceful recovery runs alongside food-based regeneration.
        self.peaceful_ticks = (self.peaceful_ticks + 1) % 20;
        if rules.natural_regeneration && difficulty == Difficulty::Peaceful {
            if self.peaceful_ticks.is_multiple_of(10) && self.food < 20 {
                self.food += 1;
            }
            if self.peaceful_ticks == 0 {
                self.heal(1);
                // Peaceful grants a whole point even at full health. The
                // threshold is checked before the pulse, unlike eating.
                if self.saturation < 20. {
                    self.saturation += 1.;
                }
            }
        }
        if self.exhaustion > 4.0 {
            self.exhaustion -= 4.0;
            if self.saturation > 0.0 {
                self.saturation = (self.saturation - 1.0).max(0.0)
            } else if difficulty != Difficulty::Peaceful {
                self.food = self.food.saturating_sub(1)
            }
        }
        if rules.natural_regeneration && self.food >= 18 && self.exact_health() < 20. {
            let fast = self.food == 20 && self.saturation > 0.0;
            // Eating can switch to the fast interval mid-count.
            self.food_timer = self.food_timer.saturating_add(1);
            let interval = if fast { 10 } else { 80 };
            if self.food_timer >= interval {
                let cost = if fast { self.saturation.min(6.0) } else { 6.0 };
                self.exhaust(cost);
                self.set_health(self.exact_health() + cost / 6.);
                self.food_timer = 0;
            }
        } else if self.food == 0 {
            self.food_timer = self.food_timer.saturating_add(1);
            if self.food_timer >= 80 {
                let floor = match difficulty {
                    Difficulty::Hard => 0,
                    Difficulty::Normal => 1,
                    // A difficulty change can leave the bar empty, especially
                    // with natural recovery disabled.
                    Difficulty::Easy | Difficulty::Peaceful => 10,
                };
                if self.health > floor {
                    // Starvation bypasses armor and Resistance, but still
                    // spends golden hearts before ordinary health.
                    let accepted = self.accept_hit(1.);
                    self.lose_health(spend_absorption(accepted));
                }
                self.food_timer = 0;
            }
        } else {
            self.food_timer = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance(v: &mut Vitals, ticks: usize) {
        for _ in 0..ticks {
            v.tick(Difficulty::Normal, false, false, false, false);
        }
    }

    #[test]
    fn saturated_healing_spends_at_most_six_and_stops_at_full_health() {
        let mut v = Vitals {
            health: 18,
            saturation: 12.,
            ..Vitals::default()
        };
        advance(&mut v, 9);
        assert_eq!((v.health, v.exhaustion), (18, 0.));
        advance(&mut v, 1);
        assert_eq!((v.health, v.exhaustion), (19, 6.));
        advance(&mut v, 10);
        assert_eq!((v.health, v.exhaustion), (20, 8.));
        advance(&mut v, 100);
        assert_eq!((v.health, v.saturation, v.exhaustion), (20, 10., 4.));
    }

    #[test]
    fn small_saturation_payments_add_up_without_rounding_each_pulse() {
        let mut v = Vitals {
            health: 15,
            saturation: 3.,
            ..Vitals::default()
        };
        advance(&mut v, 10);
        assert_eq!((v.exact_health(), v.exhaustion), (15.5, 3.));
        advance(&mut v, 10);
        assert_eq!((v.health, v.exhaustion), (16, 6.));
        advance(&mut v, 10);
        assert_eq!((v.health, v.saturation, v.exhaustion), (17, 2., 4.));
    }

    #[test]
    fn fractional_health_survives_damage_and_save_reload() {
        let mut v = Vitals {
            health: 1,
            saturation: 3.,
            ..Vitals::default()
        };
        advance(&mut v, 10);
        v.hit(1);
        let saved = serde_json::to_value(&v).unwrap();
        let mut restored: Vitals = serde_json::from_value(saved).unwrap();
        assert_eq!((restored.health, restored.exact_health()), (1, 0.5));
        restored.lose_health(1.);
        assert_eq!(restored.health, 0);
    }

    #[test]
    fn fractional_saves_cannot_create_or_conceal_hit_points() {
        let mut saved = serde_json::to_value(Vitals::default()).unwrap();
        for gap in [-0.5, 1., 10.] {
            saved["health_gap"] = gap.into();
            assert!(serde_json::from_value::<Vitals>(saved.clone()).is_err());
        }
        saved.as_object_mut().unwrap().remove("health_gap");
        assert_eq!(
            serde_json::from_value::<Vitals>(saved)
                .unwrap()
                .exact_health(),
            20.
        );
    }

    #[test]
    fn rounded_full_hearts_still_receive_the_last_fraction() {
        let mut v = Vitals {
            health: 19,
            saturation: 3.,
            ..Vitals::default()
        };
        advance(&mut v, 10);
        assert_eq!((v.health, v.exact_health()), (20, 19.5));
        advance(&mut v, 10);
        assert_eq!(v.exact_health(), 20.);
    }

    #[test]
    fn slow_healing_requires_nine_drumsticks_and_resets_when_hungry() {
        for food in 18..=20 {
            let mut v = Vitals {
                health: 18,
                food,
                saturation: 0.,
                ..Vitals::default()
            };
            advance(&mut v, 79);
            assert_eq!(v.health, 18);
            v.food = 17;
            advance(&mut v, 100);
            v.food = food;
            advance(&mut v, 79);
            assert_eq!(v.health, 18);
            advance(&mut v, 1);
            assert_eq!((v.health, v.exhaustion), (19, 6.));
            advance(&mut v, 1);
            assert_eq!(v.food, food - 1);
        }
    }

    #[test]
    fn eating_mid_interval_and_reloading_cannot_strand_the_timer() {
        let mut v = Vitals {
            health: 19,
            food: 18,
            saturation: 0.,
            ..Vitals::default()
        };
        advance(&mut v, 45);
        assert!(v.eat(6, 0.8));
        let mut restored: Vitals =
            serde_json::from_value(serde_json::to_value(v).unwrap()).unwrap();
        advance(&mut restored, 1);
        assert_eq!(restored.health, 20);
    }

    #[test]
    fn peaceful_starvation_survives_a_rule_change_with_an_empty_food_bar() {
        let mut v = Vitals {
            health: 12,
            food: 0,
            saturation: 0.,
            ..Vitals::default()
        };
        advance(&mut v, 79);
        let mut v: Vitals = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        let rules = crate::rules::ServerRules {
            difficulty: Difficulty::Peaceful,
            natural_regeneration: false,
            ..Default::default()
        };
        let tick = |v: &mut Vitals| {
            v.tick_hazards(false, Burn::Exposed, 0, false, |d, _| Impact {
                damage: d,
                physical: false,
            });
            v.tick_food(rules, |d| d);
        };
        tick(&mut v);
        assert_eq!((v.health, v.food, v.saturation), (11, 0, 0.));
        for _ in 0..79 {
            tick(&mut v);
        }
        assert_eq!(v.health, 11);
        tick(&mut v);
        assert_eq!(v.health, 10);
        for _ in 0..80 {
            tick(&mut v);
        }
        assert_eq!((v.health, v.food, v.exhaustion), (10, 0, 0.));
        for _ in 0..20 {
            v.tick(Difficulty::Peaceful, false, false, false, false);
        }
        assert_eq!((v.health, v.food, v.saturation), (11, 2, 1.));
    }

    #[test]
    fn peaceful_refills_saturation_once_per_second_even_at_full_health() {
        let mut v = Vitals {
            food: 18,
            saturation: 0.,
            ..Vitals::default()
        };
        let tick = |v: &mut Vitals| v.tick(Difficulty::Peaceful, false, false, false, false);
        for _ in 0..19 {
            tick(&mut v);
        }
        assert_eq!((v.food, v.saturation), (19, 0.));
        let mut v: Vitals = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        tick(&mut v);
        assert_eq!((v.food, v.saturation, v.exhaustion), (20, 1., 0.));
        for _ in 0..400 {
            tick(&mut v);
        }
        assert_eq!(v.saturation, 20.);
        v.saturation = 19.5;
        for _ in 0..40 {
            tick(&mut v);
        }
        assert_eq!(v.saturation, 20.5);
        v.saturation = 0.;
        advance(&mut v, 40);
        assert_eq!(v.saturation, 0.);
    }

    #[test]
    fn peaceful_recovery_precedes_exhaustion_and_saturated_healing() {
        let mut v = Vitals {
            health: 15,
            saturation: 0.,
            peaceful_ticks: 19,
            food_timer: 19,
            ..Vitals::default()
        };
        let mut tired = v.clone();
        tired.exhaust(5.);
        for player in [&mut v, &mut tired] {
            player.tick(Difficulty::Peaceful, false, false, false, false);
        }
        assert_eq!(
            (v.exact_health(), v.saturation, v.exhaustion),
            (16. + 1. / 6., 1., 1.)
        );
        assert_eq!(
            (tired.exact_health(), tired.saturation, tired.exhaustion),
            (16., 0., 1.)
        );
    }

    #[test]
    fn peaceful_recovery_is_independent_and_never_revives_the_dead() {
        for (health, expected) in [(0, 0), (15, 16)] {
            let mut v = Vitals {
                health,
                food: 0,
                saturation: 0.,
                ..Vitals::default()
            };
            for _ in 0..20 {
                v.tick(Difficulty::Peaceful, false, false, false, false);
            }
            assert_eq!(v.health, expected);
            assert_eq!(v.food, if health == 0 { 0 } else { 2 });
        }
    }
}
