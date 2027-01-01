use super::*;
use Body::{Creature as Adult, Young};
use Creature::*;

pub(super) fn moved(w: &mut World, body: Body, from: Point, to: Point, terminal: bool) -> bool {
    let mut life = Life::default();
    life.entity(from, body, 10);
    let e = &mut life.entities[0];
    e.displace(w, to, terminal);
    assert!(e.at == from || e.at == to);
    e.at == to
}

#[test]
fn displacement_checks_width_and_full_path_in_both_directions() {
    let (_, mut w) = arena();
    let a = point(0, 0);
    let b = point(2, 0);
    for wall in [Block::Air, Block::Stone, Block::Fence] {
        w.set(1, Y, 0, wall);
        for body in [
            Young(Slime),
            Adult(Chicken),
            Adult(Cow),
            Adult(Spider),
            Adult(Slime),
            Adult(Enderman),
        ] {
            for (from, to) in [(a, b), (b, a)] {
                assert_eq!(moved(&mut w, body, from, to, false), wall == Block::Air);
            }
        }
    }
    w.set(1, Y, 0, Block::Air);
    w.set(2, Y, 0, Block::Stone);
    let edge = [1.7, Y as f32, 0.5];
    for (body, clear) in [
        (Adult(Ghast), false),
        (Adult(Spider), false),
        (Adult(Cow), false),
        (Young(Slime), true),
    ] {
        assert_eq!(moved(&mut w, body, a, edge, false), clear, "{body:?}");
    }
    for (x, clear) in [(1.54, true), (1.56, false)] {
        assert_eq!(
            moved(&mut w, Adult(Cow), a, [x, Y as f32, 0.5], false),
            clear
        );
    }
}

#[test]
fn shelter_height_and_tall_fences_apply_even_when_the_foot_cell_is_empty() {
    let (_, mut w) = arena();
    for (body, clearance) in [
        (Young(Slime), 1),
        (Adult(Spider), 1),
        (Adult(Cow), 2),
        (Adult(Ghast), 4),
        (Adult(Enderman), 3),
    ] {
        for height in [1, 2, 3, 4] {
            w.set(1, Y + height, 0, Block::Stone);
            let start = [0., Y as f32, 0.5];
            assert_eq!(
                moved(&mut w, body, start, point(1, 0), false),
                clearance <= height
            );
            w.set(1, Y + height, 0, Block::Air);
        }
    }
    w.set(1, Y - 1, 0, Block::Fence);
    assert!(!moved(&mut w, Adult(Cow), point(0, 0), point(2, 0), false));
}

#[test]
fn partial_support_and_open_ledges_do_not_block_horizontal_travel() {
    let (_, mut w) = arena();
    for (floor, h) in [
        (Block::Slab, 0.5),
        (Block::Farmland, 0.9375),
        (Block::SoulSand, 0.875),
        (Block::SnowLayer, 0.),
        (Block::SnowLayer2, 0.125),
        (Block::SnowLayer8, 0.875),
    ] {
        for x in 0..3 {
            w.set(x, Y, 0, floor);
        }
        let from = above(point(0, 0), h);
        let to = above(point(2, 0), h);
        assert!(moved(&mut w, Adult(Cow), from, to, false));
        assert_eq!(
            terrain::floor_here(&mut w, Mob::unowned(Cow, to, false)),
            Some(to[1])
        );
        w.set(1, Y, 0, Block::Stone);
        assert!(!moved(&mut w, Adult(Cow), from, to, false));
    }
    for x in 0..3 {
        w.set(x, Y, 0, Block::Air);
    }
    w.set(2, Y - 1, 0, Block::Air);
    assert!(moved(&mut w, Adult(Cow), point(0, 0), point(2, 0), false));
}

#[test]
fn diagonal_corner_clipping_is_distinct_from_sliding() {
    let (_, mut w) = arena();
    w.set(1, Y, 1, Block::Stone);
    // Radius .2 expands this corner to (.8, .8). The two diagonals
    // have x + z = 1.59 and 1.61. Twelve uniform samples miss the clip.
    for (sum, clear) in [(1.59, true), (1.61, false)] {
        let a = [0.05, Y as f32, sum - 0.05];
        let b = [1.65, Y as f32, sum - 1.65];
        for (from, to) in [(a, b), (b, a)] {
            assert_eq!(moved(&mut w, Adult(Chicken), from, to, false), clear);
        }
    }
    let a = [0.8, Y as f32, 0.5];
    let b = [0.8, Y as f32, 2.5];
    assert!(moved(&mut w, Adult(Chicken), a, b, false));
}

#[test]
fn split_hazards_stay_separate_from_physical_terrain() {
    let (_, mut w) = arena();
    for hazard in [Block::Fire, Block::Lava] {
        w.set(1, Y, 0, hazard);
        let a = point(0, 0);
        let b = point(2, 0);
        assert!(moved(&mut w, Adult(Slime), a, b, false));
        assert!(!moved(&mut w, Adult(Slime), a, b, true));
        assert!(moved(&mut w, Adult(MagmaCube), a, b, true));
    }
}

