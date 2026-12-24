//! Resolve creature interactions after every member of the group has decided.
use super::*;
use crate::life::mechanisms::cart_ignition;
use brain::Focus;

pub(super) enum Action {
    Snow(Cell),
    Nest(u64),
    Wake(Cell),
    Burrow(u64, Cell),
    Drop(Point, Stack),
    Blast(u64, Cell, u8),
    Strike(u64, Mob),
    Eat(u64, u64),
    Sting(Mob, Mob),
    Missile(Point, Point, bool, u64),
    BeeSting(u64, u64),
    Bullet(Point, Observer),
    NetherShot(Point, Point, u16),
}

impl Brain {
    pub(super) fn attack(&mut self, w: &mut World, s: &Senses, actions: &mut Vec<Action>) {
        use Creature::*;
        let me = s.me;
        if matches!(me.kind, Blaze | Ghast) {
            let sight = match self.plan.focus {
                Some(Focus::Player(owner)) => s.player(owner).is_some_and(|p| {
                    p.vulnerable
                        && dist(me.at, p.feet) < 32. * 32.
                        && clear_line(w, above(me.at, me.eye_height()), above(p.feet, 0.9))
                }),
                _ => false,
            };
            self.charging = sight;
            if !sight {
                self.volley = 0;
                self.next_attack = self.next_attack.max(s.now + 20);
                return;
            }
        }
        if s.now < self.next_attack {
            return;
        }
        let point = match self.plan.focus {
            Some(Focus::Creature(id)) => {
                let Some(other) = s.neighbors().find(|m| m.id == id) else {
                    return;
                };
                if me.kind == Frog {
                    if !me.young
                        && frogs::prey(&other)
                        && dist(me.at, other.at) < 2.5 * 2.5
                        && clear_line(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height()),
                        )
                    {
                        actions.push(Action::Eat(me.id, id));
                        self.strike = Some((s.now, other.at));
                        self.next_attack = s.now + 20;
                    }
                    return;
                }
                if matches!(me.kind, Wolf | Zombie) {
                    if dist(me.at, other.at) < 2.3
                        && clear_line(w, above(me.at, 0.65), above(other.at, 0.65))
                    {
                        actions.push(Action::Strike(id, me));
                        self.strike = Some((s.now, other.at));
                        self.next_attack = s.now + 20;
                    }
                    return;
                }
                above(other.at, 0.7)
            }
            Some(Focus::Player(owner)) => {
                if !matches!(me.kind, Skeleton | Stray | Bogged | Blaze | Ghast) {
                    return;
                }
                let Some(player) = s.player(owner).filter(|p| p.vulnerable) else {
                    return;
                };
                above(player.feet, 0.9)
            }
            None => return,
        };
        let start = above(me.at, me.eye_height());
        let len = dist(start, point).sqrt();
        let range = match me.kind {
            Skeleton | Stray | Bogged => 15.,
            SnowGolem => 12.,
            Blaze | Ghast => 32.,
            _ => return,
        };
        if !(0.1..range).contains(&len) || !clear_line(w, start, point) {
            return;
        }
        let direction: Point = std::array::from_fn(|axis| (point[axis] - start[axis]) / len);
        if matches!(me.kind, Skeleton | Stray | Bogged | SnowGolem) {
            let arrow = me.kind != SnowGolem;
            let speed = if arrow { 0.55 } else { 0.5 };
            let mut velocity = direction.map(|d| d * speed);
            velocity[1] += 0.004 * (len / speed - 1.).max(0.);
            actions.push(Action::Missile(start, velocity, arrow, me.id));
            self.strike = Some((s.now, point));
            self.next_attack = s.now + if arrow { 50 } else { 35 };
        } else if len > 1.5 {
            self.strike = Some((s.now, point));
            let origin = std::array::from_fn(|axis| start[axis] + direction[axis] * 1.3);
            if me.kind == Ghast {
                actions.push(Action::NetherShot(origin, direction, 51));
                self.next_attack = s.now + 65;
            } else {
                actions.push(Action::NetherShot(origin, direction, 377));
                self.volley = (self.volley + 1) % 3;
                self.next_attack = s.now + if self.volley == 0 { 70 } else { 8 };
            }
        }
    }
}

