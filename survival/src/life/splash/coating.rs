//! The shaft remains a physical arrow. Its contents travel with its entity
//! through flight and lodging and move into a single pickup on recovery.
use super::*;
use crate::{
    alchemy::{Delivery, Dose, Effect, Formula, SPECTRAL, TIPPED},
    progress::Mode,
};

pub(in crate::life) fn doses(item: Stack) -> impl Iterator<Item = Dose> {
    let glow = (item.id == SPECTRAL).then_some(Dose {
        effect: Effect::Glowing,
        ticks: 200,
        amplifier: 0,
        splash: false,
    });
    let formula = Formula::read(item).filter(|(_, form)| *form == Delivery::Tipped);
    glow.into_iter()
        .chain(formula.into_iter().flat_map(|(f, form)| f.doses(form)))
}

impl Explorer {
    // Check the same slots in the same order when drawing and firing.
    pub(in crate::life) fn arrow_slot(&mut self) -> Option<&mut Option<Stack>> {
        let arrow = |s: Stack| matches!(s.id, 262 | TIPPED | SPECTRAL) && s.valid();
        if self.gear.offhand.is_some_and(arrow) {
            return Some(&mut self.gear.offhand);
        }
        let items = &mut self.pack.items;
        if items
            .belt
            .get(self.selected)
            .is_some_and(|slot| slot.is_some_and(arrow))
        {
            return items.belt.get_mut(self.selected);
        }
        items
            .belt
            .iter_mut()
            .chain(&mut items.bag)
            .find(|slot| slot.is_some_and(arrow))
    }

    pub(in crate::life) fn ammunition(&mut self, infinity: bool) -> Option<Stack> {
        let creative = self.mode == Mode::Creative;
        let source = self.arrow_slot();
        if creative {
            return Some(
                source
                    .and_then(|s| *s)
                    .map_or_else(|| Stack::one(262), |s| Stack { count: 1, ..s }),
            );
        }
        let source = source?;
        if infinity && source.is_some_and(|s| s.id == 262) {
            return Some(Stack::one(262));
        }
        crate::inventory::take_one(source)
    }

    pub(in crate::life) fn arrow_hit(&mut self, physical: u8, coating: Option<Stack>) -> bool {
        if self.vitals.health == 0 || self.mode == Mode::Creative {
            return false;
        }
        let landed = self.apply_hit(physical, 4, true);
        if landed && let Some(item) = coating {
            // Hurt recovery applies only the excess if the magical hit
            // exceeds the physical one in the same tick.
            for dose in doses(item) {
                self.apply(dose);
            }
        }
        landed
    }
}

impl Life {
    pub fn hit_player_arrow(
        &mut self,
        actor: &mut Explorer,
        feet: Point,
        damage: u8,
        coating: Option<Stack>,
    ) {
        if actor.vitals.health == 0 {
            return;
        }
        actor.arrow_hit(damage, coating);
        if actor.vitals.health == 0 {
            self.drop_on_death(actor, feet);
        }
    }
}

impl Alchemy {
    pub(in crate::life) fn apply_coating(&mut self, id: u64, kind: Creature, dose: Dose) {
        if super::conditions::accepts(kind, dose.effect) {
            self.absorb(id, dose, true)
        }
    }

    /// Return an instant magical hit separately from physical armor wear.
    pub(in crate::life) fn tip_creature(&mut self, shot: u64, victim: &mut Entity, cap: u16) -> u8 {
        let Some(item) = self.payloads.remove(&shot) else {
            return 0;
        };
        let (Body::Creature(kind) | Body::Young(kind)) = victim.body else {
            return 0;
        };
        let undead = super::conditions::undead(kind);
        for dose in doses(item) {
            match dose.effect {
                Effect::Healing | Effect::Harming => {
                    if (dose.effect == Effect::Harming) ^ undead {
                        return 6 << dose.amplifier;
                    }
                    if victim.health > 0 {
                        self.potion_heal(victim, 4 << dose.amplifier, cap);
                    }
                }
                _ if victim.health > 0 && super::conditions::accepts(kind, dose.effect) => {
                    self.absorb(victim.id, dose, true)
                }
                _ => {}
            }
        }
        0
    }
}
