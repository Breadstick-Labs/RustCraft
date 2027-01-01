//! Structure residents. The first visit consumes each marker once, independent
//! of terrain streaming, each resident's later location, or its death.
use super::*;
mod bastion;
mod mansion;
mod monument;
mod relocation;
mod residents;
mod ruins;
mod village;
use rustcraft_voxel::{ChunkPos, machines::PressureBody, structures};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Sentries {
    pub(super) occupied: BTreeSet<Cell>,
    /// A ship's frame and contents are independent of its living crew.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    visited_ships: BTreeSet<Cell>,
    /// Persistent structure residents share the original mansion save field.
    #[serde(
        rename = "mansion",
        default,
        skip_serializing_if = "BTreeSet::is_empty"
    )]
    pub(super) residents: BTreeSet<u64>,
    /// Host-only ticks to the next off-site patrol attempt.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "patrol::read_delay"
    )]
    pub(super) patrol: Option<u16>,
    /// Bullet entity ID → targeted explorer. Only the host needs this.
    targets: BTreeMap<u64, u64>,
    /// Ignore only the firing resident, and only until the shot clears it.
    /// A missing field marks an older save without firing IDs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) launching: Option<BTreeMap<u64, u64>>,
    /// A fallen shot cannot lock on again, even after a checkpoint.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    falling: BTreeSet<u64>,
}

impl Sentries {
    pub(in crate::life) fn check_records(
        &self,
        ids: crate::life::identity::Issued,
    ) -> std::io::Result<()> {
        ids.map(&self.targets)?;
        ids.set(&self.residents)?;
        ids.set(&self.falling)?;
        if let Some(shots) = &self.launching {
            ids.map(shots)?;
            for &id in shots.values() {
                ids.actor(id)?;
            }
        }
        Ok(())
    }

    pub(in crate::life) fn discard(&mut self, id: u64) {
        self.targets.remove(&id);
        if let Some(launching) = &mut self.launching {
            launching.remove(&id);
        }
        self.falling.remove(&id);
    }

    pub(super) fn tracks(&self, id: u64) -> bool {
        self.targets.contains_key(&id) || self.falling.contains(&id)
    }

    pub(in crate::life) fn empty(&self) -> bool {
        self.occupied.is_empty()
            && self.visited_ships.is_empty()
            && self.residents.is_empty()
            && self.patrol.is_none()
            && self.targets.is_empty()
            && self.falling.is_empty()
            && self.launching.as_ref().is_none_or(BTreeMap::is_empty)
    }
}

// ShulkerShell::face indexes the support. The lid opens away from it.
const ATTACH: [Cell; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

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
        self.surface(w, p, players, resident, false)
    }

    fn surface(
        &self,
        w: &mut World,
        p: Cell,
        players: &[Observer],
        resident: Option<u64>,
        landing: bool,
    ) -> Option<u8> {
        // Speculative landings must never bring a new column into play.
        let read = |w: &mut World, cell| {
            if landing {
                w.loaded_block(cell).unwrap_or(Block::VoidAir)
            } else {
                at(w, cell)
            }
        };
        let clear = |w: &mut World, cell: Cell| {
            if !w.contains_y(cell[1]) || read(w, cell) != Block::Air {
                return false;
            }
            // A fence below an otherwise empty cell may extend into it.
            let below = [cell[0], cell[1] - 1, cell[2]];
            let block = read(w, below);
            if block.tall_barrier()
                && rustcraft_voxel::shape::resolve(block, below, true, |q| read(w, q))
                    .parts()
                    .iter()
                    .any(|part| part.max[1] > 16)
            {
                return false;
            }
            let shell = Mob::unowned(Creature::Shulker, base(cell), false);
            let overlaps = |body, point| shell.pressure_body().overlaps(shell.at, body, point);
            let occupied = players.iter().filter(|p| p.active).any(|p| {
                let body = p.pushed_body(w);
                overlaps(body.pressure_body(), body.feet)
            });
            !occupied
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
                rustcraft_voxel::shape::full_face(read(w, support), d) && clear(w, lid)
            })
            .map(|index| index as u8)
    }
}

impl Actor {
    pub(in crate::life) fn closed_shell(&self) -> bool {
        matches!(self.body, Body::Creature(Creature::Shulker)) && !self.form.shell().open
    }

