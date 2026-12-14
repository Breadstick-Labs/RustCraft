//! One working wharf per Millwater world. A basket on the counter is shared
//! by all players. A new one requires a real trip from the reeds to the desk.
use super::{Aim, Body, Cell, Creature, Explorer, Life, Point, Stack, World, at, dist};
use crate::progress::Mode;
use rustcraft_voxel::{
    Block, Generator,
    millwater::{self, COUNTER, FIELD, REEDS},
};
use serde::{Deserialize, Serialize};

const REED: u16 = 124;
const BREAD: u16 = 297;
const BREAK: u64 = 100;
const LEG_LIMIT: u64 = 200;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Status {
    #[default]
    Missing,
    Ready,
    Waiting,
    Harvesting,
    Returning,
    Blocked,
    Sleeping,
    Unstaffed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Notice {
    NeedReeds,
    Empty,
    Full,
    Sold,
    WrongDesk,
}

/// Only the local player's instructions travel with their inventory.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Trail {
    pub status: Status,
    pub lead: bool,
    pub notice: Option<(Notice, u64)>,
}

impl Trail {
    fn tell(&mut self, notice: Notice, time: u64) {
        self.notice = Some((notice, time + 70));
    }
}

/// An appointment reserves a *destination*, never a crop or a payment.
/// The world is checked again at both ends of every trip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appointment {
    pub destination: Cell,
    pub until: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mill {
    pub trader: Option<u64>,
    pub herd: [Option<u64>; 2],
    pub counter: Option<Cell>,
    pub stock: u8,
    pub last_buyer: Option<u64>,
    pub appointment: Option<Appointment>,
    pub carrying: bool,
    pub status: Status,
    // Time spent outside the active area never consumes a delivery deadline.
    clock: u64,
    retry: u64,
    next_growth: u64,
    replacement: u64,
}

fn stand([x, y, z]: Cell) -> Point {
    [x as f32 + 0.5, y as f32, z as f32 + 0.5]
}

fn clear(w: &mut World, [x, y, z]: Cell) -> bool {
    w.get(x, y - 1, z).is_solid()
        && w.get(x, y, z) == Block::Air
        && w.get(x, y + 1, z) == Block::Air
}

fn behind([x, y, z]: Cell) -> Cell {
    [x, y, z - 1]
}

fn counter(w: &mut World, y: i32) -> Option<Cell> {
    let [x, z] = COUNTER;
    // Prefer the original desk. A player can move it inside the arcade,
    // but installing a second desk cannot create more stock.
    std::iter::once([x, y, z])
        .chain((-2..=-1).flat_map(|z| (23..=28).map(move |x| [x, y, z])))
        .find(|&p| at(w, p) == Block::MillCounter)
}

impl Mill {
    pub(super) fn destination(&self, id: u64, here: Point) -> Option<Point> {
        if self.trader != Some(id) {
            return None;
        }
        Some(match self.appointment {
            Some(leg) => stand(leg.destination),
            None if self.status == Status::Blocked => here,
            None => self.counter.map(behind).map(stand).unwrap_or(here),
        })
    }

    fn plant(&mut self, life: &mut Life, w: &mut World, y: i32) {
        if self.next_growth > self.clock {
            return;
        }
        self.next_growth = self.clock + 120;
        let sky = (life.daylight() * 15.).round() as u8;
        for x in REEDS {
            let p = [x, y, FIELD];
            if at(w, p) == Block::Air
                && w.get(x, y - 1, FIELD) == Block::Clay
                && w.get(x, y - 1, FIELD - 1) == Block::Water
                && w.light_at(p, sky) >= 9
            {
                life.change(w, p, Block::Sunreed);
                break;
            }
        }
    }

    fn populate(&mut self, life: &mut Life, w: &mut World, y: i32, first: bool) {
        if self.trader.is_some_and(|id| {
            !life.entities.iter().any(|e| {
                e.id == id && e.health > 0 && matches!(e.body, Body::Creature(Creature::Villager))
            })
        }) {
            self.trader = None;
            self.appointment = None;
            self.carrying = false;
            self.replacement = self.clock + 600;
        }
        if !life.rules.spawn_animals {
            return;
        }
        if first {
            for (slot, x) in self.herd.iter_mut().zip([24, 27]) {
                let p = [x, y, 8];
                if clear(w, p) {
                    life.entity(stand(p), Body::Creature(Creature::Sheep), 8);
                    *slot = Some(life.next_id);
                }
            }
        }
        if self.trader.is_none()
            && self.clock >= self.replacement
            && let Some(p) = self.counter.map(behind)
            && clear(w, p)
        {
            life.entity(stand(p), Body::Creature(Creature::Villager), 20);
            self.trader = Some(life.next_id);
        }
    }

