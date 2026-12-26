//! Copper golems inspect actual inventories on the host after reaching a chest.
mod patina;
use super::*;
pub(in crate::life) use patina::Patina;
use rustcraft_voxel::ChunkPos;
use std::collections::{BTreeMap, BTreeSet};

type Halves = [Option<Cell>; 2];
const INSPECT_TICKS: u64 = 60;
const RETRY_TICKS: u64 = 140;
const REMEMBERED_CHESTS: usize = 9;
const PARCEL_LIMIT: u8 = 16;
const WALK_SPEED: f32 = 0.085;
const DISCOVERIES_PER_TICK: u8 = 8;
const APPROACHES: [(i32, i32); 5] = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];

// Route and open-window claims are rebuilt after loading. Cargo is saved
// separately so a fresh search can never repeat a completed withdrawal.
#[derive(Debug, Clone, Default)]
pub(super) struct Route {
    trip: Option<Trip>,
    visited: Vec<Halves>,
    retry_at: u64,
    stepped_at: Option<u64>,
}

impl Route {
    fn fail(&mut self, cells: Halves, now: u64) {
        if self.visited.len() == REMEMBERED_CHESTS {
            self.pause(now);
        } else {
            self.visited.push(cells);
        }
    }

    fn pause(&mut self, now: u64) {
        self.visited.clear();
        self.retry_at = now + RETRY_TICKS;
    }