#[test]
fn connected_fence_arms_and_open_gates_use_their_collision_shapes() {
    let (_, mut w) = arena();
    let a = [0., Y as f32, -0.5];
    let b = [0., Y as f32, 1.5];
    w.set(0, Y, 0, Block::Fence);
    assert!(moved(&mut w, Adult(Chicken), a, b, false));
    w.set(-1, Y, 0, Block::Fence);
    assert!(!moved(&mut w, Adult(Chicken), a, b, false));
    for (gate, clear) in [(Block::FenceGate, false), (Block::OpenGate, true)] {
        w.set(0, Y, 0, gate);
        assert_eq!(
            moved(&mut w, Adult(Cow), point(0, -1), point(0, 1), false),
            clear
        );
    }
}

#[test]
fn malformed_displacements_never_request_a_distant_terrain_scan() {
    let (_, mut w) = arena();
    for x in [f32::NAN, f32::INFINITY, -100000.] {
        assert!(!moved(
            &mut w,
            Adult(Cow),
            point(0, 0),
            [x, Y as f32, 0.5],
            false
        ));
    }
}

fn punch(life: &mut Life, w: &mut World) {
    let aim = Aim {
        feet: point(0, 0),
        direction: [1., 0., 0.],
        ..aim(0.)
    };
    life.attack(w, aim, 0, &mut Explorer::default(), 0);
}

#[test]
fn grounded_hits_arc_once_and_land_after_a_checkpoint() {
    for body in [
        Adult(Pig),
        Young(Cow),
        Adult(Zombie),
        Adult(Creeper),
        Adult(Spider),
        Adult(Horse),
    ] {
        let (mut l, mut w) = arena();
        let start = point(2, 0);
        l.entity(start, body, 20);
        let id = l.entities[0].id;
        punch(&mut l, &mut w);
        let first = mob(&l, id).clone();
        assert!(l.alchemy.potion_wounded(&first, 20) && first.at[0] > start[0]);
        punch(&mut l, &mut w);
        assert_eq!(mob(&l, id).at, first.at);
        ticks(&mut l, &mut w, point(-6, 0), 5);
        let apex = mob(&l, id).at;
        assert!(
            (1.1..1.25).contains(&(apex[1] - start[1])),
            "{body:?} {apex:?}"
        );
        assert!(apex[0] > first.at[0]);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        ticks(&mut l, &mut w, point(-6, 0), 7);
        assert_eq!(mob(&l, id).at[1], start[1], "{body:?}");
    }
}

#[test]
fn recoil_respects_walls_headroom_and_airborne_hits() {
    for airborne in [false, true] {
        let (mut l, mut w) = arena();
        let start = above(point(2, 0), if airborne { 1. } else { 0. });
        l.entity(start, Adult(Zombie), 20);
        if !airborne {
            w.set(3, Y, 0, Block::Stone);
            w.set(2, Y + 2, 0, Block::Stone);
        }
        punch(&mut l, &mut w);
        ticks(&mut l, &mut w, point(-6, 0), 1);
        let at = l.entities[0].at;
        if airborne {
            assert!(at[1] < start[1]);
        } else {
            assert_eq!(at, start);
        }
    }
}

#[test]
fn fatal_hit_leaves_only_a_timed_visual_copy() {
    let (mut l, mut w) = arena();
    l.entity(point(2, 0), Adult(Pig), 1);
    let id = l.entities[0].id;
    punch(&mut l, &mut w);
    for age in 0..DEATH_TICKS {
        assert!(l.entities.iter().all(|e| e.id != id));
        let view = l
            .visible(point(0, 0))
            .into_iter()
            .find(|e| e.id == id)
            .unwrap();
        assert_eq!(view.mob_signal(), MobSignal::Defeat(age));
        if age == 5 {
            assert!(view.at[1] > Y as f32 + 1.);
        }
        if age >= 12 {
            assert_eq!(view.at[1], Y as f32);
        }
        l.tick(&mut w, &[point(0, 0)]);
    }
    assert!(l.visible(point(0, 0)).iter().all(|e| e.id != id));
}

#[test]
fn every_living_form_can_be_targeted_and_missed() {
    for &kind in Creature::ALL {
        for young in [false, true] {
            if young && kind.species().young.is_none() {
                continue;
            }
            let mut life = Life::default();
            let body = if young { Young(kind) } else { Adult(kind) };
            life.entity([0.; 3], body, 1);
            let mob = life.entities[0].collision_body().unwrap();
            let eye = [0., 0.5 * mob.height(), 3.5];
            let forward = [0., 0., -1.];
            let hit = life.creature_target(eye, forward, 4.);
            assert!(hit.is_some(), "{body:?}");
            let near = hit.unwrap().1;
            assert!(life.creature_target(eye, forward, near).is_none());
            assert!(
                life.creature_target([2.2, eye[1], 3.5], forward, 4.)
                    .is_none(),
                "{body:?}"
            );
            life.entities[0].health = 0;
            assert!(life.creature_target(eye, forward, 4.).is_none());
        }
    }
}

