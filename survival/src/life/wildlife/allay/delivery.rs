//! Movement and transfer decisions share the authoritative drop set. Piles
//! keep their indices for the entire wildlife step, even when emptied.
use super::*;

const EYES: f32 = 0.36;

pub(super) fn matches_sample(sample: Stack, item: Stack) -> bool {
    use crate::ComponentKind as Kind;
    if sample.id != item.id {
        return false;
    }
    // Colour, wood species, potion formula and similar legacy item choices
    // can share an ID. Wear and the contents of a vessel aren't item kinds.
    sample.matches(item)
        || crate::item(sample.id).is_some_and(|def| {
            matches!(
                def.components,
                Kind::Equipment
                    | Kind::Shulker
                    | Kind::Bundle
                    | Kind::Hive
                    | Kind::Book
                    | Kind::EnchantedBook
                    | Kind::NameTag
                    | Kind::FishBucket
                    | Kind::SulfurBucket
                    | Kind::Pond
                    | Kind::Compass
            )
        })
}

impl Courier {
    fn collect(
        &mut self,
        l: &mut Life,
        w: &mut World,
        me: Mob,
        sample: Stack,
        collected: &mut BTreeSet<u64>,
    ) -> Option<Point> {
        let count = self.cargo.map_or(0, |s| s.count);
        let free = self
            .cargo
            .map_or(crate::item(sample.id)?.limit, |s| {
                s.stack_limit().unwrap_or(0)
            })
            .checked_sub(count)?;
        if free == 0 {
            return None;
        }
        let mut best = None;
        let mut rank = ((32f32 * 32.).to_bits(), 0);
        for (index, e) in l.entities.iter().enumerate() {
            let Body::Drop(item) = e.body else { continue };
            let distance = dist(me.at, e.at);
            let dy = e.at[1] - me.at[1];
            let key = (distance.to_bits(), e.id);
            if e.health == 0
                || key >= rank
                || !(-16.25..16.6).contains(&dy)
                || !matches_sample(sample, item)
                || self.cargo.is_some_and(|s| !item.matches(s))
                || !l.pickups.available(e)
                || !item.valid()
                || w.loaded_block(cell(e.at)).is_none()
                || !terrain::loaded_line(w, above(me.at, EYES), above(e.at, 0.125))
            {
                continue;
            }
            rank = key;
            best = Some((index, item));
        }
        let (i, item) = best?;
        let pile = &mut l.entities[i];
        let dy = pile.at[1] - me.at[1];
        if dy > -1.25
            && dy < me.height() + 1.
            && [0, 2]
                .into_iter()
                .all(|k| (me.at[k] - pile.at[k]).abs() < me.radius() + 1.125)
        {
            let taken = item.count.min(free);
            self.cargo = Some(Stack {
                count: count + taken,
                ..item
            });
            if taken == item.count {
                l.pickups.remove(pile.id);
                pile.health = 0;
                collected.insert(pile.id);
            } else {
                pile.body = Body::Drop(Stack {
                    count: item.count - taken,
                    ..item
                });
            }
            return None;
        }
        Some(above(pile.at, 0.25))
    }

    fn toss(&mut self, l: &mut Life, me: Mob, target: Point) {
        let item = self.cargo.expect("delivery has cargo");
        consume(&mut self.cargo);
        let aim = above(target, 1.);
        let len = dist(me.at, aim).sqrt().max(0.001);
        let velocity = std::array::from_fn(|i| (aim[i] - me.at[i]) / len * [0.2, 0.3, 0.2][i]);
        l.drop_stack(above(me.at, EYES - 0.2), Stack { count: 1, ..item });
        l.pickups.allay_delivery(l.next_id, velocity);
        self.pickup_delay = 60;
    }

