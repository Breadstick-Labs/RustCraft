use super::*;
use Creature::{Camel, Cow, Horse, IronGolem, Ravager, ZombieHorse};
use rustcraft_voxel::{ChunkPos, Column};

const START: Point = [0.5, 116., 0.5];
const HOLDER: Point = [0.5, 116., 10.5];

#[test]
fn ambient_walks_and_swims_stop_at_the_boundary_until_streamed() {
    use Creature::Drowned;
    for kind in [Camel, Cow, Horse, Drowned] {
        // At t20 the first ambient walk heads due east for 4.2 blocks.
        let mut w = World::with_generator(87, rustcraft_voxel::Generator::Void);
        let floor = |w: &mut World, start| {
            for x in start..start + 16 {
                for z in 0..16 {
                    w.set(x, 115, z, Block::Sand);
                    if kind == Drowned {
                        for y in 116..=119 {
                            w.set(x, y, z, Block::Water);
                        }
                    }
                }
            }
        };
        floor(&mut w, 0);
        let mut l = Life {
            time: 19,
            ..Life::default()
        };
        l.set_world_time(18000);
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.entity([14.5, 116., 8.5], Body::Creature(kind), kind.max_hp());
        // Keep all three independent weather samples in the initial column.
        let players = [[14.5, 166., 9.5]];
        for _ in 0..40 {
            l.tick(&mut w, &players);
            let e = &l.entities[0];
            assert_eq!(w.loaded_count(), 1, "{kind:?} t{} {:?}", l.time, e.at);
            assert!(e.collision_body().unwrap().loaded_footprint(&w, e.at));
        }
        assert!(l.entities[0].at[0] > 14.8, "{kind:?}");
        floor(&mut w, 16);
        for _ in 0..64 {
            l.tick(&mut w, &players);
            assert_eq!(
                w.loaded_count(),
                2,
                "{kind:?} t{} {:?}",
                l.time,
                l.entities[0].at
            );
        }
        assert!(
            l.entities[0].at[0] > 16.2,
            "{kind:?} {:?}",
            l.entities[0].at
        );
    }
}

#[test]
fn forage_near_the_boundary_requires_space_for_the_whole_body() {
    for (kind, x, block, expected) in [
        (Horse, 13, Block::Grass, Goal::Forage),
        (Horse, 15, Block::Grass, Goal::Roam),
        (Cow, 15, Block::Water, Goal::Forage),
    ] {
        let mut w = World::with_generator(87, rustcraft_voxel::Generator::Void);
        for a in 8..16 {
            for z in 4..12 {
                w.set(a, 115, z, Block::Sand);
            }
        }
        w.set(x, 115, 8, block);
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.entity([12.5, 116., 8.5], Body::Creature(kind), kind.max_hp());
        l.tick(&mut w, &[[8.5, 166., 8.5]]);
        assert_eq!(
            l.brains[&l.entities[0].id].plan.goal, expected,
            "{kind:?} {x}"
        );
        assert_eq!(w.loaded_count(), 1);
    }
}

