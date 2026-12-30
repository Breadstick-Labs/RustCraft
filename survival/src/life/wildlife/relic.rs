//! Trial chambers share the sparse spawner index with ordinary cages.
//! Phase and facing travel with the voxel. Only the host keeps player IDs,
//! spawn budgets and outstanding payouts.
use super::*;
use crate::eggs::{self, Egg};
use std::collections::{BTreeMap, VecDeque};

mod effects;
pub(in crate::life) use effects::CarriedOmens;
mod heroes;
mod loot;
mod omen;
mod overhead;
pub use overhead::OminousLoad;
#[cfg(test)]
mod tests;
mod trial;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Relics {
    #[serde(with = "crate::environment::entries")]
    waves: BTreeMap<Cell, trial::Wave>,
    #[serde(
        default,
        with = "crate::environment::entries",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub(in crate::life) eggs: BTreeMap<Cell, u16>,
    #[serde(with = "crate::environment::entries")]
    claims: BTreeMap<Cell, VecDeque<u64>>,
    #[serde(with = "crate::environment::entries")]
    vaults: BTreeMap<Cell, Vault>,
    omens: BTreeMap<u64, Omen>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    raid_omens: BTreeMap<u64, effects::RaidOmen>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    heroes: BTreeMap<u64, heroes::Hero>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "overhead::restore"
    )]
    suspended: Vec<overhead::Suspended>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Vault {
    next: u64,
    seed: u64,
    index: usize,
    // Bind the reward table when the player pays. Older saves can already
    // be halfway through a payout and must keep the same order and length.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    fields_rewards: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bottle_levels: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    weighted_rewards: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    design_rewards: bool,
}

