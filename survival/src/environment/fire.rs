//! Fire ages on its spread clock, including on nonflammable floors.
//! Soul fire has no age and never participates in these updates.
use super::*;
use rustcraft_voxel::shape;

impl Environment {
    fn near_rain(&self, w: &mut World, p: Cell) -> bool {
        self.weather != Weather::Clear
            && std::iter::once(p).chain(SIDES.map(|d| add(p, d))).any(|q| {
                w.loaded_block(q).is_some()
                    && self.weather.precipitation_from(w, add(q, [0, 1, 0]))
                        == Some(Precipitation::Rain)
            })
    }

    pub(super) fn burn(&mut self, w: &mut World, t: u64, p: Cell) {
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
        self.pending.schedule(t + 30 + r % 10, p);
        if !fuel {
            return;
        }
        for (i, q) in nearby.into_iter().enumerate() {
            let candidate = get(w, q);
            let spark = r.rotate_left(i as u32 * 7);
            let catches = match candidate.launch_id() {
                236 | 4098 | 4290 => spark % 300 < 30,
                237 | 4096 | 4289 => spark % 300 < 5,
                4099 => spark % 300 < 60,
                4287 => spark % 300 < 15,
                _ if candidate.stalk().is_some() => spark % 300 < 60,
                _ => spark % 12 < 2,
            };
            if catches && flammable(candidate) {
                if candidate.is_tnt() {
                    if self.set(w, t, q, Block::Air) {
                        self.ignited_tnt.push(q);
                    }
                    continue;
                }
                let roll = r.rotate_left(i as u32);
                // Within the shared spread tick use carpet's relative
                // ignition and burnout weights for flame versus ash.
                if candidate.is_straw_bed() {
                    self.set(w, t, q, Block::Fire);
                    continue;
                }
                let burned_out = if get(w, q).launch_id() == 171 {
                    const IGNITE: u64 = 60;
                    const BURN: u64 = 20;
                    roll.rotate_left(11) % (IGNITE + BURN) < BURN
                } else {
                    roll.is_multiple_of(3)
                };
                let untouched = candidate == Block::BeeNestSouth && w.edited_block(q).is_none();
                let next = if burned_out {
                    Block::Air
                } else {
                    let extra = u8::from(mix(roll).is_multiple_of(5));
                    Block::fire((age + extra).min(15)).unwrap()
                };
                if self.set(w, t, q, next) && candidate.bee_home() {
                    if untouched {
                        self.grown_nests.insert(q);
                    }
                    self.burned_homes.insert(q);
                }
            }
        }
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
        e.burn(&mut w, t, P);
        assert_eq!(get(&mut w, P).fire_age(), Some(4));
        assert_eq!(e.take_changes(), [P]);
        let mut e: Environment = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        assert_eq!(e.pending.pop(t + 29), None);
        assert_eq!(e.pending.pop(t + 39), Some(P));
        e.burn(&mut w, t + 39, P);
        assert_eq!(get(&mut w, P), Block::Air);
    }

    #[test]
    fn unsupported_fire_expires_and_steady_sources_retain_the_last_age() {
        let mut e = Environment::default();
        let mut w = site(Block::Air, 0);
        e.burn(&mut w, 1, P);
        assert_eq!(get(&mut w, P), Block::Air);
        for floor in [Block::Netherrack, Block::MagmaBlock] {
            w = site(floor, 15);
            for t in 1..32 {
                e.burn(&mut w, t, P);
                assert_eq!(get(&mut w, P).fire_age(), Some(15));
            }
        }
        w = site(Block::SoulSoil, 2);
        assert!(e.set(&mut w, 1, P, Block::fire(6).unwrap()));
        e.burn(&mut w, 2, P);
        assert_eq!(get(&mut w, P), Block::SoulFire);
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
            env.burn(&mut w, tick, p);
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
                mix(r).is_multiple_of(4) && r.rotate_left(28) % 12 >= 2
            })
            .unwrap();
        w.set(9, 116, 8, Block::Planks);
        e.burn(&mut w, t, P);
        assert_eq!(get(&mut w, P), Block::Air);
        w.set(8, 116, 8, Block::fire(15).unwrap());
        w.set(8, 115, 8, Block::Planks);
        e.burn(&mut w, t, P);
        assert_eq!(get(&mut w, P).fire_age(), Some(15));
    }

    #[test]
    fn a_flame_replaces_either_tnt_state_with_one_saved_fuse() {
        for tnt in [Block::Tnt, Block::UnstableTnt] {
            let mut w = site(Block::Netherrack, 9);
            w.set(9, 116, 8, tnt);
            let mut life = Life::default();
            let t = (1..1000)
                .find(|&t| Environment::fire_roll(&w, t, P) % 12 < 2)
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
