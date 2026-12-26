fn school_pool(top: i32) -> Game {
    let mut g = Game::new(33);
    for x in 3..=13 {
        for z in 2..=7 {
            for y in 116..=top {
                g.world.set(x, y, z, Block::Water);
            }
        }
    }
    g
}

#[test]
fn school_leader_captured_and_released_follows_its_successor() {
    use rustcraft_survival::fish::{Fish, Pattern, Size, Tropical};

    // Both players should see the same live fish and its original markings.
    fn observe(g: &Game, id: u64, fish: Fish, health: u16) -> [f32; 3] {
        let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(g.life.fish_at(e), Some(fish));
        assert_eq!(e.health, health);
        for feet in [g.player.feet, [10., 116., 11.5]] {
            let seen = g.life.visible(feet);
            let view = g.life.fish_view(feet, &seen);
            assert!(view.valid(&seen));
            let copy = seen.iter().find(|e| e.id == id).unwrap();
            assert_eq!(view.animal(copy), Some(fish));
            assert_eq!((copy.at, copy.health), (e.at, health));
        }
        e.at
    }

    let salmon = Fish::Salmon;
    let reef = |pattern, base, spots| Fish::Tropical(Tropical::new(pattern, base, spots).unwrap());
    for (first, second) in [
        (Fish::Cod, Fish::Cod),
        (salmon(Size::Large), salmon(Size::Small)),
        (salmon(Size::Small), salmon(Size::Medium)),
        (reef(Pattern::Betty, 15, 12), reef(Pattern::Kob, 1, 0)),
    ] {
        let swim = |restart| {
            let mut g = school_pool(116);
            let leader = first.bucket(2).unwrap();
            g.actor.pack.items.belt[..3].copy_from_slice(&[
                Some(leader),
                second.bucket(3),
                stack(326, 1),
            ]);
            g.player.pitch = -0.64;
            for (slot, x) in [4.5, 10.5].into_iter().enumerate() {
                g.player.feet[0] = x;
                g.press(slot, Command::Use);
                assert_eq!(g.notice(), Some(Feedback::PouredWater));
            }
            g.inventory(&[stack(325, 1), stack(325, 1), stack(326, 1)]);
            let [old, next] = g.life.entities.as_slice() else {
                panic!("expected two releases")
            };
            let (old, next) = (old.id, next.id);
            let lap = |g: &mut Game| {
                g.player.feet = [10.5, 116., 11.5];
                for t in 0..12 {
                    if restart && t == 4 {
                        g.reload();
                        g.world.get(8, 116, 6);
                    }
                    activation_pair(g, restart);
                }
                assert!(g.life.valid_fish());
            };
            let east = observe(&g, next, second, 3);
            lap(&mut g);
            let west = observe(&g, old, first, 2);
            let following = observe(&g, next, second, 3);
            // Free swimming covers at most 0.78 blocks in 12 ticks.
            assert!(following[0] < east[0] - 0.9 && following[0] > west[0]);

            g.player.feet = [west[0], 116., west[2] + 2.];
            g.press(2, Command::Use);
            assert_eq!(g.notice(), Some(Feedback::DrewWater));
            if restart {
                g.reload();
            }
            g.inventory(&[stack(325, 1), stack(325, 1), Some(leader)]);
            assert_eq!(g.life.entities.len(), 1);
            assert_eq!(g.life.entities[0].id, next);
            g.player.feet = [4.5, 116., 8.5];
            g.press(2, Command::Use);
            g.inventory(&[stack(325, 1); 3]);
            assert_eq!(g.life.entities.len(), 2);
            let returned = g.life.entities.iter().find(|e| e.id != next).unwrap().id;
            assert!(returned > next && returned != old);
            let start = observe(&g, returned, first, 2);
            lap(&mut g);
            let promoted = observe(&g, next, second, 3);
            let rejoined = observe(&g, returned, first, 2);
            assert!(rejoined[0] > start[0] + 0.9 && rejoined[0] < promoted[0]);
            [west, following, promoted, rejoined]
        };
        assert_eq!(swim(false), swim(true), "{first:?} and {second:?}");
    }
}

