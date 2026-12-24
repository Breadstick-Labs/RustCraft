//! Routines for domestic animals, village residents and natural companions.
use super::*;
use brain::Focus;
use terrain::{landing, water};

mod forage;

const HOME_STOP: f32 = 0.5;

// Stop short of pushing both heads through each other. Chickens have
// shorter bodies. Partners on a step still need to get closer in X/Z
// to meet the three-dimensional birth distance.
pub(super) fn court(me: Mob, mate: Point) -> Plan {
    let stop: f32 = if me.kind == Creature::Chicken || me.at[1] != mate[1] {
        0.95
    } else if me.kind == Creature::Camel {
        2. * me.radius()
    } else {
        1.49
    };
    Plan::go(Goal::Court, mate, 0.09).within(stop)
}

impl Brain {
    /// Count time spent actually grazing, not travel or time spent behind
    /// an obstacle. Grass blocks stay intact. A dry tuft is consumed on completion.
    pub(super) fn graze(&mut self, w: &mut World, e: &mut Entity, s: &Senses) -> bool {
        let [x, y, z] = cell(e.at);
        if self.plan.goal != Goal::Forage
            || !self.plan.reached(e.at)
            || w.get(x, y - 1, z) != Block::Grass && !w.get(x, y, z).dry_grass()
        {
            self.grazing = 0;
            return false;
        }
        self.grazing = self.grazing.saturating_add(1);
        if self.plan.until != s.now + 1 || self.grazing < 40 {
            return false;
        }
        self.grazing = 0;
        if s.me.young && e.age < DAY as u32 && s.now >= self.next_growth_bonus {
            // At most one minute of growth per minute in a pasture.
            e.age = (e.age + 1_200).min(DAY as u32);
            self.next_growth_bonus = s.now + 1_200;
        }
        true
    }

    pub(super) fn farm_animal(&self, w: &mut World, s: &Senses) -> Plan {
        use Creature::*;
        let me = s.me;
        if let Some(alarm) = self.alarm {
            return Plan::escape(me, alarm.origin, 0.13);
        }
        if me.kind == Sheep
            && let Some(wolf) = s.visible_mob(w, 6., |m| m.kind == Wolf && m.owner.is_none())
        {
            return Plan::escape(me, wolf.at, 0.105);
        }
        if let Some(mate) = s.mate {
            return court(me, mate);
        }
        if matches!(me.kind, Cat | Fox | Ocelot)
            && let Some(player) = s.visible_player(w, if me.kind == Fox { 16. } else { 10. }, |p| {
                p.vulnerable
                    && !p.quiet
                    && !p.position_only
                    && match me.kind {
                        Fox => !s.trusted.is_some_and(|owners| owners.contains(&p.owner)),
                        Ocelot => s.trusted.is_none() && !me.kind.accepts_food(p.held),
                        _ => !me.kind.accepts_food(p.held),
                    }
            })
        {
            return Plan::escape(me, player.feet, 0.14);
        }
        if me.young
            && let Some(parent) = s.closest(18., |m| !m.young && m.kind == me.kind)
            && dist(me.at, parent.at) > 2.25
        {
            return Plan::go(Goal::Follow, parent.at, 0.095).within(1.25);
        }
        if !s.ridden
            && me.kind != Pig
            && let Some(player) = s.visible_player(w, 10., |p| match me.kind {
                kind if kind.horse_mount() => horses::temptation(kind, p.held),
                Fox => false,
                _ => me.kind.accepts_food_stack(Stack {
                    meta: p.held_meta,
                    ..Stack::one(p.held)
                }),
            })
        {
            // Normal following stops short of a one-cell portal. Aim for
            // the middle of the touched field even at its near edge.
            if me.kind == Frog
                && at(w, cell(player.feet)) == Block::NetherPortal
                && rustcraft_voxel::portals::active_at(w, cell(player.feet))
            {
                return Plan::go(Goal::Follow, center(cell(player.feet)), 0.085).within(0.4);
            }
            let plan = Plan::go(Goal::Follow, player.feet, 0.085).within(1.6);
            return if matches!(me.kind, Cat | Ocelot) {
                plan.target(Focus::Player(player.owner))
            } else {
                plan
            };
        }
        if me.kind == Frog
            && let Some(prey) = s.visible_mob(w, 8., frogs::prey)
        {
            return chase(prey, 0.10);
        }
        if me.kind == Frog && self.nest_wait.is_some() {
            return self.frog_nest(w, s);
        }
        if matches!(me.kind, Fox | Rabbit)
            && self.plan.until <= s.now
            && self.next_growth_bonus <= s.now
            && let Some(plan) = self.find_crop(w, s)
        {
            return plan;
        }
        // Without a steering item a mounted pig can still wander.
        if !s.ridden
            && let Some(plan) = self.group(s, if me.kind == Chicken { 4. } else { 6. })
        {
            return plan;
        }
        let stride = match me.kind {
            Horse => 0.08,
            Chicken => 0.071,
            Sheep => 0.043,
            Cow | Mooshroom => 0.037,
            _ => 0.055,
        };
        if !s.ridden && self.plan.until <= s.now && self.plan.goal != Goal::Forage {
            let [x, y, z] = cell(me.at);
            let preferred = |w: &mut World, x, z| {
                let below = w.get(x, y - 1, z);
                let here = w.get(x, y, z);
                match me.kind {
                    Sheep => below == Block::Grass || here.dry_grass(),
                    Horse => below == Block::Grass,
                    Cow => {
                        !here.is_fluid()
                            && [[1, 0], [-1, 0], [0, 1], [0, -1]]
                                .iter()
                                .any(|[dx, dz]| water(w.get(x + dx, y - 1, z + dz)))
                    }
                    Mooshroom => {
                        below == Block::Mycelium
                            || matches!(here, Block::BrownMushroom | Block::RedMushroom)
                    }
                    Pig => matches!(below, Block::Dirt | Block::Farmland),
                    Chicken => {
                        here.wheat_age().is_some()
                            || matches!(here, Block::TallGrass | Block::GrassTuft)
                    }
                    _ => false,
                }
            };
            if let Some(place) = neighborhood(x, z, 4)
                .filter(|&[x, z]| preferred(w, x, z))
                .min_by_key(|&[a, b]| (x - a).pow(2) + (z - b).pow(2))
                && let Some(point) = landing(
                    w,
                    me,
                    [place[0] as f32 + 0.5, me.at[1], place[1] as f32 + 0.5],
                    1.25,
                    1.,
                )
            {
                let pause = if me.kind == Chicken { 18 } else { 45 };
                let walk = (dist(point, me.at).sqrt() / stride) as u64;
                return Plan::go(Goal::Forage, point, stride)
                    .until(s.now + walk + pause + s.draw(w) % 20);
            }
        }
        self.roam(w, s, stride, 12.)
    }

