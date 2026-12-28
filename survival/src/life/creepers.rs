//! A lightning strike, a player lighting the fuse, and the elapsed fuse
//! time are independent events. Only the authority needs the latch.
use super::{Body, Creature, Life};
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Charge {
    pub(super) powered: bool,
    pub(super) ignited: bool,
    pub(super) fuse_ticks: u8,
}

impl Charge {
    pub(super) fn active(&self) -> bool {
        self.powered || self.ignited || self.fuse_ticks != 0
    }
}

fn damaged(id: u64) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Inconsistent creeper state for actor {id}. Restore a complete checkpoint."),
    )
}

impl Life {
    pub(super) fn charge(&self, id: u64) -> Charge {
        self.creepers.get(&id).copied().unwrap_or_default()
    }

    pub(crate) fn prepare_creepers(&mut self, legacy: bool) -> io::Result<()> {
        if legacy {
            if let Some(&id) = self.creepers.keys().next() {
                return Err(damaged(id));
            }
            for id in std::mem::take(&mut self.legacy_charged) {
                self.creepers.entry(id).or_default().powered = true;
            }
            for (id, n) in std::mem::take(&mut self.legacy_fuses) {
                if id == 0 || id > self.next_id || n >= 30 {
                    return Err(damaged(id));
                }
                if n > 0 {
                    self.creepers.entry(id).or_default().fuse_ticks = n;
                }
            }
            for (&id, brain) in &mut self.brains {
                if std::mem::take(&mut brain.legacy_ignited) {
                    self.creepers.entry(id).or_default().ignited = true;
                }
            }
            if !self.creepers.is_empty() {
                // Before schema 3, the source of a blast disappeared
                // immediately but its charge was pruned every 20 ticks.
                // Only a retired, already issued handle can be discarded.
                let present: std::collections::BTreeSet<_> =
                    self.saved_actors().map(|e| e.id).collect();
                self.creepers
                    .retain(|&id, _| id == 0 || id > self.next_id || present.contains(&id));
                self.restore_fuse_targets();
            }
        } else if let Some(&id) = self
            .legacy_charged
            .iter()
            .chain(self.legacy_fuses.keys())
            .chain(
                self.brains
                    .iter()
                    .filter_map(|(id, b)| b.legacy_ignited.then_some(id)),
            )
            .next()
        {
            return Err(damaged(id));
        }
        self.check_charges()
    }

