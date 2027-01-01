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

pub(super) fn grazing_plant(block: Block) -> bool {
    block.dry_grass() || matches!(block, Block::GrassTuft | Block::Fern)
}

impl Brain {
    /// Count time spent actually grazing, not travel or time spent behind
    /// an obstacle. Grass blocks stay intact; edible tufts are consumed.
    pub(super) fn graze(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        can_grow: bool,
    ) -> bool {
        let [x, y, z] = cell(e.at);
        if self.plan.goal != Goal::Forage
            || !self.plan.reached(e.at)
            || w.get(x, y - 1, z) != Block::Grass && !grazing_plant(w.get(x, y, z))
        {
            self.grazing = 0;
            return false;
        }
        self.grazing = self.grazing.saturating_add(1);
        if self.plan.until != s.now + 1 || self.grazing < 40 {
            return false;
        }
        self.grazing = 0;
        if can_grow && e.age < DAY as u32 && s.now >= self.next_growth_bonus {
            // At most one minute of growth per minute in a pasture.
            e.age = (e.age + 1_200).min(DAY as u32);
            self.next_growth_bonus = s.now + 1_200;
        }
        true
    }

    fn follow_adult(&self, w: &mut World, s: &Senses) -> Option<Plan> {
        let me = s.me;
        let adult = |m: &Mob| m.kind == me.kind && !m.young;
        let follow = |m: Mob, stop| {
            Plan::go(Goal::Follow, m.at, 0.095)
                .within(stop)
                .target(Focus::Creature(m.id))
        };
        if me.kind == Creature::Goat {
            // Sight queries use a strict radius. Include the outer boundary.
            let parent = s.visible_mob(w, 16.0_f32.next_up(), adult)?;
            return (dist(me.at, parent.at) >= 25.).then(|| follow(parent, 4.));
        }
        // Keep the chosen adult even if another comes closer. Only a new
        // search needs to intersect the child's bounds expanded by 8/4/8.
        if self.plan.goal == Goal::Follow
            && let Some(Focus::Creature(id)) = self.plan.focus
            && let Some(parent) = s.neighbors().find(|m| m.id == id && adult(m))
            && (9.0..=256.0).contains(&dist(me.at, parent.at))
        {
            return Some(follow(parent, 2.));
        }
        let parent = s.closest_matching(16., Some(me.kind), |m| {
            let reach = 8. + me.radius() + m.radius();
            !m.young
                && (me.at[0] - m.at[0]).abs() < reach
                && (me.at[2] - m.at[2]).abs() < reach
                && m.at[1] < me.at[1] + me.height() + 4.
                && m.at[1] + m.height() > me.at[1] - 4.
        })?;
        (dist(me.at, parent.at) >= 9.).then(|| follow(parent, 2.))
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
        if me.kind == Fox
            && let Some(predator) = s.closest(8., |&m| {
                (m.kind == Wolf && m.owner.is_none() || m.kind == PolarBear) && fox::sees(w, me, m)
            })
        {
            return Plan::escape(me, predator.at, 0.14);
        }
        if me.kind == Fox
            && let Some(player) = s.visible_player(w, 16., |p| fox::stranger(s, p))
        {
            return Plan::escape(me, player.feet, 0.14);
        }
        if me.kind == Fox
            && let Some(prey) = fox::prey(w, s)
        {
            return chase(prey, 0.21).until(s.now + 1);
        }
        // Large adults leave room for the player to mount or feed them.
        // A youngster follows the offer before looking for a parent.
        if !s.ridden && matches!(me.kind, Camel | CamelHusk | Sniffer) {
            let wants = |p: &Observer| p.offers(|item| me.kind.accepts_food_stack(item));
            let player = if me.kind == Sniffer {
                s.closest_player(10., wants)
            } else {
                attention::nearest(s, 10., |p| wants(&p))
            };
            if let Some(player) = player {
                let gap: f32 = if me.young && me.kind != CamelHusk {
                    2.5
                } else {
                    3.5
                };
                return Plan::go(Goal::Follow, player.feet, 0.085).within(gap.next_down());
            }
        }
        let farm_young = me.young
            && matches!(
                me.kind,
                Chicken | Cow | Goat | Mooshroom | Pig | Sheep | Rabbit
            );
        if me.young
            && !farm_young
            && let Some(parent) = s.closest(18., |m| !m.young && m.kind == me.kind)
            && dist(me.at, parent.at) > 2.25
        {
            return Plan::go(Goal::Follow, parent.at, 0.095).within(1.25);
        }
        if !s.ridden && !matches!(me.kind, Pig | Camel | CamelHusk | Sniffer) {
            let tempts = |p: &Observer| match me.kind {
                kind if kind.horse_mount() => p.offers(|s| horses::temptation(kind, s.id)),
                Fox => false,
                Strider if p.holds(707) => true,
                _ => p.offers(|s| me.kind.accepts_food_stack(s)),
            };
            let player = if me.kind == ZombieHorse {
                s.closest_player(10., tempts)
            } else {
                s.visible_player(w, 10., tempts)
            };
            if let Some(player) = player {
                // Stop nearer when following food through a one-cell portal.
                if me.kind == Frog
                    && at(w, cell(player.feet)) == Block::NetherPortal
                    && rustcraft_voxel::portals::active_at(w, cell(player.feet))
                {
                    return Plan::go(Goal::Follow, center(cell(player.feet)), 0.085).within(0.4);
                }
                return Plan::go(Goal::Follow, player.feet, 0.085).within(1.6);
            }
        }
        // Food takes priority over a parent. A kit is tempted too, but
        // neither follows an adult rabbit nor regroups with the herd.
        if farm_young
            && me.kind != Rabbit
            && let Some(plan) = self.follow_adult(w, s)
        {
            return plan;
        }
        if me.kind == Frog
            && let Some(prey) = s.visible_mob(w, 8., frogs::prey)
        {
            return chase(prey, 0.10);
        }
        if me.kind == Frog && self.nest_wait.is_some() {
            return self.frog_nest(w, s);
        }
        if me.kind == Fox
            && let Some(at) = s.work
        {
            return Plan::go(Goal::Gather, at, 0.1)
                .within(0.45)
                .until(s.now + 10);
        }
        if matches!(me.kind, Fox | Rabbit)
            && self.plan.until <= s.now
            && self.next_growth_bonus <= s.now
            && let Some(plan) = self.find_crop(w, s)
        {
            return plan;
        }
        if me.kind == Fox
            && let Some(plan) = self.fox_den(w, s)
        {
            return plan;
        }
        // Without a steering item a mounted pig can still wander.
        if !s.ridden
            && !farm_young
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
        if !s.ridden
            && self.plan.until <= s.now
            && self.plan.goal != Goal::Forage
            && matches!(me.kind, Sheep | Horse | Cow | Mooshroom | Pig | Chicken)
        {
            let [x, y, z] = cell(me.at);
            // Foraging is speculative. Look only at streamed food and water.
            let preferred = |w: &World, x, z| {
                let (Some(below), Some(here)) =
                    (w.loaded_block([x, y - 1, z]), w.loaded_block([x, y, z]))
                else {
                    return false;
                };
                match me.kind {
                    Sheep => below == Block::Grass || grazing_plant(here),
                    Horse => below == Block::Grass,
                    Cow => {
                        !here.is_fluid()
                            && [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().any(|[dx, dz]| {
                                w.loaded_block([x + dx, y - 1, z + dz]).is_some_and(water)
                            })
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
                .map(|[a, b]| [a as f32 + 0.5, me.at[1], b as f32 + 0.5])
                && me.loaded_strafe(w, place)
                && let Some(point) = landing(w, me, place, 1.25, 1.)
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
            if let Some(head) = self.night_bed
                && w.loaded_block(head).is_some_and(Block::is_bed)
            {
                return Plan::go(Goal::Shelter, center(head), 0.08)
                    .within(1.)
                    .until(s.now + 100);
            }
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
            if me.kind == Creature::GlowSquid || me.amphibian() || me.kind.nautilus() {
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
