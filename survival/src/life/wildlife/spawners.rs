//! Player and structure cages use the same clock. Legacy unconfigured
//! cages continue to use the historical proximity scan.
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
    // Aquatic variants share the squid cage voxel. Only accept a registered aquatic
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
        .filter(|egg| egg.kind.aquatic_cage())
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
        } else if kind.aquatic_cage() {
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
        if let Some((Block::EmptySpawner, _, _)) = block.trial_state() {
            return self.relics.custom_egg(p);
        }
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
        self.tick_relics(w, observers, &mut active);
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
            let mob = hatch::hatchling(self, egg, feet, roll);
            // Reserve adult clearance for growing young. Cubes carry a
            // fixed size marker independent of the juvenile flag.
            if self.spawn_room(
                w,
                Mob {
                    young: false,
                    ..mob
                },
            ) && (egg.spawner.trial_spawner() && !at(w, pos).is_fluid()
                || !egg.spawner.trial_spawner() && self.cage_conditions(w, pos, kind))
            {
                self.machines.vibrate(w, pos, self.time, 14, false);
                self.spawn_hatchling(w, mob, roll);
                nearby += 1;
                any = true;
            }
        }
        any
    }

    fn cage_conditions(&self, w: &mut World, p: Cell, kind: Creature) -> bool {
        use Creature::*;
        if kind == GlowSquid {
            return glow::dark_water(w, p);
        }
        let b = at(w, p);
        if kind == Squid || kind.fish() {
            return matches!(b.launch_id(), 8 | 9);
        }
        if b.is_fluid() {
            return false;
        }
        let sky = if w.generator().is_nether() {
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
mod generated;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eggs::EGGS;
    const P: Cell = [-1, 116, 16];
    const NEAR: Point = [-0.5, 116.5, 26.5];

    // The index returns every loaded cage in the surrounding columns. The
    // monster room below this fixture is too deep to start its own clock.
    fn only_deep_room(w: &mut World) {
        let room = [8, -46, 14];
        assert_eq!(w.block_state(room), Block::ZombieSpawner);
        assert_eq!(
            w.spawners_near(NEAR).collect::<Vec<_>>(),
            [(room, Block::ZombieSpawner)]
        );
    }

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

    fn flooded_cave() -> World {
        let mut w = World::new(1);
        for x in -14..=29 {
            for z in -14..=29 {
                w.set(x, 32, z, Block::Stone);
            }
        }
        for x in 2..=12 {
            for z in 2..=12 {
                w.set(x, 29, z, Block::Stone);
                w.set(x, 30, z, Block::Water);
                w.set(x, 31, z, Block::Stone);
            }
        }
        w
    }

    #[test]
    fn a_lit_dry_or_high_glow_cage_retries_without_altering_ordinary_squid() {
        let mut w = flooded_cave();
        let mut l = Life::default();
        let p = [7, 30, 7];
        let near = [Observer::at([7.5, 30., 11.5]); 2];
        w.set(7, 30, 7, Block::SquidSpawner);
        l.spawner_ticks
            .insert(p, Countdown::set(Creature::GlowSquid, 20));
        for (y, expected) in [(29, true), (30, true), (31, false)] {
            w.set(4, y, 4, Block::Water);
            assert_eq!(w.light_at([4, y, 4], 15), 0);
            assert_eq!(
                l.cage_conditions(&mut w, [4, y, 4], Creature::GlowSquid),
                expected
            );
        }
        for dry in [Block::Air, Block::Stone, Block::Lava] {
            w.set(4, 29, 4, dry);
            assert!(!l.cage_conditions(&mut w, [4, 29, 4], Creature::GlowSquid));
        }
        w.set(4, 29, 4, Block::Stone);
        w.set(7, 31, 7, Block::Glowstone);
        assert!(l.cage_conditions(&mut w, [6, 30, 7], Creature::Squid));
        assert!(!l.cage_conditions(&mut w, [6, 30, 7], Creature::GlowSquid));
        // Water attenuates the center lamp before it reaches the corners.
        // Keep the partly-lit control and verify each actual spawn cell.
        let mut mixed = l.clone();
        advance(&mut mixed, &mut w, &near, 40);
        assert!((1..=4).contains(&mixed.entities.len()));
        for e in &mixed.entities {
            assert_eq!(w.light_at(cell(e.at), 15), 0);
        }
        let roof = |w: &mut World, b| {
            for x in 3..=11 {
                for z in 3..=11 {
                    w.set(x, 31, z, b);
                }
            }
        };
        roof(&mut w, Block::Glowstone);
        for x in 3..=11 {
            for z in 3..=11 {
                assert!(w.light_at([x, 30, z], 15) > 0);
            }
        }
        advance(&mut l, &mut w, &near, 40);
        assert!(l.entities.is_empty());
        assert!(matches!(
            l.spawner_ticks[&p],
            Countdown::Fish {
                fish: 125,
                ticks: 0
            }
        ));
        roof(&mut w, Block::Stone);
        advance(&mut l, &mut w, &near, 20);
        assert!((1..=4).contains(&l.entities.len()));
        assert!(l.entities.iter().all(|e| e.glow_squid()));
    }

    #[test]
    fn every_kind_can_spawn_under_its_own_conditions() {
        let mut light = World::new(1);
        let mut dark = World::new(1);
        let mut cave = flooded_cave();
        room(&mut dark, Block::Stone);
        for x in -22..=20 {
            for z in -5..=37 {
                dark.set(x, 121, z, Block::Stone);
            }
        }
        for egg in EGGS {
            let mut l = Life::default();
            let deep = egg.kind == Creature::GlowSquid;
            let site = if deep { [7, 30, 7] } else { P };
            let observer = if deep { [7.5, 30., 11.5] } else { NEAR };
            let w = if deep {
                &mut cave
            } else if egg.kind.monster() {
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
            w.set(site[0], site[1], site[2], egg.spawner);
            if egg.kind == Creature::Horse || egg.kind.aquatic_cage() {
                l.spawner_ticks.insert(site, Countdown::set(egg.kind, 20));
            }
            if egg.infected() {
                l.recovery.cages.insert(site);
            }
            advance(&mut l, w, &[Observer::at(observer)], 48);
            assert!((1..=4).contains(&l.entities.len()), "{}", egg.name);
            for e in &l.entities {
                assert!(matches!(e.body,Body::Creature(k)|Body::Young(k) if k==egg.kind));
                assert_eq!(e.zombie_villager().is_some(), egg.infected());
                let [x, y, z] = cell(e.at);
                assert!(
                    (x - site[0]).abs() <= 4
                        && (y - site[1]).abs() <= 1
                        && (z - site[2]).abs() <= 4
                );
            }
        }
    }

    #[test]
    fn two_players_advance_one_clock_restored_at_the_same_tick() {
        let mut w = World::new(1);
        only_deep_room(&mut w);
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
        assert!(l.spawner_ticks.is_empty());
        only_deep_room(&mut w);
    }

    #[test]
    fn detonation_retires_the_clock_before_rebuilding_on_the_same_site() {
        let mut w = World::new(1);
        only_deep_room(&mut w);
        let mut l = Life::default();
        let players = [Observer::at(NEAR)];
        l.change(&mut w, P, Block::SheepSpawner);
        advance(&mut l, &mut w, &players, 19);
        assert_eq!(l.spawner_ticks[&P].ticks(), 1);
        let blast = l.machines.detonate(&mut w, P, 4, l.time);
        assert_eq!(blast.broken.get(&P), Some(&Block::SheepSpawner));
        l.apply_blast(&mut w, blast);
        only_deep_room(&mut w);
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
