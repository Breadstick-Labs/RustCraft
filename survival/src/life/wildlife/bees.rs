//! The winged body is visible to peers. The authoritative home, target,
//! pollination and sting timers are simulation state.
use super::*;
use crate::life::apiary::Resident;

mod flight;
mod gather;
mod sting;
#[cfg(test)]
mod tests;
pub(in crate::life) use gather::food;

pub(in crate::life) fn eyeblossom_poison(
    alchemy: &mut splash::Alchemy,
    id: u64,
    difficulty: Difficulty,
) {
    use crate::alchemy::{Dose, Effect};
    if difficulty != Difficulty::Peaceful && alchemy.active(id, Effect::Poison).is_none() {
        alchemy.absorb(
            id,
            Dose {
                effect: Effect::Poison,
                amplifier: 0,
                ticks: 25,
                splash: false,
            },
            false,
        );
    }
}

// The same integer can name an explorer and a creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Target {
    Player(u64),
    Mob(u64),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(in crate::life) struct Forager {
    home: Option<Cell>,
    flower: Option<Cell>,
    hover: u16,
    avoid: Option<Cell>,
    blocked: u8,
    retry: u8,
    search: u8,
    nectar: bool,
    pollinated: u8,
    wet: u16,
    pursuit: Option<(Target, u16)>,
    spent: u16,
    health: u16,
}

impl Forager {
    pub(in crate::life) fn check_records(
        &self,
        ids: crate::life::identity::Issued,
    ) -> std::io::Result<()> {
        if let Some((Target::Mob(id), _)) = self.pursuit {
            ids.actor(id)?;
        }
        Ok(())
    }

    pub(in crate::life) fn new(health: u16) -> Self {
        Self {
            health,
            ..Default::default()
        }
    }

    fn appearance(&self) -> form::Bee {
        form::Bee {
            nectar: self.nectar,
            angry: self.pursuit.is_some(),
            spent: self.spent != 0,
            foraging: self.hover != 0,
        }
    }

    pub(in crate::life) fn valid(&self, e: &Entity) -> bool {
        e.bee()
            && (1..=10).contains(&e.health)
            && (1..=10).contains(&self.health)
            && e.at.into_iter().all(f32::is_finite)
            && self.hover <= 400
            && self.spent <= 1200
            && self.pollinated <= 10
            && self
                .pursuit
                .is_none_or(|(_, timer)| (1..=780).contains(&timer) && self.spent == 0)
            && self.appearance() == e.form.bee()
            && self.search <= 20
            && self.retry <= 20
            && [self.home, self.flower, self.avoid]
                .into_iter()
                .flatten()
                .all(apiary::in_bounds)
    }
}

impl crate::life::Actor {
    pub fn bee(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Bee) | Body::Young(Creature::Bee)
        )
    }
}

impl Life {
    pub(in crate::life) fn bee_alarm(&mut self, origin: Point, owner: u64) {
        self.disturb(origin, Target::Player(owner));
    }

    fn disturb(&mut self, origin: Point, attacker: Target) {
        if self.rules.difficulty == Difficulty::Peaceful {
            return;
        }
        for e in &mut self.entities {
            if !e.bee() || e.health == 0 || dist(e.at, origin) > 16. * 16. {
                continue;
            }
            let flight = self
                .apiary
                .flight
                .entry(e.id)
                .or_insert_with(|| Forager::new(e.health));
            if flight.spent > 0 {
                continue;
            }
            let seconds = 20 + (mix(self.time.rotate_left(19) ^ e.id) % 20) as u16;
            flight.pursuit = Some((attacker, seconds * 20));
            flight.hover = 0;
            e.form = Form::Bee(flight.appearance());
        }
    }

    pub(in crate::life) fn bee_exit_open(&self, w: &mut World, p: Point, young: bool) -> bool {
        let bee = Mob::unowned(Creature::Bee, p, young);
        !at(w, cell(p)).is_fluid() && self.spawn_room(w, bee)
    }

