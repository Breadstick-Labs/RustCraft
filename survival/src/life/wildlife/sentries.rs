//! Structure residents. The first visit consumes each marker once, independent
//! of terrain streaming, each resident's later location, or its death.
use super::*;
mod residents;
use rustcraft_voxel::{ChunkPos, machines::PressureBody, structures};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Sentries {
    pub(super) occupied: BTreeSet<Cell>,
    /// Bullet entity ID → targeted explorer. Only the host needs this.
    targets: BTreeMap<u64, u64>,
    /// A fallen shot cannot lock on again, even after a checkpoint.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    falling: BTreeSet<u64>,
}

impl Sentries {
    pub(in crate::life) fn discard(&mut self, id: u64) {
        self.targets.remove(&id);
        self.falling.remove(&id);
    }

    pub(super) fn tracks(&self, id: u64) -> bool {
        self.targets.contains_key(&id) || self.falling.contains(&id)
    }

    pub(in crate::life) fn empty(&self) -> bool {
        self.occupied.is_empty() && self.targets.is_empty() && self.falling.is_empty()
    }
}

// Low three appearance bits identify the supporting face in attachment
// order. The lid extends away from that face by one cell when bit 3 is set.
const ATTACH: [Cell; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];
const OPEN: u8 = 8;
pub(in crate::life) const BULLET_RADIUS: f32 = 0.15625;

fn base([x, y, z]: Cell) -> Point {
    [x as f32 + 0.5, y as f32, z as f32 + 0.5]
}

impl Life {
    fn attachment(
        &self,
        w: &mut World,
        p: Cell,
        players: &[Observer],
        resident: Option<u64>,
    ) -> Option<u8> {
        let clear = |w: &mut World, cell: Cell| {
            if !w.contains_y(cell[1]) || at(w, cell) != Block::Air {
                return false;
            }
            // A fence below an otherwise empty cell may extend into it.
            let below = [cell[0], cell[1] - 1, cell[2]];
            let block = at(w, below);
            if block.tall_barrier()
                && rustcraft_voxel::shape::resolve(block, below, true, |q| at(w, q))
                    .parts()
                    .iter()
                    .any(|part| part.max[1] > 16)
            {
                return false;
            }
            let shell = Mob::unowned(Creature::Shulker, base(cell), false);
            let overlaps = |body, point| shell.pressure_body().overlaps(shell.at, body, point);
            !players
                .iter()
                .any(|p| p.active && overlaps(PressureBody::Player, w.after_push(p.feet)))
                && !self.fleet.views().any(|v| {
                    let body = if v.kind.boat() {
                        PressureBody::Boat
                    } else {
                        PressureBody::Cart
                    };
                    overlaps(body, v.at)
                })
                && !self.entities.iter().any(|e| {
                    e.health > 0
                        && Some(e.id) != resident
                        && (e
                            .collision_body()
                            .is_some_and(|other| shell.overlaps(other))
                            || e.lid()
                                .is_some_and(|lid| overlaps(shell.pressure_body(), lid)))
                })
        };
        if !clear(w, p) {
            return None;
        }
        ATTACH
            .iter()
            .position(|&d| {
                let support = std::array::from_fn(|i| p[i] + d[i]);
                let lid = std::array::from_fn(|i| p[i] - d[i]);
                rustcraft_voxel::shape::full_face(at(w, support), d) && clear(w, lid)
            })
            .map(|index| index as u8)
    }
}

impl Entity {
    pub(in crate::life) fn closed_shell(&self) -> bool {
        matches!(self.body, Body::Creature(Creature::Shulker)) && self.fleece & OPEN == 0
    }

    pub(in crate::life) fn lid(&self) -> Option<Point> {
        if !matches!(self.body, Body::Creature(Creature::Shulker)) || self.fleece & OPEN == 0 {
            return None;
        }
        let d = ATTACH.get(usize::from(self.fleece & 7))?;
        Some(std::array::from_fn(|i| self.at[i] - d[i] as f32))
    }

    pub(in crate::life) fn shell_damage(&self, damage: u8) -> u8 {
        if !self.closed_shell() || damage == 0 {
            return damage;
        }
        // 20 armor, zero toughness, rounded to the simulation's integer HP.
        let raw = f32::from(damage);
        let protection = (20. - raw / 2.).max(4.);
        (raw * (1. - protection / 25.)).round().max(1.) as u8
    }

