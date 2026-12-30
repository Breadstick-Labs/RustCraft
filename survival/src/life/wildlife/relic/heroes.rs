//! Village gratitude follows the beneficiary across dimensions. A later
//! weaker reward can outlast a stronger one, but never stacks its discount.
use super::*;

const DURATION: u16 = 48_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "[u16; 5]")]
pub(super) struct Hero([u16; 5]);

impl TryFrom<[u16; 5]> for Hero {
    type Error = &'static str;

    fn try_from(ticks: [u16; 5]) -> Result<Self, Self::Error> {
        if ticks == [0; 5] || ticks.iter().any(|&n| n > DURATION) {
            return Err("invalid village reward");
        }
        Ok(Self(ticks))
    }
}

impl Life {
    // Only the live player carries this timed effect across the first tame.
    // A parked layer's old reward must not create a second active effect.
    pub(in crate::life) fn assign_solo_hero(&mut self, owner: u64) {
        if let Some(hero) = self.relics.heroes.remove(&0) {
            self.relics.heroes.entry(owner).or_insert(hero);
            for brain in self.brains.values_mut() {
                if let Some(villagers::Gift::Offering {
                    owner: recipient, ..
                }) = &mut brain.hero_gift
                    && *recipient == 0
                {
                    *recipient = owner;
                }
            }
        }
    }
}

impl Relics {
    pub(in crate::life::wildlife) fn award_hero(&mut self, owner: u64, level: u8) {
        self.heroes.entry(owner).or_default().0[usize::from(level - 1)] = DURATION;
    }

    pub(in crate::life::wildlife) fn tick_heroes(&mut self, observers: &[Observer]) {
        self.heroes.retain(|owner, hero| {
            if observers
                .iter()
                .any(|p| p.owner == *owner && p.active && !p.position_only)
            {
                for ticks in &mut hero.0 {
                    *ticks = ticks.saturating_sub(1);
                }
            }
            hero.0 != [0; 5]
        });
    }

    pub(in crate::life::wildlife) fn has_heroes(&self) -> bool {
        !self.heroes.is_empty()
    }

    pub(in crate::life::wildlife) fn hero_level(&self, owner: u64) -> u8 {
        self.hero_timer(owner).0
    }

    pub(super) fn hero_timer(&self, owner: u64) -> (u8, u32) {
        self.heroes
            .get(&owner)
            .and_then(|hero| hero.0.iter().enumerate().rfind(|(_, v)| **v > 0))
            .map_or((0, 0), |(i, &ticks)| (i as u8 + 1, u32::from(ticks)))
    }
}
