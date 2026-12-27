//! Creature meals have no player hunger bar. Apply the item effects
//! directly to the carrier, keeping any stronger or longer active dose.
use super::*;

impl Alchemy {
    pub(in crate::life) fn fox_meal(&mut self, id: u64, item: Stack, roll: u64) {
        if let Some(dose) = item.stew_effect()
            && conditions::accepts(Creature::Fox, dose.effect)
        {
            self.absorb(id, dose, true);
        }
        let mut apply = |effect, ticks, amplifier| {
            self.absorb(
                id,
                Dose {
                    effect,
                    ticks,
                    amplifier,
                    splash: false,
                },
                true,
            )
        };
        match item.id {
            322 | 701 => {
                let enchanted = item.id == 701;
                apply(Effect::Regeneration, if enchanted { 400 } else { 100 }, 1);
                if enchanted {
                    apply(Effect::FireResistance, 6000, 0);
                    apply(Effect::Resistance, 6000, 0);
                }
                let c = self.conditions.entry(id).or_default();
                let points = if enchanted { 16 } else { 4 };
                if c.hearts.is_none_or(|h| h.points <= points) {
                    c.hearts = Some(Hearts {
                        fraction: 0,
                        points,
                        ticks: 2400,
                        apple: true,
                    });
                }
                c.pending_pulse = true;
            }
            375 => apply(Effect::Poison, 100, 0),
            crate::orchard::POISONOUS_POTATO if roll % 10 < 6 => apply(Effect::Poison, 100, 0),
            crate::fish::PUFFER => apply(Effect::Poison, 1200, 1),
            620 => {
                if let Some(ds) = self.affected.get_mut(&id) {
                    ds.retain(|d| d.effect != Effect::Poison);
                }
            }
            _ => (),
        }
    }
}
