//! A body and its physical state are shared by simulation and presentation.
//! Only the authority owns a resident. A snapshot cannot advance its clocks.
use super::{Body, Creature, Entity, Form, MobKit, Point, farming, horses, signals::Pose};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Actor {
    pub id: u64,
    pub at: Point,
    pub body: Body,
    pub health: u16,
    #[serde(default)]
    pub kit: MobKit,
    pub form: Form,
}

/// Data for one visible actor, scoped to the current world. Targets,
/// private possessions, birth records and growth clocks never cross here.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct ActorView {
    pub(super) actor: Actor,
    pub(super) pose: Pose,
    pub(super) flight: u32,
}

impl Actor {
    pub(super) fn new(id: u64, at: Point, body: Body, health: u16) -> Self {
        Self {
            id,
            at,
            body,
            health,
            kit: MobKit::default(),
            form: Form::Natural,
        }
    }
}

impl Entity {
    pub(super) fn as_view(&self) -> ActorView {
        ActorView {
            actor: {
                // Construction provenance, burn duration and a child's future
                // profession are private even on an otherwise idle frame.
                let mut actor = self.actor;
                if let Body::Drop(item) = actor.body {
                    actor.body = Body::Drop(item.public_cargo());
                }
                actor.form = match actor.form {
                    Form::Constructed | Form::Arrow { .. } => Form::Natural,
                    Form::Villager { .. }
                        if matches!(actor.body, Body::Young(super::Creature::Villager)) =>
                    {
                        Form::Villager {
                            outfit: actor.villager().expect("young villager"),
                            exhausted: false,
                        }
                    }
                    other => other,
                };
                actor
            },
            pose: Pose::default(),
            flight: self.projectile_sample().map_or(0, |(_, ticks)| ticks),
        }
    }
}

impl Actor {
    fn body_health(&self, kind: Creature, bonded: bool) -> u16 {
        if matches!(self.form, Form::Cube { .. })
            && let Some(size) = self.cube_size()
        {
            return u16::from(size).pow(2);
        }
        match kind {
            _ if self.weak_panda() => 10,
            Creature::Wolf if bonded => farming::TAMED_WOLF_HEALTH,
            _ => kind.max_hp(),
        }
    }
}

impl ActorView {
    // Observers see the bond, but not the owner or leader rolls. Exact
    // mount attributes, when visible, are joined by HorseView::valid.
    fn plausible_health(&self) -> bool {
        let (Body::Creature(kind) | Body::Young(kind)) = self.body else {
            return true;
        };
        let cap = if kind.inherits_horse_traits() {
            horses::Traits::MAX_HEALTH
        } else {
            self.leader_range().map_or_else(
                || self.body_health(kind, self.bonded()),
                |range| *range.end(),
            )
        };
        self.health <= cap
            || self
                .early_health_limit()
                .is_some_and(|hp| self.health <= hp)
    }
}

impl Entity {
    pub(super) fn spend_carried_health(&mut self) {
        if let (Some(hp), Body::Creature(kind) | Body::Young(kind)) = (self.carried_hp, self.body) {
            self.carried_hp = (self.health > kind.max_hp()).then_some(hp.min(self.health));
        }
    }

    pub(super) fn base_health(
        &self,
        kind: Creature,
        owners: &BTreeMap<u64, u64>,
        mounts: &BTreeMap<u64, horses::Horse>,
    ) -> u16 {
        match kind {
            Creature::Horse => mounts
                .get(&self.id)
                .map_or(self.health, |h| h.traits.health),
            k if k.inherits_horse_traits() => {
                mounts.get(&self.id).map_or(k.max_hp(), |h| h.traits.health)
            }
            Creature::Wolf => self.body_health(kind, owners.contains_key(&self.id)),
            _ => self.body_health(kind, false),
        }
    }
}

impl ActorView {
    /// Check a live projection. Studio can stage poses without a resident.
    pub fn valid_for_play(&self) -> bool {
        self.valid_pose()
            && !matches!(self.body, Body::Drop(s) if !s.valid_public_cargo())
            && self.valid_egg_color()
            && self.valid_gold_pose()
            && self.valid_enderman_hand()
            && self.fits_body()
            && self.plausible_health()
    }