impl Life {
    pub(super) fn step_missiles(&mut self, w: &mut World, players: &[Observer]) {
        if !self
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Missile { .. }))
        {
            return;
        }
        let night = self.night();
        let enemies: Vec<_> = self
            .entities
            .iter()
            .filter(|e| e.health > 0)
            .filter_map(|e| Mob::snapshot(e, &self.environment, night, self.time))
            .filter(|me| me.threat)
            .collect();
        let bees = if self.apiary.shooters.is_empty() {
            Vec::new()
        } else {
            self.entities
                .iter()
                .filter(|e| e.health > 0 && e.bee())
                .filter_map(|e| Mob::snapshot(e, &self.environment, night, self.time))
                .collect::<Vec<_>>()
        };
        let mut hits = Vec::new();
        let mut knots = Vec::new();
        let mut cart_hits = Vec::new();
        for e in &mut self.entities {
            let Body::Missile {
                mut velocity,
                arrow,
            } = e.body
            else {
                continue;
            };
            if e.age > 100 || e.health == 0 {
                e.health = 0;
                continue;
            }
            if !active(e.at, players) {
                continue;
            }
            let start = e.at;
            let wall = if arrow {
                arrows::contact(w, start, velocity)
            } else {
                None
            };
            let cart = if arrow {
                cart_ignition::intercept(&self.fleet, start, velocity, wall.as_ref())
            } else {
                None
            };
            let dest = if let Some((_, t)) = cart {
                std::array::from_fn(|axis| start[axis] + velocity[axis] * t)
            } else {
                wall.as_ref().map_or_else(
                    || std::array::from_fn(|axis| start[axis] + velocity[axis]),
                    |hit| hit.at,
                )
            };
            if arrow {
                cart_ignition::heat_arrow(w, e, dest);
            }
            e.at = dest;
            if let Some(post) = leads::crossed_knot(&self.leads, w, start, e.at) {
                knots.push(post);
                e.health = 0;
                continue;
            }
            if let Some((view, _)) = cart {
                let damage = combat::arrow_damage(velocity, false, 0);
                cart_hits.push(cart_ignition::Hit::arrow(
                    view,
                    velocity,
                    e.fleece != 0,
                    damage,
                ));
                self.apiary.shooters.remove(&e.id);
                e.health = 0;
                continue;
            }
            if let Some(hit) = wall {
                crate::life::village::projectile(
                    &mut self.notes,
                    self.time,
                    w,
                    hit.support,
                    hit.at,
                    velocity,
                );
                self.environment.hit_chorus(w, self.time, hit.support);
                self.lodged_arrows.push(hit.lodge(e, false));
                e.health = 0;
                continue;
            }
            if !arrow && !clear_line(w, start, e.at) {
                e.health = 0;
                continue;
            }
            velocity[1] -= 0.008;
            e.body = Body::Missile { velocity, arrow };
            if let Some(target) = enemies.iter().find(|m| {
                (!arrow || m.kind == Creature::Creeper)
                    && dist(above(m.at, 0.8), e.at) < 0.65
                    && clear_line(w, e.at, above(m.at, 0.8))
            }) {
                hits.push((target.id, arrow, None, velocity));
                e.health = 0;
            } else if arrow && !bees.is_empty()
                && let Some(&shooter)=self.apiary.shooters.get(&e.id)
                // Keep the same actor contact test and priority as tick_contacts.
                && !players.iter().any(|p|p.active && dist(above(p.feet,1.),e.at)<1.)
                && let Some((_,id))=bees.iter().filter_map(|m|{
                    let direction=std::array::from_fn(|i|e.at[i]-start[i]);
                    let fraction=combat::contact(start,direction,m.at,m.radius(),m.height())?;
                    (fraction<=1.).then_some((fraction,m.id))
                }).min_by(|a,b|a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            {
                hits.push((id, true, Some(shooter), velocity));
                e.health = 0;
            }
        }
        for hit in cart_hits {
            hit.apply(self, w);
        }
        for post in knots {
            self.cut_knot(post);
        }
        for (id, arrow, shooter, velocity) in hits {
            if let Some(e) = self
                .entities
                .iter_mut()
                .find(|e| e.id == id && e.health > 0)
            {
                if !arrow {
                    if matches!(e.body, Body::Creature(Creature::Shulker)) {
                        continue;
                    }
                    let [x, y, z] = e.at;
                    e.displace(w, [x + velocity[0] * 0.7, y, z + velocity[2] * 0.7], false);
                    if !matches!(e.body, Body::Creature(Creature::Blaze)) {
                        continue;
                    }
                }
                let damage = self.alchemy.damage(e, if arrow { 4 } else { 3 });
                e.health = e.health.saturating_sub(damage);
                if let Some(shooter) = shooter {
                    if e.health > 0 && damage > 0 {
                        let point = e.at;
                        self.alarmed_by_mob(point, shooter);
                    }
                } else if e.health == 0 && arrow {
                    let point = e.at;
                    let disc = 2256 + (mix(w.seed() ^ self.time ^ id) % 11) as u16;
                    self.drop_stack(point, Stack::one(disc));
                }
            }
        }
    }

    pub(super) fn resolve_actions(&mut self, w: &mut World, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::Nest(id) => self.lay_clutch(w, id),
                Action::Bullet(origin, target) => self.launch_bullet(origin, target),
                Action::Eat(frog, prey) => self.eat_cube(w, frog, prey),
                Action::Sting(target, source) => self.sting(target, source),
                Action::Strike(id, attacker) => self.creature_strike(w, id, attacker),
                Action::Wake([x, y, z]) => {
                    // Search loaded stone only. A group alarm must not trigger
                    // one terrain search per ally or recursively wake a cave.
                    for radius in 0_i32..=10 {
                        let mut woke = false;
                        for dx in -radius..=radius {
                            for dz in -radius..=radius {
                                if dx.abs().max(dz.abs()) != radius {
                                    continue;
                                }
                                for dy in -5..=5 {
                                    let p = [x + dx, y + dy, z + dz];
                                    if w.loaded_block(p).and_then(Block::infested_host).is_some()
                                        && self.change(w, p, Block::Air)
                                    {
                                        self.release_silverfish(p);
                                        woke = true;
                                    }
                                }
                            }
                        }
                        if woke {
                            break;
                        }
                    }
                }
                Action::Burrow(id, [x, y, z]) => {
                    if self.entities.iter().any(|e| e.id == id && e.health > 0) {
                        for p in [
                            [x + 1, y, z],
                            [x - 1, y, z],
                            [x, y, z + 1],
                            [x, y, z - 1],
                            [x, y - 1, z],
                            [x, y + 1, z],
                        ] {
                            if let Some(occupied) = w.loaded_block(p).and_then(Block::infested)
                                && self.change(w, p, occupied)
                            {
                                self.entities.retain(|e| e.id != id);
                                break;
                            }
                        }
                    }
                }
                Action::Snow([x, y, z]) => {
                    if w.get(x, y, z) == Block::Air && w.get(x, y - 1, z).is_solid() {
                        self.change(w, [x, y, z], Block::SnowLayer);
                    }
                }
                Action::Blast(id, point, power) => {
                    // Self-detonation consumes the source without a combat drop.
                    self.entities.retain(|e| {
                        if e.id == id {
                            self.alchemy.detonation(e);
                            false
                        } else {
                            true
                        }
                    });
                    let blast = self.machines.detonate(w, point, power, self.time);
                    let charged = self.charged_creepers.contains(&id).then_some(id);
                    self.apply_blast_from(w, blast, charged);
                }
                Action::Drop(point, stack) => self.drop_stack(point, stack),
                Action::BeeSting(bee, target) => self.sting_attacker(w, bee, target),
                Action::Missile(point, velocity, arrow, shooter) => {
                    self.entity(point, Body::Missile { velocity, arrow }, 1);
                    if arrow && !self.apiary.flight.is_empty() {
                        let id = self.entities.last().unwrap().id;
                        self.apiary.shooters.insert(id, shooter);
                    }
                }
                Action::NetherShot(point, direction, item) => {
                    self.throw_item(point, direction, item, None);
                }
            }
        }
    }
}