    fn work(&mut self, life: &mut Life, w: &mut World, y: i32) {
        let now = self.clock;
        let Some(desk) = self.counter else {
            self.status = Status::Missing;
            self.appointment = None;
            return;
        };
        if self.stock > 0 {
            self.status = Status::Ready;
            return;
        }
        let Some(worker) = life.entities.iter().find(|e| Some(e.id) == self.trader) else {
            self.status = Status::Unstaffed;
            return;
        };
        if life.night() {
            self.status = Status::Sleeping;
            self.appointment = None;
            return;
        }
        if now < self.retry {
            return;
        }
        if let Some(leg) = self.appointment {
            let [x, _, _] = leg.destination;
            let reed = [x, y, FIELD];
            if !self.carrying && at(w, reed) != Block::Sunreed {
                self.appointment = None; // harvested by a player
            } else if dist(worker.at, stand(leg.destination)) <= 0.35 * 0.35
                && clear(w, leg.destination)
            {
                self.appointment = None;
                if self.carrying {
                    self.stock = 1;
                    self.carrying = false;
                    self.status = Status::Ready;
                    return;
                }
                self.carrying = life.change(w, reed, Block::Air);
            } else if now >= leg.until {
                self.status = Status::Blocked;
                self.appointment = None;
                self.retry = now + BREAK;
                return;
            } else {
                return;
            }
        }
        let destination = if self.carrying {
            self.status = Status::Returning;
            behind(desk)
        } else {
            // The miller takes the closest accessible sheaf to the desk.
            let Some(x) = REEDS
                .filter(|&x| w.get(x, y, FIELD) == Block::Sunreed && clear(w, [x, y, FIELD + 1]))
                .min_by_key(|x| x.abs_diff(desk[0]))
            else {
                self.status = Status::Waiting;
                self.retry = now + 20;
                return;
            };
            self.status = Status::Harvesting;
            [x, y, FIELD + 1]
        };
        self.appointment = Some(Appointment {
            destination,
            until: now + LEG_LIMIT,
        });
    }
}

impl Life {
    pub(super) fn tick_mill(&mut self, w: &mut World, players: &[Point]) {
        if w.generator() != Generator::Millwater
            || self.mill.is_some() && !self.time.is_multiple_of(5)
            || !players
                .iter()
                .any(|p| (p[0] - 26.).abs() < 16. && (p[2] + 2.).abs() < 16.)
        {
            return;
        }
        let y = millwater::deck(w.seed()) + 1;
        if !players
            .iter()
            .any(|p| dist(*p, stand([26, y, -2])) <= 16. * 16.)
        {
            return;
        }
        let first = self.mill.is_none();
        let mut mill = self.mill.take().unwrap_or_else(|| Mill {
            stock: 1,
            next_growth: 120,
            ..Default::default()
        });
        mill.clock += 5;
        let desk = counter(w, y);
        if mill.counter != desk {
            mill.appointment = None;
            mill.counter = desk;
            mill.retry = 0;
        }
        mill.populate(self, w, y, first);
        mill.plant(self, w, y);
        mill.work(self, w, y);
        self.mill = Some(mill);
    }

    pub(super) fn visit_mill(&self, w: &World, a: &mut Explorer) {
        if a.trail.notice.is_some_and(|(_, until)| until <= self.time) {
            a.trail.notice = None;
        }
        if w.generator() == Generator::Millwater
            && let Some(mill) = &self.mill
        {
            a.trail.lead |= mill.last_buyer.is_some();
            a.trail.status = mill.status;
        }
    }

    pub(super) fn use_counter(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        target: Cell,
    ) -> bool {
        if at(w, target) != Block::MillCounter {
            return false;
        }
        if a.mode == Mode::Creative {
            return true;
        }
        let Some(mill) = self.mill.as_mut().filter(|m| m.counter == Some(target)) else {
            a.trail.tell(Notice::WrongDesk, self.time);
            return true;
        };
        if mill.stock == 0 {
            a.trail.tell(Notice::Empty, self.time);
            return true;
        }
        let mut items = a.pack.items.clone();
        match items.belt.get_mut(aim.slot) {
            Some(Some(stack)) if stack.id == REED && stack.count >= 2 => {
                stack.count -= 2;
                if stack.count == 0 {
                    items.belt[aim.slot] = None;
                }
            }
            _ => {
                a.trail.tell(Notice::NeedReeds, self.time);
                return true;
            }
        }
        // Never charge for a partial fit, even if the first loaf would stack.
        if items
            .insert(Stack {
                count: 2,
                ..Stack::one(BREAD)
            })
            .is_some()
        {
            a.trail.tell(Notice::Full, self.time);
            return true;
        }
        a.pack.items = items;
        mill.stock -= 1;
        mill.last_buyer = Some(a.owner);
        mill.status = Status::Waiting;
        mill.retry = mill.clock + BREAK;
        a.trail.lead = true;
        a.trail.status = mill.status;
        a.trail.tell(Notice::Sold, self.time);
        true
    }
}