    pub(super) fn group(&self, s: &Senses, spacing: f32) -> Option<Plan> {
        let other = s.closest_matching(14., Some(s.me.kind), |m| !m.young && m.owner.is_none())?;
        let d = dist(other.at, s.me.at);
        if d > spacing * spacing {
            Some(Plan::go(Goal::Gather, other.at, 0.065).within(spacing * 0.7))
        } else if d < if s.me.kind == Creature::Horse {
            2.
        } else {
            0.8
        } {
            Some(Plan::escape(s.me, other.at, 0.05))
        } else {
            None
        }
    }

    pub(super) fn villager(&self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        if let Some(alarm) = self.alarm {
            return Plan::escape(me, alarm.origin, 0.14);
        }
        if let Some(enemy) = s.visible_mob(w, 10., |m| m.threat) {
            return Plan::escape(me, enemy.at, 0.14);
        }
        if let Some((head, until)) = self.bell_refuge
            && until > s.now
            && w.loaded_block(head).is_some_and(Block::is_bed)
        {
            return Plan::go(Goal::Shelter, center(head), 0.14)
                .within(1.)
                .until(until);
        }
        if s.night {
            if let Some(plan) = self.shelter(w, s) {
                return plan;
            }
            return Plan::go(Goal::Shelter, self.home, 0.08)
                .within(HOME_STOP)
                .until(s.now + 55);
        }
        if let Some(mate) = s.mate {
            return court(me, mate);
        }
        if me.young {
            if let Some(friend) = s.closest(10., |m| m.young && m.kind == Creature::Villager)
                && dist(me.at, friend.at) > 2.25
            {
                return Plan::go(Goal::Follow, friend.at, 0.11).within(0.9);
            }
            return self.roam(w, s, 0.092, 6.);
        }
        if let Some(point) = s.work {
            return Plan::go(Goal::Gather, point, 0.085).within(0.2);
        }
        self.group(s, 4.)
            .unwrap_or_else(|| self.roam(w, s, 0.048, 8.))
    }

    pub(super) fn shelter(&self, w: &mut World, s: &Senses) -> Option<Plan> {
        let me = s.me;
        let roof =
            |w: &mut World, [x, y, z]: Cell| (y + 2..=y + 5).any(|h| w.get(x, h, z).is_solid());
        if self.plan.goal == Goal::Shelter && self.plan.until > s.now {
            let dest = self.plan.destination;
            // A villager's fallback trip home doesn't require a roof.
            let home =
                me.kind == Creature::Villager && dest == self.home && self.plan.stop == HOME_STOP;
            if home || roof(w, cell(dest)) && landing(w, me, dest, 0., 0.).is_some() {
                return Some(self.plan);
            }
        }
        let [x, y, z] = cell(me.at);
        let mut nearest = None;
        let mut best = i32::MAX;
        for [a, b] in neighborhood(x, z, 5) {
            let distance = (x - a).pow(2) + (z - b).pow(2);
            if distance >= best
                || w.get(a, y, b).is_solid()
                || w.get(a, y + 1, b).is_solid()
                || !roof(w, [a, y, b])
            {
                continue;
            }
            // A roof over a pool or a hole must not hide a usable one.
            let point = [a as f32 + 0.5, me.at[1], b as f32 + 0.5];
            if let Some(p) = landing(w, me, point, 1.25, 1.) {
                nearest = Some(p);
                best = distance;
            }
        }
        nearest.map(|p| Plan::go(Goal::Shelter, p, 0.09).until(s.now + 60))
    }

