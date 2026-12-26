use super::*;
use rustcraft_voxel::ChunkPos;

fn grove() -> (Life, World, usize) {
    let (mut l, mut w) = garden(true);
    ticks(&mut l, &mut w, point(6, 0), 27);
    let id = roots(&l)[0];
    let i = l.entities.iter().position(|e| e.id == id).unwrap();
    (l, w, i)
}

#[test]
fn a_displaced_walker_keeps_the_last_two_blocks_of_its_tether() {
    let (mut l, mut w, i) = grove();
    let id = l.entities[i].id;
    for d in [32., 33., 34., 34.01] {
        l.entities[i].at = [0.5 + d, ROOT[1] as f32, 0.5];
        reload(&mut l);
        l.awaken_hearts(&mut w, &[]);
        assert_eq!(mob(&l, id).health > 0, d <= 34., "{d}");
    }
}

#[test]
fn a_missing_heart_column_cannot_be_seen_through_or_harvested() {
    let (mut l, mut w, i) = grove();
    let id = l.entities[i].id;
    l.entities[i].at = point(4, -2);
    let (mut a, mut p) = player(7, 6);
    p.feet = point(6, -2);
    p.yaw = FRAC_PI_2;
    let (b, mut q) = player(8, -2);
    q.feet = point(-2, 4);
    q.yaw = FRAC_PI_2 * 0.5;
    let players = [Observer::new(&a, &p), Observer::new(&b, &q)];
    w.unload(ChunkPos::at(0, 0));
    reload(&mut l);
    l.time += 1;
    l.wildlife_step(&mut w, &players);
    assert!(w.loaded_block(ROOT).is_none(), "gaze");
    assert!(!observed(&l, id).creaking_frozen());
    let i = l.entities.iter().position(|e| e.id == id).unwrap();
    assert!(l.attack(&mut w, aim(6.), 258, &mut a, i));
    assert!(w.loaded_block(ROOT).is_none(), "hit");
    assert_eq!(roots(&l), [id]);
    assert_eq!(w.get(0, Y + 1, 0).heart(), Some((1, 2, true)));
    assert_eq!(clumps(&mut w), 0);
    l.time += 1;
    l.wildlife_step(&mut w, &players);
    assert!(observed(&l, id).creaking_frozen());
    let i = l.entities.iter().position(|e| e.id == id).unwrap();
    assert!(l.attack(&mut w, aim(6.), 258, &mut a, i));
    assert!((2..=3).contains(&clumps(&mut w)));
}

#[test]
fn a_walker_waits_for_its_own_column_without_leaking_a_stare() {
    let (mut l, mut w, i) = grove();
    let id = l.entities[i].id;
    let point = point(-2, 4);
    l.entities[i].at = point;
    let (a, mut p) = player(7, 3);
    p.feet[2] = point[2];
    p.yaw = -FRAC_PI_2;
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(observed(&l, id).creaking_frozen());
    let tile = cell(point);
    w.unload(ChunkPos::at(tile[0], tile[2]));
    reload(&mut l);
    l.time += 1;
    l.wildlife_step(&mut w, &[Observer::new(&a, &p)]);
    assert!(w.loaded_block(tile).is_none());
    assert_eq!(mob(&l, id).at, point);
    assert_eq!(roots(&l), [id]);
    assert!(!observed(&l, id).creaking_awake());
    w.get(tile[0], tile[1], tile[2]);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(observed(&l, id).creaking_frozen());
}

#[test]
fn a_second_saved_body_cannot_claim_the_same_heart() {
    let (mut l, mut w, i) = grove();
    let id = l.entities[i].id;
    let other = add(&mut l, Creaking, 5, 0);
    l.brains.insert(other, l.brains[&id].clone());
    reload(&mut l);
    ticks(&mut l, &mut w, point(6, 0), 1);
    assert_eq!(roots(&l), [id]);
    assert!(!l.entities.iter().any(|e| e.id == other));
}

#[test]
fn a_chase_stops_at_the_normal_tether_and_can_turn_back_in() {
    let (mut l, mut w, i) = grove();
    for x in 24..=40 {
        for z in -2..=2 {
            w.set(x, Y - 1, z, Block::Stone);
            for y in Y..=Y + 3 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let id = l.entities[i].id;
    l.entities[i].at = point(31, 0);
    let (a, mut p) = player(7, 38);
    p.yaw = -FRAC_PI_2;
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(mob(&l, id).creaking_frozen());
    p.yaw = FRAC_PI_2;
    for _ in 0..35 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    let edge = mob(&l, id).at[0];
    assert!((32.1..=32.5).contains(&edge), "{edge}");
    p.feet = point(25, 0);
    p.yaw = -FRAC_PI_2;
    for _ in 0..10 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(mob(&l, id).at[0] < edge - 1.);

    p.feet = point(38, 0);
    p.yaw = FRAC_PI_2;
    for x in 31..=33 {
        w.set(x, Y - 1, 0, Block::Air);
        w.set(x, Y - 2, 0, Block::Stone);
    }
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(32, 0);
    for _ in 0..6 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(mob(&l, id).at[1], (Y - 1) as f32);
}