    pub(in crate::life) fn release_bee(&mut self, feet: Point, r: Resident, home: Option<Cell>) {
        let body = if r.young {
            Body::Young(Creature::Bee)
        } else {
            Body::Creature(Creature::Bee)
        };
        self.append_entity(feet, body, r.health);
        let e = self.entities.last_mut().unwrap();
        let flight = Forager {
            home,
            flower: r.flower,
            nectar: r.nectar,
            ..Forager::new(r.health)
        };
        e.form = Form::Bee(flight.appearance());
        e.age = r.age;
        if let Some(ticks) = r.wither_ticks {
            self.flowers.mobs.expose(e.id, self.time, u64::from(ticks));
        }
        if let Some(ticks) = r.fed_ticks {
            self.flowers.fed_bees.insert(e.id, ticks);
        }
        if let Some(growth) = r.growth {
            self.flowers.growth.insert(e.id, growth);
        }
        if r.cooldown != 0 {
            self.environment
                .cooldown
                .insert(e.id, self.time.saturating_add(u64::from(r.cooldown)));
        }
        self.alchemy.resume_creature(e.id, r.effects);
        self.apiary.flight.insert(e.id, flight);
    }
}

impl Forager {
    fn decide(&mut self, w: &mut World, s: &Senses, prior: Plan, shelter: bool) -> Plan {
        if let Some(rope) = s.lead
            && dist(rope, s.me.at) > 3. * 3.
        {
            return Plan::go(Goal::Tether, rope, 0.16).within(2.);
        }
        if let Some(mate) = s.mate {
            return Plan::go(Goal::Court, mate, 0.14).within(0.7);
        }
        if let Some((target, _)) = self.pursuit {
            let aim = match target {
                Target::Player(owner) => s
                    .player(owner)
                    .filter(|p| p.vulnerable)
                    .map(|p| above(p.feet, 0.84)),
                Target::Mob(id) => s
                    .neighbors()
                    .find(|m| m.id == id)
                    .map(|m| above(m.at, m.height() / 2.)),
            };
            return aim.map_or_else(
                || self.roam(w, s, prior),
                |point| Plan::go(Goal::Pursue, point, 0.16).within(0.49),
            );
        }
        if let Some(player) = s.visible_player(w, 10., |p| p.offers(food)) {
            return Plan::go(Goal::Follow, above(player.feet, 0.3), 0.12).within(1.3);
        }
        if self.spent == 0 {
            if self.nectar || shelter {
                if let Some(p) = self.home
                    && let Some(point) = flight::approach(w, s.me, p)
                {
                    return Plan::go(Goal::Shelter, point, 0.13).within(0.1);
                }
            } else if let Some(plan) = self.forage(w, s) {
                return plan;
            }
        }
        self.roam(w, s, prior)
    }

    fn update(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        alchemy: &mut splash::Alchemy,
        difficulty: Difficulty,
    ) {
        self.search = self.search.saturating_sub(1);
        self.retry = self.retry.saturating_sub(1);
        if self.spent > 0 {
            self.spent -= 1;
            if self.spent == 0 {
                e.health = 0;
                return;
            }
        }
        if let Some((target, remaining)) = self.pursuit {
            self.pursuit = (remaining > 1 && difficulty != Difficulty::Peaceful)
                .then_some((target, remaining.saturating_sub(1)));
        }
        let here = at(w, cell(e.at));
        if here == Block::OpenEyeblossom {
            eyeblossom_poison(alchemy, e.id, difficulty);
        }
        if here.is_water() {
            self.wet = self.wet.saturating_add(1);
            if self.wet > 20 && self.wet.is_multiple_of(10) {
                e.health = e.health.saturating_sub(alchemy.damage(e, 1));
            }
        } else {
            self.wet = 0;
        }
        if e.health < self.health {
            self.hover = 0;
            self.retry = 20;
            if !self.nectar {
                self.flower = None;
            }
        }
        self.health = e.health;
    }
}

