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
