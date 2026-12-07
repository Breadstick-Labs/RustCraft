//! Fixed-point explorer physics. Position is the top left of a 3 by 6 cell body.
use crate::geology::{
    BASALT, CLAY, EMPTY, GLASS, GRAVEL, ICE, LAVA, ROCK, SAND, WATER, grain, solid,
};
use crate::world::{H, W, World};

pub(crate) const UNIT: i32 = 16;
pub(crate) const BODY_W: i32 = 3;
pub(crate) const BODY_H: i32 = 6;
pub(crate) const ITEMS: [u8; 7] = [ROCK, CLAY, SAND, GRAVEL, ICE, BASALT, GLASS];
pub(crate) const FULL_HEALTH: u32 = 300;
pub(crate) const FULL_BREATH: u32 = 240;
const REACH: i32 = 10;
const ROPE_Y: i32 = -8;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Player {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) vx: i32,
    pub(crate) vy: i32,
    pub(crate) facing: i32,
    pub(crate) health: u32,
    pub(crate) breath: u32,
    pub(crate) inventory: [u32; ITEMS.len()],
    pub(crate) selected: usize,
    pub(crate) deaths: u32,
    pub(crate) rescue: bool,
}

fn index(x: i32, y: i32) -> Option<usize> {
    ((0..W as i32).contains(&x) && (0..H as i32).contains(&y)).then(|| y as usize * W + x as usize)
}

fn material(w: &World, x: i32, y: i32) -> u8 {
    index(x, y).map_or(EMPTY, |i| w.cells[i])
}

fn blocks(k: u8) -> bool {
    solid(k) || grain(k)
}

fn body(x: i32, y: i32) -> impl Iterator<Item = (i32, i32)> {
    let rows = y.div_euclid(UNIT)..=(y + BODY_H * UNIT - 1).div_euclid(UNIT);
    let cols = x.div_euclid(UNIT)..=(x + BODY_W * UNIT - 1).div_euclid(UNIT);
    rows.flat_map(move |row| cols.clone().map(move |col| (col, row)))
}

fn hot(w: &World, x: i32, y: i32) -> bool {
    // Lava radiates two cells beyond the body. Hot rock hurts on contact.
    (-2..BODY_H + 2).any(|dy| {
        (-2..BODY_W + 2).any(|dx| {
            index(x + dx, y + dy).is_some_and(|i| {
                w.cells[i] == LAVA
                    || ((-1..=BODY_W).contains(&dx)
                        && (-1..=BODY_H).contains(&dy)
                        && w.heat[i] >= 155)
            })
        })
    })
}

impl Player {
    pub(crate) fn spawn(w: &World) -> Self {
        let mut p = Self {
            x: 0,
            y: 0,
            vx: 0,
            vy: 0,
            facing: 1,
            health: FULL_HEALTH,
            breath: FULL_BREATH,
            inventory: [0; ITEMS.len()],
            selected: 0,
            deaths: 0,
            rescue: false,
        };
        p.find_spawn(w);
        p
    }

    fn find_spawn(&mut self, w: &World) {
        let terrace = w.terrain.spawn as i32 - BODY_W / 2;
        for distance in 0..W as i32 {
            for x in [terrace - distance, terrace + distance] {
                if !(0..=W as i32 - BODY_W).contains(&x) {
                    continue;
                }
                for foot in 0..H as i32 {
                    let y = foot - BODY_H;
                    if (x..x + BODY_W).all(|col| blocks(material(w, col, foot)))
                        && body(x * UNIT, y * UNIT).all(|(col, row)| material(w, col, row) == EMPTY)
                        && !hot(w, x, y)
                    {
                        self.x = x * UNIT;
                        self.y = y * UNIT;
                        self.rescue = false;
                        return;
                    }
                }
            }
        }
        // Even a legacy island filled entirely with fluid has a dry emergency
        // rope above its terrace. The rope never writes to a geology plane.
        self.x = terrace * UNIT;
        self.y = (ROPE_Y - BODY_H) * UNIT;
        self.rescue = true;
    }

    fn respawn(&mut self, w: &World) {
        self.find_spawn(w);
        self.vx = 0;
        self.vy = 0;
        self.health = FULL_HEALTH;
        self.breath = FULL_BREATH;
        self.deaths = self.deaths.saturating_add(1);
    }

    fn clear(&self, w: &World, x: i32, y: i32) -> bool {
        x >= 0
            && x <= (W as i32 - BODY_W) * UNIT
            && y >= -32 * UNIT
            && y <= (H as i32 - BODY_H) * UNIT
            && body(x, y).all(|(col, row)| {
                !blocks(material(w, col, row))
                    && !(self.rescue && row == ROPE_Y && (col - w.terrain.spawn as i32).abs() <= 3)
            })
    }