    pub(super) fn check_charges(&self) -> io::Result<()> {
        if self.creepers.is_empty() {
            return Ok(());
        }
        let mut matched = 0;
        for e in &self.entities {
            if let Some(c) = self.creepers.get(&e.id) {
                if !matches!(
                    e.body,
                    Body::Creature(Creature::Creeper) | Body::Young(Creature::Creeper)
                ) || !c.active()
                    || c.fuse_ticks >= 30
                {
                    return Err(damaged(e.id));
                }
                matched += 1;
            }
        }
        if matched != self.creepers.len() {
            let missing = self
                .creepers
                .keys()
                .find(|&&id| !self.entities.iter().any(|e| e.id == id));
            return Err(damaged(missing.copied().unwrap_or_default()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::MobSignal;
    use serde_json::json;

    #[test]
    fn three_independent_properties_join_once_and_only_visible_properties_cross() {
        for powered in [false, true] {
            for ignited in [false, true] {
                for fuse_ticks in [0, 1, 29] {
                    let mut life = Life::default();
                    life.entity([0.; 3], Body::Creature(Creature::Creeper), 20);
                    assert!(life.light_creeper(0));
                    let id = life.entities[0].id;
                    let mut saved = json!(life);
                    saved.as_object_mut().unwrap().remove("creepers");
                    saved["charged_creepers"] = if powered { json!([id]) } else { json!([]) };
                    saved["creeper_fuses"] = json!({id.to_string():fuse_ticks});
                    saved["brains"][id.to_string()]["ignited"] = json!(ignited);
                    let mut opened: Life = serde_json::from_value(saved).unwrap();
                    opened.prepare_creepers(true).unwrap();
                    let before = json!(opened);
                    assert!(before.get("creeper_fuses").is_none());
                    assert!(before.get("charged_creepers").is_none());
                    assert!(before["brains"][id.to_string()].get("ignited").is_none());
                    for _ in 0..2 {
                        assert_eq!(
                            opened.charge(id),
                            Charge {
                                powered,
                                ignited,
                                fuse_ticks
                            }
                        );
                        let view = opened.visible([0.; 3]).pop().unwrap();
                        assert!(matches!(view.body, Body::Creature(Creature::Creeper)));
                        assert_eq!(view.powered(), powered);
                        if fuse_ticks > 0 {
                            assert_eq!(view.mob_signal(), MobSignal::Fuse(fuse_ticks));
                        }
                        assert!(!json!(view).to_string().contains("ignited"));
                        opened = serde_json::from_value(json!(opened)).unwrap();
                        opened.prepare_creepers(false).unwrap();
                        assert_eq!(json!(opened), before);
                    }
                }
            }
        }
    }

    #[test]
    fn peaceful_retires_the_charge_with_its_body_on_every_checkpoint() {
        use crate::Difficulty;
        use rustcraft_voxel::{Block, World};

        let mut world = World::new(64);
        world.set(8, 115, 8, Block::Stone);
        for (powered, ignited, ticks) in [
            (true, false, 0),
            (false, true, 0),
            (false, true, 1),
            (true, true, 1),
        ] {
            let mut life = Life::default();
            life.rules.spawn_animals = false;
            life.rules.difficulty = Difficulty::Normal;
            life.entity([8.5, 116., 8.5], Body::Creature(Creature::Creeper), 20);
            let id = life.next_id;
            if powered {
                life.creepers.entry(id).or_default().powered = true;
            }
            if ignited {
                assert!(life.light_creeper(0));
            }
            for _ in 0..ticks {
                life.tick(&mut world, &[[8.5, 116., 10.5]]);
            }
            assert_eq!(life.charge(id).fuse_ticks, ticks);
            life.check_charges().unwrap();
            life.rules.difficulty = Difficulty::Peaceful;
            for _ in ticks..21 {
                life.tick_players(&mut world, []);
                assert!(life.entities.iter().all(|e| e.id != id));
                let mut saved: Life = serde_json::from_value(json!(life)).unwrap();
                saved.prepare_creepers(false).unwrap();
                assert!(saved.creepers.is_empty());
            }
        }
    }

    #[test]
    fn the_old_twenty_tick_cleanup_window_cannot_reignite_a_successor() {
        let mut life = Life {
            time: 74,
            ..Life::default()
        };
        life.entity([0.; 3], Body::Creature(Creature::Creeper), 20);
        let id = life.next_id;
        life.entities.clear();
        life.legacy_charged.insert(id);
        let mut old: Life = serde_json::from_value(json!(life)).unwrap();
        old.prepare_creepers(true).unwrap();
        assert!(old.creepers.is_empty());
        old.entity([0.; 3], Body::Creature(Creature::Creeper), 20);
        assert_ne!(id, old.next_id);
        assert!(!old.visible([0.; 3])[0].powered());
        // A current writer must have settled the charge before the save.
        old.creepers.entry(id).or_default().powered = true;
        assert!(old.prepare_creepers(false).is_err());
    }

    #[test]
    fn charge_must_belong_to_a_creeper_and_expires_before_tick_thirty() {
        for (body, timer) in [(Creature::Cow, 1), (Creature::Creeper, 30)] {
            let mut life = Life::default();
            life.entity([0.; 3], Body::Creature(body), 10);
            life.legacy_fuses.insert(life.next_id, timer);
            assert!(life.clone().prepare_creepers(false).is_err());
            assert!(life.prepare_creepers(true).is_err());
        }
        let mut life = Life::default();
        life.legacy_charged.insert(91);
        assert!(life.prepare_creepers(true).is_err());
    }
}
