//! Player-configured cages have their own clock. Natural dungeon, mine,
//! fortress and stronghold cages retain their original generation rules.
use super::*;
use std::collections::BTreeMap;

// Ordinary cages keep their integer timer. A horse cage uses the existing
// cattle cage voxel and a typed timer so older readers reject, rather than
// silently re-saving, a horse assignment as ordinary cattle.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(in crate::life) enum Countdown {
    Ordinary(u16),
    Horse {
        horse: u16,
    },
    // A fish shares the squid cage voxel. Only accept a registered fish
    // egg so a corrupt save cannot turn it into a different species.
    Fish {
        #[serde(deserialize_with = "fish_egg")]
        fish: u16,
        ticks: u16,
    },
}

fn fish_egg<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
    let meta = u16::deserialize(de)?;
    crate::eggs::from_meta(meta.into())
        .filter(|egg| egg.kind.fish())
        .map(|egg| egg.meta)
        .ok_or_else(|| serde::de::Error::custom("invalid fish spawner"))
}

impl Countdown {
    pub(super) fn fish(self) -> Option<crate::eggs::Egg> {
        let Self::Fish { fish, .. } = self else {
            return None;
        };
        crate::eggs::from_meta(fish.into())
    }

    pub(super) fn set(kind: Creature, delay: u16) -> Self {
        if kind == Creature::Horse {
            Self::Horse { horse: delay }
        } else if kind.fish() {
            let egg = crate::eggs::EGGS
                .iter()
                .find(|egg| egg.kind == kind)
                .expect("fish egg");
            Self::Fish {
                fish: egg.meta,
                ticks: delay,
            }
        } else {
            Self::Ordinary(delay)
        }
    }
    fn ticks(self) -> u16 {
        match self {
            Self::Ordinary(t) | Self::Horse { horse: t } | Self::Fish { ticks: t, .. } => t,
        }
    }
}

impl Life {
    pub fn configured_egg(&self, p: Cell, block: Block) -> Option<crate::eggs::Egg> {
        if block == Block::SquidSpawner
            && let Some(egg) = self.spawner_ticks.get(&p).and_then(|c| c.fish())
        {
            Some(egg)
        } else if block == Block::CowSpawner
            && matches!(self.spawner_ticks.get(&p), Some(Countdown::Horse { .. }))
        {
            crate::eggs::from_meta(100)
        } else if block == Block::ZombieSpawner && self.recovery.cages.contains(&p) {
            crate::eggs::from_meta(27)
        } else {
            crate::eggs::configured(block)
        }
    }

    pub(in crate::life) fn tick_spawners(&mut self, w: &mut World, observers: &[Observer]) {
        // Two players watching the same cage still advance just one tick.
        // Gather before mutating the world, in stable cell order.
        let mut active = BTreeMap::new();
        for o in observers.iter().filter(|o| o.active) {
            active.extend(
                w.spawners_near(o.feet)
                    .filter(|(p, _)| dist(p.map(|n| n as f32 + 0.5), o.feet) < 16. * 16.),
            );
        }
        for (p, block) in active {
            let Some(egg) = self.configured_egg(p, block) else {
                continue;
            };
            if !self.may_spawn(egg.kind) {
                continue;
            }
            let left = self
                .spawner_ticks
                .entry(p)
                .or_insert(Countdown::Ordinary(20));
            *left = Countdown::set(egg.kind, left.ticks().saturating_sub(1));
            if left.ticks() != 0 {
                continue;
            }
            let roll = p
                .into_iter()
                .fold(w.seed() ^ self.time.rotate_left(29), |seed, n| {
                    mix(seed ^ (n as u64))
                });
            if self.spawn_batch(w, p, egg, roll) {
                self.spawner_ticks
                    .insert(p, Countdown::set(egg.kind, 200 + (roll % 600) as u16));
            }
        }
    }

