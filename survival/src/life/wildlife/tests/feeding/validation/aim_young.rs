//! The foreground animal and dispenser overlap in the player's view.
use super::*;
use serde_json::json;

fn look(p: &mut Player, at: Point) {
    let [dx, dy, dz] = std::array::from_fn(|i| at[i] - p.eye()[i]);
    p.yaw = dx.atan2(-dz);
    p.pitch = dy.atan2(dx.hypot(dz));
}

#[test]
fn young_faces_take_feed_before_the_dispenser() {
    for (kind, seed, offset, height) in [
        // Inside the beak as the chick turns, and the broad snout
        // of a young quadruped facing across the player's line of sight.
        (Chicken, 295, 0.247, 0.34),
        (Cow, 296, 0.42, 0.47),
        (Sheep, 124, 0.42, 0.47),
        (Pig, crate::alchemy::CARROT, 0.42, 0.47),
        (Mooshroom, 296, 0.42, 0.47),
        (Wolf, 366, 0.42, 0.47),
    ] {
        let (mut life, mut w) = arena();
        let (mut farmer, mut p) = player(13, 0);
        let child = point(0, -2);
        life.entity(child, Body::Young(kind), kind.max_hp());
        if kind == Wolf {
            life.environment.owner.insert(life.entities[0].id, 13);
            life.entities[0].health = 20;
        }
        farmer.pack.items.belt[0] = stack(seed, 2);
        let device = [0, Y, -3];
        w.set(0, Y, -3, Block::Dispenser);
        p.feet[0] += offset;
        look(&mut p, [child[0] + offset, child[1] + height, child[2]]);
        let target = p.target(&mut w).unwrap().cell.to_array();
        assert_eq!(target, device);
        let hint = life.feeding_target(&mut w, &p, Some(target), seed);
        point_use(&mut life, &mut w, &mut farmer, &p);
        life.machines.reconcile_storage(device, Block::Air);
        let spills = life.machines.take_spills();
        let used = farmer.journal.used.get(&seed).copied().unwrap_or(0);
        assert_eq!(hint, Some(kind));
        assert_eq!(life.entities[0].age, 2400);
        assert_eq!(used, 1);
        assert!(spills.is_empty());
        record(
            "young_feed",
            format!("{kind:?}"),
            json!({
               "item":seed,"hint":hint.map(|k|format!("{k:?}")),"age":life.entities[0].age,
               "used":used,"spills":spills,"hand":farmer.pack.items.belt[0].unwrap().count
            }),
        );
        assert_eq!(farmer.pack.items.belt[0], stack(seed, 1));
    }
}

