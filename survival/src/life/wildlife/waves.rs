//! Casts settle after movement. A delayed eruption keeps its chosen floor
//! even if the caster dies, and can never follow a defender around a corner.
use super::*;
use Creature::*;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

mod ravage;
mod teeth;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Tooth {
    at: Point,
    yaw: u8,
    due: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    caster: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Impact {
    Roar,
    Fangs,
    Orphan,
}

impl Impact {
    fn damage(self, difficulty: Difficulty) -> u8 {
        match self {
            Self::Orphan => 6,
            _ => arrows::flight::scaled(6, difficulty),
        }
    }
}

// Fangs and a roar can reach a player together. The shield only
// intercepts the roar, and the shove persists even on a block.
#[derive(Clone, Debug, Default)]
struct Contact {
    time: u64,
    fangs: u8,
    caster: Option<Combatant>,
    roar: Option<(Point, u64)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Waves {
    queued: Vec<Tooth>,
    // Only the server needs the caster, from eruption until impact.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    casters: BTreeMap<u64, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fallen: BTreeMap<u64, u64>,
    #[serde(skip)]
    contacts: BTreeMap<u64, Contact>,
    #[serde(skip)]
    roars: Vec<(Point, u64)>,
}

fn catches(origin: Point, feet: Point, radius: f32, height: f32) -> bool {
    // The player's half width is just over .3. Keep the last fraction
    // when expanding the jaws or the .75 corner drops out of the box.
    let offset = (origin[0] - feet[0]).abs().max((origin[2] - feet[2]).abs());
    feet[1] <= origin[1] + 0.8
        && origin[1] < feet[1] + height
        && f64::from(offset) < f64::from(radius) + 0.45
}

fn in_roar(origin: Point, feet: Point, radius: f32, height: f32) -> bool {
    let [width, tall, _] = Ravager.species().dimensions(false);
    // Inflate the beast's whole box. Intervening walls do not shield it.
    feet[1] <= origin[1] + tall + 4.
        && feet[1] + height > origin[1] - 4.
        && (feet[0] - origin[0]).abs().max((feet[2] - origin[2]).abs()) < width * 0.5 + 4. + radius
}

fn shove(from: Point, to: Point, recoil: f32) -> Point {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    let scale = 4. / (dx * dx + dz * dz).max(0.001) + recoil / dx.hypot(dz).max(0.001);
    [dx * scale, 0.2, dz * scale]
}

// Player launches travel over the normal motion channel in blocks per second.
fn launch([x, y, z]: Point) -> Point {
    [
        (x * 20.).clamp(-20., 20.),
        y * 20.,
        (z * 20.).clamp(-20., 20.),
    ]
}

impl Brain {
    pub(super) fn guarded_bite(&mut self, e: &Entity, feet: Point, now: u64) -> Point {
        if mix(e.id ^ now) & 1 == 1 {
            return launch(shove(e.at, feet, 0.));
        }
        self.ravager_recovery = Some(79);
        let dx = feet[0] - e.at[0];
        let dz = feet[2] - e.at[2];
        let separation = 0.05 / dx.hypot(dz).max(0.001);
        launch([dx * separation, 0., dz * separation])
    }

    pub(super) fn stun_recoil(&self, w: &mut World, e: &mut Entity, me: Mob) {
        let (Some(left @ 73..=78), Some((_, defender))) = (self.ravager_recovery, self.release)
        else {
            return;
        };
        // Contact settles after movement. Pay the initial separation on
        // the next step, then apply drag after the landing.
        let distance = if left == 78 {
            0.05 * (1. + 0.91)
        } else {
            0.05 * 0.91 * 0.91 * 0.546f32.powi(i32::from(77 - left))
        };
        let [x, y, z] = e.at;
        let dx = x - defender[0];
        let dz = z - defender[2];
        let scale = distance / dx.hypot(dz).max(0.001);
        let next = [x + dx * scale, y, z + dz * scale];
        if terrain::fits_read(w, me, next, terrain::TerrainRead::Loaded) {
            e.at = next;
        }
    }

    pub(super) fn ravager_stopped(&mut self, s: &Senses, actions: &mut Vec<Action>) -> bool {
        // Older saves kept only the deadline for ending a stun.
        let legacy = self.wake_at.take().and_then(|end| end.checked_sub(s.now));
        let Some(ticks) = self
            .ravager_recovery
            .or_else(|| legacy.map(|t| t.min(39) as u8 + 40))
        else {
            // A normal bite delays another attack without stopping pursuit.
            // Rebase the deadline after time spent outside active range.
            if let Some(ticks) = self.ravager_bite {
                let left = ticks.min(29).saturating_sub(1);
                self.ravager_bite = (left > 0).then_some(left);
                self.next_attack = s.now.saturating_add(u64::from(left));
            }
            return false;
        };
        self.ravager_bite = None;
        // The bite consumes the first stun tick. Count only active steps.
        // With the bite at 1, start roaring at 40, hit at 50, resume
        // movement after 60 and allow the next bite at 80.
        let left = ticks.min(79).saturating_sub(1);
        self.ravager_recovery = (left > 0).then_some(left);
        self.next_attack = s.now + u64::from(left);
        if left == 30 {
            self.release = Some((s.now, self.plan.destination));
            actions.push(Action::Roar(s.me.at, s.me.id));
        }
        if left < 20 {
            return false;
        }
        self.pursuit = None;
        true
    }
}

impl Waves {
    pub(in crate::life) fn check_records(
        &self,
        ids: crate::life::identity::Issued,
    ) -> std::io::Result<()> {
        ids.map(&self.casters)?;
        ids.map(&self.fallen)?;
        for &id in self
            .casters
            .values()
            .chain(self.queued.iter().filter_map(|q| q.caster.as_ref()))
        {
            ids.actor(id)?;
        }
        Ok(())
    }

