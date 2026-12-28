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
        .filter(|egg| egg.shared_cage())
        .map(|egg| egg.meta)
        .ok_or_else(|| serde::de::Error::custom("invalid cage egg"))
}

fn fish_egg<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
    let meta = u16::deserialize(de)?;
    crate::eggs::from_meta(meta.into())
        .filter(|egg| egg.kind.aquatic_cage())
        .map(|egg| egg.meta)
        .ok_or_else(|| serde::de::Error::custom("invalid fish spawner"))
}

impl Countdown {
    pub(super) fn assigned(self) -> Option<crate::eggs::Egg> {
        let Self::Assigned { egg, .. } = self else {
            return None;
        };
        crate::eggs::from_meta(egg.into()).filter(|egg| egg.shared_cage())
    }

    pub(super) fn for_egg(egg: crate::eggs::Egg, ticks: u16) -> Self {
        if egg.shared_cage() {
            Self::Assigned {
                egg: egg.meta,
                ticks,
            }
        } else {
            Self::set(egg.kind, ticks)
        }
    }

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
            Self::Ordinary(t)
            | Self::Horse { horse: t }
            | Self::Fish { ticks: t, .. }
            | Self::Assigned { ticks: t, .. } => t,
        }
    }
}

// Match the center used for the spinning preview on every axis.
pub(super) fn in_range(p: Cell, feet: Point) -> bool {
    dist(p.map(|n| n as f32 + 0.5), feet) < 16. * 16.
}

impl Life {
    pub fn dragon_cage(&self, p: Cell, block: Block) -> bool {
        block == Block::PigSpawner
            && matches!(
                self.spawner_ticks.get(&p),
                Some(Countdown::Assigned {
                    egg: crate::eggs::DRAGON,
                    ..
                })
            )
    }

    pub fn configured_egg(&self, p: Cell, block: Block) -> Option<crate::eggs::Egg> {
        if self.dragon_cage(p, block) {
            return None;
        }
        if let Some((Block::EmptySpawner, _, _)) = block.trial_state() {
            return self.relics.custom_egg(p);
        }
        if block == Block::PigSpawner
            && let Some(egg) = self.spawner_ticks.get(&p).and_then(|c| c.assigned())
        {
            return Some(egg);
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
        // Already admitted events advance before new omens expire this tick.
        self.tick_raids(w, observers);
        // Two players watching the same cage still advance just one tick.
        // Gather before mutating the world, in stable cell order.
        let mut active = BTreeMap::new();
        for o in observers.iter().filter(|o| o.active) {
            active.extend(
                w.spawners_near(o.feet)
                    .filter(|(p, _)| in_range(*p, o.feet)),
            );
        }
        self.tick_relics(w, observers, &mut active);
        self.recruit_raiders(w, observers);
        for (p, block) in active {
            if self.dragon_cage(p, block) {
                self.tick_dragon_cage(w, p);
                continue;
            }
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
            *left = Countdown::for_egg(egg, left.ticks().saturating_sub(1));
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
                    .insert(p, Countdown::for_egg(egg, 200 + (roll % 600) as u16));
            }
        }
    }