    pub(super) fn follow_companion(&self, s: &Senses) -> Plan {
        let me = s.me;
        let Some(owner) = me.owner.and_then(|id| s.player(id)).filter(|_| !s.sitting) else {
            return Plan::wait(Goal::Sit, me.at);
        };
        if let Some(mate) = s.mate {
            return court(me, mate);
        }
        let destination = if me.kind == Creature::Parrot {
            above(owner.feet, 1.1)
        } else {
            owner.feet
        };
        Plan::go(Goal::Follow, destination, 0.13).within(2.5)
    }

    pub(super) fn wolf(&self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        if let Some(id) = me.owner {
            let Some(owner) = s.player(id).filter(|_| !s.sitting) else {
                return Plan::wait(Goal::Sit, me.at);
            };
            if !me.young
                && let Some((target, until)) = self.defend
                && until > s.now
                && let Some(enemy) = s.visible_mob(w, 16., |m| {
                    m.id == target
                        && m.owner != me.owner
                        && !matches!(m.kind, Creature::Creeper | Creature::Ghast)
                })
            {
                return chase(enemy, 0.15);
            }
            if !me.young
                && dist(me.at, owner.feet) < 12. * 12.
                && let Some(enemy) = s.visible_mob(w, 9., |m| {
                    m.threat
                        && !matches!(m.kind, Creature::Creeper | Creature::Ghast)
                        && dist(m.at, owner.feet) < 64.
                })
            {
                return chase(enemy, 0.15);
            }
            if let Some(mate) = s.mate {
                return court(me, mate);
            }
            return Plan::go(Goal::Follow, owner.feet, 0.13).within(2.5);
        }
        if self.alarm.is_some() {
            return self.retaliate(w, s, 0.145);
        }
        if let Some(player) = s.visible_player(w, 7., |p| p.held == 352) {
            return Plan::go(Goal::Follow, player.feet, 0.095).within(1.75);
        }
        if let Some(prey) = s.visible_mob(w, 10., |m| {
            matches!(m.kind, Creature::Skeleton | Creature::Sheep)
        }) {
            return chase(prey, 0.125);
        }
        self.group(s, 5.)
            .unwrap_or_else(|| self.roam(w, s, 0.068, 18.))
    }

    pub(super) fn golem(&self, w: &mut World, s: &Senses) -> Plan {
        if let Some(enemy) = s.visible_mob(w, 14., |m| m.threat) {
            let d = dist(s.me.at, enemy.at);
            let mut plan = if d < 16. {
                Plan::escape(s.me, enemy.at, 0.07)
            } else {
                Plan::go(Goal::Skirmish, enemy.at, 0.06).within(8.)
            };
            plan.goal = Goal::Skirmish;
            return plan.target(Focus::Creature(enemy.id));
        }
        self.roam(w, s, 0.046, 6.)
    }

    pub(super) fn squid(&self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        if me.kind == Creature::Squid
            && let Some(alarm) = self.alarm
        {
            return Plan::escape(me, alarm.origin, 0.16).until(alarm.until);
        }
        // Active glow squid have already hydrated their own cell. A
        // speculative turn must not generate new terrain at the rim.
        let submerged = |w: &mut World, p| {
            if me.kind == Creature::GlowSquid || me.amphibian() {
                w.loaded_block(p).is_some_and(water)
            } else {
                water(at(w, p))
            }
        };
        if self.plan.goal == Goal::Swim
            && self.plan.until > s.now
            && dist(self.plan.destination, me.at) > 0.15
            && submerged(w, cell(self.plan.destination))
        {
            return self.plan;
        }
        let [x, y, z] = cell(me.at);
        let mut draw = s.draw(w);
        for _ in 0..20 {
            let next = [
                x + (draw % 7) as i32 - 3,
                y + ((draw >> 8) % 5) as i32 - 2,
                z + ((draw >> 16) % 7) as i32 - 3,
            ];
            draw = mix(draw.wrapping_add(1));
            if (next[0] != x || next[2] != z) && submerged(w, next) {
                return Plan::go(Goal::Swim, center(next), 0.065).until(s.now + 30 + draw % 40);
            }
        }
        Plan::wait(Goal::Swim, me.at).until(s.now + 12)
    }
}

pub(super) fn chase(other: Mob, speed: f32) -> Plan {
    Plan::go(Goal::Pursue, other.at, speed)
        .within(0.9)
        .target(Focus::Creature(other.id))
}

fn neighborhood(x: i32, z: i32, radius: i32) -> impl Iterator<Item = [i32; 2]> {
    (x - radius..=x + radius).flat_map(move |a| (z - radius..=z + radius).map(move |b| [a, b]))
}
