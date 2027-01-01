//! A voluntary perch is neither an owner order nor a lock in the chest.
//! The cat's physical position and a live rest goal decide each lid check.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Lounge {
    cell: Cell,
    bed: bool,
    sleeping: Option<Cell>,
    night: bool,
    until: u64,
    settled: Option<u64>,
    updated: u64,
}

fn spot(w: &mut World, me: Mob, p: Cell) -> Option<(Point, bool)> {
    let [x, y, z] = p;
    let block = w.loaded_block(p)?;
    let bed = block.is_bed();
    if !(bed || block.is_lit_furnace() || (block.is_chest() && block.launch_id() == 54))
        || w.loaded_block([x, y + 1, z]) != Some(Block::Air)
    {
        return None;
    }
    let top = above(center(p), 0.7);
    if !me.loaded_footprint(w, top) {
        return None;
    }
    let at = terrain::landing(w, me, top, 0.55, 0.01)?;
    Some((at, bed))
}

fn choose(w: &mut World, s: &Senses) -> Option<Cell> {
    let me = s.me;
    let [x, y, z] = cell(me.at);
    let mut best = None;
    let mut distance = f32::MAX;
    // One bounded scan per cat per forty ticks, staggered across IDs.
    for dx in -4..=4 {
        for dz in -4..=4 {
            for dy in [-1, 0] {
                let p = [x + dx, y + dy, z + dz];
                if let Some((at, _)) = spot(w, me, p) {
                    let d = dist(me.at, at);
                    if d < distance
                        && !s.neighbors().any(|m| {
                            m.kind == Creature::Cat && m.id != me.id && dist(m.at, at) < 0.49
                        })
                    {
                        distance = d;
                        best = Some(p);
                    }
                }
            }
        }
    }
    best
}

impl Brain {
    pub(super) fn leave_perch(&mut self) {
        if let Some(a) = self.attention.as_mut() {
            a.lounge = None;
        }
    }

    fn perch_state(&self) -> Option<Lounge> {
        if self.kind != Creature::Cat || self.plan.goal != Goal::Shelter {
            return None;
        }
        self.attention.as_ref()?.lounge
    }

    pub(in crate::life) fn on_perch(&self) -> bool {
        self.perch_state()
            .is_some_and(|t| !t.bed && t.settled.is_some())
    }

    pub(in crate::life::wildlife) fn resting_on_bed(&self) -> bool {
        self.perch_state().is_some_and(|t| t.bed)
    }

    pub(super) fn resting_pose(&self, now: u64) -> Option<FelinePose> {
        if self.attention.as_ref()?.hiss_until.is_some_and(|t| now < t) {
            return Some(FelinePose::Hiss);
        }
        let t = self.perch_state()?;
        let duration = now.checked_sub(t.settled?)?;
        if !t.bed {
            return None;
        }
        Some(if t.sleeping.is_some() && duration < 16 {
            FelinePose::Relax
        } else {
            FelinePose::Lying
        })
    }

    pub(super) fn perch(&mut self, w: &mut World, s: &Senses, owner: Observer) -> Option<Plan> {
        let me = s.me;
        let previous = self.attention.as_mut().and_then(|a| a.lounge.take());
        if s.lead.is_some() || s.mate.is_some() || s.ridden {
            return None;
        }
        let sleeping = owner.sleep.map(|(head, _)| head);
        let old = previous.filter(|t| t.until > s.now && t.sleeping == sleeping);
        let cell = if let Some((_, foot)) = owner.sleep {
            if dist(owner.feet, me.at) > 100. {
                return None;
            }
            foot
        } else {
            if dist(owner.feet, me.at) >= 100.
                || (owner.offers(|s| s.meta == 0 && me.kind.accepts_food_stack(s)))
            {
                return None;
            }
            if let Some(t) = old {
                t.cell
            } else if s.now.wrapping_add(me.id).is_multiple_of(40) {
                choose(w, s)?
            } else {
                return None;
            }
        };
        let (target, bed) = spot(w, me, cell)?;
        if sleeping.is_some() && !bed {
            return None;
        }
        let distance = dist(target, me.at);
        if s.neighbors().any(|m| {
            m.kind == Creature::Cat && m.id != me.id && {
                let d = dist(target, m.at);
                d < 0.49 && (d, m.id) < (distance, me.id)
            }
        }) {
            return None;
        }
        let mut t = old
            .filter(|p| p.cell == cell && p.bed == bed)
            .unwrap_or(Lounge {
                cell,
                bed,
                sleeping,
                night: s.night,
                until: s.now + 600,
                settled: None,
                updated: s.now,
            });
        t.updated = s.now;
        if distance <= 0.16 && (target[1] - me.at[1]).abs() < 0.08 {
            t.settled.get_or_insert(s.now);
        } else {
            if t.settled.is_some() {
                return None;
            }
            t.settled = None;
        }
        self.attention.get_or_insert_with(Default::default).lounge = Some(t);
        let plan = Plan::go(Goal::Shelter, target, 0.14)
            .within(0.28)
            .until(t.until);
        Some(if sleeping.is_some() {
            plan.target(Focus::Player(owner.owner))
        } else {
            plan
        })
    }
}