    pub(in crate::life) fn empty(&self) -> bool {
        self.queued.is_empty() && self.casters.is_empty() && self.fallen.is_empty()
    }
    pub(super) fn fallen_evoker(&mut self, id: u64, until: u64) {
        // The defeat animation itself is omitted from a save, but its
        // remaining lifetime still governs spell damage and allegiance.
        self.fallen.insert(id, until);
    }
    pub(super) fn roar(&mut self, at: Point, id: u64) {
        self.roars.push((at, id));
    }
    pub(super) fn fangs(
        &mut self,
        w: &World,
        now: u64,
        origin: Point,
        target: Point,
        caster: Option<u64>,
    ) {
        let dir = (target[0] - origin[0]).atan2(origin[2] - target[2]);
        let floor = origin[1].min(target[1]);
        let high = origin[1].max(target[1]) + 1.;
        let mut place = |radius: f32, angle: f32, delay: u64| {
            let mut p = [
                origin[0] + radius * angle.sin(),
                high,
                origin[2] - radius * angle.cos(),
            ];
            if let Some(y) = teeth::floor(w, p, floor) {
                p[1] = y;
                self.queued.push(Tooth {
                    at: p,
                    yaw: (angle.rem_euclid(TAU) * (256. / TAU)).round() as u16 as u8,
                    due: now + delay,
                    caster,
                });
            }
        };
        if dist(origin, target) < 9. {
            for i in 0..5 {
                place(1.5, dir + TAU * i as f32 / 5., 0);
            }
            for i in 0..8 {
                place(2.5, dir + TAU * (i as f32 + 0.6) / 8., 3);
            }
        } else {
            for i in 0..16 {
                place((i + 1) as f32 * 1.25, dir, i);
            }
        }
    }
    pub(in crate::life) fn touch(
        &mut self,
        a: &mut Explorer,
        feet: Point,
        now: u64,
        difficulty: Difficulty,
    ) -> Option<Point> {
        let contact = self.contacts.remove(&a.owner)?;
        if contact.time != now || a.mode == crate::progress::Mode::Creative {
            return None;
        }
        // Match creature resolution order. Hurt recovery admits only the
        // excess of a stronger second hit, before physical mitigation.
        if contact.fangs != 0 && a.apply_hit(contact.fangs, 0, false) {
            if let Some(source) = contact.caster {
                a.attacked_by(source);
            }
            if a.vitals.health == 0 {
                a.vitals.fatal(crate::vitals::FatalHit::Mob(Evoker));
                return None;
            }
        }
        let (origin, id) = contact.roar?;
        let damage = Impact::Roar.damage(difficulty);
        if a.guard_against(
            now,
            std::array::from_fn(|i| feet[i] - origin[i]),
            damage,
            Combatant::Mob(id),
        ) {
            return Some(launch(shove(origin, feet, 0.)));
        }
        let before = a.vitals.exact_health();
        if a.apply_hit(damage, 0, true) {
            a.attacked_by(Combatant::Mob(id));
        }
        a.vitals.fatal(crate::vitals::FatalHit::Mob(Ravager));
        let recoil = if before > a.vitals.exact_health() {
            0.4
        } else {
            0.
        };
        Some(launch(shove(origin, feet, recoil)))
    }
}
impl Life {
    pub(super) fn waves(&mut self, players: &[Observer]) {
        self.waves.contacts.clear();
        let mut impacts = Vec::new();
        let peaceful = self.rules.difficulty == Difficulty::Peaceful;
        if peaceful {
            self.waves = Default::default();
        }
        self.waves.fallen.retain(|_, until| {
            (1..=u64::from(DEATH_TICKS)).contains(&until.saturating_sub(self.time))
        });
        let owners = std::mem::take(&mut self.waves.casters);
        for e in &mut self.entities {
            if matches!(
                e.body,
                Body::Shot {
                    kind: ShotKind::Fangs,
                    ..
                }
            ) {
                if peaceful || e.age >= 22 {
                    e.health = 0;
                } else if e.health > 0 && e.age <= 8 {
                    let owner = owners.get(&e.id).copied();
                    if e.age == 8 {
                        impacts.push((e.at, owner));
                    } else if let Some(id) = owner {
                        self.waves.casters.insert(e.id, id);
                    }
                }
            }
        }
        let mut due = Vec::new();
        self.waves.queued.retain(|f| {
            if f.due == self.time {
                due.push((f.at, f.yaw, f.caster));
            }
            f.due > self.time
        });
        for (at, yaw, caster) in due {
            self.entity(
                at,
                Body::Shot {
                    kind: ShotKind::Fangs,
                    velocity: [0.; 3],
                },
                1,
            );
            self.entities.last_mut().unwrap().form = Form::Fangs { yaw };
            if let Some(id) = caster {
                self.waves.casters.insert(self.next_id, id);
            }
        }
        let mut evokers = BTreeSet::new();
        if !impacts.is_empty() {
            evokers.extend(self.waves.fallen.keys().copied());
            for e in &self.entities {
                if matches!(e.body, Body::Creature(Evoker)) {
                    evokers.insert(e.id);
                }
            }
        }
        let bites = impacts.into_iter().map(|(at, caster)| {
            // Old saves omitted the caster. Preserve their difficulty scaling.
            let source = if caster.is_some_and(|id| !evokers.contains(&id)) {
                Impact::Orphan
            } else {
                Impact::Fangs
            };
            (at, source, caster)
        });
        let roars = self
            .waves
            .roars
            .drain(..)
            .map(|(p, id)| (p, Impact::Roar, Some(id)));
        for (at, source, caster) in bites.chain(roars) {
            let roar = source == Impact::Roar;
            let hit = |feet: Point, radius, height| {
                if roar {
                    in_roar(at, feet, radius, height)
                } else {
                    catches(at, feet, radius, height)
                }
            };
            for p in players
                .iter()
                .filter(|p| p.active && p.vulnerable && hit(p.feet, 0.3, p.height))
            {
                let contact = self.waves.contacts.entry(p.owner).or_default();
                contact.time = self.time;
                if roar {
                    contact.roar = caster.map(|id| (at, id));
                } else if source.damage(self.rules.difficulty) > contact.fangs {
                    contact.fangs = source.damage(self.rules.difficulty);
                    contact.caster = (source == Impact::Fangs)
                        .then(|| caster.map_or(Combatant::UnidentifiedMob, Combatant::Mob));
                }
            }
            for e in &mut self.entities {
                let Some(m) = e.collision_body() else {
                    continue;
                };
                if e.health == 0
                    || (roar && m.kind == Ravager)
                    || !hit(e.at, m.radius(), m.height())
                {
                    continue;
                }
                let illager = matches!(m.kind, Evoker | Illusioner | Vindicator | Pillager);
                if source == Impact::Fangs
                    && (illager
                        || (m.kind == Vex
                            && self
                                .brains
                                .get(&e.id)
                                .and_then(Brain::vex_owner)
                                .is_some_and(|id| evokers.contains(&id))))
                {
                    continue;
                }
                let mut landed = false;
                if !roar || !illager {
                    let base =
                        self.alchemy
                            .creature_hit(&mut self.creature_recovery, e, self.time, 6);
                    let (damage, hit) = if roar {
                        self.alchemy.physical_hit(e, base, &mut self.recovery)
                    } else {
                        let injury = self.alchemy.magical_hit(e, base);
                        (injury.unwrap_or(0), injury.is_some())
                    };
                    landed = hit;
                    rescue::hands!(self).injure(e, damage, &mut self.alchemy);
                    if landed && source != Impact::Orphan {
                        self.recent_hits.mob_hit(e.id);
                    }
                }
                if roar
                    && e.health > 0
                    && m.kind != Shulker
                    && !e.creaking_frozen()
                    && !self.jockeys.iter().any(|j| j.rider == e.id)
                {
                    let extra = if landed && m.kind != IronGolem {
                        0.4
                    } else {
                        0.
                    };
                    let [x, y, z] = shove(at, e.at, extra);
                    let brain = self
                        .brains
                        .entry(e.id)
                        .or_insert_with(|| Brain::new(Mob { id: e.id, ..m }, self.time));
                    brain.navigation.recoil = Some([x.clamp(-1.5, 1.5), y, z.clamp(-1.5, 1.5)]);
                }
            }
        }
    }
    pub(super) fn summon(&mut self, w: &World, source: Mob) {
        // Admission happened when the caster began the spell. Vexes phase
        // through blocks, so each can arrive inside stone or share a cell.
        let [x, y, z] = source.at.map(f32::floor);
        let draw = mix(w.seed() ^ source.id.rotate_left(31) ^ self.time);
        for i in 0..3 {
            let seed = mix(draw ^ i);
            let offset = |n: u64| (n % 5) as f32 - 2. + 0.5;
            let at = [x + offset(seed), y + 1., z + offset(seed / 5)];
            self.entity(at, Body::Creature(Vex), Vex.max_hp());
            self.equip_raider(seed, Vex);
            let id = self.next_id;
            let me = Mob {
                id,
                ..Mob::unowned(Vex, at, false)
            };
            let mut brain = Brain::new(me, self.time);
            brain.bind_vex(source.id, 20 * (30 + ((seed >> 16) % 90) as u16));
            self.brains.insert(id, brain);
        }
    }
}