    pub(super) fn claimed(&self, now: u64) -> Option<Halves> {
        if self.stepped_at != Some(now.wrapping_sub(1)) {
            return None;
        }
        let trip = self.trip.as_ref()?;
        match trip.stage {
            Stage::Inspect { end, .. } if end >= now => Some(trip.cells),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Trip {
    chest: Cell,
    cells: Halves,
    stage: Stage,
}

#[derive(Debug, Clone, Copy)]
enum Stage {
    Walk {
        stand: Point,
        attempts: u8,
        start: u64,
        last_moving: u64,
        last_position: Point,
    },
    Inspect {
        ids: [u64; 2],
        end: u64,
    },
}

pub(super) struct Work {
    // Also count the still-open chests from the previous tick. Iteration can
    // rotate among golems and the earlier inspector keeps its claim.
    claims: BTreeMap<Cell, u64>,
    searches: u8,
}

impl Work {
    pub(super) fn new(mobs: &[(usize, Mob)], brains: &BTreeMap<u64, Brain>, now: u64) -> Self {
        let claims = mobs
            .iter()
            .filter(|(_, me)| me.kind == Creature::CopperGolem)
            .filter_map(|(_, me)| Some((me.id, brains.get(&me.id)?.copper.as_ref()?.claimed(now)?)))
            .flat_map(|(id, cells)| cells.into_iter().flatten().map(move |p| (p, id)))
            .collect();
        Self {
            claims,
            searches: DISCOVERIES_PER_TICK,
        }
    }
}

pub(super) fn active(w: &World, me: Mob) -> bool {
    // The center can remain loaded while the body straddles a missing column.
    // Test residency independently of the golem's altitude.
    me.loaded_footprint(w, [me.at[0], w.min_y() as f32, me.at[2]])
}

fn reaches(w: &mut World, me: Mob, p: Cell) -> bool {
    let feet = cell(me.at);
    let dy = p[1] - feet[1];
    let dx = me.at[0] - p[0] as f32 - 0.5;
    let dz = me.at[2] - p[2] as f32 - 0.5;
    (-2..=1).contains(&dy)
        && dx.hypot(dz) <= 1.45
        && terrain::sees_loaded_device(w, above(me.at, me.eye_height()), center(p))
}

fn walk_to(w: &mut World, me: Mob, chest: Cell, tried: u8, now: u64) -> Option<Stage> {
    let [x, y, z] = chest;
    let (i, stand) = APPROACHES
        .into_iter()
        .enumerate()
        .filter(|&(i, _)| tried & (1 << i) == 0)
        .filter_map(|(i, (dx, dz))| {
            let base = [x + dx, y, z + dz];
            w.loaded_block(base)?;
            let dest = [base[0] as f32 + 0.5, y as f32, base[2] as f32 + 0.5];
            let stand = terrain::walking_landing(w, me, dest, 1., 2.9, true)?;
            reaches(w, Mob { at: stand, ..me }, chest).then_some((i, stand))
        })
        .min_by(|(_, a), (_, b)| dist(me.at, *a).total_cmp(&dist(me.at, *b)))?;
    Some(Stage::Walk {
        stand,
        attempts: tried | 1 << i,
        start: now,
        last_moving: now,
        last_position: me.at,
    })
}

fn find_chest(w: &World, me: Mob, carrying: bool, route: &Route) -> Option<Cell> {
    let [x, y, z] = cell(me.at);
    let low = ChunkPos::at(x - 32, z - 32);
    let high = ChunkPos::at(x + 32, z + 32);
    (low.x..=high.x)
        .flat_map(|cx| (low.z..=high.z).map(move |cz| ChunkPos { x: cx, z: cz }))
        .filter_map(|pos| Some((pos, w.loaded(pos)?)))
        .flat_map(|(pos, col)| col.chest_cells(pos))
        .filter(|&[px, py, pz]| (px - x).abs() <= 32 && (py - y).abs() <= 8 && (pz - z).abs() <= 32)
        .filter(|p| {
            !route
                .visited
                .iter()
                .flatten()
                .any(|c| c.as_ref() == Some(p))
        })
        .filter(|&p| {
            w.loaded_block(p).is_some_and(|b| match b.launch_id() {
                241 => !carrying,
                54 | 239 => carrying,
                _ => false,
            })
        })
        .min_by(|&a, &b| {
            dist(center(a), me.at)
                .total_cmp(&dist(center(b), me.at))
                .then_with(|| a.cmp(&b))
        })
}

// Many legacy IDs combine separate item types. The catalog distinguishes
// those types and also lists some component variants of a single type.
fn sorts_with(a: Stack, b: Stack) -> bool {
    if a.id != b.id {
        return false;
    }
    match a.id {
        373 => {
            let form = |s| crate::alchemy::Formula::read(s).map(|(_, form)| form);
            form(a) == form(b)
        }
        // Contents, instruments and poses keep the underlying item type.
        crate::alchemy::LINGERING
        | crate::alchemy::TIPPED
        | crate::fish::REEF_BUCKET..=crate::fish::PUFFER_BUCKET
        | 682
        | 704
        | 4257
        | 4309..=4316
        | 4390 => true,
        id => {
            let kind = |s: Stack| {
                crate::creative::variant_key(id, s.meta)
                    .or_else(|| crate::creative::variant_key(id, 0))
            };
            kind(a) == kind(b)
        }
    }
}

impl Life {
    pub fn copper_golem_cargo(&self, id: u64) -> Option<Stack> {
        self.copper_cargo.get(&id).copied()
    }

    pub(in crate::life) fn valid_copper_cargo(&self) -> bool {
        let cargo = &self.copper_cargo;
        if cargo.is_empty() && self.copper_weather.is_empty() {
            return true;
        }
        if cargo.values().any(|s| !s.valid() || s.count > PARCEL_LIMIT)
            || self.copper_weather.values().any(|p| !p.valid(self.time))
        {
            return false;
        }
        let owners: BTreeSet<_> = cargo
            .keys()
            .chain(self.copper_weather.keys())
            .copied()
            .collect();
        let mut seen = BTreeSet::new();
        for e in &self.entities {
            if owners.contains(&e.id)
                && (e.id == 0
                    || e.id > self.next_id
                    || !matches!(e.body, Body::Creature(Creature::CopperGolem))
                    || !seen.insert(e.id))
            {
                return false;
            }
        }
        owners == seen
            && !self
                .lodged_arrows
                .iter()
                .any(|shot| owners.contains(&shot.arrow.id))
    }

    pub(in crate::life) fn receive_copper_cargo(
        &mut self,
        actor: &Explorer,
        slot: usize,
        target: usize,
    ) -> bool {
        let e = &self.entities[target];
        if !matches!(actor.pack.items.belt.get(slot), Some(None))
            || !matches!(e.body, Body::Creature(Creature::CopperGolem))
            || e.health == 0
        {
            return false;
        }
        let (id, at) = (e.id, e.at);
        self.spill_copper_cargo(id, at)
    }

    pub(super) fn spill_copper_cargo(&mut self, id: u64, at: Point) -> bool {
        let Some(stack) = self.copper_cargo.remove(&id) else {
            return false;
        };
        if let Some(brain) = self.brains.get_mut(&id) {
            brain.copper = None;
            brain.navigation.clear_route();
            brain.next_thought = self.time;
        }
        self.drop_stack(at, stack);
        true
    }

    pub(super) fn copper_turn(&mut self, w: &mut World, s: &Senses, seated: bool, work: &mut Work) {
        let (me, now) = (s.me, s.now);
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, now));
        if brain.kind != me.kind {
            *brain = Brain::new(me, now);
        }
        if brain.alarm.is_some_and(|a| a.until > now)
            || s.lead.is_some_and(|end| dist(end, me.at) > 3.5 * 3.5)
        {
            brain.copper = None;
            brain.next_thought = now;
            return;
        }
        let mut route = brain.copper.take().unwrap_or_default();
        if route.stepped_at != Some(now.wrapping_sub(1)) {
            route.trip = None;
        }
        route.stepped_at = Some(now);
        let plan = self.copper_plan(w, s, seated, &mut route, work);
        let brain = self.brains.get_mut(&me.id).expect("golem brain");
        brain.copper = Some(route);
        if let Some(plan) = plan {
            if plan.goal != brain.plan.goal || plan.destination != brain.plan.destination {
                brain.navigation.clear_route();
            }
            // Alarm expiry normally forces a fresh plan in Brain::step.
            brain.alarm = None;
            brain.plan = plan.until(now + 1);
            brain.next_thought = now + 1;
        }
    }

    fn copper_plan(
        &mut self,
        w: &mut World,
        s: &Senses,
        seated: bool,
        route: &mut Route,
        work: &mut Work,
    ) -> Option<Plan> {
        let (me, now) = (s.me, s.now);
        if now < route.retry_at {
            return None;
        }
        let carrying = self.copper_golem_cargo(me.id).is_some();
        let mut trip = if let Some(trip) = route.trip.take() {
            trip
        } else {
            if work.searches == 0 {
                return None;
            }
            work.searches -= 1;
            let Some(chest) = find_chest(w, me, carrying, route) else {
                route.pause(now);
                return None;
            };
            let Some(cells) = self.golem_chest_halves(w, chest, carrying) else {
                route.fail([Some(chest), None], now);
                return None;
            };
            // An already-near golem need not move to a square center first.
            let stage = if reaches(w, me, chest) {
                Stage::Walk {
                    stand: me.at,
                    attempts: 0,
                    start: now,
                    last_moving: now,
                    last_position: me.at,
                }
            } else if !seated && let Some(stage) = walk_to(w, me, chest, 0, now) {
                stage
            } else {
                route.fail(cells, now);
                return None;
            };
            Trip {
                chest,
                cells,
                stage,
            }
        };
        if self.golem_chest_halves(w, trip.chest, carrying) != Some(trip.cells) {
            route.fail(trip.cells, now);
            return None;
        }
        if trip
            .cells
            .into_iter()
            .flatten()
            .any(|p| work.claims.get(&p).is_some_and(|&id| id != me.id))
        {
            route.fail(trip.cells, now);
            return None;
        }
        let near = reaches(w, me, trip.chest);
        if near && !self.golem_chest_lid_clear(w, trip.cells) {
            route.fail(trip.cells, now);
            return None;
        }
        let plan = match trip.stage {
            Stage::Inspect { ids, end } => {
                if !near || self.golem_window_ids(trip.cells) != ids {
                    route.fail(trip.cells, now);
                    return None;
                }
                if now >= end {
                    if self.move_copper_parcel(me.id, trip.cells) {
                        route.visited.clear();
                    } else {
                        route.fail(trip.cells, now);
                    }
                    return None;
                }
                Plan::wait(Goal::Rest, me.at)
            }
            Stage::Walk { .. } if near => {
                for p in trip.cells.into_iter().flatten() {
                    work.claims.insert(p, me.id);
                }
                trip.stage = Stage::Inspect {
                    ids: self.open_golem_window(w, trip.cells),
                    end: now + INSPECT_TICKS,
                };
                Plan::wait(Goal::Rest, me.at)
            }
            Stage::Walk {
                stand,
                attempts,
                start,
                mut last_moving,
                mut last_position,
            } => {
                if seated {
                    route.fail(trip.cells, now);
                    return None;
                }
                if dist(me.at, last_position) > 0.01 {
                    last_moving = now;
                    last_position = me.at;
                }
                if now - last_moving >= 50 || now - start >= 700 {
                    if let Some(stage) = walk_to(w, me, trip.chest, attempts, now) {
                        trip.stage = stage;
                        route.trip = Some(trip);
                        return None;
                    }
                    route.fail(trip.cells, now);
                    return None;
                }
                trip.stage = Stage::Walk {
                    stand,
                    attempts,
                    start,
                    last_moving,
                    last_position,
                };
                Plan::go(Goal::Gather, stand, WALK_SPEED)
            }
        };
        route.trip = Some(trip);
        Some(plan)
    }

    fn move_copper_parcel(&mut self, id: u64, cells: Halves) -> bool {
        let mut slots = cells.into_iter().flatten().flat_map(|p| {
            self.environment
                .chests
                .get(&p)
                .into_iter()
                .flat_map(move |slots| {
                    slots
                        .iter()
                        .copied()
                        .enumerate()
                        .map(move |(i, slot)| (p, i, slot))
                })
        });
        if let Some(mut held) = self.copper_golem_cargo(id) {
            if !slots
                .clone()
                .any(|(_, _, s)| s.is_some_and(|s| sorts_with(s, held)))
                && slots.clone().any(|(_, _, s)| s.is_some())
            {
                return false;
            }
            let Some(limit) = crate::item(held.id).map(|item| item.limit) else {
                return false;
            };
            let Some((p, i, slot)) =
                slots.find(|(_, _, slot)| slot.is_none_or(|s| s.matches(held) && s.count < limit))
            else {
                return false;
            };
            let prior = slot.map_or(0, |s| s.count);
            let moved = held.count.min(limit - prior);
            self.environment
                .chests
                .get_mut(&p)
                .expect("inspected chest")[i] = Some(Stack {
                count: prior + moved,
                ..held
            });
            held.count -= moved;
            if held.count == 0 {
                self.copper_cargo.remove(&id);
            } else {
                self.copper_cargo.insert(id, held);
            }
        } else {
            let Some((p, i, current)) = slots
                .filter_map(|(p, i, s)| Some((p, i, s?)))
                .find(|(_, _, s)| s.valid())
            else {
                return false;
            };
            let count = current.count.min(PARCEL_LIMIT);
            self.environment
                .chests
                .get_mut(&p)
                .expect("inspected chest")[i] = (current.count > count).then(|| Stack {
                count: current.count - count,
                ..current
            });
            self.copper_cargo.insert(id, Stack { count, ..current });
        }
        true
    }
}

#[cfg(test)]
mod tests;
