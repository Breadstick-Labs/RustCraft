//! The item in the visitor's hand is fixed at the start of the drink.
//! Weather, daylight and a competing splash can change before the last sip.
use super::*;
use crate::alchemy::{Delivery, Effect, Formula, Grade, Kind};

const MILK: u16 = u16::MAX;
fn invisibility() -> Formula {
    Formula::find(Kind::Invisibility, Grade::Base).expect("standard invisibility potion")
}

impl Brain {
    pub(in crate::life) fn trader_hand(&self) -> Option<Stack> {
        let (age, item) = self.drink?;
        if self.kind != Creature::WanderingTrader || age >= 32 {
            return None;
        }
        if item == MILK {
            Some(Stack::one(335))
        } else {
            let potion = invisibility();
            (item == potion.index()).then(|| potion.stack(Delivery::Drink))
        }
    }

    pub(in crate::life::wildlife) fn traveler(&self, w: &mut World, s: &Senses) -> Plan {
        use Creature::*;
        let me = s.me;
        if let Some(alert) = self.alarm {
            return Plan::escape(me, alert.origin, 0.21);
        }
        let danger = s.closest(15.0_f32.next_up(), |m| {
            let range = match m.kind {
                Pillager => 15.,
                Evoker | Illusioner => 12.,
                Zoglin => 10.,
                Pigman | Vindicator | Vex => 8.,
                k if k.zombie_family() => 8.,
                _ => return false,
            };
            (me.at[1] - m.at[1]).abs() <= 3. + me.height()
                && dist(me.at, m.at) <= range * range
                && terrain::loaded_sight(
                    w,
                    above(me.at, me.eye_height()),
                    above(m.at, m.eye_height()),
                )
        });
        danger.map_or_else(
            || self.roam(w, s, 0.055, 12.),
            |enemy| {
                Plan::escape(
                    me,
                    enemy.at,
                    if dist(me.at, enemy.at) < 49. {
                        0.21
                    } else {
                        0.15
                    },
                )
            },
        )
    }
}

impl Life {
    pub(in crate::life) fn valid_trader_drinks(&self) -> bool {
        self.brains.iter().all(|(&id, brain)| {
            brain.kind != Creature::WanderingTrader
                || brain.drink.is_none()
                || id != 0
                    && id <= self.next_id
                    && brain.trader_hand().is_some()
                    && self
                        .entities
                        .iter()
                        .find(|e| e.id == id)
                        .is_none_or(|e| matches!(e.body, Body::Creature(Creature::WanderingTrader)))
        })
    }

    pub(in crate::life::wildlife) fn trader_drink(&mut self, w: &World, me: &mut Mob) {
        let id = me.id;
        let hidden = self.alchemy.active(id, Effect::Invisibility).is_some();
        me.veiled = hidden;
        let dark = self.sleep_window();
        let brain = self
            .brains
            .entry(id)
            .or_insert_with(|| Brain::new(*me, self.time));
        if let Some((age, item)) = brain.drink.take() {
            if age < 31 {
                brain.drink = Some((age + 1, item));
            } else if age == 31 && item == MILK {
                self.alchemy.milk(id);
                self.flowers.mobs.clear(id);
                self.flowers.struck_mobs.clear(id);
                self.flowers.skull_mobs.clear(id);
                me.veiled = false;
            } else if age == 31 && item == invisibility().index() {
                for mut dose in invisibility().doses(Delivery::Drink) {
                    // Creature effects age at the end of this very step.
                    dose.ticks += 1;
                    self.alchemy.absorb(id, dose, true);
                }
                me.veiled = true;
            }
        } else if w.generator().is_overworld() && dark != hidden {
            brain.drink = Some((0, if dark { invisibility().index() } else { MILK }));
        }
    }
}
