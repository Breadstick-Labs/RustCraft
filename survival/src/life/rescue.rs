//! Death protection is checked once on a living-to-dead transition.
//! Void damage can spend temporary hearts but bypasses this check.
use super::*;
use crate::{
    alchemy::{Dose, Effect},
    progress::Mode,
};

pub(super) const TOTEM: u16 = 705;

pub(super) fn doses() -> [Dose; 2] {
    [
        (Effect::Regeneration, 900, 1),
        (Effect::FireResistance, 800, 0),
    ]
    .map(|(effect, ticks, amplifier)| Dose {
        effect,
        ticks,
        amplifier,
        splash: false,
    })
}

/// Only the actual held items can prevent death, never a display kit or
/// the spare stack in an Allay's inventory.
pub(super) struct Hands<'a> {
    pub recovery: &'a mut wildlife::recovery::Recovery,
    pub families: &'a mut wildlife::Families,
    pub parcels: &'a mut std::collections::BTreeMap<u64, Stack>,
    pub flowers: &'a mut flowers::Flowers,
}

// Borrow the same fields at each impact, leaving the entity iteration
// and the active potion or projectile state independently borrowed.
macro_rules! hands {
    ($life:ident) => {
        crate::life::rescue::Hands {
            recovery: &mut $life.recovery,
            families: &mut $life.families,
            parcels: &mut $life.copper_cargo,
            flowers: &mut $life.flowers,
        }
    };
}
pub(super) use hands;

