use super::*;
use Creature::*;

#[test]
fn spawned_neighbors_choose_independent_routes_and_replay_exactly_after_reload() {
    // A save stores edits over the generated terrain, so exercise the
    // same generated ground on both sides of the reload.
    let (mut life, mut w) = arena_on(World::new(7));
    let a = add(&mut life, Cow, 0, 0);
    let b = add(&mut life, Cow, 3, 2);
    let actor = point(12, 2);
    ticks(&mut life, &mut w, actor, 35);
    let first = mob(&life, a).at;
    let second = mob(&life, b).at;
    assert!(dist(first, point(0, 0)) > 1.);
    assert!(dist(second, point(3, 2)) > 1.);
    assert!((first[0] - second[0] + 3.).abs() > 0.1);
    let mut restored: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    // Nearby plants tick only in loaded columns. Resume the same terrain
    // and active area so the comparison also checks growth under the arena.
    let mut snapshot = Vec::new();
    w.snapshot().write_to(&mut snapshot).unwrap();
    let mut other_world = World::from_bytes(&snapshot).unwrap();
    for pos in w.loaded_positions() {
        other_world.column(pos);
    }
    ticks(&mut life, &mut w, actor, 300);
    ticks(&mut restored, &mut other_world, actor, 300);
    assert_eq!(
        serde_json::to_vec(&life).unwrap(),
        serde_json::to_vec(&restored).unwrap()
    );
}

#[test]
fn legacy_world_builds_brains_lazily_and_remembers_no_discarded_mobs() {
    // Under seed 7 the first active window misses every search at
    // ticks 21–40, but a window starting on tick 47 acquires immediately.
    for (start, sees_player) in [(0, false), (26, true)] {
        let (mut life, mut w) = arena();
        life.time = start;
        let id = add(&mut life, Zombie, 0, 0);
        let mut data = serde_json::to_value(&life).unwrap();
        data.as_object_mut().unwrap().remove("brains");
        let mut legacy: Life = serde_json::from_value(data).unwrap();
        ticks(&mut legacy, &mut w, point(100, 0), 20);
        assert_eq!(mob(&legacy, id).at, point(0, 0));
        assert!(legacy.brains.is_empty());
        ticks(&mut legacy, &mut w, point(8, 0), 20);
        assert_eq!(
            legacy.brains[&id].plan.focus,
            sees_player.then_some(brain::Focus::Player(0))
        );
        if sees_player {
            assert!(mob(&legacy, id).at[0] > 1.);
        } else {
            assert_eq!(mob(&legacy, id).at, point(0, 0));
        }
        legacy.rules.difficulty = Difficulty::Peaceful;
        ticks(&mut legacy, &mut w, point(8, 0), 20);
        assert!(legacy.entities.is_empty() && legacy.brains.is_empty());
    }
}

#[test]
fn a_new_obstacle_diverts_a_pursuer_and_a_climber_goes_over_it() {
    for kind in [Zombie, Spider, CaveSpider] {
        let (mut life, mut w) = arena();
        let id = add(&mut life, kind, 0, 0);
        let target = point(6, 0);
        ticks(&mut life, &mut w, target, 5);
        for y in Y..Y + 2 {
            w.set(2, y, 0, Block::Stone);
        }
        let mut highest = 0.;
        let mut sidestep = 0.;
        for _ in 0..120 {
            life.tick(&mut w, &[target]);
            let at = mob(&life, id).at;
            highest = f32::max(highest, at[1] - Y as f32);
            sidestep = f32::max(sidestep, (at[2] - 0.5).abs());
            assert_ne!(w.get(cell(at)[0], cell(at)[1], cell(at)[2]), Block::Stone);
        }
        let end = mob(&life, id).at;
        assert!(
            end[0] > 4.,
            "{kind:?} stuck at {end:?}, peak {highest}, sidestep {sidestep}"
        );
        if kind == Zombie {
            assert!(sidestep > 0.7 && highest < 0.01);
        } else {
            assert!(highest >= 2.);
        }
    }
}