    pub(in crate::life) fn bullet_contact(
        &mut self,
        actor: &mut Explorer,
        now: u64,
        difficulty: Difficulty,
    ) {
        let Body::ShulkerBullet { velocity } = self.body else {
            return;
        };
        if self.health == 0 {
            return;
        }
        self.health = 0;
        let damage = match difficulty {
            Difficulty::Peaceful => return,
            Difficulty::Easy => 3,
            Difficulty::Normal => 4,
            Difficulty::Hard => 6,
        };
        if !actor.guard_hit(now, velocity, damage)
            && actor.apply_hit(damage, 4, true)
            && actor.vitals.health > 0
        {
            actor.levitate(200);
        }
        actor
            .vitals
            .fatal(crate::vitals::FatalHit::Mob(Creature::Shulker));
    }
}

impl Life {
    pub(super) fn city_residents(&mut self, w: &mut World, players: &[Observer]) {
        let terrain = w.generator();
        if !terrain.is_end()
            || !terrain.has_furnished_landmarks()
            || !(self.time == 1 || self.time.is_multiple_of(20))
        {
            return;
        }
        let mut sites = BTreeSet::new();
        for player in players.iter().filter(|p| p.active) {
            let [x, _, z] = cell(player.feet);
            for site in structures::sites_in(w.generator(), w.seed(), ChunkPos::at(x, z)) {
                if site.kind != structures::Kind::EndCity || !sites.insert(site.origin) {
                    continue;
                }
                for p in site.sentries() {
                    if self.sentries.occupied.contains(&p) || !active(base(p), players) {
                        continue;
                    }
                    // Never replace a player's edit or populate a blocked cell.
                    let Some(face) = self.attachment(w, p, players, None) else {
                        continue;
                    };
                    self.sentries.occupied.insert(p);
                    self.spawn_creature(base(p), Creature::Shulker);
                    self.entities.last_mut().unwrap().fleece = face;
                }
            }
        }
    }

    pub(super) fn shulker_bullets(&mut self, w: &mut World, players: &[Observer]) {
        if self.sentries.targets.is_empty() && self.sentries.falling.is_empty() {
            return;
        }
        use arrows::flight::{BodyHit, Flight, Sweep};
        let bodies: Vec<_> = self
            .entities
            .iter()
            .filter(|e| e.health > 0)
            .filter_map(|e| Mob::snapshot(e, &self.environment, self.night(), self.time))
            .collect();
        let mut hits = Vec::new();
        let mut live = BTreeMap::new();
        let mut falling = BTreeSet::new();
        for e in &mut self.entities {
            let Body::ShulkerBullet { velocity: old } = e.body else {
                continue;
            };
            let owner = self.sentries.targets.get(&e.id);
            if owner.is_none() && !self.sentries.falling.contains(&e.id) {
                e.health = 0;
                continue;
            }
            if self.rules.difficulty == Difficulty::Peaceful || e.age >= 200 || e.health == 0 {
                e.health = 0;
                continue;
            }
            // Track one player for the entire flight. Travel along one axis at
            // a time. A lost target leaves a falling shot, never a new lock.
            let player =
                owner.and_then(|&id| players.iter().find(|p| p.owner == id && p.vulnerable));
            let velocity = if let Some(p) = player {
                guide(e.at, above(p.feet, 0.9), old, e.age)
            } else {
                [0., -0.2, 0.]
            };
            let next: Point = std::array::from_fn(|i| e.at[i] + velocity[i]);
            if !active(e.at, players)
                || !w.generator().contains_y(cell(next)[1])
                || [cell(e.at), cell(next)]
                    .into_iter()
                    .any(|p| matches!(at(w, p), Block::Lava | Block::FlowingLava))
            {
                e.health = 0;
                continue;
            }
            let wall = arrows::contact(w, e.at, velocity);
            let mut sweep = Sweep::new(e.at, velocity, 0, wall.as_ref());
            let mut test = |who, feet, radius: f32, height: f32| {
                sweep.test(
                    who,
                    above(feet, -BULLET_RADIUS),
                    radius + BULLET_RADIUS,
                    height + 2. * BULLET_RADIUS,
                );
            };
            for p in players.iter().filter(|p| p.active && p.vulnerable) {
                test(BodyHit::Player(p.owner), p.feet, 0.3, 1.8);
            }
            for m in &bodies {
                if m.kind == Creature::Shulker && dist(e.at, m.at) < 4. && e.age < 10 {
                    continue;
                }
                test(BodyHit::Creature(m.id), m.at, m.radius(), m.height());
            }
            e.at = sweep.point();
            e.body = Body::ShulkerBullet { velocity };
            match sweep.hit {
                Some(BodyHit::Player(id)) => {
                    self.arrow_flights.insert(
                        e.id,
                        Flight {
                            pending: Some((self.time, id)),
                            ready: true,
                            ..Default::default()
                        },
                    );
                }
                Some(BodyHit::Creature(id)) => {
                    hits.push(id);
                    e.health = 0;
                    continue;
                }
                None if wall.is_some() => {
                    e.health = 0;
                    continue;
                }
                None => {}
            }
            if let Some(p) = player {
                live.insert(e.id, p.owner);
            } else {
                falling.insert(e.id);
            }
        }
        for id in hits {
            if let Some(e) = self
                .entities
                .iter_mut()
                .find(|e| e.id == id && e.health > 0)
                && let Body::Creature(kind) | Body::Young(kind) = e.body
            {
                if kind == Creature::Enderman {
                    Brain::dodge(&mut self.brains, e, self.time);
                    continue;
                }
                let (raw, _) =
                    combat::creature_impact(&mut self.creature_recovery, id, self.time, 4);
                let damage = self.alchemy.damage(e, e.physical_damage(raw));
                e.health = e.health.saturating_sub(damage);
                if damage > 0 && e.health > 0 {
                    self.alchemy.apply_coating(
                        id,
                        kind,
                        crate::alchemy::Dose {
                            effect: crate::alchemy::Effect::Levitation,
                            ticks: 200,
                            amplifier: 0,
                            splash: false,
                        },
                    );
                }
            }
        }
        self.sentries.targets = live;
        self.sentries.falling = falling;
    }

