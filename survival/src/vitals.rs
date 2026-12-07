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
        if self.food >= 20 || self.health == 0 {
            return false;
        }
        self.food = self.food.saturating_add(points).min(20);
        self.saturation =
            (self.saturation + f32::from(points) * modifier * 2.0).min(f32::from(self.food));
        true
    }
    pub fn hit(&mut self, damage: u8) {
        let applied = self.accept_hit(damage);
        self.health = self.health.saturating_sub(applied);
    }
    pub(crate) fn accept_hit(&mut self, damage: u8) -> u8 {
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
            self.exhaust(0.3);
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
        if self.health == 0 {
            return;
        }
        self.hurt_ticks = self.hurt_ticks.saturating_sub(1);
        if submerged {
            self.air -= 1;
            if self.air <= -20 {
                self.air = 0;
                self.hit(2);
            }
        } else {
            self.air = 300
        }
        if lava {
            self.fire_ticks = 300;
            self.hit(4)
        } else if fire {
            self.fire_ticks = 160;
            self.hit(1)
        } else if wet {
            self.fire_ticks = 0
        } else if self.fire_ticks > 0 {
            if self.fire_ticks.is_multiple_of(20) {
                self.hit(1)
            }
            self.fire_ticks -= 1;
        }
        if self.exhaustion > 4.0 {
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
