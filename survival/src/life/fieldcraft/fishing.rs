//! One sweep selects either an actor or a water surface. Only water
//! schedules a bite. An attached hook follows the original local handle.
use super::*;
use rustcraft_voxel::machines::PressureBody;

impl Explorer {
    pub(super) fn reeled_item(&mut self, stack: Stack) {
        if matches!(
            stack.id,
            349 | crate::fish::RAW_SALMON | crate::fish::REEF | crate::fish::PUFFER
        ) {
            self.achieve(crate::progress::Goal::CatchFish);
        }
    }
}

#[derive(Clone, Copy)]
struct Target {
    id: u64,
    feet: Point,
    radius: f32,
    height: f32,
}

impl Target {
    fn anchor(self) -> Point {
        let [x, y, z] = self.feet;
        [x, y + self.height * 0.8, z]
    }

    fn first(
        targets: &[Self],
        start: Point,
        velocity: Point,
        step: u8,
        limit: f32,
    ) -> Option<(f32, Self)> {
        // The hook starts precise and gains up to 0.3 blocks of leeway
        // during the first eight steps of flight.
        let pad = f32::from(step.saturating_sub(1).min(6)) * 0.05;
        targets
            .iter()
            .filter_map(|&target| {
                let mut base = target.feet;
                base[1] -= pad;
                let t = combat::contact(
                    start,
                    velocity,
                    base,
                    target.radius + pad,
                    target.height + 2. * pad,
                )?;
                (t <= 1. && t < limit).then_some((t, target))
            })
            .min_by(|(a, first), (b, second)| a.total_cmp(b).then(first.id.cmp(&second.id)))
    }
}

impl FishingLine {
    /// Check the line limit from the angler's feet, including the endpoint.
    pub fn reachable(feet: Point, float: Point) -> bool {
        dist(feet, float) <= 32. * 32.
    }

    pub(crate) fn landing(w: &mut World, eye: Point, aim: Point) -> Option<Point> {
        Self::flight(w, eye, aim, &[]).map(|(point, _)| point)
    }

    fn flight(
        w: &mut World,
        eye: Point,
        aim: Point,
        targets: &[Target],
    ) -> Option<(Point, Option<u64>)> {
        // Bound both segment searches before converting coordinates to cells.
        if !eye.iter().all(|v| v.abs() < 16_000_000.) || !aim.iter().all(|v| v.abs() <= 1.) {
            return None;
        }
        let mut p = eye;
        let mut velocity = aim.map(|d| d * 0.85);
        for step in 0..39 {
            let end = std::array::from_fn(|i| p[i] + velocity[i]);
            let impact = arrows::contact(w, p, velocity);
            let limit = impact.as_ref().map_or(f32::INFINITY, |hit| hit.fraction);
            // A wall wins ties. Water must be closer than both the wall and
            // the target to start a wait for fish on this segment.
            let hit = Target::first(targets, p, velocity, step, limit);
            let limit = hit.map_or(limit, |(t, _)| t);
            // A submerged cast travels one unobstructed step out of the hand.
            let immersed = step == 0 && w.medium(eye).is_water();
            if !immersed && let Some(q) = Self::first_water(w, p, end, velocity, limit) {
                return Self::surface(w, q).map(|surface| (surface, None));
            }
            if let Some((_, target)) = hit {
                return Some((target.anchor(), Some(target.id)));
            }
            if impact.is_some() {
                return None;
            }
            p = end;
            velocity[1] -= 0.055;
        }
        None
    }

    // A single segment can cross a shallow pool and reach stone. Test the
    // same water triangles as picking, including the water in aquatic plants.
    fn first_water(
        w: &mut World,
        p: Point,
        end: Point,
        velocity: Point,
        mut limit: f32,
    ) -> Option<Point> {
        use rustcraft_voxel::water;
        let a = cell(p);
        let b = cell(end);
        let [xs, ys, zs] = std::array::from_fn(|i| a[i].min(b[i])..=a[i].max(b[i]));
        let mut first = None;
        for y in ys {
            for x in xs.clone() {
                for z in zs.clone() {
                    if !Self::can_float(w.get(x, y, z)) {
                        continue;
                    }
                    let pos = [x, y, z];
                    let heights = water::corners(pos, |c| at(w, c));
                    let origin: Point = std::array::from_fn(|i| p[i] - pos[i] as f32);
                    if let Some((t, _)) =
                        water::intersection(heights, origin.into(), velocity.into(), 1.)
                        && t < limit
                    {
                        limit = t;
                        // Keep a hit on a shared face in its actual wet cell.
                        first = Some(std::array::from_fn(|i| {
                            let low = pos[i] as f32;
                            (p[i] + velocity[i] * t).clamp(low, (low + 1.).next_down())
                        }));
                    }
                }
            }
        }
        first
    }
}

