//! Analog sources that live outside the voxel registry. Inspect live slots
//! without opening a window, counting viewers or changing ownership.
use super::*;
use crate::environment::Weather;

fn fullness(slots: usize, stacks: impl Iterator<Item = Stack>) -> u8 {
    let units: usize = stacks
        .filter_map(|s| {
            let limit = usize::from(crate::item(s.id)?.limit).max(1);
            Some(usize::from(s.count) * 64 / limit)
        })
        .sum();
    if units == 0 {
        0
    } else {
        (1 + 14 * units / (64 * slots)).min(15) as u8
    }
}

fn cargo((id, meta, count): (u16, u64, u8)) -> Stack {
    Stack { id, meta, count }
}

impl Life {
    pub(super) fn refresh_sun(&mut self) {
        let weather = self.environment.weather;
        self.machines.set_sun(
            self.time,
            self.world_time(),
            weather == Weather::Rain,
            weather == Weather::Thunder,
        );
    }

    pub(super) fn refresh_sensors(&mut self, w: &mut World) {
        self.refresh_sun();
        let readings = self
            .machines
            .comparator_sources(w)
            .into_iter()
            .map(|(q, b)| {
                let level = match b.launch_id() {
                    4394..=4396 => self.logic.output(q, b),
                    4377 | 4378 => self.automation.get(&q).map_or(0, |device| {
                        let contents = device.slots.iter().flatten();
                        if device.crafter {
                            (device.disabled.count_ones() as u8) + contents.count() as u8
                        } else {
                            fullness(9, contents.copied())
                        }
                    }),
                    23 => fullness(9, self.machines.dispenser_stacks(q).map(cargo)),
                    28 => match self.fleet.detected_command(q, w, &self.machines) {
                        Some(id) => self.logic.cart_output(id),
                        None => self.fleet.cart_contents(q, w, &self.machines).map_or(
                            0,
                            |(slots, contents)| {
                                fullness(slots, contents.iter().copied().map(cargo))
                            },
                        ),
                    },
                    4290 => self.village_signal(q, b).unwrap_or(0),
                    4327 | 4328 | 4354..=4366 => {
                        if b.launch_id() == 4328 {
                            self.prepare_pot(w, q);
                        }
                        self.earthen_signal(q).unwrap_or(0)
                    }
                    // The box can be measured even when its lid is blocked.
                    4337..=4353 => self
                        .chest(q)
                        .map_or(0, |slots| fullness(27, slots.iter().flatten().copied())),
                    54 | 239 | 241 | 4250 => self.accessible_halves(w, q).map_or(0, |halves| {
                        let cells = halves.into_iter().flatten();
                        for cell in cells.clone() {
                            self.prepare_storage(w, cell);
                        }
                        fullness(
                            27 * cells.clone().count(),
                            cells.flat_map(|cell| {
                                self.environment.chests[&cell].into_iter().flatten()
                            }),
                        )
                    }),
                    61 | 62 | 4294 | 4295 => self
                        .furnaces
                        .iter()
                        .find(|(p, _)| *p == q)
                        .map_or(0, |(_, f)| {
                            fullness(3, [f.input, f.fuel, f.output].into_iter().flatten())
                        }),
                    84 => self.furnishings.records.get(&q).map_or(0, |r| r.signal()),
                    117 => self
                        .brewing
                        .iter()
                        .find(|(p, _)| *p == q)
                        .map_or(0, |(_, stand)| stand.signal()),
                    120 => u8::from(self.encounter.filled_frame(q)) * 15,
                    210 => self.hopper_signal(q).unwrap_or(0),
                    _ => 0,
                };
                (q, level)
            })
            .collect();
        self.machines.update_readings(readings);
        let frames = &self.furnishings.frames;
        self.machines
            .update_frame_readings(!frames.is_empty(), |p, normal| {
                let frame = frames.get(&p)?;
                (frame.normal.map(i32::from) == normal).then(|| frame.signal())
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detector_comparator_reads_the_overhanging_cart_across_a_seam_and_reload() {
        use rustcraft_voxel::vehicles::VehicleKind;
        for kind in [
            VehicleKind::ChestCart,
            VehicleKind::HopperCart { enabled: true },
        ] {
            for rise in [0, 1] {
                let mut w = World::new(77);
                let mut l = Life::default();
                let rail = [15, 115, 0];
                let gauge = [15, 115, 1];
                for p in [rail, gauge, [16, 115 + rise, 0]] {
                    w.set(p[0], p[1] - 1, p[2], Block::Stone);
                }
                w.set(15, 116, 0, Block::Air);
                l.change(&mut w, rail, Block::DetectorRail);
                l.change(&mut w, [16, 115 + rise, 0], Block::Rail);
                l.change(&mut w, gauge, Block::Comparator);
                l.machines.edit(&mut w, gauge, [0., 0., 1.], [0, -1, 0]);
                let id = l.fleet.launch(&mut w, kind, rail, [1., 0., 0.]).unwrap();
                assert!(l.fleet.store(id, 4, 0, 64));
                // A standing player stops the cart just across the column
                // boundary, with the rear still over the detector.
                let y = 115. + rise as f32 * 0.5;
                assert_eq!(l.fleet.views().next().unwrap().at[1], y + 0.14);
                for t in 1..=24 {
                    if t <= 3 {
                        let x = 14.7 + 0.2 * (t - 1) as f32;
                        l.fleet.push_carts([x, y, 0.5], [x + 0.2, y, 0.5]);
                    }
                    l.time = t;
                    l.fleet.cart_obstacle([16.95, 115. + rise as f32, 0.5]);
                    l.step_machines(&mut w, &[[15.5, 115., 3.5]]);
                    if t == 6 {
                        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                    }
                }
                let at = l.fleet.views().next().unwrap().at;
                assert!((16.0..16.29).contains(&at[0]), "{kind:?} {rise} {at:?}");
                assert_eq!(l.machines.signal(rail), 15);
                assert_eq!(l.machines.signal(gauge), 1, "{kind:?} {at:?}");
                // Query the saved cells without regenerating either column.
                let columns = [15, 16].map(|x| rustcraft_voxel::ChunkPos::at(x, 0));
                for pos in columns {
                    w.unload(pos);
                }
                let (_, cargo) = l.fleet.cart_contents(rail, &w, &l.machines).unwrap();
                assert_eq!(cargo[0], (4, 0, 1));
                assert!(columns.iter().all(|&pos| w.loaded(pos).is_none()));
                if rise == 1 {
                    // A removed high rail invalidates even a remembered ramp.
                    w.set(16, 116, 0, Block::Air);
                    w.unload(columns[1]);
                    assert!(l.fleet.cart_contents(rail, &w, &l.machines).is_none());
                }
                l.fleet.break_vehicle(id);
                for t in 25..=28 {
                    l.time = t;
                    l.step_machines(&mut w, &[]);
                }
                // The comparator clears before the next pressure deadline.
                assert_eq!(l.machines.signal(rail), 15);
                assert_eq!(l.machines.signal(gauge), 0);
            }
        }
    }

    #[test]
    fn comparators_read_each_shulker_even_with_a_blocked_lid() {
        for id in 4337..=4353 {
            let mut w = World::new(77);
            let mut l = Life::default();
            let rear = [15, 115, 1];
            let p = [16, 115, 1];
            w.set(15, 116, 1, Block::Stone);
            w.set(16, 114, 1, Block::Stone);
            let b = Block::from_launch_id(id).unwrap();
            l.change(&mut w, rear, b);
            assert!(!l.clear_lid(&mut w, rear, b));
            l.change(&mut w, p, Block::Comparator);
            l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
            for (i, (item, want)) in [(None, 0), (Some(Stack::one(257)), 15), (None, 0)]
                .into_iter()
                .enumerate()
            {
                l.environment.chests.insert(rear, [item; 27]);
                for t in 0..=3 {
                    l.time = i as u64 * 4 + t;
                    l.step_machines(&mut w, &[]);
                }
                assert_eq!(l.machines.signal(p), want, "{b:?}");
            }
        }
    }

    #[test]
    fn sensors_read_covered_barrels_and_each_composter_level() {
        let mut w = World::new(77);
        let mut l = Life::default();
        let rear = [15, 115, 1];
        let p = [16, 115, 1];
        w.set(15, 116, 1, Block::Stone);
        w.set(16, 114, 1, Block::Stone);
        l.change(&mut w, rear, Block::Barrel);
        l.environment
            .chests
            .insert(rear, [Some(Stack::one(257)); 27]);
        l.change(&mut w, p, Block::Comparator);
        l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        for time in 0..=2 {
            l.time = time;
            l.step_machines(&mut w, &[]);
        }
        assert_eq!(l.machines.signal(p), 15);
        for level in 0..=8 {
            l.change(&mut w, rear, Block::composter(level));
            for _ in 0..3 {
                l.time += 1;
                l.step_machines(&mut w, &[]);
            }
            assert_eq!(l.machines.signal(p), level);
        }
    }

    #[test]
    fn sensors_read_the_last_shelf_slot_and_the_fill_of_a_pot_across_a_seam() {
        for (block, item, slot, count, expected) in [
            (Block::ChiseledBookshelf, 340, Some(0), 1, 1),
            (Block::wood_shelf(4, 3, 0, false), 4, None, 129, 7),
            (Block::wood_shelf(4, 1, 0, false), 4, None, 129, 0),
            (Block::OakShelf, 4, None, 129, 0),
            (Block::ChiseledBookshelf, 340, Some(5), 1, 6),
            (Block::DecoratedPot, 4, None, 1, 1),
            (Block::DecoratedPot, 4, None, 32, 8),
            (Block::DecoratedPot, 4, None, 64, 15),
        ] {
            let mut w = World::new(77);
            let mut l = Life::default();
            let rear = [15, 115, 1];
            let p = [16, 115, 1];
            for q in [rear, p] {
                w.set(q[0], 116, q[2], Block::Air);
                w.set(q[0], 114, q[2], Block::Stone);
            }
            l.change(&mut w, rear, block);
            l.change(&mut w, p, Block::Comparator);
            l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
            for _ in 0..count {
                assert!(l.fill_earthen(&mut w, rear, Stack::one(item), slot));
            }
            for t in 0..=2 {
                l.time = t;
                l.step_machines(&mut w, &[]);
            }
            assert_eq!(l.machines.signal(p), expected, "{block:?} {count} {slot:?}");
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.time = 3;
            l.step_machines(&mut w, &[]);
            assert_eq!(l.machines.signal(p), expected);
        }
    }

    #[test]
    fn sensors_read_a_covered_and_double_chest_after_reload() {
        let mut w = World::new(77);
        let mut l = Life::default();
        let rear = [15, 115, 1];
        let second = [15, 115, 2];
        let p = [16, 115, 1];
        for q in [rear, second, p] {
            w.set(q[0], 116, q[2], Block::Air);
            w.set(q[0], 114, q[2], Block::Stone);
        }
        for q in [rear, second] {
            l.change(&mut w, q, Block::Chest);
            l.environment.chests.insert(q, [None; 27]);
        }
        l.change(&mut w, p, Block::Comparator);
        l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        l.environment
            .chests
            .insert(rear, [Some(Stack::one(257)); 27]);
        assert_eq!(
            l.machines.comparator_sources(&mut w),
            vec![(rear, Block::Chest)]
        );
        assert_eq!(
            l.accessible_halves(&mut w, rear)
                .unwrap()
                .into_iter()
                .flatten()
                .count(),
            2
        );
        l.step_machines(&mut w, &[]);
        l.time = 1;
        l.step_machines(&mut w, &[]);
        assert_eq!(l.machines.signal(p), 0);
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(
            l.machines.comparator_sources(&mut w),
            vec![(rear, Block::Chest)]
        );
        assert_eq!(l.chest(rear).unwrap()[0], Some(Stack::one(257)));
        l.time = 2;
        l.step_machines(&mut w, &[]);
        assert_eq!(l.machines.signal(p), 8);
        l.environment.chests.insert(
            second,
            [Some(Stack {
                id: 4,
                meta: 0,
                count: 64,
            }); 27],
        );
        for t in 3..=5 {
            l.time = t;
            l.step_machines(&mut w, &[]);
        }
        assert_eq!(l.machines.signal(p), 15);
        w.set(15, 116, 2, Block::Stone);
        for t in 6..=8 {
            l.time = t;
            l.step_machines(&mut w, &[]);
        }
        assert_eq!(l.machines.signal(p), 0);
        assert_eq!(l.chest(second).unwrap()[0].unwrap().count, 64);
    }

    #[test]
    fn sensors_swept_arrow_and_egg_use_impact_point_and_distinct_deadlines() {
        for (item, z, expected, ticks) in [(262, 0.5, 15, 20), (344, 0.98, 1, 8)] {
            let mut w = World::new(11);
            let mut l = Life::default();
            let p = [16, 115, 0];
            w.set(16, 115, 0, Block::Target);
            l.launch_projectile([15.25, 115.5, z], [1.5, 0., 0.], item, None);
            let player = [[13., 115., 1.]];
            l.step_machines(&mut w, &player);
            assert_eq!(l.machines.signal(p), expected);
            assert_eq!(at(&mut w, p), Block::target(expected));
            l.time = ticks - 1;
            l.step_machines(&mut w, &player);
            assert_eq!(l.machines.signal(p), expected);
            l.time = ticks;
            l.step_machines(&mut w, &player);
            assert_eq!(l.machines.signal(p), 0);
            assert_eq!(at(&mut w, p), Block::Target);
        }
    }
}