#[test]
fn a_solid_step_is_climbable_but_a_fence_lava_or_a_cliff_is_not() {
    for hazard in [Block::Stone, Block::Fence, Block::Lava, Block::Air] {
        let (mut life, mut w) = arena();
        let id = add(&mut life, Zombie, 0, 0);
        for z in -10..=10 {
            let y = if hazard == Block::Air { Y - 1 } else { Y };
            w.set(2, y, z, hazard);
        }
        ticks(&mut life, &mut w, point(5, 0), 75);
        let x = mob(&life, id).at[0];
        if hazard == Block::Stone {
            assert!(x > 4.);
        } else if hazard == Block::Fence {
            // The connected fence occupies the middle four sixteenths of its cell.
            assert!(x + 0.29 <= 2.375, "crossed fence at {x}");
        } else {
            assert!(x < 2., "walked into {hazard:?} at {x}");
        }
    }
}

/// Measure the real world step without rendering. Timings are informational,
/// since the build profile and available CPU vary across machines.
#[test]
fn crowd_tick_cost() {
    use std::time::Instant;
    for (count, blocked) in [(24, false), (256, false), (512, false), (256, true)] {
        let (mut life, mut w) = arena();
        let species = [Sheep, Cow, Pig, Chicken];
        for i in 0..count {
            if blocked {
                add(&mut life, Zombie, -1, (i % 12) as i32 - 6);
                continue;
            }
            add(
                &mut life,
                species[i % 4],
                (i % 32) as i32 - 16,
                (i / 32) as i32 - 8,
            );
        }
        if blocked {
            life.tick(&mut w, &[point(2, 0)]);
            for z in -10..=10 {
                for y in Y..Y + 3 {
                    w.set(0, y, z, Block::Stone);
                }
            }
        }
        let mut samples = Vec::new();
        for _ in 0..500 {
            let start = Instant::now();
            life.tick(&mut w, &[point(2, 0)]);
            samples.push(start.elapsed().as_micros());
        }
        samples.sort_unstable();
        assert_eq!(life.brains.len(), count);
        assert!(
            life.entities
                .iter()
                .all(|e| e.at.iter().all(|v| v.is_finite()))
        );
        if blocked {
            assert!(life.entities.iter().all(|e| e.at[0] < 0.));
        }
        println!(
            "{count} mobs, wall={blocked} (µs/tick) median {} p95 {} p99 {} max {}",
            samples[250], samples[475], samples[495], samples[499]
        );
    }
}

#[test]
fn naturally_spawned_creatures_travel_on_generated_terrain_in_all_three_dimensions() {
    use std::collections::{BTreeMap, HashSet};
    for (dimension, seed) in [
        (Generator::Launch, 64),
        (Generator::Nether, 23),  // Fortress approach.
        (Generator::Nether, 136), // Open valley, enough space for a full-sized Ghast.
        (Generator::End, 64),
    ] {
        let mut w = World::with_generator(seed, dimension);
        let mut life = Life::default();
        let mut player = Player::in_world(&w);
        if dimension == Generator::End {
            // Cross the gap from the arrival platform to the main island.
            player.relocate([0.5, 71., 0.5]);
        }
        let q = rustcraft_voxel::ChunkPos::at(
            player.feet[0].floor() as i32,
            player.feet[2].floor() as i32,
        );
        for dx in -4..=4 {
            for dz in -4..=4 {
                w.column(rustcraft_voxel::ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                });
            }
        }
        let actor = Explorer::default();
        let mut first = BTreeMap::new();
        let mut moved = HashSet::new();
        for tick in 0..1800 {
            if tick == 850 {
                life.set_world_time(15_000);
            }
            life.tick_players(&mut w, [(&actor, &player)]);
            for e in &life.entities {
                if let Body::Creature(kind) = e.body {
                    let start = first.entry(e.id).or_insert(e.at);
                    if (start[0] - e.at[0]).hypot(start[2] - e.at[2]) > 1. {
                        moved.insert(kind);
                    }
                }
            }
        }
        println!("{dimension:?} seed {seed} moving species {moved:?}");
        match dimension {
            Generator::Launch => assert!(
                moved.iter().any(|kind| !kind.monster()) && moved.iter().any(|kind| kind.monster())
            ),
            Generator::Nether if seed == 136 => assert!(moved.contains(&Ghast)),
            Generator::Nether => assert!(
                moved.contains(&Blaze) && moved.contains(&Pigman) && moved.contains(&MagmaCube)
            ),
            Generator::End => assert!(moved.contains(&Enderman) && life.encounter.dragon.is_some()),
            _ => unreachable!(),
        }
    }
}