impl Life {
    fn hook_target(&self, e: &Entity) -> Option<Target> {
        if e.health == 0 {
            return None;
        }
        let (radius, height) = match e.pressure_body() {
            PressureBody::Pickup => (0.125, 0.25),
            PressureBody::Creature { radius, height } => {
                // Anchored bodies and riders must keep their supporting face
                // or seat. A tether never dismounts an animal or its owner.
                if matches!(e.body, Body::Creature(k) if k == Creature::Shulker || k.is_display())
                    || e.creaking_frozen()
                    || e.charging()
                    || self.vehicle_passenger(e.id)
                    || self.in_jockey_pair(e.id)
                    || self.pig_rider(e).is_some()
                    || self
                        .horses
                        .get(&e.id)
                        .is_some_and(|h| h.rider_tickets().next().is_some() || h.jockey.is_some())
                    || self.horses.values().any(|h| h.jockey == Some(e.id))
                {
                    return None;
                }
                (radius, height)
            }
            _ => return None,
        };
        Some(Target {
            id: e.id,
            feet: e.at,
            radius,
            height,
        })
    }

    pub(super) fn cast_line(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        eye: Point,
        stack: Stack,
    ) {
        let targets = self
            .entities
            .iter()
            .filter(|e| dist(e.at, aim.feet) <= 36. * 36.)
            .filter_map(|e| self.hook_target(e))
            .collect::<Vec<_>>();
        let Some((float, target)) = FishingLine::flight(w, eye, aim.direction, &targets) else {
            return;
        };
        if let Some(id) = target {
            // An expanded hit box may protrude past the edge of cover.
            if !FishingLine::reachable(aim.feet, float) || !Self::dragon_sight(w, eye, float) {
                return;
            }
            self.furnishings.lines.insert(
                a.owner,
                FishingLine {
                    hand: eye,
                    float,
                    cast: self.time,
                    nibble: 0,
                },
            );
            self.fishing_hooks.insert(a.owner, id);
        } else {
            let spells = stack.spells();
            let rod = RodCast {
                time: self.time,
                lure: spells.level(crate::enchant::LURE),
                luck: spells.level(crate::enchant::LUCK_OF_THE_SEA),
            };
            let Some(start) = self.furnishings.float_rod(
                w,
                a.owner,
                (aim.feet, eye),
                float,
                rod,
                self.environment.weather,
            ) else {
                return;
            };
            if rod.lure != 0 || rod.luck != 0 {
                self.alchemy.rods.insert(a.owner, rod);
            }
            self.alchemy.approaches.insert(a.owner, start);
        }
        a.journal.use_item(stack.id);
    }

    /// Follow movement after pickup merging, hopper intake and the wildlife
    /// turn. A retired handle cannot transfer the line to another stack.
    pub(in crate::life) fn follow_hooks(&mut self) {
        let mut gone = Vec::new();
        for (&owner, &id) in &self.fishing_hooks {
            let target = self
                .entities
                .iter()
                .find(|e| e.id == id)
                .and_then(|e| self.hook_target(e));
            if let Some(target) = target
                && let Some(line) = self.furnishings.lines.get_mut(&owner)
                && line.hooked()
            {
                line.float = target.anchor();
            } else {
                gone.push(owner);
            }
        }
        for owner in gone {
            self.stop_fishing(owner);
        }
    }

    /// Resolve the current target again. Another player may have moved it,
    /// taken the drop or built a wall since the previous simulation step.
    pub(super) fn reel_hook(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        feet: Point,
        eye: Point,
    ) -> Option<u8> {
        let id = *self.fishing_hooks.get(&actor.owner)?;
        let index = self.entities.iter().position(|e| e.id == id)?;
        let hook = self.hook_target(&self.entities[index])?.anchor();
        if !FishingLine::reachable(feet, hook) || !Self::dragon_sight(w, eye, hook) {
            return None;
        }
        let delta = std::array::from_fn(|i| (feet[i] - hook[i]) * 0.1);
        let target = &mut self.entities[index];
        if let Body::Drop(item) = target.body {
            self.pickups.reel(id, delta);
            actor.reeled_item(item);
            Some(3)
        } else {
            target.reel(w, delta);
            Some(5)
        }
    }
}

#[cfg(test)]
mod tests;