    pub(in crate::life) fn lid(&self) -> Option<Point> {
        if !matches!(self.body, Body::Creature(Creature::Shulker)) {
            return None;
        }
        let shell = self.form.shell();
        if !shell.open {
            return None;
        }
        let d = ATTACH[usize::from(shell.face)];
        Some(std::array::from_fn(|i| self.at[i] - d[i] as f32))
    }
}
impl Entity {
    pub(in crate::life) fn bullet_contact(
        &mut self,
        actor: &mut Explorer,
        now: u64,
        difficulty: Difficulty,
        source: Combatant,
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
        if actor.guard_hit(now, velocity, damage) {
            actor.record_block(Some(source), true);
        } else if actor.apply_hit(damage, 4, true) {
            actor.attacked_by(source);
            if actor.vitals.health > 0 {
                actor.levitate(200);
            }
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
                if let Some((p, normal)) = site.ship_frame()
                    && active(base(p), players)
                    && self.sentries.visited_ships.insert(p)
                {
                    self.furnish_ship(w, p, normal);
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
                    self.entities.last_mut().unwrap().form = Form::Shulker(ShulkerShell {
                        face,
                        ..Default::default()
                    });
                }
            }
        }
    }

    pub(super) fn shulker_bullets(&mut self, w: &mut World, players: &[Observer]) {
        if self.sentries.targets.is_empty() && self.sentries.falling.is_empty() {
            return;
        }
        use arrows::flight::{BodyHit, Sweep};
        let bodies: Vec<_> = self
            .entities
            .iter()
            .filter(|e| e.health > 0)
            .filter_map(|e| {
                Some((
                    Mob::snapshot(e, &self.environment, self.night(), self.time)?,
                    e.lid(),
                ))
            })
            .collect();
        let mut hits = Vec::new();
        let mut live = BTreeMap::new();
        let mut launching = BTreeMap::new();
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
                    .any(|p| at(w, p).is_lava())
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
                test(BodyHit::Player(p.owner), p.feet, 0.3, p.height);
            }
            let source = self
                .sentries
                .launching
                .as_ref()
                .and_then(|ids| ids.get(&e.id));
            for (m, lid) in &bodies {
                // The old format protected every nearby shell for ten
                // ticks. Infer only an overlapping source on the first load.
                let legacy = self.sentries.launching.is_none()
                    && e.age < 10
                    && m.kind == Creature::Shulker
                    && !launching.contains_key(&e.id);
                if (source == Some(&m.id) || legacy)
                    && std::iter::once(m.at).chain(*lid).any(|feet| {
                        let center = above(feet, 0.5);
                        (0..3).all(|i| (e.at[i] - center[i]).abs() <= 0.5 + BULLET_RADIUS)
                    })
                {
                    launching.insert(e.id, m.id);
                    continue;
                }
                test(BodyHit::Creature(m.id), m.at, m.radius(), m.height());
                if let Some(lid) = lid {
                    test(BodyHit::Creature(m.id), *lid, m.radius(), m.height());
                }
            }
            e.at = sweep.point();
            e.body = Body::ShulkerBullet { velocity };
            match sweep.hit {
                Some(BodyHit::Player(id)) => {
                    let flight = self.arrow_flights.entry(e.id).or_default();
                    flight.pending = Some((self.time, id));
                    flight.ready = true;
                }
                Some(BodyHit::Creature(id)) => {
                    hits.push((id, e.id));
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
        for (id, shot) in hits {
            if let Some(index) = self
                .entities
                .iter()
                .position(|e| e.id == id && e.health > 0)
                && let Body::Creature(kind) | Body::Young(kind) = self.entities[index].body
            {
                let e = &mut self.entities[index];
                if kind == Creature::Enderman {
                    Brain::dodge(&mut self.brains, e, self.time);
                    continue;
                }
                let raw = self
                    .alchemy
                    .creature_hit(&mut self.creature_recovery, e, self.time, 4);
                let (damage, landed) = self.alchemy.physical_hit(e, raw, &mut self.recovery);
                rescue::hands!(self).injure(e, damage, &mut self.alchemy);
                if landed {
                    self.recent_hits.mob_hit(id);
                    if e.health == 0
                        && kind == Creature::Skeleton
                        && let Some(owner) = self.recent_hits.credited_player(id, self.time)
                    {
                        self.achievements.skeleton_shot(owner, players, e.at, None);
                    }
                }
                if landed && e.health > 0 {
                    if kind == Creature::Shulker {
                        self.shell_hit(w, players, index, shot);
                    }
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
        launching.retain(|id, _| self.sentries.tracks(*id));
        self.sentries.launching = Some(launching);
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
        roll: u64,
        actions: &mut Vec<Action>,
    ) {
        let e = &self.entities[index];
        let p = cell(e.at);
        let id = Some(e.id);
        let mut shell = e.form.shell();
        let Some(face) = self.attachment(w, p, players, id) else {
            shell.open = false;
            self.entities[index].form = Form::Shulker(shell);
            self.relocate_shell(w, players, index, roll);
            return;
        };
        let e = &mut self.entities[index];
        let open = shell.open;
        shell.open = target.is_some();
        shell.face = face;
        e.form = Form::Shulker(shell);
        let Some(player) = target else {
            return;
        };
        let brain = self.brains.get_mut(&e.id).unwrap();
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
            actions.push(Action::Bullet(origin, player, e.id));
            brain.release = Some((self.time, above(player.eye, -1.62)));
            brain.next_attack = self.time + 20 + (roll % 10) * 10;
        }
    }
}

#[cfg(test)]
mod tests;
