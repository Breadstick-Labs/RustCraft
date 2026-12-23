//! Resolve creature interactions after every member of the group has decided.
use super::*;
use brain::Focus;

pub(super) enum Action {
    Snow(Cell),
    Egg(Point),
    Blast(u64, Cell, u8),
    Strike(u64, Mob),
    Sting(Mob, Mob),
    Missile(Point, Point, bool, u64),
    BeeSting(u64, u64),
    NetherShot(Point, Point, u16),
}

impl Brain {
    pub(super) fn attack(&mut self, w: &mut World, s: &Senses, actions: &mut Vec<Action>) {
        if s.now < self.next_attack {
            return;
        }
        use Creature::*;
        let me = s.me;
        let point = match self.plan.focus {
            Some(Focus::Creature(id)) => {
                let Some(other) = s.neighbors().find(|m| m.id == id) else {
                    return;
                };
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
            e.at = wall.as_ref().map_or_else(
                || std::array::from_fn(|axis| start[axis] + velocity[axis]),
                |hit| hit.at,
            );
            if let Some(post) = leads::crossed_knot(&self.leads, w, start, e.at) {
                knots.push(post);
                e.health = 0;
                continue;
            }
            if let Some(hit) = wall {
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
                hits.push((target.id, arrow, None));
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
                hits.push((id, true, Some(shooter)));
                e.health = 0;
            }
        }
        for post in knots {
            self.cut_knot(post);
        }
        for (id, arrow, shooter) in hits {
            if let Some(e) = self
                .entities
                .iter_mut()
                .find(|e| e.id == id && e.health > 0)
            {
                let damage = self.alchemy.damage(e, if arrow { 4 } else { 2 });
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
                Action::Sting(target, source) => self.sting(target, source),
                Action::Strike(id, attacker) => self.creature_strike(w, id, attacker),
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
                    self.apply_blast(w, blast);
                }
                Action::Egg(point) => self.drop_stack(point, Stack::one(344)),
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
