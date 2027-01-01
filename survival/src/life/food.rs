mod stew;

use super::{Aim, Explorer, Life, Stack, consume};
use crate::{
    alchemy::{Dose, Effect},
    environment::mix,
    progress::Mode,
};

/// Hunger points and saturation modifier. Wolves share the meat values.
pub(super) fn nutrition(id: u16) -> Option<(u8, f32)> {
    Some(match id {
        199 | 357 | crate::orchard::SWEET_BERRIES => (2, 0.1),
        620 => (6, 0.1),
        656 | crate::orchard::POTATO => (1, 0.3),
        crate::orchard::BAKED_POTATO => (5, 0.6),
        crate::orchard::POISONOUS_POTATO => (2, 0.3),
        260 | 650 => (4, 0.3),
        crate::alchemy::CARROT => (3, 0.6),
        crate::alchemy::GOLDEN_CARROT => (6, 1.2),
        crate::orchard::BEETROOT => (1, 0.6),
        282 | 366 | 682 | crate::orchard::BEETROOT_SOUP => (6, 0.6),
        297 | 350 | 412 => (5, 0.6),
        413 => (10, 0.6),
        crate::orchard::PUMPKIN_PIE => (8, 0.3),
        424 => (6, 0.8),
        322 | 701 => (4, 1.2),
        320 | 364 => (8, 0.8),
        349 | crate::fish::RAW_SALMON => (2, 0.1),
        crate::fish::COOKED_SALMON => (6, 0.8),
        crate::fish::PUFFER | crate::fish::REEF => (1, 0.1),
        319 | 363 | 411 => (3, 0.3),
        360 | 365 | 423 => (2, 0.3),
        367 => (4, 0.1),
        375 => (2, 0.8),
        _ => return None,
    })
}

impl Life {
    /// An emptied hand keeps the product. A partial stack stays selected
    /// and excess bottles fall at the actor's feet.
    pub(super) fn exchange_bottle(&mut self, a: &mut Explorer, aim: Aim, product: Stack) {
        let slot = a.held_mut(aim.slot);
        consume(slot);
        if slot.is_none() {
            *slot = Some(product);
        } else if let Some(rest) = a.pack.items.insert(product) {
            self.drop_stack(aim.feet, rest);
        }
    }

    pub(super) fn drink_honey(&mut self, a: &mut Explorer, aim: Aim) {
        let (points, modifier) = nutrition(620).unwrap();
        if !a.vitals.eat_meal(points, modifier, true) {
            return;
        }
        // Covered poison doses must not reappear when the strong one ends.
        a.gear.effects.retain(|dose| dose.effect != Effect::Poison);
        a.poison = 0;
        if a.mode != Mode::Creative {
            self.exchange_bottle(a, aim, Stack::one(374));
        }
        a.record_meal(620);
    }
}

impl Explorer {
    pub(super) fn record_meal(&mut self, id: u16) -> u32 {
        if self.journal.consumed(id) {
            self.gear.gain(crate::progress::Goal::Diet.xp());
        }
        // Finishing a serving is the trigger. Infinite supplies still
        // leave the stack and the survival use counter untouched.
        if self.mode == Mode::Creative {
            0
        } else {
            self.journal.use_item(id)
        }
    }