    /// Create a display subject without allocating a saved identity.
    pub fn staged(id: u64, at: Point, body: Body, form: Form) -> Self {
        Self {
            actor: Actor {
                form,
                ..Actor::new(id, at, body, 10)
            },
            pose: Pose::default(),
            flight: 0,
        }
    }
}

impl Deref for Entity {
    type Target = Actor;
    fn deref(&self) -> &Actor {
        &self.actor
    }
}
impl DerefMut for Entity {
    fn deref_mut(&mut self) -> &mut Actor {
        &mut self.actor
    }
}
impl Deref for ActorView {
    type Target = Actor;
    fn deref(&self) -> &Actor {
        &self.actor
    }
}
impl DerefMut for ActorView {
    fn deref_mut(&mut self) -> &mut Actor {
        &mut self.actor
    }
}

#[cfg(test)]
impl super::Life {
    // Preserve input order and every resident, including deliberately
    // duplicated or malformed entries in validation fixtures.
    pub(super) fn resident_views(&self) -> Vec<ActorView> {
        self.entities
            .iter()
            .map(|e| {
                let mut view = e.as_view();
                self.signal_view(&mut view, e.age, None);
                view
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::{ArmorMaterial, Creature, Life, MobSignal, ParrotCall};
    use crate::travel::Dimension;
    use serde_json::json;

    #[test]
    fn a_public_pose_has_no_birth_clock_or_wearable_side_effects() {
        let mut life = Life::default();
        life.entity([2., 3., 5.], Body::Creature(Creature::Parrot), 6);
        let bird = &mut life.entities[0];
        let handle = u64::MAX - 4;
        bird.relocate(Dimension::Nether, handle);
        bird.age = 0xc700_0171;
        bird.kit = MobKit::default().with_armor(2, ArmorMaterial::Netherite);
        let saved = json!(bird);
        let view = bird
            .as_view()
            .with_mob_pose(MobSignal::Rest, 1., -0.4, false)
            .with_companion_pose(true, false)
            .with_parrot_pose(false, Some(true), Some(ParrotCall::EnderDragon));
        let data = json!(view);
        for key in ["age", "birth", "owner", "brains"] {
            assert!(data.get(key).is_none() && data["actor"].get(key).is_none());
        }
        assert_eq!(data["actor"]["id"], handle);
        let received: ActorView = serde_json::from_value(data.clone()).unwrap();
        assert!(received.valid_pose());
        assert_eq!(received.kit, bird.kit);
        assert_eq!(received.parrot_shoulder(), Some(true));
        assert_eq!(received.parrot_imitation(), Some(ParrotCall::EnderDragon));
        assert_eq!(json!(bird), saved);
        assert!(serde_json::from_value::<Entity>(data).is_err());
        assert!(serde_json::from_value::<ActorView>(saved).is_err());
    }

    #[test]
    fn wrong_species_or_out_of_range_cues_cannot_be_presented() {
        let mut view = ActorView::staged(5, [0.; 3], Body::Young(Creature::Sheep), Form::Natural);
        view.set_rainbow_wool(Some(399));
        assert_eq!(view.kit, MobKit::default());
        assert!(view.valid_pose());
        let mut value = json!(view);
        value["pose"]["detail"]["Rainbow"] = json!(400);
        assert!(
            !serde_json::from_value::<ActorView>(value)
                .unwrap()
                .valid_pose()
        );
        view.body = Body::Creature(Creature::Wolf);
        assert!(!view.valid_pose());
        view = view
            .with_companion_pose(true, false)
            .with_wolf_pose(false, Some(23), false, true)
            .with_collar_dye(9);
        assert!(view.valid_pose() && view.wolf_wet() && view.wolf_begging());
        assert_eq!(view.wolf_shake(), Some(23));
        assert_eq!(view.collar_dye(), Some(9));
        assert_eq!(view.kit, MobKit::default());
        view.flight = 1;
        assert!(!view.valid_pose());
    }
}
