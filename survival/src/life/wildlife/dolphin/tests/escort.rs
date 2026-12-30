use super::*;

fn pilot(owner: u64, x: f32) -> Observer {
    let mut driver = Observer::at([x, 112., HOME[2]]);
    driver.owner = owner;
    driver.piloting = true;
    driver.gaze = [1., 0., 0.];
    driver
}

fn turn(l: &mut Life, w: &mut World, observers: &[Observer]) -> Plan {
    l.time += 1;
    l.wildlife_step(w, observers);
    l.brains[&l.entities[0].id].plan
}

#[test]
fn dolphins_approach_from_behind_then_lead_until_the_driver_stops() {
    for young in [true, false] {
        let (mut l, mut w) = pool(young);
        let mut driver = pilot(9, 4.5);
        let columns = w.loaded_count();
        let behind = turn(&mut l, &mut w, &[driver]);
        assert_eq!(behind.goal, Goal::Follow);
        assert_eq!(behind.destination, [3.5, 111., HOME[2]]);
        let ahead = turn(&mut l, &mut w, &[driver]);
        assert_eq!(ahead.destination, [14.5, 111., HOME[2]]);
        l.entities[0].at = [12.5, 111., HOME[2]];
        let other = pilot(1, 13.5);
        let plan = turn(&mut l, &mut w, &[other, driver]);
        assert_eq!(plan.focus, Some(Focus::Player(driver.owner)));
        assert!(l.swimmers_in_tow.is_empty());
        // A stale route cannot make a distant pilot reappear on reload.
        let mut loaded = checkpoint(&l);
        assert_ne!(turn(&mut loaded, &mut w, &[driver]).goal, Goal::Follow);
        driver.piloting = false;
        assert_ne!(turn(&mut l, &mut w, &[driver]).goal, Goal::Follow);
        assert_eq!(w.loaded_count(), columns);
    }
}

#[test]
fn dolphins_require_sight_and_keep_the_leading_destination_in_loaded_water() {
    let (mut l, mut w) = pool(false);
    let driver = pilot(11, 8.5);
    for y in 110..=113 {
        w.set(7, y, 5, Block::Stone);
    }
    assert_ne!(turn(&mut l, &mut w, &[driver]).goal, Goal::Follow);
    for y in 110..=113 {
        w.set(7, y, 5, Block::Water);
    }
    w.unload(rustcraft_voxel::ChunkPos { x: 1, z: 0 });
    let columns = w.loaded_count();
    assert_eq!(turn(&mut l, &mut w, &[driver]).goal, Goal::Follow);
    let ahead = turn(&mut l, &mut w, &[driver]);
    assert_eq!(ahead.goal, Goal::Follow);
    assert!(ahead.destination[0] < 16.);
    assert_eq!(w.loaded_count(), columns);
}

#[test]
fn dolphins_can_watch_but_cannot_toss_a_stack_with_mob_griefing_off() {
    let (mut l, mut w) = pool(false);
    l.drop_stack([5.8, 111.15, 5.5], WOOL);
    l.entities[1].age = 40;
    let id = l.entities[1].id;
    l.rules.mob_griefing = false;
    step(&mut l, &mut w);
    assert_eq!(l.brains[&l.entities[0].id].plan.goal, Goal::Forage);
    assert!(!l.entities[0].form.dolphin().playing);
    assert!(l.pickups.available(&l.entities[1]));
    l = checkpoint(&l);
    l.rules.mob_griefing = true;
    step(&mut l, &mut w);
    assert!(l.entities[0].form.dolphin().playing);
    assert!(!l.pickups.available(&l.entities[1]));
    assert_eq!(l.entities.len(), 2);
    assert_eq!(l.entities[1].id, id);
    assert!(matches!(l.entities[1].body, Body::Drop(stack) if stack == WOOL));
}