    fn tick_dragon_cage(&mut self, w: &mut World, p: Cell) {
        if !self.rules.spawn_monsters {
            return;
        }
        let Some(Countdown::Assigned { ticks, .. }) = self.spawner_ticks.get_mut(&p) else {
            return;
        };
        *ticks = ticks.saturating_sub(1);
        if *ticks > 0 {
            return;
        }
        let [x, y, z] = p;
        let seed = p
            .into_iter()
            .fold(w.seed() ^ self.time.rotate_left(29), |s, n| {
                mix(s ^ n as u64)
            });
        // The 16-by-8 body overlaps the cage at either lower spawn height.
        // Check the entire candidate volume and the nearby group cap.
        let full = self
            .encounter
            .summons
            .iter()
            .filter(|d| in_range(p, d.position))
            .count()
            >= 6;
        if !full {
            if y + 8 > w.max_y() {
                return;
            }
            let mut placed = false;
            for i in 0..4 {
                let r = mix(seed.wrapping_add(i));
                if r % 3 != 2 {
                    continue;
                }
                let a = x + ((r >> 8) % 9) as i32 - 4;
                let b = z + ((r >> 16) % 9) as i32 - 4;
                if (y + 1..=y + 8).any(|v| {
                    (a - 8..=a + 8).any(|u| (b - 8..=b + 8).any(|j| w.get(u, v, j).is_solid()))
                }) {
                    continue;
                }
                placed = self.hatch_dragon(w, [a, y + 1, b]);
                break;
            }
            if !placed {
                return;
            }
        }
        self.spawner_ticks.insert(
            p,
            Countdown::Assigned {
                egg: crate::eggs::DRAGON,
                ticks: 200 + (seed % 600) as u16,
            },
        );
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
                            && (kind != Creature::Frog || m.young == egg.tadpole())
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
            if kind == Creature::Ocelot && roll.is_multiple_of(3) {
                continue;
            }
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
                || egg.tadpole()
                || !egg.spawner.trial_spawner() && self.cage_conditions(w, pos, kind, roll))
            {
                self.machines.vibrate(w, pos, self.time, 14, false);
                self.spawn_from_egg(w, mob, roll);
                nearby += 1;
                any = true;
            }
        }
        any
    }

    fn cage_conditions(&self, w: &mut World, p: Cell, kind: Creature, roll: u64) -> bool {
        use Creature::*;
        match kind {
            GlowSquid => return glow::dark_water(w, p),
            Guardian | ElderGuardian => return spawn::guardian_water(w, p, roll),
            Dolphin | Axolotl | Nautilus => return spawn::open_water(w, p, kind),
            ZombieNautilus => return true,
            _ => {}
        }
        let b = at(w, p);
        if kind == Squid || kind.fish() {
            return matches!(b.launch_id(), 8 | 9);
        }
        if b.is_fluid() && kind != Strider && !(kind == Drowned && matches!(b.launch_id(), 8 | 9)) {
            return false;
        }
        let sky = if w.generator().is_nether() {
            0
        } else {
            (self.daylight() * 15.).round() as u8
        };
        match kind {
            Pig | Cow | Chicken | Sheep | Wolf | Mooshroom | Horse | Donkey | Mule | Llama
            | TraderLlama | HappyGhast => {
                let support = if kind == Mooshroom {
                    Block::Mycelium
                } else {
                    Block::Grass
                };
                w.get(p[0], p[1] - 1, p[2]) == support && w.light_at(p, sky) >= 9
            }
            Armadillo | Ocelot | PolarBear | Rabbit | Goat | Cat | Parrot | Fox | Panda | Frog
            | Turtle => {
                let [x, y, z] = p;
                let floor = w.get(x, y - 1, z);
                spawn::soil(kind, floor, y, w.habitat(x, y, z))
                    && (kind == Ocelot || w.light_at(p, sky) >= 9)
            }
            Bat => {
                let [x, y, z] = p;
                let floor = w.get(x, y - 1, z);
                bat::admitted(w, p, floor, sky, mix(roll ^ 0x6117_92bc))
            }
            Piglin | Hoglin => w.get(p[0], p[1] - 1, p[2]) != Block::NetherWartBlock,
            SkeletonHorse => w.light_at(p, sky) >= 9,
            Camel => {
                matches!(w.get(p[0], p[1] - 1, p[2]), Block::Sand | Block::RedSand)
                    && w.light_at(p, sky) >= 9
            }
            Blaze | Silverfish => w.light_at(p, sky) <= 11,
            Pillager => w.light_at(p, sky) <= 8,
            Zombie | Skeleton | WitherSkeleton | Spider | CaveSpider | Creeper | Enderman
            | Husk | Stray | Bogged | Parched | Frostbite | Drowned | Vindicator | Evoker
            | Ravager | Witch | Vex | Creaking | Warden | Wither | CamelHusk | ZombieHorse => {
                w.light_at(p, sky) == 0
            }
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
                l.cage_conditions(&mut w, [4, y, 4], Creature::GlowSquid, 0),
                expected
            );
        }
        for dry in [Block::Air, Block::Stone, Block::Lava] {
            w.set(4, 29, 4, dry);
            assert!(!l.cage_conditions(&mut w, [4, 29, 4], Creature::GlowSquid, 0));
        }
        w.set(4, 29, 4, Block::Stone);
        // A level-15 lamp now reaches every corner through the water.
        // Use a weaker emitter for the partly lit control.
        w.set(6, 31, 7, Block::MagmaBlock);
        assert_eq!(w.light_at([6, 30, 7], 15), 2);
        assert_eq!(w.light_at([3, 30, 3], 15), 0);
        assert!(l.cage_conditions(&mut w, [6, 30, 7], Creature::Squid, 0));
        assert!(!l.cage_conditions(&mut w, [6, 30, 7], Creature::GlowSquid, 0));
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
    fn bat_cages_follow_the_same_darkness_draw_but_allow_a_single_block_perch() {
        let mut l = Life::default();
        l.set_world_time(18000);
        let mut w = World::new(64);
        let p = [7, 160, 7];
        w.set(7, 159, 7, Block::Tuff);
        let best = (0..256)
            .find(|&r| mix(r ^ 0x6117_92bc) & 0x301 == 0x300)
            .unwrap();
        let admit = |w: &mut World| l.cage_conditions(w, p, Creature::Bat, best);
        assert!(!admit(&mut w));
        for height in [161, 163] {
            w.set(7, height, 7, Block::Stone);
            w.set(3, 160, 7, Block::RedstoneTorch);
            assert_eq!(w.light_at(p, 2), 3);
            assert!(admit(&mut w));
            for r in 0..128 {
                let draw = mix(r ^ 0x6117_92bc);
                assert_eq!(
                    l.cage_conditions(&mut w, p, Creature::Bat, r),
                    draw & 0x301 == 0x300
                );
            }
            w.set(4, 160, 7, Block::RedstoneTorch);
            assert_eq!(w.light_at(p, 2), 4);
            assert!(!admit(&mut w));
            w.set(4, 160, 7, Block::Air);
            w.set(7, 159, 7, Block::Dirt);
            assert!(!admit(&mut w));
            w.set(7, 159, 7, Block::Tuff);
            assert!(admit(&mut w));
            w.set(7, height, 7, Block::Air);
            assert!(!admit(&mut w));
        }
    }

    #[test]
    fn land_cages_check_the_floor_and_light_at_each_attempt() {
        use Creature::*;
        let mut w = World::new(1);
        let mut l = Life::default();
        let site = [0, 116, 16];
        l.set_world_time(6000);
        for (floor, allowed) in [
            (Block::Air, &[Parrot][..]),
            (Block::Stone, &[Goat]),
            (
                Block::Grass,
                &[
                    Armadillo, Ocelot, PolarBear, Rabbit, Goat, Cat, Parrot, Fox, Panda,
                ],
            ),
            (Block::CoarseDirt, &[Armadillo, Fox]),
            (Block::Terracotta, &[Armadillo]),
            (Block::Leaves, &[Ocelot, Parrot]),
            (Block::Sand, &[Rabbit]),
            (Block::Snow, &[Rabbit, Goat, Fox]),
        ] {
            w.set(0, 115, 16, floor);
            for kind in [
                Armadillo, Ocelot, PolarBear, Rabbit, Goat, Cat, Parrot, Fox, Panda,
            ] {
                let yes = allowed.contains(&kind);
                assert_eq!(
                    l.cage_conditions(&mut w, site, kind, 0),
                    yes,
                    "{kind:?} on {floor:?}"
                );
            }
        }
        w.set(0, 115, 16, Block::Grass);
        l.set_world_time(18000);
        assert!(l.cage_conditions(&mut w, site, Ocelot, 0));
        for kind in [Armadillo, PolarBear, Rabbit, Goat, Cat, Parrot, Fox, Panda] {
            assert!(!l.cage_conditions(&mut w, site, kind, 0));
            w.set(1, 116, 16, Block::Glowstone);
            assert!(l.cage_conditions(&mut w, site, kind, 0));
            w.set(1, 116, 16, Block::Air);
        }
    }

    #[test]
    fn all_cage_previews_use_the_same_vertical_center_as_activation() {
        let mut l = Life::default();
        let viewer = Explorer::default();
        let egg = crate::eggs::from_meta(132).unwrap();
        l.recovery.cages.insert(P);
        for (y, visible) in [(132.4, true), (132.5, false), (100.4, false), (100.6, true)] {
            let feet = [-0.5, y, 16.5];
            assert_eq!(in_range(P, feet), visible);
            l.spawner_ticks.insert(P, Countdown::for_egg(egg, 20));
            let v = l.village_view(feet, 1, &[]);
            assert_eq!(v.assigned_egg(P).is_some(), visible);
            assert_eq!(v.cages.contains(&P), visible);
            l.spawner_ticks
                .insert(P, Countdown::set(Creature::Horse, 20));
            assert_eq!(
                l.horse_view(feet, &[], &viewer, []).cages.contains(&P),
                visible
            );
            l.spawner_ticks.insert(P, Countdown::set(Creature::Cod, 20));
            assert_eq!(l.fish_view(feet, &[]).cage(P).is_some(), visible);
        }
    }

    #[test]
    fn assigned_cages_validate_the_species_and_reject_ambiguous_saves() {
        for meta in [0, 90, 100, 121, 127, 128, 129, 130, 131, u16::MAX] {
            let value = serde_json::json!({"egg":meta,"ticks":1});
            assert!(
                serde_json::from_value::<Countdown>(value).is_err(),
                "{meta}"
            );
        }
        for value in [
            serde_json::json!({"egg":132,"ticks":1,"fish":121}),
            serde_json::json!({"egg":132,"ticks":-1}),
            serde_json::json!({"egg":132}),
        ] {
            assert!(serde_json::from_value::<Countdown>(value).is_err());
        }
        assert!(matches!(
            serde_json::from_str::<Countdown>("20").unwrap(),
            Countdown::Ordinary(20)
        ));
        for cage in [
            Block::TrialHuskSpawner,
            Block::TrialStraySpawner,
            Block::TrialBoggedSpawner,
            Block::TrialBreezeSpawner,
        ] {
            let profile = crate::eggs::configured(cage).unwrap();
            if let Some(entry) = crate::eggs::from_meta(profile.meta.into()) {
                assert_eq!(entry.kind, profile.kind);
            }
        }
    }

    fn shore(w: &mut World, kind: Creature) -> Option<(Cell, Point)> {
        use Creature::*;
        if !matches!(
            kind,
            Turtle | Dolphin | Nautilus | Guardian | ElderGuardian | Axolotl
        ) {
            return None;
        }
        for x in -6..=4 {
            for z in 11..=21 {
                for y in 51..=121 {
                    let b = match y {
                        53 if kind == Turtle => Block::Sand,
                        53 if kind == Axolotl => Block::Clay,
                        52..=56 if kind != Turtle => Block::Water,
                        58 if kind.monster() => Block::Stone,
                        _ => Block::Air,
                    };
                    w.set(x, y, z, b);
                }
            }
        }
        Some(([-1, 54, 16], [-0.5, 54.5, 26.5]))
    }

    #[test]
    fn aquatic_cages_check_the_column_and_guardian_sky_exposure() {
        use Creature::*;
        let l = Life::default();
        let mut w = World::new(1);
        let (p, _) = shore(&mut w, Dolphin).unwrap();
        assert!(l.cage_conditions(&mut w, p, ZombieNautilus, 0));
        for kind in [Dolphin, Nautilus] {
            assert!(l.cage_conditions(&mut w, p, kind, 0));
            for y in 53..=55 {
                w.set(-1, y, 16, Block::Air);
                assert!(!l.cage_conditions(&mut w, p, kind, 0));
                w.set(-1, y, 16, Block::Water);
            }
        }
        for kind in [Guardian, ElderGuardian] {
            let hits = (0..100)
                .filter(|&draw| l.cage_conditions(&mut w, p, kind, draw))
                .count();
            assert_eq!(hits, 5);
            w.set(-1, 60, 16, Block::Stone);
            assert!(l.cage_conditions(&mut w, p, kind, 1));
            w.set(-1, 60, 16, Block::Air);
            w.set(-1, 53, 16, Block::Air);
            assert!(!l.cage_conditions(&mut w, p, kind, 0));
            w.set(-1, 53, 16, Block::Water);
        }
        assert!(!l.cage_conditions(&mut w, p, Axolotl, 0));
        w.set(-1, 53, 16, Block::Clay);
        assert!(l.cage_conditions(&mut w, p, Axolotl, 0));
        w.set(-1, 54, 16, Block::Air);
        assert!(!l.cage_conditions(&mut w, p, Axolotl, 0));
        assert!(l.cage_conditions(&mut w, p, ZombieNautilus, 0));
    }

    #[test]
    fn assigned_cages_keep_one_clock_and_a_bounded_preview_until_replaced() {
        let mut w = World::new(1);
        for &egg in crate::eggs::all().filter(|e| e.shared_cage()) {
            let mut l = Life::default();
            let (site, observer) = shore(&mut w, egg.kind).unwrap_or((P, NEAR));
            let peers = [Observer::at(observer), Observer::at(observer)];
            let cave = egg.kind.monster() || egg.kind == Creature::Bat;
            if site == P {
                room(
                    &mut w,
                    if cave {
                        Block::Stone
                    } else if egg.kind == Creature::Camel {
                        Block::Sand
                    } else {
                        Block::Grass
                    },
                );
            }
            if cave {
                l.set_world_time(18000);
                for x in -6..=4 {
                    for z in 11..=21 {
                        w.set(x, 120, z, Block::Stone);
                    }
                }
            }
            assert!(l.change(&mut w, site, egg.spawner));
            l.spawner_ticks.insert(site, Countdown::for_egg(egg, 20));
            advance(&mut l, &mut w, &peers, 19);
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            assert_eq!(l.spawner_ticks[&site].ticks(), 1);
            assert!(l.entities.is_empty());
            let mut v = l.village_view(observer, 1, &[]);
            assert!(v.valid());
            assert_eq!(v.assigned_egg(site).unwrap().meta, egg.meta);
            assert_eq!(v, l.village_view(observer, 2, &[]));
            assert!(
                l.village_view([-0.5, observer[1], 32.5], 1, &[])
                    .assigned_cages
                    .is_empty()
            );
            v.assigned_cages.push((site, egg.meta));
            assert!(!v.valid());
            v.assigned_cages = vec![(site, 90)];
            assert!(!v.valid());
            v.assigned_cages = vec![([0, i32::MAX, 0], egg.meta)];
            assert!(!v.valid());
            advance(&mut l, &mut w, &peers, 20);
            assert!(!l.entities.is_empty(), "{}", egg.name);
            assert!(
                l.entities
                    .iter()
                    .all(|e| matches!(e.body,Body::Creature(k)|Body::Young(k) if k==egg.kind))
            );
            assert_eq!(l.configured_egg(site, egg.spawner).unwrap().kind, egg.kind);
            assert!(l.change(&mut w, site, Block::Air));
            assert!(l.village_view(observer, 1, &[]).assigned_cages.is_empty());
            assert_eq!(
                l.configured_egg(site, Block::PigSpawner).unwrap().kind,
                Creature::Pig
            );
        }
    }

    #[test]
    fn pack_cages_match_light_and_ground_independently() {
        use Creature::*;
        let mut w = World::new(1);
        let mut l = Life::default();
        l.set_world_time(6000);
        for floor in [Block::Stone, Block::Grass, Block::Sand, Block::RedSand] {
            room(&mut w, floor);
            for dark in [false, true] {
                if dark {
                    for x in -18..=16 {
                        for z in -1..=33 {
                            w.set(x, 121, z, Block::Stone);
                        }
                    }
                } else {
                    w.set(P[0], 121, P[2], Block::Air);
                }
                for kind in [
                    Donkey,
                    Mule,
                    Llama,
                    TraderLlama,
                    WanderingTrader,
                    Camel,
                    CamelHusk,
                    SkeletonHorse,
                    ZombieHorse,
                    HappyGhast,
                ] {
                    let allowed = match kind {
                        Camel => !dark && matches!(floor, Block::Sand | Block::RedSand),
                        WanderingTrader => true,
                        CamelHusk | ZombieHorse => dark,
                        SkeletonHorse => !dark,
                        _ => !dark && floor == Block::Grass,
                    };
                    assert_eq!(
                        l.cage_conditions(&mut w, P, kind, 0),
                        allowed,
                        "{kind:?} {floor:?} {dark}"
                    );
                }
            }
        }
    }

    #[test]
    fn pack_eggs_give_both_llamas_four_coats_and_persistent_traits() {
        use Creature::*;
        let w = World::new(1);
        for kind in [Llama, TraderLlama] {
            let mut l = Life::default();
            let mut coats = 0u8;
            let egg = *EGGS.iter().find(|e| e.kind == kind).unwrap();
            for roll in 0..64 {
                let mob = hatch::hatchling(&l, egg, NEAR, roll);
                l.spawn_from_egg(&w, mob, roll);
                let e = l.entities.last().unwrap();
                assert!(matches!(e.body,Body::Creature(k) if k==kind));
                assert!((15..=30).contains(&e.health));
                assert!(l.horses.contains_key(&e.id));
                coats |= 1 << (e.fleece & 15);
            }
            assert_eq!(coats, 15);
            let saved: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            assert_eq!(saved.horses.len(), 64);
            for (before, after) in l.entities.iter().zip(&saved.entities) {
                assert_eq!(
                    (before.id, before.health, before.fleece),
                    (after.id, after.health, after.fleece)
                );
                assert!(saved.horses.contains_key(&after.id));
            }
        }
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
        let mut pond = World::new(1);
        for egg in crate::eggs::all() {
            let mut l = Life::default();
            let deep = egg.kind == Creature::GlowSquid;
            let shore = shore(&mut pond, egg.kind);
            let (site, observer) = shore.unwrap_or(if deep {
                ([7, 30, 7], [7.5, 30., 11.5])
            } else {
                (P, NEAR)
            });
            let w = if shore.is_some() {
                &mut pond
            } else if deep {
                &mut cave
            } else if egg.kind.monster() || egg.kind == Creature::Bat {
                &mut dark
            } else {
                room(
                    &mut light,
                    match egg.kind {
                        Creature::Camel => Block::Sand,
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
            if egg.shared_cage() || egg.kind == Creature::Horse || egg.kind.aquatic_cage() {
                l.spawner_ticks.insert(site, Countdown::for_egg(*egg, 20));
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

    #[test]
    fn hostile_cages_check_each_light_limit_and_drowned_water() {
        use Creature::*;
        let mut l = Life::default();
        l.set_world_time(18000);
        let mut w = World::new(64);
        room(&mut w, Block::Stone);
        for x in -8..=6 {
            for z in 9..=23 {
                w.set(x, 120, z, Block::Stone);
            }
        }
        let dark = [
            Husk, Stray, Bogged, Parched, Frostbite, Drowned, Vindicator, Evoker, Ravager, Witch,
            Vex, Creaking, Warden,
        ];
        for kind in dark {
            assert!(l.cage_conditions(&mut w, P, kind, 0), "{kind:?}");
        }
        let [x, y, z] = P;
        w.set(x, y, z, Block::Water);
        assert!(l.cage_conditions(&mut w, P, Drowned, 0));
        assert!(!l.cage_conditions(&mut w, P, Husk, 0));
        w.set(x, y, z, Block::Lava);
        assert!(!l.cage_conditions(&mut w, P, Drowned, 0));
        w.set(x, y, z, Block::Air);
        for (offset, light) in [(6, 8), (5, 9)] {
            w.set(x + offset, y, z, Block::Torch);
            assert_eq!(w.light_at(P, 2), light);
            assert_eq!(l.cage_conditions(&mut w, P, Pillager, 0), light == 8);
            for kind in dark {
                assert!(!l.cage_conditions(&mut w, P, kind, 0), "{kind:?}");
            }
            for kind in [
                Breeze,
                Phantom,
                Shulker,
                CopperGolem,
                IronGolem,
                Endermite,
                Sniffer,
                SulfurCube,
                Allay,
            ] {
                assert!(l.cage_conditions(&mut w, P, kind, 0), "{kind:?}");
            }
            w.set(x + offset, y, z, Block::Air);
        }
    }

    #[test]
    fn ordinary_undead_eggs_share_equipment_draws_with_natural_arrivals() {
        use Creature::*;
        let w = World::new(64);
        for kind in [Husk, Stray, Bogged, Parched, Frostbite, Drowned] {
            let egg = *EGGS.iter().find(|e| e.kind == kind).unwrap();
            let mut young = 0;
            let mut hands = std::collections::HashSet::new();
            for seed in 0..256 {
                let mut life = Life::default();
                let mob = hatch::hatchling(&life, egg, NEAR, seed);
                life.spawn_from_egg(&w, mob, seed);
                let e = &life.entities[0];
                let (kit, baby) =
                    loadout::outfit(kind, seed, life.rules.difficulty, life.time).unwrap();
                assert_eq!(e.kit, kit, "{kind:?} {seed}");
                assert_eq!(matches!(e.body, Body::Young(_)), baby);
                young += usize::from(baby);
                hands.insert(e.weapon());
            }
            assert_eq!(young > 0, matches!(kind, Husk | Frostbite | Drowned));
            if kind == Drowned {
                assert!(hands.contains(&Weapon::Trident) && hands.contains(&Weapon::FishingRod));
            }
            if kind == Frostbite {
                assert!(hands.contains(&Weapon::IceBall));
            }
        }
    }

    #[test]
    fn nether_egg_cages_distinguish_terrain_and_light() {
        use Creature::*;
        let mut l = Life::default();
        let mut w = World::new(64);
        room(&mut w, Block::NetherWartBlock);
        for k in [Piglin, Hoglin, PiglinBrute, Zoglin, Strider] {
            assert_eq!(
                l.cage_conditions(&mut w, P, k, 0),
                !matches!(k, Piglin | Hoglin),
                "{k:?}"
            );
        }
        w.set(P[0], 115, P[2], Block::WarpedWartBlock);
        for k in [Piglin, Hoglin] {
            assert!(l.cage_conditions(&mut w, P, k, 0));
        }
        l.time = 6000;
        assert!(!l.cage_conditions(&mut w, P, WitherSkeleton, 0));
        l.time = 18000;
        assert!(!l.cage_conditions(&mut w, P, WitherSkeleton, 0));
        for x in -6..=4 {
            for z in 11..=21 {
                w.set(x, 120, z, Block::Stone);
            }
        }
        assert_eq!(w.light_at(P, 2), 0);
        assert!(l.cage_conditions(&mut w, P, WitherSkeleton, 0));
        for b in [Block::Lava, Block::Water] {
            w.set(P[0], P[1], P[2], b);
            assert!(l.cage_conditions(&mut w, P, Strider, 0));
            for k in [Piglin, PiglinBrute, Hoglin, Zoglin, WitherSkeleton] {
                assert!(!l.cage_conditions(&mut w, P, k, 0));
            }
        }
    }
}

#[cfg(test)]
mod hatch_traits {
    use super::*;
    use rustcraft_voxel::climate::Habitat::*;

    #[test]
    fn eggs_and_cages_share_adult_coats_without_a_wild_herd_age_roll() {
        use Creature::*;
        let world = World::new(0);
        let mut life = Life::default();
        for (kind, habitat, expected) in [
            (Rabbit, Plains, &[0, 2, 5][..]),
            (Rabbit, SnowyTaiga, &[1, 3]),
            (Rabbit, Desert, &[4]),
            (Cat, Plains, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
            (Goat, Plains, &[0, 1, 2]),
            (Parrot, Jungle, &[0, 1, 2, 3, 4]),
        ] {
            let mut seen = std::collections::BTreeSet::new();
            let mut screaming = false;
            for draw in 0..512 {
                life.hatch_adult(&world, [0.; 3], kind, draw, habitat);
                let e = life.entities.pop().unwrap();
                assert!(matches!(e.body,Body::Creature(k) if k == kind));
                seen.insert(e.fleece & 15);
                screaming |= kind == Goat && e.fleece & 32 != 0;
            }
            assert_eq!(seen.into_iter().collect::<Vec<_>>(), expected, "{kind:?}");
            assert_eq!(screaming, kind == Goat);
        }
        life.set_world_time(DAY + 6000);
        for draw in 0..256 {
            life.hatch_adult(&world, [0.; 3], Cat, draw, Plains);
            assert_ne!(life.entities.pop().unwrap().fleece & 15, 1);
        }
    }
}