    pub(crate) fn grounded(&self, w: &World) -> bool {
        !self.clear(w, self.x, self.y + 1)
    }

    pub(crate) fn step(&mut self, w: &World, walk: i32, swim: i32, jump: bool) {
        // A moving roof or bank may enter the player's previous position.
        if !self.clear(w, self.x, self.y) {
            let escape = (1..=BODY_H)
                .flat_map(|d| [(0, -d), (-d, 0), (d, 0)])
                .map(|(dx, dy)| (self.x + dx * UNIT, self.y + dy * UNIT))
                .find(|&(x, y)| self.clear(w, x, y));
            if let Some((x, y)) = escape {
                self.x = x;
                self.y = y;
                self.vy = 0;
            } else {
                self.respawn(w);
                return;
            }
        }
        let cx = (self.x + BODY_W * UNIT / 2).div_euclid(UNIT);
        let row = self.y.div_euclid(UNIT);
        let wet = material(w, cx, row + BODY_H / 2) == WATER;
        let speed = if wet { 6 } else { 10 };
        let target = walk.clamp(-1, 1) * speed;
        self.vx += (target - self.vx).clamp(-3, 3);
        if walk != 0 {
            self.facing = walk.signum();
        }
        for _ in 0..self.vx.abs() {
            let next = self.x + self.vx.signum();
            if self.clear(w, next, self.y) {
                self.x = next;
            } else if self.grounded(w)
                && self.clear(w, self.x, self.y - UNIT)
                && self.clear(w, next, self.y - UNIT)
            {
                self.y -= UNIT;
                self.x = next;
            } else {
                self.vx = 0;
                break;
            }
        }
        if wet {
            // At rest buoyancy lifts the body until its waist breaks the surface.
            let target = match swim.signum() {
                -1 => -11,
                1 => 9,
                _ => -3,
            };
            self.vy += (target - self.vy).clamp(-3, 3);
        } else if jump && self.grounded(w) {
            self.vy = -22;
        } else {
            self.vy = (self.vy + 2).min(25);
        }
        for _ in 0..self.vy.abs() {
            let next = self.y + self.vy.signum();
            if !self.clear(w, self.x, next) {
                self.vy = 0;
                break;
            }
            self.y = next;
        }
        let x = self.x.div_euclid(UNIT);
        let y = self.y.div_euclid(UNIT);
        let head = material(w, (self.x + BODY_W * UNIT / 2).div_euclid(UNIT), y + 1);
        self.breath = if head == WATER {
            self.breath.saturating_sub(1)
        } else {
            (self.breath + 5).min(FULL_BREATH)
        };
        let damage = if hot(w, x, y) {
            4
        } else if self.breath == 0 {
            2
        } else {
            0
        };
        if damage > 0 {
            self.health = self.health.saturating_sub(damage);
        } else if w.tick.is_multiple_of(10) && self.breath == FULL_BREATH {
            self.health = (self.health + 1).min(FULL_HEALTH);
        }
        if self.health == 0 {
            self.respawn(w);
        }
    }

    pub(crate) fn in_reach(&self, x: i32, y: i32) -> bool {
        if index(x, y).is_none() {
            return false;
        }
        let dx = x * UNIT + UNIT / 2 - (self.x + BODY_W * UNIT / 2);
        let dy = y * UNIT + UNIT / 2 - (self.y + BODY_H * UNIT / 2);
        dx * dx + dy * dy <= (REACH * UNIT).pow(2)
    }

    pub(crate) fn mine(&mut self, w: &mut World, x: i32, y: i32) -> u32 {
        if !self.in_reach(x, y) {
            return 0;
        }
        let mut mined = 0;
        for row in y - 1..=y + 1 {
            for col in x - 1..=x + 1 {
                if self.in_reach(col, row) {
                    let i = row as usize * W + col as usize;
                    if let Some(slot) = ITEMS.iter().position(|&k| k == w.cells[i]) {
                        w.replace_material(i, EMPTY);
                        self.inventory[slot] += 1;
                        mined += 1;
                    }
                }
            }
        }
        mined
    }

    pub(crate) fn place(&mut self, w: &mut World, x: i32, y: i32) -> bool {
        if !self.in_reach(x, y)
            || self.inventory[self.selected] == 0
            || material(w, x, y) != EMPTY
            || body(self.x, self.y).any(|cell| cell == (x, y))
        {
            return false;
        }
        w.replace_material(y as usize * W + x as usize, ITEMS[self.selected]);
        self.inventory[self.selected] -= 1;
        true
    }
}
