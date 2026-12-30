//! A cage describes the next birth. The authority owns the choice and the
//! clock. A visible occupant has no identity, health, owner or wave state.
use super::{Block, Cell, Creature, Life, Point, World, dist};
use crate::eggs::{self, Egg};
use serde::{Deserialize, Serialize};
mod upgrade;
pub(super) use upgrade::Countdown;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpawnSpec {
    Adult(Creature),
    Young(Creature),
    ZombieVillager,
    Dragon,
}

pub(super) fn valid_vehicle(kind: rustcraft_voxel::vehicles::VehicleKind) -> bool {
    use rustcraft_voxel::vehicles::VehicleKind;
    match kind {
        VehicleKind::SpawnerCart { egg: Some(egg) } => eggs::valid(u64::from(egg)),
        _ => true,
    }
}

impl SpawnSpec {
    pub fn from_egg(egg: Egg) -> Self {
        if egg.infected() {
            Self::ZombieVillager
        } else if egg.tadpole() || egg.preset == Some(Block::TrialBabyZombieSpawner) {
            Self::Young(egg.kind)
        } else {
            Self::Adult(egg.kind)
        }
    }

    fn egg(self) -> Option<Egg> {
        match self {
            Self::Adult(kind) => kind.egg(),
            Self::Young(Creature::Frog) => Some(eggs::TADPOLE),
            Self::Young(_) | Self::Dragon => None,
            Self::ZombieVillager => Some(eggs::ZOMBIE_VILLAGER),
        }
    }

