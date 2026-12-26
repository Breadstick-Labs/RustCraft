use super::*;
use crate::progress::Mode;

fn displaced(l: &mut Life, bound: bool) -> u64 {
    let home = above(point(-9, 0), 6.);
    l.spawn_creature(home, Vex);
    let id = l.next_id;
    let mut b = Brain::new(
        Mob {
            id,
            ..Mob::unowned(Vex, home, false)
        },
        l.time,
    );
    if bound {
        b.bind_vex(500, 1000);
    }
    l.brains.insert(id, b);
    l.entities.last_mut().unwrap().at = above(point(9, 0), 6.);
    id
}

#[test]
fn only_summoned_vex_choose_idle_air_around_the_initial_origin() {
    let (base, mut w) = arena();
    let loaded = w.loaded_count();
    let (mut a, p) = player(50, 4);
    a.mode = Mode::Creative;
    for bound in [true, false] {
        let mut early = 0;
        let mut low = [i32::MAX; 3];
        let mut high = [i32::MIN; 3];
        for individual in 1..=96 {
            let mut l = base.clone();
            l.next_id = individual;
            let id = displaced(&mut l, bound);
            let origin = if bound { -9 } else { 9 };
            for t in 1..=64 {
                let anchor = if bound {
                    l.brains[&id].home
                } else {
                    mob(&l, id).at
                };
                let anchor = cell(anchor);
                l.tick_players(&mut w, [(&a, &p)]);
                let plan = l.brains[&id].plan;
                if plan.goal != Goal::Roam {
                    assert!(t < 64);
                    continue;
                }
                early += usize::from(t == 1);
                let site = cell(plan.destination);
                assert_eq!(w.loaded_block(site), Some(Block::Air));
                assert_eq!(site.map(|v| v as f32 + 0.5), plan.destination);
                assert_eq!(anchor[0], origin);
                for i in 0..3 {
                    low[i] = low[i].min(site[i] - anchor[i]);
                    high[i] = high[i].max(site[i] - anchor[i]);
                }
                if individual == 1 {
                    let mut saved = l.clone();
                    reload(&mut saved);
                    for _ in 0..12 {
                        l.tick_players(&mut w, [(&a, &p)]);
                        saved.tick_players(&mut w, [(&a, &p)]);
                        assert_eq!(mob(&saved, id).at, mob(&l, id).at);
                        assert_eq!(
                            saved.brains[&id].plan.destination,
                            l.brains[&id].plan.destination
                        );
                    }
                }
                break;
            }
        }
        assert_eq!(low, [-7, -5, -7]);
        assert_eq!(high, [7, 5, 7]);
        assert!((10..40).contains(&early), "{early}");
    }
    assert_eq!(loaded, w.loaded_count());
}

#[test]
fn a_blocked_or_unloaded_idle_volume_does_not_pull_helpers_into_new_terrain() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(45, 3);
    a.mode = Mode::Creative;
    for x in -16..=-2 {
        for y in Y + 1..=Y + 11 {
            for z in -7..=7 {
                w.set(x, y, z, Block::Stone);
            }
        }
    }
    let id = displaced(&mut l, true);
    let off = displaced(&mut l, true);
    l.brains.get_mut(&off).unwrap().home = point(-55, 0);
    let count = w.loaded_count();
    for _ in 1..=40 {
        l.tick_players(&mut w, [(&a, &p)]);
        for helper in [id, off] {
            assert_eq!(l.brains[&helper].plan.goal, Goal::Rest);
        }
    }
    assert_eq!(w.loaded_count(), count);
}

#[test]
fn flight_ignores_solid_and_web_drag_but_retains_a_real_target() {
    let (base, mut w) = arena();
    let (a, p) = player(82, 7);
    let mut trajectories = Vec::new();
    for b in [Block::Air, Block::Cobweb, Block::PowderSnow, Block::Bedrock] {
        let mut l = base.clone();
        l.spawn_creature(point(0, 0), Vex);
        let id = l.next_id;
        l.tick_players(&mut w, [(&a, &p)]);
        for x in 0..=4 {
            for y in Y - 1..=Y + 3 {
                w.set(x, y, 0, b);
            }
        }
        let mut trace = Vec::new();
        for _ in 0..12 {
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(
                l.brains[&id].plan.focus,
                Some(brain::Focus::Player(a.owner))
            );
            trace.push(mob(&l, id).at);
        }
        assert!(trace.first() != trace.last());
        if trajectories.is_empty() {
            trajectories = trace;
        } else {
            assert_eq!(trajectories, trace, "{b:?}");
        }
        for x in 0..=4 {
            for y in Y - 1..=Y + 3 {
                w.set(x, y, 0, if y < Y { Block::Stone } else { Block::Air });
            }
        }
    }
}

#[test]
fn vex_keep_fire_immunity_without_losing_nonthermal_damage() {
    let (base, mut w) = arena();
    let (mut a, p) = player(82, 4);
    a.mode = Mode::Creative;
    for (b, steps) in [
        (Block::SoulFire, 20),
        (Block::LavaCauldron, 20),
        (Block::Air, 20),
        (Block::PowderSnow, 220),
    ] {
        let mut l = base.clone();
        l.spawn_creature(point(0, 0), Vex);
        let id = l.next_id;
        if b == Block::Air {
            l.burning.insert(id, 500);
            reload(&mut l);
        }
        w.set(0, Y, 0, b);
        for _ in 0..steps {
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
        }
        if b == Block::PowderSnow {
            assert!(mob(&l, id).health < 14);
        } else {
            assert_eq!(mob(&l, id).health, 14, "{b:?}");
        }
        assert!(!l.burning.contains_key(&id), "{b:?}");
    }
}
