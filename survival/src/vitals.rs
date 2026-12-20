use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vitals {
    pub health: u8,
    pub food: u8,
    pub saturation: f32,
    exhaustion: f32,
    pub air: i16,
    pub fire_ticks: u16,
    food_timer: u8,
    hurt_ticks: u8,
    last_hit: u8,
    // Reset on bed entry. Healing later in the same tick must not erase a hit.
    #[serde(skip)]
    pub(crate) damaged_since_rest: bool,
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
            hurt_ticks: 0,
            last_hit: 0,
            damaged_since_rest: false,
        }
    }
}

impl Vitals {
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
    pub(crate) fn heal(&mut self, points: u8) {
        if (1..20).contains(&self.health) {
            self.health = self.health.saturating_add(points).min(20);
        }
    }
    pub fn hit(&mut self, damage: u8) {
        let applied = self.accept_hit(damage, false);
        self.lose_health(applied);
    }
    pub(crate) fn lose_health(&mut self, damage: u8) {
        self.damaged_since_rest |= damage > 0 && self.health > 0;
        self.health = self.health.saturating_sub(damage);
    }
    /// Only a distinct, armor-eligible impact has an exertion cost.
    /// Falling, drowning, starvation and lingering effects bypass it.
    pub(crate) fn accept_hit(&mut self, damage: u8, physical: bool) -> u8 {
        if damage == 0 || self.health == 0 {
            return 0;
        }
        let applied = if self.hurt_ticks > 10 {
            damage.saturating_sub(self.last_hit)
        } else {
            self.hurt_ticks = 20;
            damage
        };
        if applied > 0 {
            self.last_hit = damage;
            if physical {
                self.exhaust(0.1);
            }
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
        self.tick_with_heat(difficulty, submerged, wet, fire, lava, |damage, _| damage);
    }
    pub(crate) fn tick_with_heat(
        &mut self,
        difficulty: Difficulty,
        submerged: bool,
        wet: bool,
        fire: bool,
        lava: bool,
        mut reduce: impl FnMut(u8, bool) -> u8,
    ) {
        if self.health == 0 {
            return;
        }
        self.hurt_ticks = self.hurt_ticks.saturating_sub(1);
        if submerged {
            self.air -= 1;
            if self.air <= -20 {
                self.air = 0;
                let d = self.accept_hit(2, false);
                self.lose_health(reduce(d, false));
            }
        } else {
            self.air = 300
        }
        let heat = if lava {
            self.fire_ticks = 300;
            4
        } else if fire {
            self.fire_ticks = 160;
            1
        } else if wet {
            self.fire_ticks = 0;
            0
        } else if self.fire_ticks > 0 {
            let burning = self.fire_ticks.is_multiple_of(20);
            self.fire_ticks -= 1;
            u8::from(burning)
        } else {
            0
        };
        let accepted = self.accept_hit(heat, fire || lava);
        self.lose_health(reduce(accepted, fire || lava));
        // A lethal contact wins even when natural recovery is due on this tick.
        if self.health == 0 {
            return;
        }
        if self.exhaustion >= 4.0 {
            self.exhaustion -= 4.0;
            if self.saturation > 0.0 {
                self.saturation = (self.saturation - 1.0).max(0.0)
            } else if difficulty != Difficulty::Peaceful {
                self.food = self.food.saturating_sub(1)
            }
        }
        if self.food >= 18 && self.health < 20 {
            self.food_timer += 1;
            if self.food_timer == 80 {
                self.health += 1;
                self.exhaust(3.0);
                self.food_timer = 0;
            }
        } else if self.food == 0 {
            self.food_timer += 1;
            if self.food_timer == 80 {
                let floor = match difficulty {
                    Difficulty::Hard => 0,
                    Difficulty::Normal => 1,
                    Difficulty::Easy => 10,
                    Difficulty::Peaceful => 20,
                };
                if self.health > floor {
                    self.hit(1)
                }
                self.food_timer = 0;
            }
        } else {
            self.food_timer = 0;
        }
    }
}