fn gift(draw: u64) -> u16 {
    [586, 415, 287, 367, 288, 365, 587][((draw % 62) / 10) as usize]
}

impl Life {
    pub(in crate::life) fn cat_blocks_lid(&self, [x, y, z]: Cell) -> bool {
        self.entities.iter().any(|e| {
            matches!(
                e.body,
                Body::Creature(Creature::Cat) | Body::Young(Creature::Cat)
            ) && e.health > 0
                && self.environment.owner.contains_key(&e.id)
                && (self.environment.sitting.contains(&e.id)
                    || self.brains.get(&e.id).is_some_and(Brain::on_perch))
                && e.at[0].floor() as i32 == x
                && e.at[2].floor() as i32 == z
                && (0.8..=1.25).contains(&(e.at[1] - y as f32))
        })
    }

    pub(in crate::life) fn cat_gift(
        &mut self,
        w: &World,
        owner: u64,
        head: Cell,
        foot: Cell,
        night: bool,
    ) {
        let mut first = None;
        let mut trapped = Vec::new();
        // Measure from the sleeping owner's position, not their feet before bed entry.
        let [x, y, z] = head;
        let pillow = [x as f32 + 0.5, y as f32 + 0.6875, z as f32 + 0.5];
        for e in &self.entities {
            if e.health == 0
                || !matches!(
                    e.body,
                    Body::Creature(Creature::Cat) | Body::Young(Creature::Cat)
                )
                || self.environment.owner.get(&e.id) != Some(&owner)
                || self.environment.sitting.contains(&e.id)
            {
                continue;
            }
            if let Some(&ticket) = self.passengers.get(&e.id) {
                if night
                    && dist(e.at, pillow) <= 100.
                    && self.fleet.rider_position(ticket) == Some(e.at)
                    && w.loaded_block(cell(e.at)).is_some()
                {
                    trapped.push((e.id, e.at));
                }
                continue;
            }
            let Some(b) = self.brains.get_mut(&e.id) else {
                continue;
            };
            let Some(t) = b
                .perch_state()
                .filter(|t| t.sleeping == Some(head) && t.cell == foot)
            else {
                continue;
            };
            b.leave_perch();
            if t.night
                && self.time.wrapping_sub(t.updated) <= 1
                && t.until > self.time
                && t.settled
                    .is_some_and(|at| self.time.saturating_sub(at) >= 16)
                && dist(e.at, b.plan.destination) <= 0.16
                && w.loaded_block(cell(e.at)).is_some()
                && first.is_none_or(|(id, _)| e.id < id)
            {
                first = Some((e.id, e.at));
            }
        }
        // A settled companion owns the only roll, even when it brings nothing.
        // Otherwise each standing passenger has an independent chance.
        if first.is_some() {
            trapped.clear();
        }
        for (id, point) in first.into_iter().chain(trapped) {
            let draw = mix(w.seed() ^ mix(id) ^ self.time);
            if draw % 10 < 7 {
                self.drop_stack(point, Stack::one(gift(draw / 10)));
            }
        }
    }
}