impl Life {
    pub(super) fn fly_bee(
        &mut self,
        w: &mut World,
        index: usize,
        s: &Senses,
        arrivals: &mut Vec<(u64, Cell)>,
        actions: &mut Vec<Action>,
    ) {
        let shelter = self.bees_shelter(w);
        let e = &mut self.entities[index];
        let f = self
            .apiary
            .flight
            .entry(e.id)
            .or_insert_with(|| Forager::new(e.health));
        f.update(w, e, &mut self.alchemy, self.rules.difficulty);
        if e.health == 0 {
            return;
        }
        f.select_home(&self.apiary.homes, e.at);
        f.fertilize(w, &mut self.environment, s);
        let brain = self
            .brains
            .entry(e.id)
            .or_insert_with(|| Brain::new(s.me, s.now));
        let plan = f.decide(w, s, brain.plan, shelter);
        if plan.goal != Goal::Gather {
            f.hover = 0;
        }
        let speed = self
            .alchemy
            .terrain_speed(at(w, cell(e.at)), e, Creature::Bee);
        e.at = f.steer(w, s, plan, speed);
        e.form = Form::Bee(f.appearance());
        brain.plan = plan;
        if plan.goal == Goal::Shelter
            && let Some(p) = f.home
            && plan.reached(e.at)
        {
            arrivals.push((e.id, p));
        }
        if let Some((Target::Mob(id), _)) = f.pursuit {
            actions.push(Action::BeeSting(e.id, id));
        }
    }

    /// Commit after every creature has used the same perception snapshot.
    /// Never extract a resident before rechecking capacity and clearance.
    pub(super) fn admit_bees(&mut self, w: &mut World, arrivals: Vec<(u64, Cell)>) {
        for (id, p) in arrivals {
            let Some(home) = self.apiary.homes.get(&p) else {
                continue;
            };
            if home.residents.len() >= apiary::CAPACITY || at(w, p).launch_id() != home.id {
                continue;
            }
            let Some(index) = self
                .entities
                .iter()
                .position(|e| e.id == id && e.health > 0 && e.bee())
            else {
                continue;
            };
            let Some(f) = self.apiary.flight.get(&id) else {
                continue;
            };
            if f.home != Some(p)
                || f.spent != 0
                || f.pursuit.is_some()
                || !self.entities[index]
                    .collision_body()
                    .is_some_and(|me| flight::entrance(w, me, p))
            {
                continue;
            }
            let f = self.apiary.flight.remove(&id).unwrap();
            self.unclip_resident(id);
            let e = self.entities.swap_remove(index);
            let effects = self.alchemy.house_bee(id);
            let cooldown = self
                .environment
                .cooldown
                .remove(&id)
                .unwrap_or(0)
                .saturating_sub(self.time)
                .min(6000) as u16;
            self.environment.love.remove(&id);
            self.environment.angry.remove(&id);
            self.families.forget(id);
            self.burning.remove(&id);
            self.brains.remove(&id);
            self.creature_recovery.remove(&id);
            let home = self.apiary.homes.get_mut(&p).unwrap();
            if f.nectar && f.flower.is_some() {
                home.flower = f.flower;
            }
            home.residents.push(Resident {
                health: e.health,
                age: e.age,
                young: matches!(e.body, Body::Young(_)),
                growth: self.flowers.growth.remove(&id),
                wither_ticks: self.flowers.mobs.suspend(id, self.time),
                fed_ticks: self.flowers.fed_bees.remove(&id),
                nectar: f.nectar,
                remaining: if f.nectar { apiary::WORK } else { apiary::REST },
                flower: f.flower,
                cooldown,
                effects,
            });
            self.machines
                .apiary(self.time, p, rustcraft_voxel::machines::ApiarySound::Enter);
        }
    }
}
