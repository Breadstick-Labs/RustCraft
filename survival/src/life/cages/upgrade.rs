//! Join the old terrain and simulation vocabularies exactly once, before
//! the first tick. No actor, terrain edit, wave, drop or clock is advanced.
use super::*;

use rustcraft_voxel::{ChunkPos, Column, WIDTH};
use std::io;

#[cfg(test)]
mod tests;

// Only the pre-1.6 reader interprets timer shapes as species selectors.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(in crate::life) enum Countdown {
    Assigned {
        #[serde(deserialize_with = "assigned_egg")]
        egg: u16,
        ticks: u16,
    },
    Ordinary(u16),
    Horse {
        horse: u16,
    },
    // Aquatic variants share the squid cage voxel. Only accept a registered aquatic
    // egg so a corrupt save cannot turn it into a different species.
    Fish {
        #[serde(deserialize_with = "fish_egg")]
        fish: u16,
        ticks: u16,
    },
}

fn assigned_egg<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
    let meta = u16::deserialize(de)?;
    if meta == crate::eggs::DRAGON {
        return Ok(meta);
    }
    crate::eggs::from_meta(meta.into())
        .filter(|egg| (132..=190).contains(&egg.meta))
        .map(|egg| egg.meta)
        .ok_or_else(|| serde::de::Error::custom("invalid cage egg"))
}

fn fish_egg<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
    let meta = u16::deserialize(de)?;
    crate::eggs::from_meta(meta.into())
        .filter(|egg| (121..=125).contains(&egg.meta))
        .map(|egg| egg.meta)
        .ok_or_else(|| serde::de::Error::custom("invalid fish spawner"))
}

impl Cage {
    fn valid_carrier(self, block: Block) -> bool {
        match self {
            Self::Timed { occupant, .. } => {
                // Pre-1.6 assignments keep the exact terrain byte, even
                // for a shared carrier. New assignments always use neutral bars.
                block == Block::EmptySpawner
                    || block.configured_spawner()
                        && (eggs::configured(block)
                            .is_some_and(|egg| SpawnSpec::from_egg(egg) == occupant)
                            || match occupant {
                                SpawnSpec::Dragon => block == Block::PigSpawner,
                                SpawnSpec::ZombieVillager => block == Block::ZombieSpawner,
                                SpawnSpec::Adult(Creature::Horse) => block == Block::CowSpawner,
                                _ => occupant.egg().is_some_and(|egg| match egg.meta {
                                    121..=125 => block == Block::SquidSpawner,
                                    132..=190 => block == Block::PigSpawner,
                                    _ => false,
                                }),
                            })
            }
            Self::Trial { .. } => matches!(block.trial_state(), Some((Block::EmptySpawner, ..))),
        }
    }
}

struct Reader<'a> {
    world: &'a World,
    last: Option<(ChunkPos, Column)>,
}

fn damaged(p: Cell) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!(
            "Inconsistent cage, timer or encounter at {p:?}. Restore the matching terrain and simulation."
        ),
    )
}

impl Reader<'_> {
    fn block(&mut self, p @ [x, y, z]: Cell) -> io::Result<Block> {
        let w = self.world;
        if !w.contains_y(y) {
            return Err(damaged(p));
        }
        if let Some(block) = w.edited_block(p).or_else(|| w.loaded_cell(p)) {
            return Ok(block);
        }
        // A running clock can refer to an untouched structure. Use the
        // original generator, never today's default or the live chunk cache.
        let pos = ChunkPos::at(x, z);
        if x.unsigned_abs() > i32::MAX as u32 - 4096 || z.unsigned_abs() > i32::MAX as u32 - 4096 {
            return Err(damaged(p));
        }
        if self.last.as_ref().is_none_or(|(last, _)| *last != pos) {
            self.last = Some((pos, w.generator().column(w.seed(), pos)));
        }
        let local = |coord: i32| coord.rem_euclid(WIDTH as i32) as usize;
        Ok(self
            .last
            .as_ref()
            .unwrap()
            .1
            .get_signed(local(x), y, local(z)))
    }
}

impl Life {
    /// Bare terrain has no saved players or encounter state. Refuse active
    /// waves and assigned trials whose choices would otherwise be lost on
    /// the first tick. Generated selectors need no extra records.
    pub fn from_terrain(world: &World) -> io::Result<Self> {
        let mut life = if world.generator().legacy_overworld() {
            Self::legacy()
        } else {
            Self::default()
        };
        life.prepare_cages(world, false)?;
        Ok(life)
    }