#[test]
fn school_requires_submerged_neighbors_inside_eight_blocks() {
    use Creature::{Cod, Pufferfish, Salmon, TropicalFish};

    for kind in [Cod, Salmon, TropicalFish, Pufferfish] {
        let swim = |older, x, y, wet: bool| {
            let mut g = school_pool(117);
            g.player.feet[2] = 11.5;
            if !wet {
                g.world.set(6, 117, 6, Block::Air);
            }
            g.life.entity([x, y, 6.5], Body::Creature(older), 3);
            g.life.entity([12.5, 116.5, 6.5], Body::Creature(kind), 3);
            let fish = g.life.entities[1].id;
            g.reload();
            g.world.get(8, 116, 6);
            g.wait(6);
            assert!(g.life.valid_fish());
            g.life.entities.iter().find(|e| e.id == fish).unwrap().at
        };
        // Keep the younger fish, its ID and the water around it identical.
        let other = if kind == Cod { Salmon } else { Cod };
        let alone = swim(other, 6.5, 117.5, true);
        assert_ne!(alone, [12.5, 116.5, 6.5]);
        assert_eq!(swim(kind, 4.5, 116.5, true), alone); // Exactly eight.
        assert_eq!(swim(kind, 4.51, 117.5, true), alone); // Outside in 3D.
        assert_eq!(swim(kind, 6.5, 117.5, false), alone); // Air over water.
        for joined in [swim(kind, 4.51, 116.5, true), swim(kind, 6.5, 117.5, true)] {
            if kind == Pufferfish {
                assert_eq!(joined, alone);
            } else {
                assert!(joined[0] < 12. && joined[0] < alone[0], "{kind:?}");
            }
        }
    }
}

#[test]
fn school_overflow_pair_regroups_when_a_place_opens() {
    use Creature::{Cod, Salmon, TropicalFish};

    for (kind, limit) in [(Salmon, 5), (Cod, 8), (TropicalFish, 8)] {
        for capture in [false, true] {
            let mut g = school_pool(116);
            // Fill one school on the west side. Its two closest eastern
            // neighbors should form a separate pair within the same pool.
            for i in 0..limit {
                let x = 4.5 + (i % 2) as f32 * 1.5;
                let z = 6.5 - (i / 2) as f32 * 1.25;
                g.life.entity([x, 116.3, z], Body::Creature(kind), 3);
            }
            let pair = [10.5, 7.5].map(|x| {
                g.life.entity([x, 116.3, 5.5], Body::Creature(kind), 3);
                g.life.entities.last().unwrap().id
            });
            let travel = |g: &mut Game| {
                let x = |g: &Game, id| g.life.entities.iter().find(|e| e.id == id).unwrap().at[0];
                let start = pair.map(|id| x(g, id));
                g.wait(6);
                [x(g, pair[0]) - start[0], x(g, pair[1]) - start[1]]
            };
            let [leader, follower] = travel(&mut g);
            assert!(leader.abs() < 0.4 && follower > 0.45);
            let [x, _, z] = g.life.entities[0].at;
            g.player.feet = [x, 116., z + 1.95];
            g.player.pitch = -0.58;
            g.actor.pack.items.belt[0] = stack(326, 1);
            if capture {
                g.press(0, Command::Use);
                assert_eq!(g.notice(), Some(Feedback::DrewWater));
            } else {
                g.wait(1);
            }
            g.reload();
            g.world.get(8, 116, 5);
            assert_eq!(g.life.entities.len(), limit + 2 - usize::from(capture));
            assert!(g.life.valid_fish());
            g.wait(8); // Allow the previous swim destination to expire.
            let [leader, follower] = travel(&mut g);
            if capture {
                // The older of the pair fills the vacancy to its west.
                assert!(leader < -0.45 && follower.abs() < 0.4, "{kind:?}");
            } else {
                assert!(leader.abs() < 0.4 && follower > 0.45, "{kind:?}");
            }
        }
    }
}

#[test]
fn school_pufferfish_relaxes_and_stings_again_after_restart() {
    use rustcraft_survival::{
        Difficulty,
        fish::{Fish, Puff},
        progress::Mode,
    };

    for (difficulty, mode, full, warning) in [
        (Difficulty::Normal, Mode::Survival, 3, 2),
        (Difficulty::Hard, Mode::Survival, 5, 3),
        (Difficulty::Peaceful, Mode::Survival, 0, 0),
        (Difficulty::Normal, Mode::Creative, 0, 0),
    ] {
        let mut g = Game::new(831);
        g.life.rules.difficulty = difficulty;
        for (x, z) in [(7, 6), (9, 6), (8, 5), (8, 7)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 116, 6, Block::Water);
        g.actor.pack.items.belt[0] = Fish::Pufferfish(Puff::Calm).bucket(3);
        g.player.feet = [8.5, 117., 6.5];
        g.player.pitch = -1.56;
        g.press(0, Command::Use);
        g.inventory(&[stack(325, 1)]);
        let puff = |g: &Game| {
            let [e] = g.life.entities.as_slice() else {
                panic!("expected one pufferfish")
            };
            assert_eq!(e.at.map(|p| p.floor() as i32), [8, 116, 6]);
            g.life.fish_at(e).unwrap()
        };
        let poison = |g: &Game| {
            g.actor
                .gear
                .effects
                .iter()
                .find(|d| d.effect == Effect::Poison)
                .map(|d| {
                    assert_eq!(d.amplifier, 0);
                    d.ticks
                })
        };

        // Close enough to inflate, but outside the reach of the spines.
        g.player.feet = [8.5, 116., 8.5];
        g.wait(42);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Full));
        assert_eq!((g.actor.vitals.health, poison(&g)), (20, None));

        // Even the Creative control encounters an already inflated fish.
        g.actor.mode = mode;
        g.reload();
        g.player.feet[2] = 6.5;
        assert_eq!(g.world.get(8, 116, 6), Block::Water);
        g.wait(1);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Full));
        assert_eq!(g.actor.vitals.health, 20 - full);
        assert_eq!(poison(&g), (full > 0).then_some(120));
        g.reload();
        g.wait(1);
        assert_eq!(g.actor.vitals.health, 20 - full);
        assert_eq!(poison(&g), (full > 0).then_some(119));
        if mode == Mode::Creative {
            continue;
        }

        g.player.feet[2] = 12.5;
        g.wait(62);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Full));
        g.reload();
        g.wait(1);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Warning));
        g.wait(39);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Warning));
        g.reload();
        g.wait(1);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Calm));
        g.wait(16); // Let any remaining poison expire before the next approach.
        assert_eq!(poison(&g), None);
        let health = g.actor.vitals.health;
        assert_eq!(health < 20 - full, full > 0);
        g.player.feet[2] = 6.5;
        g.wait(1);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Calm));
        assert_eq!((g.actor.vitals.health, poison(&g)), (health, None));
        g.reload();
        g.wait(1);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Warning));
        assert_eq!(g.actor.vitals.health, health - warning);
        assert_eq!(poison(&g), (warning > 0).then_some(60));
    }
}

