use super::*;
use raids::Village;

const DELAY: u16 = 600;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct RaidOmen {
    #[serde(deserialize_with = "capture")]
    pub(super) entry: Cell,
    #[serde(deserialize_with = "amplifier")]
    pub(super) amplifier: u8,
    #[serde(deserialize_with = "delay")]
    pub(super) remaining: u16,
}

fn capture<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Cell, D::Error> {
    let p = Cell::deserialize(d)?;
    if !raids::valid_center(p) {
        return Err(serde::de::Error::custom("invalid raid entry"));
    }
    Ok(p)
}

pub(super) fn amplifier<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let amp = u8::deserialize(d)?;
    if amp > 4 {
        return Err(serde::de::Error::custom("invalid omen amplifier"));
    }
    Ok(amp)
}

fn delay<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let ticks = u16::deserialize(d)?;
    if !(1..=DELAY).contains(&ticks) {
        return Err(serde::de::Error::custom("invalid raid omen duration"));
    }
    Ok(ticks)
}

pub(in crate::life) struct CarriedOmens {
    omen: Option<Omen>,
    raid: Option<RaidOmen>,
    hero: Option<heroes::Hero>,
}

impl Relics {
    pub(in crate::life) fn assign_solo_owner(&mut self, owner: u64) {
        if let Some(omen) = self.omens.remove(&0) {
            self.omens.insert(owner, omen);
        }
        if let Some(raid) = self.raid_omens.remove(&0) {
            self.raid_omens.insert(owner, raid);
        }
    }

    pub(in crate::life) fn pending_raid_owners(&self) -> impl Iterator<Item = u64> + '_ {
        self.raid_omens
            .keys()
            .chain(
                self.heroes
                    .keys()
                    .filter(|id| !self.raid_omens.contains_key(id)),
            )
            .copied()
    }

    pub(in crate::life) fn take_omens(&mut self, owner: u64) -> CarriedOmens {
        CarriedOmens {
            omen: self.omens.remove(&owner),
            raid: self.raid_omens.remove(&owner),
            hero: self.heroes.remove(&owner),
        }
    }

    pub(in crate::life) fn bring_omens(
        &mut self,
        owner: u64,
        carry: CarriedOmens,
        from: u64,
        now: u64,
    ) {
        // An old Bad or Trial Omen can predate a cure on the active layer.
        // Raid and Hero effects are already unique across dimensions. A
        // duplicate empty delivery cannot cancel a successfully moved raid.
        self.omens.remove(&owner);
        if let Some(mut omen) = carry.omen {
            omen.rebase(from, now);
            if omen.trial_until > now || omen.bad_level(now).is_some() {
                self.omens.insert(owner, omen);
            }
        }
        if let Some(raid) = carry.raid {
            self.raid_omens.insert(owner, raid);
        }
        if let Some(hero) = carry.hero {
            self.heroes.insert(owner, hero);
        }
    }
}

impl Life {
    pub(super) fn tick_raid_omens(&mut self, w: &World, observers: &[Observer]) {
        if self.relics.omens.is_empty() && self.relics.raid_omens.is_empty() {
            return;
        }

        // One clock per connected owner. Duplicate views cannot pay ticks twice.
        let mut due = Vec::new();
        self.relics.raid_omens.retain(|owner, omen| {
            if observers.iter().any(|o| o.active && o.owner == *owner) {
                omen.remaining -= 1;
                if omen.remaining == 0 {
                    due.push((omen.entry, omen.amplifier + 1));
                    return false;
                }
            }
            true
        });
        if !self.rules.allows_monsters() {
            return;
        }
        let mut village = None;
        if !w.generator().is_nether() && !due.is_empty() {
            let sites = village.insert(Village::survey(self, w));
            for (entry, level) in due {
                self.raids.admit(self.rules.difficulty, sites, entry, level);
            }
        }
        for o in observers.iter().filter(|o| o.active) {
            let Some(level) = self
                .relics
                .omens
                .get(&o.owner)
                .and_then(|m| m.bad_level(self.time))
            else {
                continue;
            };
            let entry = cell(o.feet);
            let sites = village.get_or_insert_with(|| Village::survey(self, w));
            if !raids::valid_center(entry) || !sites.contains(entry) || !self.raids.accepts(entry) {
                continue;
            }
            let amplifier = (level - 1) as u8;
            self.relics.omens.retain(|owner, omen| {
                if *owner != o.owner {
                    return true;
                }
                omen.bad_until = [0; 5];
                omen.trial_until > self.time
            });
            let pending = self.relics.raid_omens.entry(o.owner).or_insert(RaidOmen {
                entry,
                amplifier,
                remaining: DELAY,
            });
            pending.entry = entry;
            if amplifier >= pending.amplifier {
                pending.amplifier = amplifier;
                pending.remaining = DELAY;
            }
        }
    }
}