    /// Keep the belt and automation clients on the same whole-second readout.
    pub fn condition_label(&self) -> Option<String> {
        if self.gear.effects.is_empty() && self.poison == 0 && self.gear.absorption_ticks() == 0 {
            return None;
        }
        let mut poison = (0, self.poison);
        let mut hunger = (0, 0);
        let mut regen = (0, 0);
        let mut nausea = (0, 0);
        let mut breathing = (0, 0);
        for dose in crate::alchemy::active_effects(&self.gear.effects) {
            let status = (dose.amplifier, dose.ticks);
            match dose.effect {
                // A longer level-I sting must not extend a stronger timer.
                Effect::Poison => poison = poison.max(status),
                Effect::Hunger => hunger = status,
                Effect::Nausea => nausea = status,
                Effect::WaterBreathing => breathing = status,
                Effect::Regeneration => regen = status,
                _ => (),
            }
        }
        let mut text = String::new();
        let mut append = |name: &str, (amplifier, ticks): (u8, u16)| {
            use std::fmt::Write;
            if ticks == 0 {
                return;
            }
            if !text.is_empty() {
                text.push_str(" · ");
            }
            let rank = ["", " II", " III", " IV", " V", " VI"]
                .get(usize::from(amplifier))
                .copied()
                .unwrap_or_default();
            write!(&mut text, "{name}{rank} {}s", ticks.div_ceil(20)).unwrap();
        };
        append("Poison", poison);
        append("Hunger", hunger);
        append("Nausea", nausea);
        append("Water Breathing", breathing);
        append("Regen", regen);
        append(
            self.gear.absorption_label(),
            (0, self.gear.absorption_ticks()),
        );
        for dose in crate::alchemy::active_effects(&self.gear.effects) {
            let name = match dose.effect {
                Effect::Speed => "Speed",
                Effect::Slowness => "Slowness",
                Effect::Strength => "Strength",
                Effect::FireResistance => "Fire Resistance",
                Effect::Weakness => "Weakness",
                Effect::NightVision => "Night Vision",
                Effect::Invisibility => "Invisibility",
                Effect::JumpBoost => "Jump Boost",
                Effect::Luck => "Luck",
                Effect::Resistance => "Resistance",
                Effect::SlowFalling => "Slow Falling",
                Effect::Infested => "Infested",
                Effect::Oozing => "Oozing",
                Effect::Weaving => "Weaving",
                Effect::WindCharged => "Wind Charged",
                Effect::Freezing => "Freezing",
                Effect::Glowing => "Glowing",
                Effect::Haste => "Haste",
                Effect::ConduitPower => "Conduit Power",
                Effect::Levitation => "Levitation",
                Effect::DolphinsGrace => "Dolphin's Grace",
                Effect::Wither => "Wither",
                Effect::Saturation => "Saturation",
                _ => continue,
            };
            append(name, (dose.amplifier, dose.ticks));
        }
        (!text.is_empty()).then_some(text)
    }

    pub(super) fn consume_meal(&mut self, slot: usize, id: u16, seed: u64) {
        if id == 373 {
            use crate::alchemy::{Delivery, Formula};
            let Some((formula, Delivery::Drink)) = self
                .held(slot)
                .filter(|s| s.count == 1)
                .and_then(Formula::read)
            else {
                return;
            };
            for dose in formula.doses(Delivery::Drink) {
                self.apply(dose);
            }
            if self.mode != Mode::Creative {
                *self.held_mut(slot) = Some(Stack::one(374));
            }
            self.record_meal(id);
            return;
        }
        if id == 335 {
            self.gear.clear_effects();
            self.poison = 0;
            if self.mode != Mode::Creative {
                *self.held_mut(slot) = Some(Stack::one(325));
            }
            self.record_meal(id);
            return;
        }
        let Some((points, modifier)) = nutrition(id) else {
            return;
        };
        // Hunger gates the start of the action. A Peaceful refill in the
        // middle of a bite still lets that serving finish and add saturation.
        if !self.vitals.eat_meal(points, modifier, true) {
            return;
        }
        if let Some(dose) = self.held(slot).and_then(Stack::stew_effect) {
            self.apply(dose);
        }
        if self.mode != Mode::Creative {
            if matches!(id, 282 | 413 | 682 | crate::orchard::BEETROOT_SOUP) {
                *self.held_mut(slot) = Some(Stack::one(281));
            } else {
                consume(self.held_mut(slot));
            }
        }
        let count = self.record_meal(id);
        let risk = || {
            mix(seed
                ^ self.owner.rotate_left(19)
                ^ u64::from(id).rotate_left(48)
                ^ u64::from(count))
                % 10
        };
        let (effect, ticks) = match id {
            322 | 701 => {
                let enchanted = id == 701;
                self.gear.golden_hearts(enchanted);
                self.apply(Dose {
                    effect: Effect::Regeneration,
                    ticks: if enchanted { 400 } else { 100 },
                    amplifier: 1,
                    splash: false,
                });
                if !enchanted {
                    return;
                }
                for (effect, ticks, amplifier) in [
                    (Effect::Resistance, 6000, 0),
                    (Effect::FireResistance, 6000, 0),
                ] {
                    self.apply(Dose {
                        effect,
                        ticks,
                        amplifier,
                        splash: false,
                    });
                }
                return;
            }
            375 => (Effect::Poison, 100),
            crate::orchard::POISONOUS_POTATO if risk() < 6 => (Effect::Poison, 100),
            crate::fish::PUFFER => {
                for (effect, ticks, amplifier) in [
                    (Effect::Hunger, 300, 2),
                    (Effect::Poison, 1200, 1),
                    (Effect::Nausea, 300, 0),
                ] {
                    self.apply(Dose {
                        effect,
                        ticks,
                        amplifier,
                        splash: false,
                    });
                }
                return;
            }
            365 if risk() < 3 => (Effect::Hunger, 600),
            367 if risk() < 8 => (Effect::Hunger, 600),
            _ => return,
        };
        self.apply(Dose {
            effect,
            ticks,
            amplifier: 0,
            splash: false,
        });
    }
}
