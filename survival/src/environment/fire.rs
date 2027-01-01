//! Fire ages on its spread clock, including on nonflammable floors.
//! Soul fire has no age and never participates in these updates.
use super::*;
use rustcraft_voxel::{climate::Habitat, machines::Machines, shape};

impl Environment {
    /// The shot has already stopped at its first contact. Only candles and
    /// candle cakes can be lit by a mob when terrain damage is disabled.
    pub(crate) fn burning_impact(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        machines: &mut Machines,
        may_interact: bool,
    ) {
        let Some(block) = w.loaded_block(p) else {
            return;
        };
        if block.is_tnt() {
            if may_interact {
                machines.prime(w, p, t);
            }
        } else if (may_interact || !block.is_campfire())
            && let Some(lit) = block.ignite_fixture()
        {
            self.replace_with_wakes(w, t, p, block, lit, true);
        }
    }

    fn near_rain(&self, w: &mut World, p: Cell) -> bool {
        self.weather != Weather::Clear
            && std::iter::once(p).chain(SIDES.map(|d| add(p, d))).any(|q| {
                w.loaded_block(q).is_some()
                    && self.weather.precipitation_from(w, add(q, [0, 1, 0]))
                        == Some(Precipitation::Rain)
            })
    }

    fn spread_to_air(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        age: u8,
        difficulty: crate::Difficulty,
        burnout: bool,
    ) {
        // A spark can travel one cell sideways and up to four cells up.
        // Roll before looking at neighbors so most sparks need no world reads.
        let heat = 40 + 7 * difficulty as u64;
        let age_scale = (u64::from(age) + 30) * if burnout { 2 } else { 1 };
        let strongest = (60 + heat) / age_scale;
        let mut roll = Self::fire_roll(w, t, p) ^ (p[1] as u64).rotate_left(29);
        for dy in -1..=4 {
            if !w.contains_y(p[1] + dy) {
                continue;
            }
            let scale = 100 * dy.max(1) as u64;
            for dx in -1..=1 {
                for dz in -1..=1 {
                    if [dx, dy, dz] == [0; 3] {
                        continue;
                    }
                    roll = mix(roll.wrapping_add(1));
                    let draw = roll % scale;
                    if draw > strongest {
                        continue;
                    }
                    let q = add(p, [dx, dy, dz]);
                    if w.loaded_block(q) != Some(Block::Air) {
                        continue;
                    }
                    let fuel = ADJ
                        .into_iter()
                        .filter_map(|d| w.loaded_block(add(q, d)))
                        .map(|b| b.fire_odds().0)
                        .max()
                        .unwrap_or(0);
                    let chance = (u64::from(fuel) + heat) / age_scale;
                    if fuel == 0 || chance == 0 || draw > chance || self.near_rain(w, q) {
                        continue;
                    }
                    let extra = u8::from(mix(roll).is_multiple_of(5));
                    let next = Block::fire((age + extra).min(15)).unwrap();
                    if self.set(w, t, q, next) && w.loaded_block(q) == Some(next) {
                        self.schedule_flame(t, q, roll);
                    }
                }
            }
        }
    }

    fn schedule_flame(&mut self, t: u64, p: Cell, roll: u64) {
        // Placing a new flame wakes neighbors on the next tick. That
        // must not count as another spread tick for its source.
        self.pending.cancel(p);
        self.pending.schedule(t + 30 + roll % 10, p);
    }