#[test]
fn chick_body_sweep_grows_only_the_visible_child() {
    let (_, mut w) = arena();
    let child = point(0, -2);
    let mut trials = 0;
    for blocked in [false, true] {
        w.set(0, Y, -3, Block::Dispenser);
        for y in Y..=Y + 2 {
            w.set(0, y, -1, if blocked { Block::Stone } else { Block::Air });
        }
        for slope in [-1, 0, 1] {
            for y in Y - 2..=Y {
                w.set(
                    0,
                    y,
                    0,
                    if y == Y + slope - 1 {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
            for crouched in [true, false] {
                for cm in [12, 22, 30, 40, 48] {
                    let height = cm as f32 / 100.;
                    for seed in [295, 361, 362, 684, 687, 688] {
                        for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
                            let mut life = Life::default();
                            let (mut a, mut p) = player(13, 0);
                            a.mode = mode;
                            p.feet[1] += slope as f32;
                            p.sneaking = crouched;
                            a.pack.items.belt[0] = stack(seed, 2);
                            look(&mut p, [child[0], child[1] + height, child[2]]);
                            life.entity(child, Body::Young(Chicken), 4);
                            let hit = p.target(&mut w).map(|h| h.cell.to_array());
                            assert_eq!(
                                life.feeding_target(&mut w, &p, hit, seed),
                                (!blocked).then_some(Chicken)
                            );
                            point_use(&mut life, &mut w, &mut a, &p);
                            assert_eq!(life.entities[0].age, if blocked { 0 } else { 2400 });
                            assert!(life.environment.love.is_empty());
                            assert_eq!(
                                a.pack.items.belt[0],
                                stack(
                                    seed,
                                    if blocked || mode == Mode::Creative {
                                        2
                                    } else {
                                        1
                                    }
                                )
                            );
                            assert_eq!(a.journal.used.get(&seed).copied(), (!blocked).then_some(1));
                            life.machines.reconcile_storage([0, Y, -3], Block::Air);
                            let spills = life.machines.take_spills();
                            assert!(spills.is_empty());
                            let sight = if blocked { "wall" } else { "clear" };
                            let pose = if crouched { "crouched" } else { "standing" };
                            record(
                                "chick_feed",
                                format!("{mode:?}/{seed}/{sight}/{pose}/{slope}/{cm}"),
                                json!({
                                    "item":seed,"hand":a.pack.items.belt[0].unwrap().count,
                                    "used":a.journal.used.get(&seed).copied().unwrap_or(0),
                                    "age":life.entities[0].age, "ready":!life.environment.love.is_empty(),
                                    "spills":spills
                                }),
                            );
                            trials += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(trials, 1080);
}

#[test]
fn high_aim_keeps_the_background_and_a_nearer_resident_keeps_priority() {
    let (mut life, mut w) = arena();
    let (mut a, mut p) = player(13, 0);
    w.set(0, Y, -3, Block::Dispenser);
    let child = point(0, -2);
    life.entity(child, Body::Young(Chicken), 4);
    a.pack.items.belt[0] = stack(295, 2);
    // The original matrix aims above the chick.
    p.yaw = 0.;
    p.pitch = -0.4179056_f32.atan2(0.9084905);
    assert_eq!(p.target(&mut w).unwrap().cell.to_array(), [0, Y, -3]);
    point_use(&mut life, &mut w, &mut a, &p);
    assert_eq!(life.entities[0].age, 0);
    life.machines.reconcile_storage([0, Y, -3], Block::Air);
    assert_eq!(life.machines.take_spills(), vec![([0, Y, -3], 295, 0, 1)]);
    // The near cow masks the chick even though the cow refuses seeds.
    life.entity(point(0, -1), Body::Creature(Cow), 10);
    look(&mut p, [child[0], child[1] + 0.3, child[2]]);
    let hit = p.target(&mut w).map(|h| h.cell.to_array());
    assert_eq!(life.feeding_target(&mut w, &p, hit, 295), None);
    assert_eq!(life.feeding_target(&mut w, &p, hit, 296), Some(Cow));
}

#[test]
fn extending_the_visible_nose_does_not_select_an_empty_corner_or_reach_past_four() {
    let (mut life, mut w) = arena();
    let (_, mut p) = player(13, 0);
    life.entity(point(0, -2), Body::Young(Cow), 10);
    p.feet = [0.93, Y as f32, -1.07];
    p.pitch = -std::f32::consts::FRAC_PI_2;
    assert_eq!(life.feeding_target(&mut w, &p, None, 296), None);
    p.feet = [0.92, Y as f32, -1.5];
    assert_eq!(life.feeding_target(&mut w, &p, None, 296), Some(Cow));
    p.feet = point(0, 3);
    look(&mut p, [0.5, Y as f32 + 0.47, -1.5]);
    assert_eq!(life.feeding_target(&mut w, &p, None, 296), None);
}

#[test]
fn a_solid_block_in_front_of_the_extended_face_still_wins() {
    for (kind, seed, side, height) in [(Chicken, 295, 0.247, 0.34), (Cow, 296, 0.42, 0.47)] {
        let (mut life, mut w) = arena();
        let (mut farmer, mut p) = player(13, 0);
        let child = point(0, -2);
        life.entity(child, Body::Young(kind), kind.max_hp());
        farmer.pack.items.belt[0] = stack(seed, 2);
        p.feet[0] += side;
        look(&mut p, [child[0] + side, child[1] + height, child[2]]);
        for y in Y..=Y + 1 {
            w.set(0, y, -1, Block::Stone);
        }
        let hit = p.target(&mut w).unwrap().cell.to_array();
        assert_eq!(hit[2], -1);
        assert!(life.feeding_target(&mut w, &p, Some(hit), seed).is_none());
        point_use(&mut life, &mut w, &mut farmer, &p);
        assert_eq!(life.entities[0].age, 0);
        assert_eq!(farmer.pack.items.belt[0], stack(seed, 2));
    }
}
