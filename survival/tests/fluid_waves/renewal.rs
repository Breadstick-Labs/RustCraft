use super::*;

impl Basin {
    fn host_steps(&mut self, count: u64) {
        self.life.rules.spawn_animals = false;
        self.life.rules.spawn_monsters = false;
        for _ in 0..count {
            self.life.tick(&mut self.world, &[[0.5, 111., 0.5]]);
            self.life.take_changes();
        }
    }
}

#[test]
fn two_sources_outweigh_a_fall_only_with_support() {
    for floor in [Stone, StonePlate, Water, Air] {
        for fall in [true, false] {
            let mut b = Basin::new(Generator::Trials);
            b.channel(-1, 1);
            b.world.set(0, 109, 0, floor);
            if floor == StonePlate {
                b.world.set(0, 108, 0, Stone);
            }
            if fall {
                for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    b.world.set(x, 111, z, Stone);
                }
                b.edit([0, 111, 0], Water);
                b.step(7);
                assert_eq!(b.world.get(0, 110, 0), FallingWater);
            }
            for x in [-1, 1] {
                b.edit([x, 110, 0], Water);
            }
            b.step(4);
            b.restart();
            b.step(1);
            let center = b.world.get(0, 110, 0);
            assert_eq!(center == Water, floor != Air, "{floor:?} fall={fall}");
            if fall {
                b.edit([0, 111, 0], Air);
            }
            if floor == Air {
                assert!(center.is_water() && !center.is_water_source());
                b.step(10);
                assert_eq!(b.world.get(0, 109, 0), FallingWater);
            } else {
                assert_eq!(b.world.get(0, 109, 0), floor);
            }
            assert_eq!(
                b.scoop([0, 110, 0]).pack.items.belt[0],
                Some(Stack::one(if floor == Air { 325 } else { 326 }))
            );
        }
    }
}

#[test]
fn every_corner_of_the_two_by_two_pool_recovers_but_isolated_diagonals_cannot_feed() {
    let mut b = Basin::new(Generator::Trials);
    for x in -2..=2 {
        for z in -2..=2 {
            if !(0..2).contains(&x) || !(0..2).contains(&z) {
                b.world.set(x, 110, z, Stone);
            }
        }
    }
    b.edit([0, 110, 0], Water);
    b.edit([1, 110, 1], Water);
    let corners = [[0, 110, 1], [1, 110, 0], [0, 110, 0], [1, 110, 1]];
    for p in corners {
        b.step(5);
        assert!(
            corners
                .iter()
                .all(|&q| b.world.loaded_block(q) == Some(Water))
        );
        assert_eq!(b.scoop(p).pack.items.belt[0], Some(Stack::one(326)));
        assert_eq!(b.world.loaded_block(p), Some(Air));
    }
    b.step(5);
    assert!(
        corners
            .iter()
            .all(|&q| b.world.loaded_block(q) == Some(Water))
    );
    let mut b = Basin::new(Generator::Trials);
    for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        b.world.set(x, 110, z, Stone);
    }
    b.edit([-1, 110, -1], Water);
    b.edit([1, 110, 1], Water);
    b.step(30);
    assert_eq!(b.world.get(0, 110, 0), Air);
}

#[test]
fn the_center_can_be_collected_with_adjacent_or_opposite_feeds_but_not_one() {
    for other in [None, Some([0, 110, -1]), Some([1, 110, 0])] {
        let mut b = Basin::new(Generator::Trials);
        b.pour([-1, 110, 0], Water);
        if let Some(p) = other {
            b.pour(p, Water);
        }
        b.step(5);
        let renews = other.is_some();
        assert_eq!(
            b.world.get(0, 110, 0),
            if renews { Water } else { FlowingWater }
        );
        assert_eq!(
            b.scoop([0, 110, 0]).pack.items.belt[0],
            Some(Stack::one(if renews { 326 } else { 325 }))
        );
        assert_eq!(
            b.world.get(0, 110, 0),
            if renews { Air } else { FlowingWater }
        );
    }
}

#[test]
fn each_saved_conversion_rule_controls_only_its_liquid() {
    for (g, source, period, _) in LIQUIDS {
        for (water, lava) in [(false, false), (false, true), (true, true), (true, false)] {
            let mut b = Basin::new(g);
            b.channel(-1, 1);
            b.life.rules.water_source_conversion = water;
            b.life.rules.lava_source_conversion = lava;
            for x in [-1, 1] {
                b.edit([x, 110, 0], source);
            }
            let renew = if source == Water { water } else { lava };
            for round in 0..3 {
                b.host_steps(period - 1);
                if round == 0 {
                    b.restart();
                }
                b.host_steps(1);
                assert_eq!(
                    b.world.get(0, 110, 0) == source,
                    renew,
                    "{g:?} {source:?} {water} {lava}"
                );
                let bucket = if !renew {
                    325
                } else if source == Water {
                    326
                } else {
                    327
                };
                assert_eq!(
                    b.scoop([0, 110, 0]).pack.items.belt[0],
                    Some(Stack::one(bucket))
                );
                for x in [-1, 1] {
                    assert_eq!(b.world.get(x, 110, 0), source);
                }
            }
        }
    }
}

#[test]
fn lava_can_ignite_exposed_fuel_only_when_fire_spread_is_enabled() {
    let run = |fuel, enabled_from| {
        let mut b = Basin::new(Generator::Trials);
        b.life.rules.fire_spread = enabled_from == 1;
        for y in 110..=112 {
            for x in -1..=1 {
                for z in -1..=1 {
                    if (x, z) != (0, 0) || y == 112 {
                        b.world.set(x, y, z, Stone);
                    }
                }
            }
        }
        b.world.set(1, 111, 0, fuel);
        b.edit([0, 110, 0], Lava);
        for t in 1..=900 {
            if t == enabled_from && t > 1 {
                b.restart();
                assert!(!b.life.rules.fire_spread);
                b.life.rules.fire_spread = true;
            }
            b.host_steps(1);
            if b.world.get(0, 111, 0) == Fire {
                assert!(t >= enabled_from);
                assert_eq!(b.world.get(0, 110, 0), Lava);
                return Some(t);
            }
            assert_eq!(b.world.get(1, 111, 0), fuel);
        }
        if fuel == Stone {
            let env = serde_json::to_value(&b.life.environment).unwrap();
            assert!(env["pending"].as_array().unwrap().is_empty());
        }
        None
    };
    // Same seed, site and weather, so the controls see the successful draw too.
    assert_eq!(run(Planks, 1), Some(251));
    assert_eq!(run(Stone, 1), None);
    assert_eq!(run(Planks, 901), None);
    assert_eq!(run(Stone, 901), None);
    assert!(run(Planks, 301).is_some());
}

#[test]
fn paused_fire_keeps_a_turn_until_the_host_resumes_burning() {
    let mut b = Basin::new(Generator::Trials);
    b.life.rules.fire_spread = false;
    b.edit([0, 110, 0], Fire);
    b.host_steps(240);
    b.restart();
    b.host_steps(60);
    assert_eq!(b.world.get(0, 110, 0), Fire);
    b.life.rules.fire_spread = true;
    b.host_steps(100);
    assert_eq!(b.world.get(0, 110, 0), Air);
}