    pub(super) fn burn(&mut self, w: &mut World, t: u64, p: Cell, difficulty: crate::Difficulty) {
        let Some(age) = get(w, p).fire_age() else {
            return;
        };
        let down = get(w, add(p, [0, -1, 0]));
        let r = Self::fire_roll(w, t, p);
        let nearby = ADJ.map(|d| add(p, d));
        let steady = matches!(down, Block::Netherrack | Block::MagmaBlock)
            || (down == Block::Bedrock && w.generator().is_end());
        let fuel = steady || nearby.iter().any(|&q| flammable(get(w, q)));
        if !steady {
            let unsupported = !fuel && (age > 3 || !shape::full_face(down, [0, -1, 0]));
            let spent = age == 15 && !flammable(down) && mix(r).is_multiple_of(4);
            let wet = mix(r ^ 1) % 100 < 20 + 3 * u64::from(age) && self.near_rain(w, p);
            if unsupported || spent || wet {
                self.set(w, t, p, Block::Air);
                return;
            }
        }
        // This state-only change has no effect on adjacent supports, light or
        // collision. A full placement wake would shorten the spread interval
        // to a single game tick whenever the age changes.
        if age < 15
            && mix(r ^ 2).is_multiple_of(3)
            && w.set(p[0], p[1], p[2], Block::fire(age + 1).unwrap())
        {
            self.changed.insert(p);
        }
        if !fuel {
            self.schedule_flame(t, p, r);
            return;
        }
        // In these habitats direct hits consume fuel faster but rising
        // sparks get half the usual chance. Sample at the source flame.
        use Habitat::*;
        let burnout = matches!(
            w.habitat(p[0], p[1], p[2]),
            BambooJungle
                | Jungle
                | MangroveSwamp
                | FrozenPeaks
                | SnowySlopes
                | Swamp
                | JaggedPeaks
                | MushroomFields
        );
        let penalty = if burnout { 50 } else { 0 };
        for (i, q) in nearby.into_iter().enumerate() {
            let candidate = get(w, q);
            let spark = r.rotate_left(i as u32 * 7);
            let denominator = if q[1] == p[1] { 300 } else { 250 } - penalty;
            if spark % denominator < u64::from(candidate.fire_odds().1) {
                if candidate.is_tnt() {
                    if self.set(w, t, q, Block::Air) {
                        self.ignited_tnt.push(q);
                    }
                    continue;
                }
                // Replacing straw with a flame releases the matching bed half and its drop.
                if candidate.is_straw_bed() {
                    if self.set(w, t, q, Block::Fire) && w.loaded_block(q) == Some(Block::Fire) {
                        self.schedule_flame(t, q, spark);
                    }
                    continue;
                }
                let roll = mix(spark);
                let burned_out = roll % (10 + u64::from(age)) >= 5
                    || self.weather.precipitation_from(w, add(q, [0, 1, 0]))
                        == Some(Precipitation::Rain);
                let untouched = candidate == Block::BeeNestSouth && w.edited_block(q).is_none();
                let next = if burned_out {
                    Block::Air
                } else {
                    let extra = u8::from(mix(roll).is_multiple_of(5));
                    Block::fire((age + extra).min(15)).unwrap()
                };
                if self.set(w, t, q, next) {
                    if next.is_fire() && w.loaded_block(q) == Some(next) {
                        self.schedule_flame(t, q, roll);
                    }
                    if candidate.bee_home() {
                        if untouched {
                            self.grown_nests.insert(q);
                        }
                        self.burned_homes.insert(q);
                    }
                }
            }
        }
        self.spread_to_air(w, t, p, age, difficulty, burnout);
        self.schedule_flame(t, p, r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::Life;

    const P: Cell = [8, 116, 8];
    const Q: Cell = [9, 116, 8];

    fn site(floor: Block, age: u8) -> World {
        let mut w = World::new(65);
        w.set(8, 115, 8, floor);
        w.set(8, 116, 8, Block::fire(age).unwrap());
        w
    }

    #[test]
    fn young_fire_on_stone_ages_without_a_one_tick_wake_then_goes_out() {
        let mut w = site(Block::Stone, 3);
        let mut e = Environment::default();
        let t = (1..1000)
            .find(|&t| mix(Environment::fire_roll(&w, t, P) ^ 2).is_multiple_of(3))
            .unwrap();
        e.burn(&mut w, t, P, crate::Difficulty::Normal);
        assert_eq!(get(&mut w, P).fire_age(), Some(4));
        assert_eq!(e.take_changes(), [P]);
        let mut e: Environment = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        assert_eq!(e.pending.pop(t + 29), None);
        assert_eq!(e.pending.pop(t + 39), Some(P));
        e.burn(&mut w, t + 39, P, crate::Difficulty::Normal);
        assert_eq!(get(&mut w, P), Block::Air);
    }

    #[test]
    fn unsupported_fire_expires_and_steady_sources_retain_the_last_age() {
        let mut e = Environment::default();
        let mut w = site(Block::Air, 0);
        e.burn(&mut w, 1, P, crate::Difficulty::Normal);
        assert_eq!(get(&mut w, P), Block::Air);
        for floor in [Block::Netherrack, Block::MagmaBlock] {
            w = site(floor, 15);
            for t in 1..32 {
                e.burn(&mut w, t, P, crate::Difficulty::Normal);
                assert_eq!(get(&mut w, P).fire_age(), Some(15));
            }
        }
        w = site(Block::SoulSoil, 2);
        assert!(e.set(&mut w, 1, P, Block::fire(6).unwrap()));
        e.burn(&mut w, 2, P, crate::Difficulty::Normal);
        assert_eq!(get(&mut w, P), Block::SoulFire);
    }

    #[test]
    fn flames_cling_to_and_consume_bushes_and_flowers_but_spare_pots_and_shelf_mushrooms() {
        let mut w = site(Block::Air, 0);
        let tick = (1..10000)
            .find(|&t| Environment::fire_roll(&w, t, P).is_multiple_of(300))
            .unwrap();
        let plants = [
            Block::DeadBush,
            Block::Flower,
            Block::PottedDeadBush,
            Block::PottedDandelion,
        ];
        let shelves = Block::ALL.iter().copied().filter(|b| b.launch_id() == 4304);
        for block in plants.into_iter().chain(shelves) {
            let fuel = matches!(block, Block::DeadBush | Block::Flower);
            w.set(8, 116, 8, Block::Fire);
            w.set(9, 116, 8, block);
            let faces = shape::fire_faces(|d| get(&mut w, add(P, d)));
            assert_eq!(faces != 0, fuel, "{block:?}");
            Environment::default().burn(&mut w, tick, P, crate::Difficulty::Normal);
            assert_eq!(get(&mut w, P).is_fire(), fuel, "{block:?}");
            assert_eq!(get(&mut w, Q) != block, fuel, "{block:?}");
        }
    }

    #[test]
    fn a_spark_four_cells_up_uses_the_best_adjacent_ignition_weight() {
        use crate::Difficulty::{Hard, Normal};
        // On tick 12 this upper cell draws 3 out of 400. Hay draws a
        // flame more readily than dried kelp, even though it burns slower.
        for (fuel, age, difficulty, expected) in [
            (Block::HayBlock, 0, Normal, true),
            (Block::HayBlock, 15, Normal, false),
            (Block::DriedKelpBlock, 0, Normal, false),
            (Block::DriedKelpBlock, 0, Hard, true),
            (Block::Stone, 0, Hard, false),
            (Block::WetOakSlab, 0, Hard, false),
        ] {
            let mut w = site(Block::Netherrack, age);
            let mut env = Environment::default();
            w.set(8, 121, 8, fuel);
            w.set(7, 120, 8, Block::Log);
            env.burn(&mut w, 12, P, difficulty);
            assert_eq!(
                w.get(8, 120, 8).is_fire(),
                expected,
                "{fuel:?} age {age} {difficulty:?}"
            );
            assert_eq!(w.get(8, 121, 8), fuel);
            assert_eq!(w.get(8, 122, 8), Block::Air);
            assert!(env.pending.live().scheduled[&P] >= 42);
            if expected {
                assert!(env.pending.live().scheduled[&[8, 120, 8]] >= 42);
            }
        }
    }

    #[test]
    fn a_habitat_boundary_changes_direct_burn_and_air_spread_in_opposite_directions() {
        for (x, habitat, fast_burn) in [
            (9, Habitat::MushroomFields, true),
            (10, Habitat::Plains, false),
        ] {
            let mut w = World::with_generator(79, Generator::Uplands);
            let p = [x, 116, -8];
            assert_eq!(w.habitat(x, 116, -8), habitat);
            w.set(x, 115, -8, Block::Netherrack);
            w.set(x, 116, -8, Block::Fire);
            w.set(x + 1, 116, -8, Block::HayBlock);
            w.set(x, 121, -8, Block::HayBlock);
            // Cancel the x term so both locations get the same draws. The
            // direct hit rolls 5/250 or 255/300. The spark above draws 2.
            let tick = 678 ^ ((9 ^ x as u64) << 13);
            Environment::default().burn(&mut w, tick, p, crate::Difficulty::Normal);
            assert_eq!(w.get(x + 1, 116, -8) != Block::HayBlock, fast_burn);
            assert_eq!(w.get(x, 120, -8).is_fire(), !fast_burn);
        }
    }

    #[test]
    fn a_direct_hit_only_wakes_a_flame_that_loses_its_support() {
        let other = [9, 116, 9];
        for steady in [true, false] {
            let mut w = site(Block::Netherrack, 0);
            let mut env = Environment::default();
            w.set(
                9,
                115,
                9,
                if steady {
                    Block::Netherrack
                } else {
                    Block::Air
                },
            );
            w.set(9, 116, 9, Block::Fire);
            w.set(9, 116, 8, Block::HayBlock);
            env.burn(&mut w, 0, other, crate::Difficulty::Normal);
            assert_eq!(w.get(9, 116, 8), Block::HayBlock);
            let due = env.pending.deadline(other).unwrap();
            assert!((30..=39).contains(&due));
            env.burn(&mut w, 1, P, crate::Difficulty::Normal);
            assert!(w.get(9, 116, 8).is_fire());
            assert_eq!(
                env.pending.deadline(other),
                Some(if steady { due } else { 2 })
            );
        }
    }

    #[test]
    fn neighboring_sparks_keep_independent_spread_deadlines() {
        let mut w = site(Block::Netherrack, 0);
        let mut env = Environment::default();
        w.set(10, 116, 8, Block::HayBlock);
        w.set(10, 116, 9, Block::HayBlock);
        env.burn(&mut w, 518, P, crate::Difficulty::Normal);
        let mut env: Environment =
            serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
        for cell in [P, Q, [9, 116, 9]] {
            assert!(get(&mut w, cell).is_fire(), "{cell:?}");
            let deadline = env.pending.deadline(cell).unwrap();
            assert!(
                (548..=557).contains(&deadline),
                "{cell:?} due at {deadline}"
            );
        }
    }

    #[test]
    fn rising_sparks_require_empty_space_and_avoid_rain_even_over_a_steady_flame() {
        let mut w = World::with_generator(79, Generator::Uplands);
        let origin = [0, 116, 0];
        w.set(0, 115, 0, Block::Netherrack);
        w.set(1, 120, 0, Block::HayBlock);
        for (weather, occupied, expected) in [
            (Weather::Rain, Block::Air, false),
            (Weather::Clear, Block::Glass, false),
            (Weather::Clear, Block::Air, true),
        ] {
            w.set(0, 116, 0, Block::Fire);
            w.set(0, 120, 0, occupied);
            let mut env = Environment {
                weather,
                ..Environment::default()
            };
            env.burn(&mut w, 34, origin, crate::Difficulty::Normal);
            let result = w.get(0, 120, 0);
            assert_eq!(result.is_fire(), expected);
            if !expected {
                assert_eq!(result, occupied);
            }
        }
    }

    #[test]
    fn direct_vertical_hits_roll_against_two_hundred_fifty() {
        for (index, dy) in [(4, -1), (5, 1)] {
            let mut w = site(Block::Netherrack, 0);
            for draw in [20, 19] {
                let t = (1..10000)
                    .find(|&t| {
                        Environment::fire_roll(&w, t, P).rotate_left(7 * index) % 250 == draw
                    })
                    .unwrap();
                w.set(8, 116 + dy, 8, Block::HayBlock);
                Environment::default().burn(&mut w, t, P, crate::Difficulty::Normal);
                assert_eq!(w.get(8, 116 + dy, 8) == Block::HayBlock, draw == 20);
            }
        }
    }

    #[test]
    fn rain_beside_a_covered_flame_can_quench_it_more_often_as_it_ages() {
        let mut w = World::with_generator(79, Generator::Uplands);
        let p = [0, 116, 0];
        w.set(0, 115, 0, Block::Planks);
        w.set(0, 117, 0, Block::Glass);
        for [dx, _, dz] in SIDES {
            w.set(dx, 117, dz, Block::Glass);
        }
        // Seed 79 rolls 12 out of 100 on the first tick and 55 on the
        // second. The latter is above a new flame's threshold but below
        // the threshold for a flame at age fifteen.
        for (cover, tick, flame, expected) in [
            (Block::Glass, 250001, Block::Fire, Block::Fire),
            (Block::Air, 250001, Block::Fire, Block::Air),
            (Block::Air, 250002, Block::Fire, Block::Fire),
            (Block::Air, 250002, Block::Fire15, Block::Air),
        ] {
            w.set(1, 117, 0, cover);
            w.set(0, 116, 0, flame);
            let mut env = Environment {
                weather: Weather::Rain,
                ..Environment::default()
            };
            assert_eq!(env.weather.precipitation_from(&mut w, [0, 117, 0]), None);
            assert_eq!(
                env.weather.precipitation_from(&mut w, [1, 117, 0]),
                (cover == Block::Air).then_some(Precipitation::Rain)
            );
            env.burn(&mut w, tick, p, crate::Difficulty::Normal);
            assert_eq!(get(&mut w, p), expected, "{cover:?}/{tick}/{flame:?}");
        }
    }

    #[test]
    fn old_fire_rechecks_its_floor_even_with_side_fuel() {
        let mut w = site(Block::Stone, 15);
        let mut e = Environment::default();
        let t = (1..1000)
            .find(|&t| {
                let r = Environment::fire_roll(&w, t, P);
                mix(r).is_multiple_of(4) && r.rotate_left(28) % 250 >= 20
            })
            .unwrap();
        w.set(9, 116, 8, Block::Planks);
        e.burn(&mut w, t, P, crate::Difficulty::Normal);
        assert_eq!(get(&mut w, P), Block::Air);
        w.set(8, 116, 8, Block::fire(15).unwrap());
        w.set(8, 115, 8, Block::Planks);
        e.burn(&mut w, t, P, crate::Difficulty::Normal);
        assert_eq!(get(&mut w, P).fire_age(), Some(15));
    }

    #[test]
    fn a_flame_replaces_either_tnt_state_with_one_saved_fuse() {
        for tnt in [Block::Tnt, Block::UnstableTnt] {
            let mut w = site(Block::Netherrack, 9);
            w.set(9, 116, 8, tnt);
            let mut life = Life::default();
            let t = (1..1000)
                .find(|&t| Environment::fire_roll(&w, t, P) % 300 < 100)
                .unwrap();
            life.time = t - 1;
            life.environment.pending.schedule(t, P);
            life.tick(&mut w, &[[8.5, 116., 11.5]]);
            assert_eq!(get(&mut w, Q), Block::Air);
            assert!(life.environment.ignited_tnt.is_empty());
            let life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            assert!(life.machines.primed(life.time).eq([(Q, 80)]));
        }
    }
}