    pub fn creature(self) -> Option<Creature> {
        match self {
            Self::Adult(kind) | Self::Young(kind) => Some(kind),
            Self::ZombieVillager => Some(Creature::Zombie),
            Self::Dragon => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CageView {
    pub cell: Cell,
    pub occupant: SpawnSpec,
}

/// Sparse state belongs to one dimension. Untouched site and chamber
/// presets need no record. Encounter progress lives with the wave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Cage {
    Timed { occupant: SpawnSpec, ticks: u16 },
    Trial { occupant: SpawnSpec },
}

impl Cage {
    pub(super) fn timed(egg: Egg, ticks: u16) -> Self {
        Self::Timed {
            occupant: SpawnSpec::from_egg(egg),
            ticks,
        }
    }

    #[cfg(test)]
    pub(super) fn ticks(self) -> u16 {
        match self {
            Self::Timed { ticks, .. } => ticks,
            Self::Trial { .. } => panic!("trial clocks belong to the wave"),
        }
    }

    pub(super) fn matches(self, block: Block) -> bool {
        match self {
            Self::Timed { .. } => block == Block::EmptySpawner || block.configured_spawner(),
            Self::Trial { .. } => matches!(block.trial_state(), Some((Block::EmptySpawner, ..))),
        }
    }
}

pub(super) fn site_draw(w: &World, turn: u64) -> u64 {
    crate::environment::mix(
        w.seed()
            .wrapping_add(turn.wrapping_mul(6364136223846793005)),
    )
}

impl Life {
    fn next_site_draw(&self, w: &World) -> u64 {
        let cadence = if w.generator().is_overworld() {
            160
        } else {
            120
        };
        let mut n = if self.time == 0 {
            0
        } else {
            self.time / cadence + 1
        };
        let players = self.growth_players.len().max(1) as u64;
        let group = n / players;
        if !group.is_multiple_of(3) {
            n = (group + 3 - group % 3) * players;
        }
        site_draw(w, n)
    }

    fn fixed_choice(&self, p: Cell, block: Block) -> Option<Choice> {
        let preset = eggs::configured(block);
        let Some(record) = self.cages.get(&p).filter(|record| record.matches(block)) else {
            return preset.map(Choice::Egg);
        };
        let occupant = match *record {
            Cage::Timed { occupant, .. } | Cage::Trial { occupant } => occupant,
        };
        if occupant == SpawnSpec::Dragon {
            return Some(Choice::Dragon);
        }
        preset
            .filter(|egg| SpawnSpec::from_egg(*egg) == occupant)
            .or_else(|| occupant.egg())
            .map(Choice::Egg)
    }

    pub fn configured_egg(&self, p: Cell, block: Block) -> Option<Egg> {
        match self.fixed_choice(p, block)? {
            Choice::Egg(egg) => Some(egg),
            _ => None,
        }
    }

    pub fn dragon_cage(&self, p: Cell, block: Block) -> bool {
        matches!(self.fixed_choice(p, block), Some(Choice::Dragon))
    }

    pub(super) fn cage_choice(
        &self,
        w: &World,
        p: Cell,
        block: Block,
        draw: u64,
    ) -> Option<Choice> {
        if block != Block::Spawner {
            return self.fixed_choice(p, block);
        }
        let [x, y, z] = p;
        let kind = if w.generator().is_nether() {
            Creature::Blaze
        } else if y == 25
            && w.generator()
                .strongholds(w.seed())
                .any(|[sx, sz]| x == sx && z == sz + 5)
        {
            Creature::Silverfish
        } else if (z - 4..=z + 4).any(|dz| w.site_cell([x, y + 1, dz]) == Block::Cobweb) {
            Creature::CaveSpider
        } else if draw & 1 == 0 {
            Creature::Zombie
        } else {
            Creature::Skeleton
        };
        Some(Choice::Site(kind))
    }

    /// Current full views also refresh when an egg replacement leaves the
    /// terrain revision unchanged. Selection and memory are bounded even
    /// for a room packed solid with cages. Persist no preview state.
    pub fn cage_views(&self, w: &World, feet: Point) -> Vec<CageView> {
        self.nearby_cages(w, feet, CageView::LIMIT)
    }

    /// Offline film frames select their own cast budget. Keeping every
    /// candidate avoids losing the only cage inside a narrow camera frustum.
    pub fn studio_cages(&self, w: &World, eye: Point) -> Vec<CageView> {
        self.nearby_cages(w, eye, usize::MAX)
    }

    fn nearby_cages(&self, w: &World, feet: Point, limit: usize) -> Vec<CageView> {
        let mut nearest = Vec::<(f32, CageView)>::new();
        let draw = self.next_site_draw(w);
        for (cell, block) in w.spawners_near(feet) {
            let d = dist(cell.map(|v| v as f32 + 0.5), feet);
            if d >= 256.
                || block
                    .trial_state()
                    .is_some_and(|(_, _, phase)| !matches!(phase, 1 | 2))
            {
                continue;
            }
            let i = if limit == usize::MAX {
                nearest.len()
            } else {
                nearest.partition_point(|(distance, v)| (*distance, v.cell) < (d, cell))
            };
            if i == limit {
                continue;
            }
            let Some(choice) = self.cage_choice(w, cell, block, draw) else {
                continue;
            };
            if nearest.len() == limit {
                nearest.pop();
            }
            nearest.insert(
                i,
                (
                    d,
                    CageView {
                        cell,
                        occupant: choice.occupant(),
                    },
                ),
            );
        }
        if limit == usize::MAX {
            nearest.sort_unstable_by(|(da, a), (db, b)| {
                da.total_cmp(db).then_with(|| a.cell.cmp(&b.cell))
            });
        }
        nearest.into_iter().map(|(_, v)| v).collect()
    }
}

/// The immutable trial profile still selects its chamber rate, size draw
/// and age. Its historical numbers are never interpreted as item IDs.
#[derive(Clone, Copy)]
pub(super) enum Choice {
    Egg(Egg),
    Dragon,
    Site(Creature),
}

impl Choice {
    pub(super) fn occupant(self) -> SpawnSpec {
        match self {
            Self::Egg(egg) => SpawnSpec::from_egg(egg),
            Self::Dragon => SpawnSpec::Dragon,
            Self::Site(kind) => SpawnSpec::Adult(kind),
        }
    }
}

impl CageView {
    pub const LIMIT: usize = 24;

    pub fn valid(views: &[Self]) -> bool {
        views.len() <= Self::LIMIT
            && views.iter().enumerate().all(|(i, view)| {
                super::saved_cell(view.cell[1])
                    && !views[..i].iter().any(|other| other.cell == view.cell)
                    && match view.occupant {
                        SpawnSpec::Dragon | SpawnSpec::Young(Creature::Zombie) => true,
                        spec => spec.egg().is_some(),
                    }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_previews_choose_nearest_cells_and_do_not_spend_gameplay_ids() {
        let mut world = World::new(64);
        let life = Life::default();
        let eye = [0.5, 116.5, 0.5];
        for x in -5..=5 {
            for z in -5..=5 {
                world.set(
                    x,
                    116,
                    z,
                    if x == z {
                        Block::EmptySpawner
                    } else {
                        Block::PigSpawner
                    },
                );
            }
        }
        let before = serde_json::to_vec(&life).unwrap();
        let all = life.studio_cages(&world, eye);
        let selected = life.cage_views(&world, eye);
        assert_eq!(all.len(), 110);
        assert_eq!(selected, all[..24]);
        assert!(CageView::valid(&selected));
        assert_eq!(selected.first().unwrap().cell, [-1, 116, 0]);
        assert_eq!(serde_json::to_vec(&life).unwrap(), before);
    }

    #[test]
    fn an_unloaded_mineshaft_web_decides_both_previews_and_the_first_birth() {
        use rustcraft_voxel::{ChunkPos, Generator};

        let mut w = World::with_generator(0, Generator::Launch);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        let feet = [36.5, 36., 163.5];
        let web = [36, 37, 158];
        let cell = [36, 36, 160];
        assert_eq!(w.get(36, 36, 160), Block::Spawner);
        let seen = |w: &World, life: &Life, kind| {
            for views in [life.cage_views(w, feet), life.studio_cages(w, feet)] {
                let view = views.iter().find(|v| v.cell == cell).unwrap();
                assert_eq!(view.occupant, SpawnSpec::Adult(kind));
            }
        };
        assert_eq!(w.loaded_cell(web), None);
        seen(&w, &life, Creature::CaveSpider);
        assert_eq!(w.loaded_cell(web), None);
        assert_eq!(w.loaded_columns().count(), 1);
        life.tick(&mut w, &[feet]);
        assert_eq!(w.loaded_cell(web), Some(Block::Cobweb));
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, super::super::Body::Creature(Creature::CaveSpider)))
        );
        seen(&w, &life, Creature::CaveSpider);

        // Explicit air must win over the original site even after eviction.
        let [x, y, z] = web;
        assert!(w.set(x, y, z, Block::Air));
        w.unload(ChunkPos::at(x, z));
        assert_eq!(w.loaded_cell(web), None);
        let next = if life.next_site_draw(&w) & 1 == 0 {
            Creature::Zombie
        } else {
            Creature::Skeleton
        };
        seen(&w, &life, next);
        assert!(w.set(x, y, z, Block::Cobweb));
        w.unload(ChunkPos::at(x, z));
        seen(&w, &life, Creature::CaveSpider);
    }

    #[test]
    fn site_previews_follow_the_next_eligible_draw_and_local_structure() {
        let mut w = World::new(64);
        let eye = [8.5, 116.5, 9.5];
        let mut life = Life::default();
        w.set(8, 116, 8, Block::Spawner);
        for (time, turn) in [(0, 0), (1, 3), (159, 3), (479, 3), (480, 6)] {
            life.time = time;
            let wanted = if site_draw(&w, turn) & 1 == 0 {
                Creature::Zombie
            } else {
                Creature::Skeleton
            };
            assert_eq!(
                life.cage_views(&w, eye)[0].occupant,
                SpawnSpec::Adult(wanted)
            );
        }
        w.set(8, 117, 12, Block::Cobweb);
        assert_eq!(
            life.cage_views(&w, eye)[0].occupant,
            SpawnSpec::Adult(Creature::CaveSpider)
        );
    }
}