    fn join_cages(&mut self, terrain: &mut Reader<'_>) -> io::Result<()> {
        let mut insert = |p, record: Cage, block| {
            if record.valid_carrier(block) && self.cages.insert(p, record).is_none() {
                Ok(())
            } else {
                Err(damaged(p))
            }
        };
        for (cell, count) in std::mem::take(&mut self.spawner_ticks) {
            let block = terrain.block(cell)?;
            if !block.configured_spawner() {
                return Err(damaged(cell));
            }
            let recovery = self.recovery.cages.remove(&cell);
            let record = match count {
                Countdown::Ordinary(ticks) => {
                    let egg = if recovery && block == Block::ZombieSpawner {
                        Some(eggs::ZOMBIE_VILLAGER)
                    } else if !recovery {
                        eggs::configured(block)
                    } else {
                        None
                    };
                    Cage::timed(egg.ok_or_else(|| damaged(cell))?, ticks)
                }
                _ if recovery => return Err(damaged(cell)),
                Countdown::Horse { horse } => Cage::Timed {
                    occupant: SpawnSpec::Adult(Creature::Horse),
                    ticks: horse,
                },
                Countdown::Assigned {
                    egg: eggs::DRAGON,
                    ticks,
                } => Cage::Timed {
                    occupant: SpawnSpec::Dragon,
                    ticks,
                },
                Countdown::Fish { fish: meta, ticks }
                | Countdown::Assigned { egg: meta, ticks } => Cage::timed(
                    eggs::from_meta(meta.into()).ok_or_else(|| damaged(cell))?,
                    ticks,
                ),
            };
            insert(cell, record, block)?;
        }
        // A newly assigned infected villager may never have been activated.
        for cell in std::mem::take(&mut self.recovery.cages) {
            if terrain.block(cell)? != Block::ZombieSpawner {
                return Err(damaged(cell));
            }
            insert(
                cell,
                Cage::Timed {
                    occupant: SpawnSpec::ZombieVillager,
                    ticks: 20,
                },
                Block::ZombieSpawner,
            )?;
        }
        for (cell, meta) in std::mem::take(&mut self.relics.eggs) {
            let egg = eggs::from_meta(meta.into()).ok_or_else(|| damaged(cell))?;
            insert(
                cell,
                Cage::Trial {
                    occupant: SpawnSpec::from_egg(egg),
                },
                terrain.block(cell)?,
            )?;
        }
        Ok(())
    }

    pub(crate) fn prepare_cages(&mut self, world: &World, legacy: bool) -> io::Result<()> {
        let mut reader = Reader { world, last: None };
        if legacy {
            if let Some(&p) = self.cages.keys().next() {
                return Err(damaged(p));
            }
            self.join_cages(&mut reader)?;
        } else if let Some(&p) = self
            .spawner_ticks
            .keys()
            .chain(self.recovery.cages.iter())
            .chain(self.relics.eggs.keys())
            .next()
        {
            return Err(damaged(p));
        }
        for (&cell, &record) in &self.cages {
            let block = reader.block(cell)?;
            if !record.valid_carrier(block) || self.fixed_choice(cell, block).is_none() {
                return Err(damaged(cell));
            }
            let valid = match record {
                Cage::Timed { occupant, .. } => {
                    occupant == SpawnSpec::Dragon
                        || occupant.egg().is_some()
                        || (block == Block::TrialBabyZombieSpawner
                            && occupant == SpawnSpec::Young(Creature::Zombie))
                }
                Cage::Trial { occupant } => occupant.egg().is_some(),
            };
            if !valid {
                return Err(damaged(cell));
            }
        }
        for (cell, block) in world.indexed_devices() {
            if let Some((selector, _, phase)) = block.trial_state()
                && (selector == Block::EmptySpawner && !self.cages.contains_key(&cell)
                    || !self.relics.wave_matches(cell, phase))
            {
                return Err(damaged(cell));
            }
        }
        for cell in self.relics.wave_cells() {
            let Some((_, _, phase)) = reader.block(cell)?.trial_state() else {
                return Err(damaged(cell));
            };
            if !self.relics.wave_matches(cell, phase) {
                return Err(damaged(cell));
            }
        }
        Ok(())
    }
}