#[test]
fn each_pack_member_approaches_from_its_own_side_regardless_of_update_order() {
    let (mut life, mut w) = arena();
    let ids = [
        add(&mut life, Silverfish, 0, 0),
        add(&mut life, Silverfish, 0, 0),
    ];
    let mut reversed = life.clone();
    reversed.entities.reverse();
    let (_, mut other) = arena();
    let target = point(5, 0);
    ticks(&mut life, &mut w, target, 65);
    ticks(&mut reversed, &mut other, target, 65);
    for id in ids {
        assert_eq!(mob(&life, id).at, mob(&reversed, id).at);
        assert!(dist(mob(&life, id).at, target) < 2.3);
    }
    assert!(dist(mob(&life, ids[0]).at, mob(&life, ids[1]).at) > 0.1);
}

#[test]
fn detour_budget_is_shared_by_a_crowd_waiting_at_the_same_wall() {
    let (mut life, mut w) = arena();
    for _ in 0..48 {
        add(&mut life, Zombie, 0, 0);
    }
    let target = point(6, 0);
    // The wall must interrupt all 48 routes, including those whose
    // autonomous search would otherwise start after it is already up.
    life.alarm(life.entities[0].id, 0, target);
    ticks(&mut life, &mut w, target, 5);
    assert!(
        life.entities
            .iter()
            .all(|e| life.brains[&e.id].plan.focus == Some(brain::Focus::Player(0)))
    );
    for y in Y..Y + 2 {
        w.set(2, y, 0, Block::Stone);
    }
    ticks(&mut life, &mut w, target, 125);
    assert_eq!(life.entities.len(), 48);
    assert!(
        life.entities.iter().all(|e| e.at[0] > 4.),
        "some mobs never got a route"
    );
}

#[test]
fn followers_and_hunters_can_take_a_longer_detour_around_cover() {
    for kind in [Zombie, Pig] {
        let (mut life, mut w) = arena();
        let id = add(&mut life, kind, 0, 0);
        let (mut a, p) = player(1, 4);
        a.pack.items.belt[0] = Some(Stack::one(585));
        life.tick_players(&mut w, [(&a, &p)]);
        for z in -5..=3 {
            for y in Y..Y + 2 {
                w.set(1, y, z, Block::Stone);
            }
        }
        for _ in 0..170 {
            life.tick_players(&mut w, [(&a, &p)]);
        }
        let pos = mob(&life, id).at;
        let range = if kind == Zombie { 1.34 } else { 2.5 };
        assert!(
            dist(pos, p.feet) < range * range,
            "{kind:?} stopped at {pos:?}"
        );
    }
}

#[test]
fn hungry_pig_waits_at_a_sealed_wall_then_finds_a_side_opening() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Pig, 0, 0);
    let (mut a, p) = player(1, 5);
    a.pack.items.belt[0] = Some(Stack::one(585));
    for z in -10..=10 {
        for y in Y..Y + 2 {
            w.set(1, y, z, Block::Stone);
        }
    }
    for _ in 0..100 {
        life.tick_players(&mut w, [(&a, &p)]);
        assert!(mob(&life, id).at[0] < 1.);
    }
    for y in Y..Y + 2 {
        w.set(1, y, -4, Block::Air);
    }
    for _ in 0..170 {
        life.tick_players(&mut w, [(&a, &p)]);
    }
    let pos = mob(&life, id).at;
    assert!(dist(pos, p.feet) < 6.25, "pig stopped at {pos:?}");
}