    /// A full room resets the clock. A failed search retries next tick,
    /// so removing a torch or opening the chamber takes effect immediately.
    fn spawn_batch(
        &mut self,
        w: &mut World,
        p: Cell,
        egg: crate::eggs::Egg,
        mut roll: u64,
    ) -> bool {
        let kind = egg.kind;
        let [x, y, z] = p;
        let c = p.map(|n| n as f32 + 0.5);
        let mut nearby = self
            .entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && e.collision_body().is_some_and(|m| {
                        m.kind == kind
                            && m.infected == egg.infected()
                            && (m.at[0] - c[0]).abs() < 4.5 + m.radius()
                            && (m.at[2] - c[2]).abs() < 4.5 + m.radius()
                            && m.at[1] < c[1] + 4.5
                            && m.at[1] + m.height() > c[1] - 4.5
                    })
            })
            .count();
        let mut any = false;
        for _ in 0..4 {
            if nearby >= 6 || !self.may_spawn(kind) {
                return true;
            }
            roll = mix(roll.wrapping_add(1));
            let pos = [
                x + (roll % 9) as i32 - 4,
                y + ((roll >> 16) % 3) as i32 - 1,
                z + ((roll >> 32) % 9) as i32 - 4,
            ];
            let feet = [pos[0] as f32 + 0.5, pos[1] as f32, pos[2] as f32 + 0.5];
            let mob = hatch::hatchling(egg, feet, roll);
            // Cages reserve adult clearance even when rolling a small cube.
            if self.spawn_room(
                w,
                Mob {
                    young: false,
                    ..mob
                },
            ) && self.cage_conditions(w, pos, kind)
            {
                self.spawn_hatchling(w, mob, roll);
                nearby += 1;
                any = true;
            }
        }
        any
    }

    fn cage_conditions(&self, w: &mut World, p: Cell, kind: Creature) -> bool {
        use Creature::*;
        let b = at(w, p);
        if kind == Squid || kind.fish() {
            return matches!(b.launch_id(), 8 | 9);
        }
        if b.is_fluid() {
            return false;
        }
        let sky = if w.generator() == Generator::Nether {
            0
        } else {
            (self.daylight() * 15.).round() as u8
        };
        match kind {
            Pig | Cow | Chicken | Sheep | Wolf | Mooshroom | Horse => {
                let support = if kind == Mooshroom {
                    Block::Mycelium
                } else {
                    Block::Grass
                };
                w.get(p[0], p[1] - 1, p[2]) == support && w.light_at(p, sky) >= 9
            }
            Blaze | Silverfish => w.light_at(p, sky) <= 11,
            Zombie | Skeleton | Spider | CaveSpider | Creeper | Enderman => w.light_at(p, sky) == 0,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eggs::EGGS;
    const P: Cell = [-1, 116, 16];
    const NEAR: Point = [-0.5, 116.5, 26.5];

    fn room(w: &mut World, floor: Block) {
        for x in -6..=4 {
            for z in 11..=21 {
                w.set(x, 115, z, floor);
                for y in 116..=120 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
    }

    fn advance(l: &mut Life, w: &mut World, players: &[Observer], ticks: u16) {
        for _ in 0..ticks {
            l.time += 1;
            l.tick_spawners(w, players);
        }
    }

    #[test]
    fn every_kind_can_spawn_under_its_own_conditions() {
        let mut light = World::new(1);
        let mut dark = World::new(1);
        room(&mut dark, Block::Stone);
        for x in -22..=20 {
            for z in -5..=37 {
                dark.set(x, 121, z, Block::Stone);
            }
        }
        for egg in EGGS {
            let mut l = Life::default();
            let w = if egg.kind.monster() {
                &mut dark
            } else {
                room(
                    &mut light,
                    match egg.kind {
                        Creature::Mooshroom => Block::Mycelium,
                        _ => Block::Grass,
                    },
                );
                if egg.kind == Creature::Squid || egg.kind.fish() {
                    for x in -6..=4 {
                        for z in 11..=21 {
                            light.set(x, 116, z, Block::Water);
                        }
                    }
                }
                &mut light
            };
            w.set(P[0], P[1], P[2], egg.spawner);
            if egg.kind == Creature::Horse || egg.kind.fish() {
                l.spawner_ticks.insert(P, Countdown::set(egg.kind, 20));
            }
            if egg.infected() {
                l.recovery.cages.insert(P);
            }
            advance(&mut l, w, &[Observer::at(NEAR)], 48);
            assert!((1..=4).contains(&l.entities.len()), "{}", egg.name);
            for e in &l.entities {
                assert!(matches!(e.body,Body::Creature(k)|Body::Young(k) if k==egg.kind));
                assert_eq!(e.zombie_villager().is_some(), egg.infected());
                let [x, y, z] = cell(e.at);
                assert!((x - P[0]).abs() <= 4 && (y - P[1]).abs() <= 1 && (z - P[2]).abs() <= 4);
            }
        }
    }

    #[test]
    fn two_players_advance_one_clock_restored_at_the_same_tick() {
        let mut w = World::new(1);
        room(&mut w, Block::Stone);
        let mut l = Life::default();
        let mut inactive = Observer::at(NEAR);
        inactive.active = false;
        let both = [Observer::at(NEAR); 2];
        l.change(&mut w, P, Block::EmptySpawner);
        advance(&mut l, &mut w, &both, 30);
        assert!(l.entities.is_empty() && l.spawner_ticks.is_empty());
        l.change(&mut w, P, Block::PigSpawner);
        advance(&mut l, &mut w, &both, 19);
        assert_eq!(l.spawner_ticks[&P].ticks(), 1);
        advance(
            &mut l,
            &mut w,
            &[
                inactive,
                Observer::at([-0.5, 116.5, 32.5]),
                Observer::at([-0.5, 100.5, 16.5]),
            ],
            40,
        );
        assert_eq!(l.spawner_ticks[&P].ticks(), 1);
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("cages.rcvox");
        w.save(&path).unwrap();
        let mut w = World::load(&path).unwrap();
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(
            w.spawners_near(NEAR).collect::<Vec<_>>(),
            [(P, Block::PigSpawner)]
        );
        advance(&mut l, &mut w, &both, 30);
        assert!(l.entities.is_empty());
        assert_eq!(l.spawner_ticks[&P].ticks(), 0);
        room(&mut w, Block::Grass);
        w.set(P[0], P[1], P[2], Block::PigSpawner);
        for _ in 0..40 {
            advance(&mut l, &mut w, &both, 1);
            if !l.entities.is_empty() {
                break;
            }
        }
        let delay = l.spawner_ticks[&P].ticks();
        assert!((200..800).contains(&delay));
        let n = l.entities.len();
        assert!((1..=4).contains(&n));
        advance(&mut l, &mut w, &both, delay - 1);
        assert_eq!(l.entities.len(), n);
        assert_eq!(l.spawner_ticks[&P].ticks(), 1);
        l.change(&mut w, P, Block::ZombieSpawner);
        assert!(l.spawner_ticks.is_empty());
        advance(&mut l, &mut w, &both, 35);
        assert_eq!(l.entities.len(), n, "daylight inhibits zombies");
        l.change(&mut w, P, Block::Air);
        assert!(l.spawner_ticks.is_empty() && w.spawners_near(NEAR).next().is_none());
    }

    #[test]
    fn detonation_retires_the_clock_before_rebuilding_on_the_same_site() {
        let mut w = World::new(1);
        let mut l = Life::default();
        let players = [Observer::at(NEAR)];
        l.change(&mut w, P, Block::SheepSpawner);
        advance(&mut l, &mut w, &players, 19);
        assert_eq!(l.spawner_ticks[&P].ticks(), 1);
        let blast = l.machines.detonate(&mut w, P, 4, l.time);
        assert_eq!(blast.broken.get(&P), Some(&Block::SheepSpawner));
        l.apply_blast(&mut w, blast);
        assert!(w.spawners_near(NEAR).next().is_none());
        assert!(l.spawner_ticks.is_empty());
        l.change(&mut w, P, Block::EmptySpawner);
        l.change(&mut w, P, Block::CowSpawner);
        advance(&mut l, &mut w, &players, 1);
        assert_eq!(l.spawner_ticks[&P].ticks(), 19);
    }

    #[test]
    fn population_limit_counts_intersecting_bodies_and_respects_server_rules() {
        let mut w = World::new(1);
        let mut l = Life::default();
        room(&mut w, Block::Grass);
        l.change(&mut w, P, Block::PigSpawner);
        l.rules.spawn_animals = false;
        let players = [Observer::at(NEAR)];
        advance(&mut l, &mut w, &players, 50);
        assert!(l.entities.is_empty());
        l.rules.spawn_animals = true;
        for x in 0..6 {
            l.spawn_creature([x as f32 - 3., 116., 21.1], Creature::Pig);
        }
        advance(&mut l, &mut w, &players, 20);
        assert_eq!(l.entities.len(), 6);
        assert!((200..800).contains(&l.spawner_ticks[&P].ticks()));
        l.entities.clear();
        l.change(&mut w, P, Block::MagmaCubeSpawner);
        l.rules.difficulty = crate::Difficulty::Peaceful;
        advance(&mut l, &mut w, &players, 40);
        assert!(l.entities.is_empty());
        l.rules.difficulty = crate::Difficulty::Normal;
        l.rules.spawn_monsters = false;
        advance(&mut l, &mut w, &players, 40);
        assert!(l.entities.is_empty());
    }
}