impl Vault {
    fn current(&self, ominous: bool) -> Option<Stack> {
        let table = if self.design_rewards {
            loot::Table::Designs
        } else if self.weighted_rewards {
            loot::Table::Fields
        } else if self.fields_rewards {
            loot::Table::Apples
        } else {
            loot::Table::Legacy
        };
        let items = loot::payout(self.seed, ominous, table);
        let stack = *items.get(self.index)?;
        Some(if self.bottle_levels {
            loot::level_bottle(stack, self.seed, self.index, ominous)
        } else {
            stack
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "SavedOmen")]
struct Omen {
    // Weaker, longer effects can resurface when the strongest wears off.
    bad_until: [u64; 5],
    trial_until: u64,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum SavedOmen {
    Current {
        bad_until: [u64; 5],
        trial_until: u64,
    },
    Legacy {
        trial: bool,
        until: u64,
        #[serde(default, deserialize_with = "effects::amplifier")]
        amplifier: u8,
    },
}

impl From<SavedOmen> for Omen {
    fn from(saved: SavedOmen) -> Self {
        match saved {
            SavedOmen::Current {
                bad_until,
                trial_until,
            } => Self {
                bad_until,
                trial_until,
            },
            SavedOmen::Legacy {
                trial: true, until, ..
            } => Self {
                trial_until: until,
                ..Self::default()
            },
            SavedOmen::Legacy {
                trial: false,
                until,
                amplifier,
            } => {
                let mut effect = Self::default();
                effect.bad_until[amplifier as usize] = until;
                effect
            }
        }
    }
}

impl Omen {
    fn rebase(&mut self, from: u64, to: u64) {
        for end in self.bad_until.iter_mut().chain([&mut self.trial_until]) {
            *end = if *end > from {
                to.saturating_add(*end - from)
            } else {
                0
            };
        }
    }

    fn bad_level(&self, now: u64) -> Option<u64> {
        self.bad_until
            .iter()
            .rposition(|&end| now < end)
            .map(|index| index as u64 + 1)
    }
}

impl Relics {
    pub(in crate::life) fn empty(&self) -> bool {
        self.waves.is_empty()
            && self.suspended.is_empty()
            && self.eggs.is_empty()
            && self.claims.is_empty()
            && self.vaults.is_empty()
            && self.omens.is_empty()
            && self.raid_omens.is_empty()
            && self.heroes.is_empty()
    }

    pub(in crate::life) fn forget(&mut self, p: Cell) {
        self.eggs.remove(&p);
        self.waves.remove(&p);
        self.claims.remove(&p);
        self.vaults.remove(&p);
    }

    /// Active levels and remaining ticks. A full bottle can outlast u16.
    pub(in crate::life) fn village_effects(&self, owner: u64, now: u64) -> [(u8, u32); 4] {
        let (bad, trial) = self.omen_timers(owner, now);
        let raid = self.raid_omens.get(&owner).map_or((0, 0), |omen| {
            (omen.amplifier + 1, u32::from(omen.remaining))
        });
        [
            bad.unwrap_or_default(),
            (0, trial),
            raid,
            self.hero_timer(owner),
        ]
    }

    // Only expose the active tier. An expired entry can still be present
    // between world steps, and a weaker bottle may have outlasted it.
    pub(in crate::life) fn omen_timers(&self, owner: u64, now: u64) -> (Option<(u8, u32)>, u32) {
        let Some(omen) = self.omens.get(&owner) else {
            return (None, 0);
        };
        let bad = omen.bad_level(now).map(|level| {
            let ticks = omen.bad_until[level as usize - 1] - now;
            (level as u8, ticks.min(120_000) as u32)
        });
        let trial = omen.trial_until.saturating_sub(now).min(90_000) as u32;
        (bad, trial)
    }

    pub(in crate::life) fn clear_omen(&mut self, owner: u64) {
        self.omens.remove(&owner);
        self.raid_omens.remove(&owner);
        self.heroes.remove(&owner);
    }

    // The chamber needs absolute deadlines. Only the owner's online ticks
    // spend them, even when peers keep this dimension running after a reload.
    pub(in crate::life) fn pause_absent_omens(&mut self, now: u64, observers: &[Observer]) {
        if self.omens.is_empty() {
            return;
        }
        let online: BTreeSet<_> = observers.iter().map(|o| o.owner).collect();
        for (owner, omen) in &mut self.omens {
            if !online.contains(owner) {
                omen.rebase(now, now.wrapping_add(1));
            }
        }
    }

    pub(in crate::life::wildlife) fn assign_solo_claims(&mut self, owner: u64) {
        for claims in self.claims.values_mut() {
            if let Some(index) = claims.iter().position(|&id| id == 0) {
                // Older worlds may have paid both numbers. Keep the later
                // claim and preserve everyone else's place in the queue.
                if claims.contains(&owner) {
                    claims.remove(index);
                } else {
                    claims[index] = owner;
                }
            }
        }
    }

    fn claimed(&self, p: Cell, owner: u64) -> bool {
        self.claims
            .get(&p)
            .is_some_and(|list| list.contains(&owner))
    }
}

fn middle(p: Cell) -> Point {
    p.map(|n| n as f32 + 0.5)
}

fn draw(p: Cell, seed: u64, time: u64) -> u64 {
    p.into_iter()
        .fold(seed ^ time.rotate_left(29), |s, n| mix(s ^ n as u64))
}

impl Life {
    // Pose transitions keep the same inventory, claim history and support.
    // Publish a chunk change without tearing down the device at this cell.
    fn set_relic(&mut self, w: &mut World, p: Cell, next: Block) -> bool {
        let changed = w.set(p[0], p[1], p[2], next);
        if changed {
            self.environment.mark(p);
        }
        changed
    }

    pub(in crate::life) fn drink_omen(&mut self, actor: &mut Explorer, aim: Aim) {
        let Some(stack) = actor.held(aim.slot).filter(|s| s.id == 677 && s.valid()) else {
            return;
        };
        let omen = self.relics.omens.entry(actor.owner).or_default();
        omen.bad_until[stack.meta as usize] = self.time.saturating_add(120_000);
        if actor.mode != crate::progress::Mode::Creative {
            consume(actor.held_mut(aim.slot));
        }
        actor.record_meal(677);
    }

    pub(in crate::life) fn use_relic(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        p: Cell,
        held: Option<Stack>,
        out: &mut Outcome,
    ) -> bool {
        let Some(stack) = held.filter(|s| matches!(s.id, 383 | 675 | 676)) else {
            return false;
        };
        let block = at(w, p);
        if !matches!(
            (block.launch_id(), stack.id),
            (4318, 383) | (4319, 675 | 676)
        ) {
            return false;
        }
        if !stack.valid() || dist(middle(p), above(aim.feet, 0.9)) > 16. {
            return true;
        }
        if let Some((facing, ominous, state)) = block.vault_state() {
            if state != 1
                || stack.id != 675 + u16::from(ominous)
                || self.relics.claimed(p, actor.owner)
                || !self.set_relic(w, p, Block::vault(facing, ominous, 2))
            {
                return true;
            }
            // Commit the claim before processing another player's action.
            let claims = self.relics.claims.entry(p).or_default();
            if claims.len() >= 128 {
                claims.pop_front();
            }
            claims.push_back(actor.owner);
            actor.achieve(if ominous {
                crate::progress::Goal::OminousVault
            } else {
                crate::progress::Goal::TrialVault
            });
            self.relics.vaults.insert(
                p,
                Vault {
                    seed: draw(p, w.seed() ^ actor.owner, self.time),
                    index: 0,
                    next: self.time + 14,
                    fields_rewards: ominous && w.generator().has_fields(),
                    bottle_levels: true,
                    weighted_rewards: w.generator().has_fields(),
                    design_rewards: w.generator().has_fields(),
                },
            );
        } else if let Some((_, ominous, 0 | 1)) = block.trial_state()
            && let Some(egg) = eggs::from_meta(stack.meta)
            && self.difficulty_allows(egg.kind)
        {
            let next = Block::EmptySpawner.trial_pose(ominous, 1);
            if next != block && !self.change(w, p, next) {
                return true;
            }
            self.cages.insert(
                p,
                cages::Cage::Trial {
                    occupant: SpawnSpec::from_egg(egg),
                },
            );
        } else {
            return true;
        }
        consume(actor.held_mut(aim.slot));
        actor.journal.use_item(stack.id);
        out.changed = Some(p);
        true
    }

    pub(super) fn tick_relics(
        &mut self,
        w: &mut World,
        observers: &[Observer],
        active: &mut BTreeMap<Cell, Block>,
    ) {
        self.relics
            .omens
            .retain(|_, o| self.time < o.trial_until || o.bad_level(self.time).is_some());
        self.tick_raid_omens(w, observers);
        self.tick_trial_items(w, observers);
        // Keep loaded encounters running even if the last player leaves.
        // Never force terrain to load for a distant reward or cooldown.
        for &p in self.relics.waves.keys().chain(self.relics.vaults.keys()) {
            if let Some(b) = w.loaded_block(p) {
                active.insert(p, b);
            }
        }
        active.retain(|&p, &mut block| {
            if let Some(state) = block.trial_state() {
                self.tick_trial(w, observers, p, state);
            } else if let Some(state) = block.vault_state() {
                self.tick_vault(w, observers, p, state);
            } else {
                return true;
            }
            false
        });
    }

    /// Shared by client and host. Uses the simulation clock at 20 Hz.
    pub fn vault_preview(p: Cell, block: Block, time: u64) -> Option<Stack> {
        let (_, ominous, 1) = block.vault_state()? else {
            return None;
        };
        let seed = draw(p, 0x5641554c54, time / 20);
        let items = loot::vault(seed, ominous);
        let index = (mix(seed) % items.len() as u64) as usize;
        Some(loot::level_bottle(items[index], seed, index, ominous))
    }

    /// Idle previews use a separate stream, never the next opening's rolls.
    pub fn vault_display(&self, p: Cell, block: Block) -> Option<Stack> {
        let (_, ominous, state) = block.vault_state()?;
        if state == 1 {
            return Self::vault_preview(p, block, self.time);
        }
        if state == 0 {
            return None;
        }
        self.relics.vaults.get(&p)?.current(ominous)
    }

    fn tick_vault(
        &mut self,
        w: &mut World,
        observers: &[Observer],
        p: Cell,
        (face, ominous, state): (u8, bool, u8),
    ) {
        if state < 2 {
            let limit = if state == 0 { 9. } else { 16. };
            let nearby = observers.iter().any(|o| {
                o.active
                    && dist(above(o.feet, 0.9), middle(p)) <= limit
                    && !self.relics.claimed(p, o.owner)
            });
            if nearby && state == 0 {
                self.set_relic(w, p, Block::vault(face, ominous, 1));
                self.relics.vaults.insert(p, Vault::default());
            } else if !nearby && state == 1 {
                self.set_relic(w, p, Block::vault(face, ominous, 0));
                self.relics.vaults.remove(&p);
            }
            return;
        }
        let Some(opening) = self.relics.vaults.get_mut(&p) else {
            // A copied pose without a paid claim must never dispense loot.
            self.set_relic(w, p, Block::vault(face, ominous, 0));
            return;
        };
        if opening.next > self.time {
            return;
        }
        opening.next = self.time + 20;
        if state == 2 {
            self.set_relic(w, p, Block::vault(face, ominous, 3));
        } else if let Some(stack) = opening.current(ominous) {
            opening.index += 1;
            self.drop_stack(above(middle(p), 0.7), stack);
        } else {
            self.relics.vaults.remove(&p);
            self.set_relic(w, p, Block::vault(face, ominous, 0));
        }
    }
}