#[test]
fn rabbit_clearance_steps_and_targeting_follow_the_live_body_at_each_age() {
    let (base, mut w) = arena();
    w.set(1, Y, 0, Block::Stone);
    w.set(0, Y + 1, 0, Block::Stone);
    w.set(-2, Y, 0, Block::Stone);
    let [x, y, z] = point(0, 0);
    for (body, radius, height) in [(Adult(Rabbit), 0.245, 0.6), (Young(Rabbit), 0.12, 0.4)] {
        for coat in 0..=7 {
            let mut life = base.clone();
            life.entity([x, y, z], body, 3);
            life.entities[0].paint(coat);
            let m = life.entities[0].collision_body().unwrap();
            assert_eq!((m.radius(), m.height()), (radius, height));
            for (offset, inside) in [(-0.002, true), (0.002, false)] {
                assert_eq!(
                    terrain::fits(&mut w, m, [1. - radius + offset, y, z]),
                    inside
                );
                assert_eq!(
                    terrain::fits(&mut w, m, [x, y + 1. - height + offset, z]),
                    inside
                );
                // The selection ray allows an extra tenth of a block on each side and above.
                for eye in [
                    [x + radius + 0.1 + offset, y + 0.2, z + 2.],
                    [x, y + height + 0.1 + offset, z + 2.],
                ] {
                    assert_eq!(
                        life.creature_target(eye, [0., 0., -1.], 4.).is_some(),
                        inside
                    );
                }
            }
            let step = point(-2, 0);
            assert_eq!(
                terrain::walking_landing(&mut w, m, step, 0.5, 1., false),
                Some(above(step, 1.))
            );
            assert!(terrain::walking_landing(&mut w, m, step, 0.5, 0.5, false).is_none());
        }
    }
}

#[test]
fn rabbit_sight_uses_the_eye_height_for_each_age() {
    let (base, _) = arena();
    for (body, eye) in [(Adult(Rabbit), 0.59), (Young(Rabbit), 0.39)] {
        let mut life = base.clone();
        life.entity(point(0, 0), body, 3);
        let rabbit = &life.entities[0];
        assert_eq!(rabbit.gaze_height(), eye);
        assert_eq!(rabbit.collision_body().unwrap().eye_height(), eye);
    }
}

#[test]
fn defeated_motion_respects_loaded_ground_and_the_whole_sweep() {
    use rustcraft_voxel::ChunkPos;

    for (home, neighbor, wall, vy) in [
        (true, true, false, 0.4),
        (true, true, true, 0.4),
        (true, false, false, 0.4),
        (false, true, false, -0.2),
        (false, false, false, 0.4),
    ] {
        let (mut life, mut w) = arena();
        if wall {
            w.set(16, Y + 1, 0, Block::Stone);
        }
        for (x, loaded) in [(0, home), (1, neighbor)] {
            if !loaded {
                w.unload(ChunkPos { x, z: 0 });
            }
        }
        let from = point(15, 0);
        life.entity(from, Adult(Skeleton), 1);
        let mut e = life.entities.pop().unwrap();
        e.health = 0;
        life.defeated.push(Defeated {
            until: life.time + 20,
            resident: e,
            recoil: Some([1.5, vy, 0.]),
            powered: false,
        });
        let before = w.loaded_count();
        life.advance_defeated(&mut w);
        assert_eq!(w.loaded_count(), before, "{home} {neighbor} {wall} {vy}");
        let end = life.defeated[0].resident.at;
        let dx = if home && neighbor && !wall { 1.5 } else { 0. };
        assert_eq!(end[0], from[0] + dx);
        assert_eq!(end[1], if home { from[1] + vy } else { from[1] });
    }
}

#[test]
fn a_patrol_keeps_its_loaded_terrain_policy_during_a_live_launch() {
    let (mut life, mut w) = arena();
    w.unload(rustcraft_voxel::ChunkPos { x: 1, z: 0 });
    let from = point(15, 0);
    life.entity(from, Adult(Pillager), 10);
    let e = &mut life.entities[0];
    let mut me = e.collision_body().unwrap();
    me.patrolling = true;
    let mut recoil = Some([1.5, 0.4, 0.]);
    let before = w.loaded_count();
    assert!(navigation::advance_recoil(
        &mut recoil,
        &mut w,
        e,
        me,
        me.terrain_read()
    ));
    assert_eq!(w.loaded_count(), before);
    assert_eq!(e.at, above(from, 0.4));
    assert_eq!(recoil.unwrap()[0], 0.);
}
