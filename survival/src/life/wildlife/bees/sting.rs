//! A successful hit spends the stinger exactly once. Keep player and
//! creature identifiers typed even when their numeric values coincide.
use super::*;
use crate::alchemy::{Dose, Effect};

fn venom(d: Difficulty) -> Option<Dose> {
    let ticks = match d {
        Difficulty::Peaceful | Difficulty::Easy => return None,
        Difficulty::Normal => 200,
        Difficulty::Hard => 360,
    };
    Some(Dose {
        effect: Effect::Poison,
        amplifier: 0,
        ticks,
        splash: false,
    })
}

fn reaches(w: &mut World, me: Mob, p: Point, radius: f32, height: f32) -> bool {
    let reach = me.radius() + radius + 0.28;
    (p[0] - me.at[0]).abs() < reach
        && (p[2] - me.at[2]).abs() < reach
        && p[1] < me.at[1] + me.height() + 0.28
        && me.at[1] < p[1] + height + 0.28
        && clear_line(w, above(me.at, me.eye_height()), above(p, height * 0.5))
}

impl Forager {
    fn spend(&mut self, e: &mut Entity) {
        self.pursuit = None;
        self.spent = 1200;
        e.form = Form::Bee(self.appearance());
    }

    pub(in crate::life) fn touch(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        a: &mut Explorer,
        feet: Point,
        difficulty: Difficulty,
        alchemy: &splash::Alchemy,
    ) {
        if difficulty == Difficulty::Peaceful
            || e.health == 0
            || !matches!(self.pursuit,Some((Target::Player(owner),_)) if owner==a.owner)
            || a.blocking()
            || !e
                .collision_body()
                .is_some_and(|me| reaches(w, me, feet, 0.3, a.body_height()))
        {
            return;
        }
        let base = if difficulty == Difficulty::Hard { 3 } else { 2 };
        if a.apply_hit(alchemy.attack(e.id, base, false), 0, true) {
            a.attacked_by(Combatant::Mob(e.id));
            if let Some(venom) = venom(difficulty) {
                a.apply(venom);
            }
            self.spend(e);
        }
    }

    pub(in crate::life) fn attacker(&self) -> Option<u64> {
        match self.pursuit {
            Some((Target::Mob(id), _)) => Some(id),
            _ => None,
        }
    }
}

impl Life {
    pub(in crate::life::wildlife) fn alarmed_by_mob(&mut self, origin: Point, id: u64) {
        if self
            .entities
            .iter()
            .any(|e| e.id == id && e.health > 0 && !e.bee() && e.collision_body().is_some())
        {
            self.disturb(origin, Target::Mob(id));
        }
    }

    pub(in crate::life) fn forget_attacker(&mut self, id: u64) {
        self.apiary.shooters.retain(|_, owner| *owner != id);
        for (&bee, f) in &mut self.apiary.flight {
            if f.attacker() == Some(id) {
                f.pursuit = None;
                if let Some(e) = self.entities.iter_mut().find(|e| e.id == bee) {
                    e.form = Form::Bee(f.appearance());
                }
            }
        }
    }

    pub(in crate::life::wildlife) fn sting_attacker(&mut self, w: &mut World, bee: u64, id: u64) {
        let Some(f) = self.apiary.flight.get(&bee) else {
            return;
        };
        if self.rules.difficulty == Difficulty::Peaceful || f.attacker() != Some(id) {
            return;
        }
        let Some(i) = self
            .entities
            .iter()
            .position(|e| e.id == bee && e.health > 0 && e.bee())
        else {
            return;
        };
        let Some(me) = self.entities[i].collision_body() else {
            return;
        };
        let Some(index) = self
            .entities
            .iter()
            .position(|e| e.id == id && e.health > 0)
        else {
            return;
        };
        let Some(mob) = self.entities[index].collision_body() else {
            return;
        };
        if !reaches(w, me, mob.at, mob.radius(), mob.height()) {
            return;
        }
        self.answer_spines(index, bee);
        let target = &mut self.entities[index];
        let base = if self.rules.difficulty == Difficulty::Hard {
            3
        } else {
            2
        };
        let damage = self.alchemy.creature_hit(
            &mut self.creature_recovery,
            target,
            self.time,
            self.alchemy.attack(bee, base, false),
        );
        if damage == 0 {
            return;
        }
        let (damage, landed) = self
            .alchemy
            .physical_hit(target, damage, &mut self.recovery);
        rescue::hands!(self).injure(target, damage, &mut self.alchemy);
        if landed {
            self.recent_hits.mob_hit(id);
        }
        use Creature::*;
        if target.health != 0
            && !matches!(
                mob.kind,
                Zombie | Skeleton | Husk | Stray | Bogged | Pigman | Spider | CaveSpider
            )
            && let Some(effect) = venom(self.rules.difficulty)
        {
            self.alchemy.sting(id, effect);
        }
        if let Some(f) = self.apiary.flight.get_mut(&bee) {
            f.spend(&mut self.entities[i]);
        }
    }
}

impl Life {
    pub(in crate::life) fn valid_attackers(&self) -> bool {
        if self.apiary.shooters.is_empty()
            && !self.apiary.flight.values().any(|f| f.attacker().is_some())
        {
            return true;
        }
        let mut ids = std::collections::BTreeMap::new();
        for e in &self.entities {
            if e.health != 0 && (e.id == 0 || e.id > self.next_id || ids.insert(e.id, e).is_some())
            {
                return false;
            }
        }
        self.apiary.shooters.iter().all(|(shot, source)| {
            ids.get(shot)
                .is_some_and(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
                && ids
                    .get(source)
                    .is_some_and(|e| matches!(e.body, Body::Creature(Creature::Skeleton)))
        }) && self
            .apiary
            .flight
            .values()
            .filter_map(Forager::attacker)
            .all(|id| {
                ids.get(&id)
                    .is_some_and(|e| !e.bee() && e.collision_body().is_some())
            })
    }

    pub(in crate::life::wildlife) fn clean_attackers(&mut self) {
        // Peaceful despawns and void deaths bypass ordinary loot. A sleeping
        // bee cannot notice the loss itself before the next checkpoint.
        let mut missing: BTreeSet<_> = self
            .apiary
            .flight
            .values()
            .filter_map(Forager::attacker)
            .collect();
        if self.apiary.shooters.is_empty() && missing.is_empty() {
            return;
        }
        let mut live = BTreeSet::new();
        for e in &self.entities {
            if e.health == 0 {
                continue;
            }
            if !missing.is_empty()
                && missing.contains(&e.id)
                && !e.bee()
                && e.collision_body().is_some()
            {
                missing.remove(&e.id);
            }
            if !self.apiary.shooters.is_empty()
                && matches!(
                    e.body,
                    Body::Missile { arrow: true, .. } | Body::Creature(Creature::Skeleton)
                )
            {
                live.insert(e.id);
            }
        }
        self.apiary
            .shooters
            .retain(|shot, source| live.contains(shot) && live.contains(source));
        if missing.is_empty() {
            return;
        }
        // Multiple attackers can disappear together on a difficulty change.
        // Refresh the saved pursuit and the visible anger bit in one pass.
        for e in &mut self.entities {
            if e.bee()
                && let Some(f) = self.apiary.flight.get_mut(&e.id)
                && f.attacker().is_some_and(|id| missing.contains(&id))
            {
                f.pursuit = None;
                e.form = Form::Bee(f.appearance());
            }
        }
    }
}