impl Hands<'_> {
    /// Resolve one hit before attributing kills, awarding loot or applying
    /// another damage source. Despawns and void loss never use this path.
    pub(super) fn injure(&mut self, e: &mut Entity, damage: u16, alchemy: &mut splash::Alchemy) {
        self.hit(e, damage, alchemy, None);
    }

    pub(super) fn burn(
        &mut self,
        e: &mut Entity,
        damage: u16,
        alchemy: &mut splash::Alchemy,
        now: u64,
    ) {
        self.hit(e, damage, alchemy, Some(now));
    }

    fn hit(
        &mut self,
        e: &mut Entity,
        damage: u16,
        alchemy: &mut splash::Alchemy,
        fire: Option<u64>,
    ) {
        if e.health == 0 || damage == 0 || self.recovery.emerging_warden(e) {
            return;
        }
        e.health = e.health.saturating_sub(damage);
        alchemy.record_injury(e, fire);
        if e.health == 0 {
            self.save(e, alchemy);
        }
    }

    pub(super) fn save(&mut self, e: &mut Entity, alchemy: &mut splash::Alchemy) {
        debug_assert_eq!(e.health, 0);
        match e.body {
            Body::Creature(Creature::Allay) if self.families.spend_sample(e.id) => (),
            Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                if self.families.fox_chew.contains_key(&e.id)
                    && self.families.carried.get(&e.id) == Some(&Stack::one(TOTEM)) =>
            {
                self.families.eject(e.id);
            }
            Body::Creature(Creature::CopperGolem)
                if self.parcels.get(&e.id) == Some(&Stack::one(TOTEM)) =>
            {
                self.parcels.remove(&e.id);
            }
            Body::Creature(_) | Body::Young(_) => {
                if !self.recovery.spend_totem(e) {
                    return;
                }
            }
            _ => return,
        }
        e.health = 1;
        self.flowers.mobs.clear(e.id);
        self.flowers.skull_mobs.clear(e.id);
        self.flowers.struck_mobs.clear(e.id);
        alchemy.revive(e);
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum PendingRescue {
    ClearEffects,
    Announce,
}

impl Life {
    pub(super) fn clear_player_effects(&mut self, actor: &mut Explorer) {
        let owner = actor.owner;
        actor.visible_blindness(0);
        self.flowers.clear_player(owner);
        self.afflictions.clear(owner);
        self.relics.clear_omen(owner);
    }

    // Host attacks precede the world tick. New effects applied between
    // the hit and the avatar update must survive.
    pub(super) fn clear_rescue_effects(&mut self, actor: &mut Explorer) {
        if matches!(actor.pending_rescue, Some(PendingRescue::ClearEffects)) {
            self.clear_player_effects(actor);
            actor.pending_rescue = Some(PendingRescue::Announce);
        }
    }

    pub(super) fn finish_rescue(&mut self, actor: &mut Explorer) {
        self.clear_rescue_effects(actor);
        if actor.pending_rescue.take().is_some() {
            actor.interaction.rescue = Some(self.time);
        }
    }
}

impl Explorer {
    /// Host melee resolves before the avatar's normal movement update.
    pub fn select_hand(&mut self, slot: usize) {
        self.selected = slot;
    }

    // Sonic booms bypass armor, guarding and enchantments, but not Resistance.
    pub(super) fn sonic_hit(&mut self, damage: u8) -> bool {
        if self.mode == Mode::Creative {
            return false;
        }
        let accepted = self.vitals.accept_hit(f32::from(damage));
        let reduced = self.gear.resistance(accepted);
        let cost = self.gear.spend_absorption(reduced);
        self.take_damage(crate::vitals::Impact {
            damage: cost,
            physical: false,
        });
        accepted > 0.
    }

    pub(super) fn take_damage(&mut self, damage: crate::vitals::Impact) {
        let before = self.vitals.health;
        self.vitals.apply_impact(damage);
        self.check_rescue(before);
    }

    pub(super) fn check_rescue(&mut self, before: u8) {
        if before == 0 || self.vitals.health != 0 || self.mode == Mode::Creative {
            return;
        }
        let selected = self.pack.items.belt.get_mut(self.selected);
        let hand = selected
            .into_iter()
            .chain([&mut self.gear.offhand])
            .find(|slot| **slot == Some(Stack::one(TOTEM)));
        let Some(slot) = hand else { return };
        *slot = None;
        // lose_health already clamped exact health (including its fraction)
        // to zero. Preserve the hit recovery window and existing inventory.
        self.vitals.health = 1;
        self.journal.use_item(TOTEM);
        self.achieve(crate::progress::Goal::Totem);
        self.pending_rescue = Some(PendingRescue::ClearEffects);
        self.poison = 0;
        self.gear.clear_effects();
        self.gear.rescue_hearts();
        for dose in doses() {
            self.gear.absorb(dose, true);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json, to_value};

    const CHARM: Option<Stack> = Some(Stack::one(TOTEM));

    #[test]
    fn totems_reject_malformed_stacks_before_transfer_or_loading() {
        let charm = Stack::one(TOTEM);
        assert!(charm.valid_for_transfer());
        let saved = to_value(charm).unwrap();
        assert_eq!(from_value::<Stack>(saved).unwrap(), charm);
        for (meta, count) in [(1, 1), (0, 2), (0, 0)] {
            let item = Stack {
                meta,
                count,
                ..charm
            };
            assert!(!item.valid());
            assert!(!item.valid_for_transfer());
            assert!(from_value::<Stack>(to_value(item).unwrap()).is_err());
            assert!(from_value::<Stack>(json!({"id":TOTEM,"meta":meta,"count":count})).is_err());
        }
        assert!(charm.requires_block_palette());
    }

    #[test]
    fn new_effects_between_host_impact_and_rescue_feedback_survive() {
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.gear.offhand = CHARM;
        assert!(!a.journal.has(crate::progress::Goal::Totem));
        assert!(l.hit_player(&mut a, [0.; 3], 30, false));
        assert!(a.journal.has(crate::progress::Goal::Totem));
        assert!(!a.journal.has(crate::progress::Goal::Adventure));
        l.time += 1;
        l.afflictions.blind(a.owner, l.time);
        l.finish_rescue(&mut a);
        assert!(l.blindness(a.owner) > 0);
        assert_eq!(a.interaction.rescue, Some(1));
        assert_eq!(a.journal.used.get(&TOTEM), Some(&1));
    }

    #[test]
    fn only_physical_damage_past_temporary_hearts_costs_exhaustion() {
        for (hearts, ticks) in [(8u8, 32868), (16, 2400)] {
            for damage in [1, 8, 9, 16, 17] {
                let mut v = to_value(Explorer::default()).unwrap();
                v["gear"]["absorption"] = json!([hearts, ticks]);
                let mut a: Explorer = from_value(v).unwrap();
                assert!(a.apply_hit(damage, 0, true));
                let cost = to_value(&a.vitals).unwrap()["exhaustion"].as_f64().unwrap();
                assert_eq!(cost as f32, if damage > hearts { 0.1 } else { 0. });
                assert_eq!(a.vitals.health, 20 - damage.saturating_sub(hearts));
                assert_eq!(a.gear.absorption(), hearts.saturating_sub(damage));
                assert!(a.gear.absorption_ticks() > 0);
                Life::default().tick_effects(&mut a, [0., 99., 0.]);
                assert_eq!(a.gear.absorption_ticks() > 0, damage < hearts);
            }
        }
    }

    #[test]
    fn starvation_spends_temporary_hearts_before_another_rescue() {
        let mut w = World::with_generator(42, rustcraft_voxel::Generator::Tall);
        let mut l = Life::default();
        l.rules.difficulty = Difficulty::Hard;
        w.set(8, -36, 8, Block::Stone);
        for hp in [1, 5] {
            for (hearts, ticks) in [(8, 32868), (16, 2400)] {
                let mut v = to_value(Explorer::default()).unwrap();
                v["gear"]["absorption"] = json!([hearts, ticks]);
                let mut a: Explorer = from_value(v).unwrap();
                a.gear.offhand = CHARM;
                a.vitals.health = hp;
                a.vitals.food = 0;
                a.vitals.saturation = 0.;
                for _ in 0..80 {
                    l.time += 1;
                    l.tick_actor(&mut w, &mut a, [8.5, -35., 8.5], false);
                }
                assert_eq!(a.gear.offhand, CHARM);
                assert_eq!(a.gear.absorption(), hearts - 1);
                assert_eq!(a.vitals.health, hp);
            }
        }
    }

    #[test]
    fn a_rescue_clears_world_effects_only_for_its_owner_and_preserves_cooldowns() {
        let mut l = Life::default();
        let mut a = Explorer {
            owner: 1,
            ..Default::default()
        };
        for owner in [1, 2] {
            l.afflictions.blind(owner, l.time);
            l.afflictions.disable(owner, l.time);
            l.flowers.struck_players.dose(owner, l.time);
        }
        a.gear.offhand = CHARM;
        a.vitals.health = 1;
        assert!(l.hit_player(&mut a, [0.; 3], 30, false));
        let l: Life = from_value(to_value(l).unwrap()).unwrap();
        assert_eq!(l.blindness(1), 0);
        assert!(l.blindness(2) > 0);
        assert!(l.afflictions.disabled(1, l.time));
        let flowers = to_value(l.flowers).unwrap();
        assert!(flowers["struck_players"]["1"].is_null());
        assert!(flowers["struck_players"]["2"].is_number());
    }

    #[test]
    fn survival_contact_and_starvation_allow_rescue_but_the_end_void_does_not() {
        use rustcraft_voxel::Generator;
        for medium in [Block::Lava, Block::Water, Block::SoulFire, Block::Air] {
            let mut w = World::with_generator(42, Generator::Tall);
            let mut l = Life::default();
            l.rules.difficulty = Difficulty::Hard;
            w.set(8, -36, 8, Block::Stone);
            w.set(8, -35, 8, medium);
            w.set(8, -34, 8, medium);
            let mut a = Explorer::default();
            a.gear.offhand = CHARM;
            a.vitals.health = 1;
            a.vitals.air = -19;
            a.vitals.food = 0;
            a.vitals.saturation = 0.;
            for _ in 0..if medium == Block::Air { 80 } else { 1 } {
                l.tick_survival(&mut w, &mut a, [8.5, -35., 8.5], Descent::default(), false);
            }
            assert_eq!(a.gear.offhand, None, "{medium:?}");
            assert_eq!(a.gear.absorption(), 8);
            assert!(a.vitals.health > 0);
        }
        let mut w = World::with_generator(42, Generator::TallEnd);
        let mut l = Life {
            time: 10,
            ..Default::default()
        };
        let mut a = Explorer::default();
        a.gear.offhand = CHARM;
        a.vitals.health = 1;
        let void = [8.5, w.min_y() as f32 - 64., 8.5];
        let mut protected = a.clone();
        protected.gear.rescue_hearts();
        protected.gear.absorb(
            Dose {
                effect: Effect::Resistance,
                ticks: 100,
                amplifier: 1,
                splash: false,
            },
            true,
        );
        l.tick_survival(&mut w, &mut protected, void, Descent::default(), true);
        assert_eq!(protected.vitals.health, 1);
        assert_eq!(protected.gear.absorption(), 4);
        assert_eq!(protected.gear.offhand, CHARM);
        l.tick_survival(&mut w, &mut a, void, Descent::default(), true);
        assert_eq!(a.vitals.health, 0);
        assert_eq!(a.gear.offhand, CHARM);
    }

    #[test]
    fn only_a_held_totem_can_prevent_a_fatal_hit_and_the_selected_hand_goes_first() {
        for flags in 0..4 {
            for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
                let mut l = Life::default();
                let mut a = Explorer {
                    mode,
                    ..Default::default()
                };
                a.vitals.health = 4;
                a.select_hand(5);
                let main = flags & 1 != 0;
                let off = flags & 2 != 0;
                a.pack.items.belt[1] = CHARM;
                a.pack.items.belt[5] = main.then_some(Stack::one(TOTEM));
                a.gear.offhand = off.then_some(Stack::one(TOTEM));
                a.apply(Dose {
                    effect: Effect::Poison,
                    ticks: 450,
                    amplifier: 0,
                    splash: false,
                });
                a.poison = 80;
                let creative = mode == Mode::Creative;
                assert_eq!(l.hit_player(&mut a, [0., 98., 0.], 8, false), !creative);
                if creative {
                    assert_eq!(a.vitals.health, 4);
                    assert_eq!(a.gear.offhand.is_some(), off);
                    assert_eq!(a.pack.items.belt[5].is_some(), main);
                } else if flags == 0 {
                    assert_eq!(a.vitals.health, 0);
                    assert!(
                        l.entities
                            .iter()
                            .any(|e| matches!(e.body, Body::Drop(stack) if Some(stack)==CHARM))
                    );
                } else {
                    assert_eq!(a.vitals.exact_health(), 1.);
                    assert_eq!(a.pack.items.belt[1], CHARM);
                    assert_eq!(a.pack.items.belt[5], None);
                    assert_eq!(a.gear.offhand.is_some(), main && off);
                    assert_eq!(a.gear.active(Effect::Poison), None);
                    assert_eq!(a.poison, 0);
                    assert!(l.entities.is_empty());
                    assert_eq!(
                        (
                            a.gear.absorption_level(),
                            a.gear.absorption(),
                            a.gear.absorption_ticks()
                        ),
                        (2, 8, 100)
                    );
                    assert!(a.condition_label().unwrap().contains("Absorption II 5s"));
                    assert_eq!(a.gear.active(Effect::Regeneration), Some(1));
                    assert_eq!(a.gear.active(Effect::FireResistance), Some(0));
                }
            }
        }
    }

    #[test]
    fn a_spent_heart_cannot_refill_and_the_effects_expire_on_independent_clocks() {
        let mut a = Explorer::default();
        let mut l = Life::default();
        a.gear.offhand = CHARM;
        a.gear.golden_hearts(true);
        a.hurt(45, 0, false);
        assert_eq!(a.vitals.health, 1);
        assert_eq!(a.gear.spend_absorption(5.), 0.);
        let saved = to_value(&a).unwrap();
        for invalid in [[9, 32868], [1, 32869], [0, 32768]] {
            let mut malformed = saved.clone();
            malformed["gear"]["absorption"] = json!(invalid);
            assert!(from_value::<Explorer>(malformed).is_err());
        }
        let mut a: Explorer = from_value(saved).unwrap();
        assert_eq!(a.gear.absorption(), 3);
        let mut spent = a.clone();
        assert_eq!(spent.gear.spend_absorption(3.), 0.);
        let mut spent: Explorer = from_value(to_value(&spent).unwrap()).unwrap();
        assert_eq!(spent.gear.absorption_ticks(), 100);
        l.tick_effects(&mut spent, [0., 99., 0.]);
        assert_eq!(spent.gear.absorption_level(), 0);
        assert_eq!(spent.gear.absorption_ticks(), 0);
        for t in 1..=900 {
            if t == 50 {
                a = from_value(to_value(&a).unwrap()).unwrap();
            }
            l.tick_effects(&mut a, [0., 99., 0.]);
            assert_eq!(a.vitals.health, (2 + (t - 1) / 25).min(20) as u8);
            assert_eq!(a.gear.absorption_level(), if t < 100 { 2 } else { 0 });
            assert_eq!(a.gear.absorption(), if t < 100 { 3 } else { 0 });
            assert_eq!(a.gear.active(Effect::FireResistance).is_some(), t < 800);
            assert_eq!(a.gear.active(Effect::Regeneration).is_some(), t < 900);
        }
    }

    #[test]
    fn a_nonlethal_or_bypassing_blow_cannot_spend_a_totem_or_revive_the_dead() {
        let mut a = Explorer::default();
        a.gear.offhand = CHARM;
        a.sonic_hit(18);
        assert_eq!(a.vitals.health, 2);
        assert_eq!(a.gear.offhand, CHARM);
        a.vitals.hit(24);
        a.hurt(45, 0, false);
        assert_eq!(a.vitals.health, 0);
        assert_eq!(a.gear.offhand, CHARM);
    }
}
