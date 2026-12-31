//! Decisions can outlive a target, but they must not select a future birth.
use super::*;
use crate::life::identity::Issued;

impl Focus {
    pub(in crate::life::wildlife) fn check_record(self, ids: Issued) -> std::io::Result<()> {
        match self {
            Self::Player(_) => Ok(()),
            Self::Creature(id) => ids.actor(id),
        }
    }
}

impl Brain {
    pub(in crate::life) fn check_records(&self, ids: Issued) -> std::io::Result<()> {
        // Both pack signals refer to other residents. An alarm and a
        // remembered player (including a caster's victim) use account IDs.
        if let Some(hunt) = &self.nautilus {
            hunt.check_records(self.kind, ids)?;
        }
        if let Some(gift) = self.hero_gift
            && (self.kind != Creature::Villager || !gift.valid())
        {
            return Err(std::io::Error::other("Invalid villager gift clock"));
        }
        let summoned = self.summoned.as_deref();
        let residents = [
            self.defend.map(|(id, _)| id),
            self.protect.map(|(id, _)| id),
            self.herd.as_ref().and_then(|h| h.adult),
            self.piglin
                .as_ref()
                .and_then(|b| b.retreat)
                .map(|(id, _)| id),
            // The former deadline-only Vex record has no known caster.
            summoned.map(|v| v.caster).filter(|&id| id != 0),
        ];
        for id in residents.into_iter().flatten() {
            ids.actor(id)?;
        }

        let targets = [
            self.plan.focus,
            self.dolphin.as_ref().and_then(|pod| pod.target),
            self.fox_guard.as_ref().map(|defense| defense.attacker),
            self.patrol.as_ref().and_then(|march| march.engaged),
            self.barrage.as_ref().map(|b| b.focus),
            self.magic.as_ref().and_then(|m| m.focus),
            self.ritual.as_ref().and_then(|r| r.focus),
            self.bow.as_ref().map(|b| b.focus),
            self.attention.as_ref().and_then(|a| a.pursuit),
            match self.goat.as_deref() {
                Some(goats::Run::Prepare { focus, .. }) => Some(*focus),
                _ => None,
            },
        ];
        for focus in targets
            .into_iter()
            .flatten()
            .chain(self.pursuit.iter().flat_map(|p| p.targets()))
            .chain(self.crown.iter().flat_map(|c| c.targets()))
        {
            focus.check_record(ids)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::travel::Dimension::Overworld;

    fn saved(life: &Life) -> Life {
        serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
    }

    #[test]
    fn retaliation_cannot_pick_the_next_birth_or_an_unissued_local_target() {
        let mut life = Life::default();
        life.entity([8.; 3], Body::Creature(Creature::IronGolem), 100);
        life.entity([9.; 3], Body::Creature(Creature::Pig), 10);
        life.entities.pop();
        let me = Mob::snapshot(&life.entities[0], &life.environment, false, 79).unwrap();
        let mut brain = Brain::new(me, 79);
        brain.alarm = Some(Alarm {
            owner: 99_999,
            origin: me.at,
            until: 179,
        });
        brain.plan.focus = Some(Focus::Player(33));
        brain.defend = Some((2, 179)); // Issued, although no longer present.
        let mut allowed = |brain: Brain| {
            life.brains.insert(1, brain);
            Life::check_actors([(Overworld, &saved(&life))].into_iter()).is_ok()
        };
        assert!(allowed(brain.clone()));
        for id in [0, 3, u64::MAX] {
            let mut bad = brain.clone();
            bad.defend = Some((id, 179));
            assert!(!allowed(bad));
            let mut bad = brain.clone();
            bad.protect = Some((id, 179));
            assert!(!allowed(bad));
            let mut bad = brain.clone();
            bad.plan.focus = Some(Focus::Creature(id));
            assert!(!allowed(bad));
        }
    }

    #[test]
    fn a_legacy_vex_can_have_no_caster_but_cannot_follow_a_future_one() {
        let mut life = Life::default();
        life.entity([6.; 3], Body::Creature(Creature::Vex), 14);
        let me = Mob::snapshot(&life.entities[0], &life.environment, false, 1).unwrap();
        for caster in [0, 1, 2] {
            let mut brain = Brain::new(me, 1);
            brain.bind_vex(caster, 600);
            life.brains.insert(1, brain);
            assert_eq!(
                Life::check_actors([(Overworld, &saved(&life))].into_iter()).is_ok(),
                caster != 2
            );
        }
    }
}