#[test]
fn school_salmon_bucket_requires_room_for_its_saved_size() {
    use rustcraft_survival::fish::{Fish, Size};

    for size in Size::ALL {
        for (wall, neighbor, fits) in [
            (false, false, true),
            (true, false, size != Size::Large),
            (false, true, size == Size::Small),
        ] {
            let mut g = school_pool(116);
            // The wall leaves half a block to the east. The swimming
            // neighbor leaves room for only the smallest Salmon.
            if wall {
                g.world.set(9, 116, 6, Block::Stone);
            }
            if neighbor {
                g.life
                    .entity([8.94, 116., 6.5], Body::Creature(Creature::Pufferfish), 3);
            }
            let bucket = Fish::Salmon(size).bucket(2).unwrap();
            g.actor.pack.items.belt[0] = Some(bucket);
            g.player.pitch = -0.64;
            g.reload();
            g.press(0, Command::Use);
            g.inventory(&[if fits { stack(325, 1) } else { Some(bucket) }]);
            assert_eq!(
                g.life.entities.len(),
                usize::from(neighbor) + usize::from(fits)
            );
            let released = g
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Salmon)));
            assert_eq!(released.is_some(), fits);
            if let Some(e) = released {
                assert_eq!(g.life.fish_at(e), Some(Fish::Salmon(size)));
                assert_eq!((e.at, e.health), ([8.5, 116., 6.5], 2));
            }
        }
    }
}

#[test]
fn school_tropical_fish_arrive_as_a_matching_group_or_a_single_variant() {
    use rustcraft_survival::fish::{Fish, Pattern, Tropical};
    use rustcraft_voxel::Generator;

    // Two natural spawn turns at the same Warm Ocean reef.
    for (turn, count, pattern, base, detail) in [
        (300, 8, Pattern::Snooper, 7, 14),
        (780, 1, Pattern::Brinely, 6, 8),
    ] {
        let expected = Tropical::new(pattern, base, detail).unwrap();
        assert_eq!(expected.name().is_some(), count > 1);
        for enabled in [false, true] {
            let mut g = Game::new(79);
            g.world = World::with_generator(79, Generator::Reefs);
            g.player.feet = [120.5, 64., 8.5];
            g.life.rules.spawn_animals = enabled;
            g.life.time = turn - 1;
            let sample = |g: &mut Game| {
                g.world.get(120, 63, 8);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        g.world.get(152 + 16 * dx, 57, 8 + 16 * dz);
                    }
                }
                g.wait(1);
                let seen = g.life.visible(g.player.feet);
                let view = g.life.fish_view(g.player.feet, &seen);
                assert!(view.valid(&seen));
                let mut ids = Vec::new();
                for e in &g.life.entities {
                    if matches!(e.body, Body::Creature(Creature::TropicalFish)) {
                        assert_eq!(g.life.fish_at(e), Some(Fish::Tropical(expected)));
                        let copy = seen.iter().find(|copy| copy.id == e.id).unwrap();
                        assert_eq!(view.animal(copy), Some(Fish::Tropical(expected)));
                        ids.push(e.id);
                    }
                }
                assert_eq!(ids.len(), if enabled { count } else { 0 });
                ids.sort_unstable();
                ids
            };
            let arrived = sample(&mut g);
            g.reload();
            assert_eq!(sample(&mut g), arrived);
        }
    }
}