    pub(super) fn launch_bullet(&mut self, start: Point, target: Observer) {
        let velocity = [0.; 3];
        self.entity(start, Body::ShulkerBullet { velocity }, 1);
        self.sentries.targets.insert(self.next_id, target.owner);
    }
}

fn guide(from: Point, to: Point, old: Point, age: u32) -> Point {
    let delta: Point = std::array::from_fn(|i| to[i] - from[i]);
    let axis = (0..3)
        .max_by(|&a, &b| delta[a].abs().total_cmp(&delta[b].abs()))
        .unwrap();
    // Accelerate toward the dominant axis, preserving some inertia when
    // turning a corner. Bound the long-flight speed and the steering step.
    let speed = 0.1536 * 1.025_f32.powi(age.saturating_sub(1).min(26) as i32);
    let mut velocity = old.map(|v| v * 0.8);
    velocity[axis] += delta[axis].clamp(-speed, speed) * 0.2;
    velocity
}

impl Life {
    pub(super) fn guard(
        &mut self,
        w: &mut World,
        index: usize,
        players: &[Observer],
        target: Option<Observer>,
        mut roll: u64,
        actions: &mut Vec<Action>,
    ) {
        let e = &self.entities[index];
        let p = cell(e.at);
        let id = Some(e.id);
        let Some(face) = self.attachment(w, p, players, id) else {
            self.entities[index].fleece &= !OPEN;
            for _ in 0..5 {
                let candidate = p.map(|n| {
                    roll = mix(roll);
                    n + (roll % 17) as i32 - 8
                });
                if candidate[1] > w.min_y()
                    && let Some(face) = self.attachment(w, candidate, players, id)
                {
                    let e = &mut self.entities[index];
                    e.at = base(candidate);
                    e.fleece = face;
                    break;
                }
            }
            return;
        };
        let e = &mut self.entities[index];
        let open = e.fleece & OPEN != 0;
        e.fleece = face;
        let Some(player) = target else {
            return;
        };
        let brain = self.brains.get_mut(&e.id).unwrap();
        e.fleece |= OPEN;
        let focus = brain::Focus::Player(player.owner);
        if !open || brain.plan.focus != Some(focus) || brain.plan.until != self.time {
            brain.next_attack = self.time + 19;
        }
        brain.plan = Plan::wait(Goal::Pursue, e.at)
            .target(focus)
            .until(self.time + 1);
        brain.last_seen = Some((above(player.eye, -1.62), self.time));
        if brain.next_attack <= self.time {
            let lid = e.lid().unwrap();
            let origin = above(std::array::from_fn(|i| (e.at[i] + lid[i]) * 0.5), 0.5);
            actions.push(Action::Bullet(origin, player));
            brain.release = Some((self.time, above(player.eye, -1.62)));
            brain.next_attack = self.time + 20 + (roll % 10) * 10;
        }
    }
}

#[cfg(test)]
mod tests;
