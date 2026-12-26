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

    pub(in crate::life::wildlife) fn hero_level(&self, owner: u64) -> u8 {
        self.heroes
            .get(&owner)
            .and_then(|hero| hero.0.iter().rposition(|&v| v > 0))
            .map_or(0, |i| i as u8 + 1)
    }
}