fn arena(wall: i32) -> World {
    let mut w = World::new(25);
    for x in -1..=0 {
        for z in -1..=0 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in -12..=12 {
        for z in -5..=14 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    for x in -wall..=wall {
        for y in 116..=119 {
            w.set(x, y, 5, Block::Stone);
        }
    }
    w
}

fn lure() -> (Life, Explorer, Player) {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.rules.advance_time = false;
    life.set_world_time(18_000);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(Block::RedMushroom.launch_id()));
    let mut p = Player::new(25);
    p.feet = HOLDER;
    (life, actor, p)
}

#[test]
fn mushroom_follower_rounds_a_standing_pillar_after_reload() {
    let mut w = arena(0);
    let (mut life, actor, p) = lure();
    life.entity(START, Body::Creature(ZombieHorse), 25);
    let id = life.entities[0].id;
    for _ in 0..45 {
        life.tick_players(&mut w, [(&actor, &p)]);
    }
    assert!(!life.brains[&id].navigation.route.is_empty());
    let mut resumed: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    let mut other = arena(0);
    for _ in 45..240 {
        life.tick_players(&mut w, [(&actor, &p)]);
        resumed.tick_players(&mut other, [(&actor, &p)]);
        let e = &life.entities[0];
        assert_eq!(e.at, resumed.entities[0].at);
        assert!(fits(&mut w, e.collision_body().unwrap(), e.at));
    }
    let pos = life.entities[0].at;
    assert!(horizontal(pos, HOLDER) <= 1.6, "stopped at {pos:?}");
}

#[test]
fn detours_start_clear_of_the_pillar_for_each_body_width() {
    let mut w = arena(0);
    for kind in [ZombieHorse, Horse, IronGolem, Camel, Ravager, Cow] {
        let mut me = Mob::unowned(kind, START, false);
        me.at[2] = 5. - me.radius() - 0.01;
        let route = detour(&mut w, me, HOLDER, false);
        assert!(!route.is_empty(), "{kind:?}");
        assert!(route.len() <= 48);
        let mut body = me;
        for &next in route.iter().rev() {
            assert!(body.clear_slide(&mut w, next, true), "{kind:?} to {next:?}");
            body.at = next;
        }
        assert!(horizontal(body.at, HOLDER) < 0.75);
    }
}

#[test]
fn reachable_centers_still_line_up_turns() {
    let mut w = arena(0);
    for (kind, z) in [(Cow, 4.2), (Horse, 3.8)] {
        let me = Mob::unowned(kind, [0.25, 116., z], false);
        let route = detour(&mut w, me, HOLDER, false);
        assert_eq!(route.last(), Some(&[0.5, 116., z.floor() + 0.5]));
    }
}

#[test]
fn a_sealed_wall_defers_excess_searches_and_does_not_move_the_herd() {
    let mut w = arena(12);
    let (mut life, actor, p) = lure();
    let at = [0.5, 116., 4.24];
    for _ in 0..=DETOURS_PER_TICK {
        life.entity(at, Body::Creature(ZombieHorse), 25);
    }
    for extra in [0, 1] {
        life.tick_players(&mut w, [(&actor, &p)]);
        let searched = life
            .brains
            .values()
            .filter(|b| b.navigation.retry_at > 0)
            .count();
        assert_eq!(searched, usize::from(DETOURS_PER_TICK) + extra);
        assert!(life.entities.iter().all(|e| e.at == at));
        assert!(life.brains.values().all(|b| b.navigation.route.is_empty()));
    }
}

#[test]
fn detour_search_does_not_generate_columns_beyond_the_floor() {
    let mut w = arena(0);
    w.set(0, 116, 15, Block::Fence);
    let loaded = w.loaded_count();
    for kind in [Horse, Cow] {
        let me = Mob::unowned(kind, [0.5, 116., 14.2], false);
        let route = detour(&mut w, me, [0.5, 116., 22.5], false);
        assert!(route.is_empty());
        let back = detour(&mut w, me, HOLDER, false);
        assert!(!back.is_empty());
        assert!(back.iter().all(|&p| me.loaded_footprint(&w, p)));
        assert_eq!(w.loaded_count(), loaded);
    }
}

#[test]
fn an_idle_frog_commits_to_a_clear_jump_and_resumes_the_arc_on_reload() {
    let (mut l, _, _) = lure();
    let mut w = arena(0);
    l.entity(START, Body::Creature(Creature::Frog), 10);
    let id = l.entities[0].id;
    let airborne = (0..180).any(|_| {
        l.tick(&mut w, &[HOLDER]);
        l.brains[&id].navigation.leap.is_some()
    });
    assert!(airborne);
    let end = l.brains[&id].navigation.leap.unwrap().end;
    let mut resumed: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let mut other = arena(0);
    let mut peak = 0.0f32;
    for _ in 0..20 {
        l.tick(&mut w, &[HOLDER]);
        resumed.tick(&mut other, &[HOLDER]);
        let at = l.entities[0].at;
        assert_eq!(at, resumed.entities[0].at);
        peak = peak.max(at[1]);
        if l.brains[&id].navigation.leap.is_none() {
            break;
        }
    }
    assert!(peak > START[1] + 1.);
    assert_eq!(l.entities[0].at, end);
    assert!(l.brains[&id].navigation.jump_at > l.time);
}

#[test]
fn frog_jumps_prefer_lily_and_dripleaf_when_the_arc_is_clear() {
    let me = Mob::unowned(Creature::Frog, START, false);
    for (leaf, height) in [(Block::LilyPad, 1.), (Block::BigDripleafEast, 15.)] {
        let mut w = arena(0);
        w.set(3, 115, 0, Block::Water);
        w.set(3, 116, 0, leaf);
        let end = [3.5, 116. + height / 16., 0.5];
        let leap = frog::choose(&mut w, me, 0).unwrap();
        assert_eq!(leap.end, end);
        // A new overhang blocks the original arc and permits a dry fallback.
        w.set(3, 117, 0, Block::Stone);
        assert!((1..=Leap::STEPS).any(|i| !leap.clear(&mut w, me, i)));
        assert_ne!(frog::choose(&mut w, me, 0).unwrap().end, end);
        w.set(0, 117, 0, Block::Stone);
        assert!(frog::choose(&mut w, me, 0).is_none());
    }
}

#[test]
fn frog_jumps_do_not_choose_open_water_or_generate_columns() {
    let mut w = World::new(25);
    w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
    let me = Mob::unowned(Creature::Frog, [2.5, 116., 2.5], false);
    for x in 0..7 {
        for z in 0..7 {
            w.set(x, 115, z, Block::Stone);
            w.set(x, 116, z, Block::Water);
        }
    }
    w.set(2, 116, 2, Block::Air);
    let loaded = w.loaded_count();
    assert!(frog::choose(&mut w, me, 0).is_none());
    w.set(5, 116, 5, Block::Air);
    assert_eq!(frog::choose(&mut w, me, 0).unwrap().end, [5.5, 116., 5.5]);
    assert_eq!(w.loaded_count(), loaded);
}
