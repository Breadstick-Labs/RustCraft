//! Bounded-work regressions. Real time and GPU measurements are separate.
use super::*;

impl Basin {
    fn assert_quiet(&mut self) {
        let snapshot = serde_json::to_value(&self.life.environment).unwrap();
        for kind in ["water", "lava"] {
            assert_eq!(snapshot[kind].as_array().unwrap().len(), 0, "{kind}");
        }
        assert!(self.life.take_changes().is_empty());
    }
}

#[test]
fn settled_pools_generate_no_edits_or_new_fluid_work_for_a_minute() {
    for material in [Air, Water, Lava] {
        let mut b = Basin::new(Generator::Trials);
        for x in -17..=16 {
            for z in -17..=16 {
                if !(-16..16).contains(&x) || !(-16..16).contains(&z) {
                    b.world.set(x, 110, z, Stone);
                } else if material != Air {
                    b.edit([x, 110, z], material);
                }
            }
        }
        b.step(240);
        b.life.take_changes();
        b.assert_quiet();
        b.step(1200);
        b.assert_quiet();
        for x in -16..16 {
            for z in -16..16 {
                assert_eq!(b.world.get(x, 110, z), material);
            }
        }
    }
}

const TOP: i32 = 122;
const FOOT: i32 = 110;

fn chute(w: &mut World, [x, _, z]: [i32; 3]) {
    for dx in -1..=9 {
        w.set(x + dx, FOOT - 1, z, Stone);
        for s in [-1, 1] {
            w.set(x + dx, FOOT, z + s, Stone);
        }
    }
    for dx in [-1, 9] {
        w.set(x + dx, FOOT, z, Stone);
    }
    for y in FOOT + 1..=TOP {
        for [u, v] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            w.set(x + u, y, z + v, Stone);
        }
    }
}

fn section(w: &World, [x, _, z]: [i32; 3]) -> Vec<Block> {
    (FOOT..=TOP)
        .map(|y| [x, y, z])
        .chain((1..=8).map(|dx| [x + dx, FOOT, z]))
        .map(|p| w.loaded_block(p).unwrap())
        .collect()
}

#[test]
fn thirty_two_falls_of_each_kind_finish_like_isolated_chutes_and_drain() {
    let g = Generator::Trials;
    let isolated = [Water, Lava].map(|liquid| {
        let mut b = Basin::new(g);
        let p = [0, TOP, 0];
        chute(&mut b.world, p);
        b.edit(p, liquid);
        b.step(720);
        let line = section(&b.world, p);
        assert_eq!(
            line.iter().filter(|c| c.is_fluid()).count(),
            if liquid == Water { 20 } else { 16 }
        );
        line
    });

    let mut b = Basin::new(g);
    for x in [-4, -3, 3, 4] {
        for z in -2..=2 {
            b.world.install(ChunkPos { x, z }, Column::empty_for(g));
        }
    }
    let mut inputs = vec![];
    for i in 0..8 {
        for j in 0..8 {
            let p = [(i - 4) * 12, TOP, (j - 4) * 4];
            let k = (i + j) as usize % 2;
            chute(&mut b.world, p);
            inputs.push((p, k));
        }
    }
    for &(p, k) in &inputs {
        b.edit(p, [Water, Lava][k]);
    }
    b.step(60);
    for &([x, _, z], _) in &inputs {
        assert!(b.world.get(x, TOP - 1, z).is_fluid());
    }
    b.step(1080);
    b.life.take_changes();
    b.step(60);
    b.assert_quiet();
    for &(p, k) in &inputs {
        assert_eq!(section(&b.world, p), isolated[k], "{p:?}");
    }
    for &(p, _) in &inputs {
        b.edit(p, Air);
    }
    b.step(1140);
    b.life.take_changes();
    b.step(60);
    b.assert_quiet();
    for &(p, _) in &inputs {
        assert!(
            section(&b.world, p).iter().all(|&cell| cell == Air),
            "{p:?}"
        );
    }
}

#[test]
fn fresh_columns_share_one_budget_and_rotate_between_players() {
    let g = Generator::Trials;
    let positions = [0, 320, -320];
    let players = positions.map(|x| [x as f32 + 0.5, 111., 0.5]);
    let centers = positions.map(|x| ChunkPos::at(x, 0));

    // One player has only one fresh column. Whoever follows them can
    // spend the three remaining admissions on the same tick.
    for (tick, expected) in [(1, [1, 1, 5]), (2, [1, 5, 1]), (3, [0, 2, 5])] {
        let mut world = World::with_generator(7, g);
        for (center, count) in centers.into_iter().zip([1, 5, 5]) {
            for z in 0..count {
                world.install(ChunkPos { z, ..center }, Column::empty_for(g));
            }
        }
        Life::default().environment.tick(&mut world, tick, &players);
        let left =
            centers.map(|center| std::iter::from_fn(|| world.take_fresh_column(center, 4)).count());
        assert_eq!(left, expected, "tick {tick}");
        assert_eq!(world.loaded_count(), 11);
    }
}

#[test]
fn retries_in_distant_regions_leave_room_for_both_local_channels() {
    for (g, source, delay, _) in LIQUIDS {
        let mut b = Basin::new(g);
        let kind = if source == Water { "water" } else { "lava" };
        // Place dormant turns on both sides of each player in queue order.
        let count = 96 * (delay + 2);
        let mut state = serde_json::to_value(&b.life.environment).unwrap();
        state[kind] = serde_json::Value::Array(
            (0..count)
                .map(|i| {
                    let d = 1000 + i as i32;
                    let [x, z] = [[-d, 0], [2, -d], [2, d], [d, 0]][i as usize % 4];
                    serde_json::json!([delay, [x, 110, z]])
                })
                .collect(),
        );
        b.life.environment = serde_json::from_value(state).unwrap();
        b.world.install(ChunkPos::at(322, 5), Column::empty_for(g));
        for x in [2, 322] {
            b.world.set(x - 1, 110, 5, Stone);
            for dx in 0..=3 {
                b.world.set(x + dx, 109, 5, Stone);
                for z in [4, 6] {
                    b.world.set(x + dx, 110, z, Stone);
                }
            }
            b.pour([x, 110, 5], source);
        }
        let loaded = b.world.loaded_count();
        let players = [[2.5, 111., 5.5], [322.5, 111., 5.5]];
        for t in 1..=2 * delay {
            b.life.time = t;
            if t == delay {
                b.life = serde_json::from_slice(&serde_json::to_vec(&b.life).unwrap()).unwrap();
            }
            b.life.environment.tick(&mut b.world, t, &players);
            for x in [2, 322] {
                for dx in 1..=2 {
                    assert_eq!(
                        b.world.loaded_block([x + dx, 110, 5]).unwrap().is_fluid(),
                        t >= delay * dx as u64,
                        "{g:?} {source:?} x={x} step={dx} t={t}"
                    );
                }
            }
            if t == delay {
                let state = serde_json::to_value(&b.life.environment).unwrap();
                let turns = state[kind].as_array().unwrap();
                let parked = turns.iter().filter(|e| e[0] == delay + 100).count();
                let waiting = turns.iter().filter(|e| e[0] == delay).count();
                assert_eq!(parked + waiting, count as usize);
                assert!((48..96).contains(&parked));
                assert_eq!(b.world.loaded_count(), loaded);
            }
        }
    }
}
