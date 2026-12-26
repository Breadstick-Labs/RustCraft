use super::{Aim, Explorer, Life, Stack, consume};
use crate::{
    alchemy::{Dose, Effect},
    environment::mix,
    progress::Mode,
};

impl Stack {
    pub(crate) fn stew_effect(self) -> Option<Dose> {
        if self.id != 682 {
            return None;
        }
        let (effect, ticks) = match self.meta {
            1 => (Effect::JumpBoost, 160),
            2 => (Effect::NightVision, 160),
            3 => (Effect::Poison, 300),
            4 => (Effect::Weakness, 140),
            5 => (Effect::NightVision, 100),
            _ => return None,
        };
        Some(Dose {
            effect,
            ticks,
            amplifier: 0,
            splash: false,
        })
    }
}

/// Hunger points and saturation modifier. Wolves share the meat values.
pub(super) fn nutrition(id: u16) -> Option<(u8, f32)> {
    Some(match id {
        199 | 357 | crate::orchard::SWEET_BERRIES => (2, 0.1),
        620 => (6, 0.1),
        656 | crate::orchard::POTATO => (1, 0.3),
        crate::orchard::BAKED_POTATO => (5, 0.6),
        crate::orchard::POISONOUS_POTATO => (2, 0.3),
        260 => (4, 0.3),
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
        let slot = &mut a.pack.items.belt[aim.slot];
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
            a.journal.use_item(620);
        }
    }
}

impl Explorer {
    /// Keep the belt and automation clients on the same whole-second readout.
    pub fn condition_label(&self) -> Option<String> {
        if self.gear.effects.is_empty() && self.poison == 0 && self.gear.absorption_ticks() == 0 {
            return None;
        }
        let mut poison = self.poison;
        let mut hunger = 0;
        let mut regen = 0;
        let mut nausea = 0;
        let mut breathing = 0;
        for dose in crate::alchemy::active_effects(&self.gear.effects) {
            match dose.effect {
                Effect::Poison => poison = poison.max(dose.ticks),
                Effect::Hunger => hunger = dose.ticks,
                Effect::Nausea => nausea = dose.ticks,
                Effect::WaterBreathing => breathing = dose.ticks,
                Effect::Regeneration => regen = dose.ticks,
                _ => (),
            }
        }
        let mut text = String::new();
        for (name, ticks) in [
            ("Poison", poison),
            ("Hunger", hunger),
            ("Nausea", nausea),
            ("Water Breathing", breathing),
            ("Regen", regen),
            (self.gear.absorption_label(), self.gear.absorption_ticks()),
        ] {
            if ticks > 0 {
                use std::fmt::Write;
                if !text.is_empty() {
                    text.push_str(" · ");
                }
                write!(&mut text, "{name} {}s", ticks.div_ceil(20)).unwrap();
            }
        }
        for dose in crate::alchemy::active_effects(&self.gear.effects) {
            use std::fmt::Write;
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
                _ => continue,
            };
            if !text.is_empty() {
                text.push_str(" · ");
            }
            let rank = ["", " II", " III", " IV", " V", " VI"]
                .get(usize::from(dose.amplifier))
                .copied()
                .unwrap_or_default();
            write!(&mut text, "{name}{rank} {}s", dose.ticks.div_ceil(20)).unwrap();
        }
        (!text.is_empty()).then_some(text)
    }

    pub(super) fn consume_meal(&mut self, slot: usize, id: u16, seed: u64) {
        if id == 373 {
            use crate::alchemy::{Delivery, Formula};
            let Some((formula, Delivery::Drink)) = self.pack.items.belt[slot]
                .filter(|s| s.count == 1)
                .and_then(Formula::read)
            else {
                return;
            };
            for dose in formula.doses(Delivery::Drink) {
                self.apply(dose);
            }
            if self.mode != Mode::Creative {
                self.pack.items.belt[slot] = Some(Stack::one(374));
                self.journal.use_item(id);
            }
            return;
        }
        if id == 335 {
            self.gear.clear_effects();
            self.poison = 0;
            self.pack.items.belt[slot] = Some(Stack::one(325));
            if self.mode != Mode::Creative {
                self.journal.use_item(id);
            }
            return;
        }
        let Some((points, modifier)) = nutrition(id) else {
            return;
        };
        if !self
            .vitals
            .eat_meal(points, modifier, matches!(id, 322 | 682 | 701))
        {
            return;
        }
        if let Some(dose) = self.pack.items.belt[slot].and_then(Stack::stew_effect) {
            self.apply(dose);
        }
        if matches!(id, 282 | 413 | 682 | crate::orchard::BEETROOT_SOUP) {
            self.pack.items.belt[slot] = Some(Stack::one(281));
        } else {
            consume(&mut self.pack.items.belt[slot]);
        }
        if self.mode == Mode::Creative {
            return;
        }
        // Include the saved meal count to keep the sequence stable across saves.
        let count = self.journal.use_item(id);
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