    fn route(
        &mut self,
        l: &mut Life,
        w: &mut World,
        s: &Senses,
        collected: &mut BTreeSet<u64>,
    ) -> (Plan, Option<Point>) {
        let me = s.me;
        let waiting = self.pickup_delay != 0;
        self.pickup_delay = self.pickup_delay.saturating_sub(1);
        if w.loaded_block(cell(me.at)).is_some_and(terrain::water) {
            self.panic = self.panic.saturating_sub(1);
            return (Plan::go(Goal::Swim, above(me.at, 1.), 0.18), None);
        }
        if self.panic != 0 {
            self.panic -= 1;
            let attacker = l
                .brains
                .get(&me.id)
                .and_then(|b| b.alarm)
                .filter(|a| a.until > s.now)
                .map_or(me.at, |a| a.origin);
            let mut away = Plan::escape(me, attacker, 0.25);
            away.destination[1] += 0.9;
            return (away, None);
        }
        let mut destination = self.rhythm.depot();
        if let Some(owner) = self.hand.map(|h| h.0).or(self.remembered) {
            destination = destination.or_else(|| {
                s.player(owner)
                    .filter(|p| dist(me.at, p.feet) < 64. * 64.)
                    .map(|p| p.eye)
            });
            let wanted = self
                .hand
                // A pickup restriction never strands cargo already entrusted
                // to a courier or revokes its keeper.
                .filter(|_| !waiting && l.rules.mob_griefing)
                .and_then(|(_, sample)| self.collect(l, w, me, sample, collected));
            if let Some(target) = destination
                && self.cargo.is_some()
            {
                let close = dist(above(me.at, EYES), target) < 9.;
                if close
                    && w.loaded_block(cell(target)).is_some()
                    && terrain::loaded_line(w, above(me.at, EYES), target)
                {
                    if self.cargo.is_some_and(|item| item.id == 354)
                        && self.rhythm.depot().is_some()
                        && w.loaded_block(cell(above(target, -1.))) == Some(Block::NoteBlock)
                    {
                        l.achievements
                            .award(owner, crate::progress::Goal::AllayCake);
                    }
                    self.toss(l, me, target);
                    return (Plan::wait(Goal::Follow, target), Some(above(target, -1.62)));
                }
                return (Plan::go(Goal::Follow, target, 0.225).within(1.5), None);
            }
            if let Some(drop) = wanted {
                return (Plan::go(Goal::Follow, drop, 0.175), None);
            }
        }
        let previous = l.brains.get(&me.id).map(|b| b.plan);
        if let Some(target) = destination {
            let distance = dist(me.at, target);
            if distance > 16. * 16.
                || distance > 4. * 4.
                    && previous.is_some_and(|p| p.goal == Goal::Follow && p.speed > 0.)
            {
                return (Plan::go(Goal::Follow, target, 0.225).within(4.), None);
            }
        }
        (self.rest(w, s, previous, destination), None)
    }

    fn rest(
        &mut self,
        w: &mut World,
        s: &Senses,
        previous: Option<Plan>,
        destination: Option<Point>,
    ) -> Plan {
        if self.idle > 0
            && let Some(mut plan) = previous
        {
            self.idle -= 1;
            match plan.goal {
                Goal::Roam | Goal::Rest if plan.focus.is_none() => return plan,
                Goal::Investigate | Goal::Rest => {
                    if let Some((eye, _)) = watch(s, w, plan.focus) {
                        plan.destination = eye;
                        return plan;
                    }
                }
                _ => {}
            }
        }
        let roll = s.draw(w);
        self.idle = 29 + ((roll >> 18) % 31) as u8;
        let choice = (roll >> 32) % 5;
        if choice <= 2
            && let Some((eye, focus)) = watch(s, w, None)
        {
            return if choice == 0 {
                Plan::wait(Goal::Rest, eye).target(focus)
            } else {
                Plan::go(Goal::Investigate, eye, 0.1)
                    .within(3.)
                    .target(focus)
            };
        }
        if choice == 0 {
            return Plan::wait(Goal::Rest, s.me.at);
        }
        let (x, z) = ((roll % 360) as f32).to_radians().sin_cos();
        let altitude = ((roll >> 12) % 33) as f32 * 0.1 - 1.6;
        let center = destination
            .filter(|p| dist(*p, s.me.at) > 36.)
            .unwrap_or(s.me.at);
        Plan::go(
            Goal::Roam,
            [
                center[0] + 2.5 * x,
                center[1] + altitude,
                center[2] + 2.5 * z,
            ],
            0.1,
        )
    }
}

fn watch(s: &Senses, w: &mut World, focus: Option<brain::Focus>) -> Option<(Point, brain::Focus)> {
    use brain::Focus;
    let player = s
        .visible_player(w, 6., |p| focus.is_none_or(|f| f == Focus::Player(p.owner)))
        .map(|p| (p.eye, Focus::Player(p.owner)));
    let mob = s
        .visible_mob(w, 6., |m| focus.is_none_or(|f| f == Focus::Creature(m.id)))
        .map(|m| (above(m.at, m.eye_height()), Focus::Creature(m.id)));
    player
        .into_iter()
        .chain(mob)
        .min_by(|a, b| dist(s.me.at, a.0).total_cmp(&dist(s.me.at, b.0)))
}

impl Life {
    fn active_courier(&mut self, w: &World, index: usize, me: Mob, now: u64) -> Courier {
        let id = me.id;
        let mut courier = self.families.allays.remove(&id).unwrap_or_default();
        let e = &mut self.entities[index];
        if e.health < courier.last_health
            || self
                .brains
                .get(&id)
                .and_then(|b| b.alarm)
                .is_some_and(|a| a.until == now + 59)
        {
            courier.panic = 60;
        }
        if e.age.is_multiple_of(10) {
            e.health = e.health.saturating_add(1).min(20);
        }
        courier.last_health = e.health;
        courier.rhythm.tick(self, w, me.at, courier.panic != 0);
        courier
    }

    // Riders still heal and listen, but cannot fly, collect or deliver.
    pub(in crate::life::wildlife) fn seated_courier(
        &mut self,
        w: &World,
        index: usize,
        me: Mob,
        now: u64,
    ) {
        let mut courier = self.active_courier(w, index, me, now);
        courier.panic = courier.panic.saturating_sub(1);
        courier.pickup_delay = courier.pickup_delay.saturating_sub(1);
        self.families.allays.insert(me.id, courier);
    }

    pub(in crate::life::wildlife) fn courier_turn(
        &mut self,
        w: &mut World,
        index: usize,
        s: &Senses,
        collected: &mut BTreeSet<u64>,
    ) -> (Plan, Option<Point>) {
        let id = s.me.id;
        let mut courier = self.active_courier(w, index, s.me, s.now);
        let route = courier.route(self, w, s, collected);
        self.families.allays.insert(id, courier);
        route
    }
}

/// A flyer can climb over a low obstruction. Check each intervening
/// footprint in loaded space and stop rather than cross into water.
pub(in crate::life::wildlife) fn fly(w: &mut World, me: Mob, plan: Plan, stride: f32) -> Point {
    let distance = dist(me.at, plan.destination).sqrt();
    if distance <= plan.stop || stride == 0. {
        return me.at;
    }
    let step = (distance - plan.stop).min(stride);
    let direct: Point =
        std::array::from_fn(|k| me.at[k] + (plan.destination[k] - me.at[k]) * step / distance);
    let mut safe = |to: Point| {
        me.loaded_footprint(w, to)
            && (plan.goal == Goal::Swim || !terrain::water(at(w, cell(to))))
            && terrain::fits(w, me, to)
            && terrain::fits(w, me, std::array::from_fn(|i| (to[i] + me.at[i]) * 0.5))
    };
    if safe(direct) {
        return direct;
    }
    let up = above(me.at, step);
    if safe(up) {
        return up;
    }
    for k in [0, 2, 1] {
        let mut slide = me.at;
        slide[k] = direct[k];
        if slide != me.at && safe(slide) {
            return slide;
        }
    }
    me.at
}
