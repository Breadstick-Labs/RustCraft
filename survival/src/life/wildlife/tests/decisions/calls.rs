use super::*;

#[test]
fn silverfish_alarm_stops_between_hosts_and_checks_the_center_level_first() {
    use Block::{Air, InfestedStone};
    let (mut l, mut w) = arena();
    let hosts = [
        [0, Y, 3],
        [0, Y, -3],
        [0, Y, 4],
        [1, Y, 0],
        [-1, Y, 0],
        [2, Y, 0],
        [0, Y + 1, 0],
        [3, Y + 1, 0],
        [0, Y - 2, 0],
    ];
    let mut first = 0;
    let mut longest = 0;
    for t in 0..256 {
        l.time = t;
        for [x, y, z] in hosts {
            w.set(x, y, z, InfestedStone);
        }
        l.resolve_actions(&mut w, vec![Action::Wake([0, Y, 0], mix(t))]);
        let n = l.entities.len();
        assert!((1..=hosts.len()).contains(&n));
        first += usize::from(n == 1);
        longest = longest.max(n);
        for (i, [x, y, z]) in hosts.into_iter().enumerate() {
            assert_eq!(
                w.get(x, y, z),
                if i < n { Air } else { InfestedStone },
                "t={t} index={i}"
            );
        }
        l.entities.clear();
    }
    assert!((90..=166).contains(&first), "{first}");
    assert!(longest >= 5);
}

#[test]
fn silverfish_next_selector_survives_a_second_alarm_and_a_save() {
    for (age, expected) in [(0, 19), (1, 20), (2, 19), (11, 20)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Silverfish, 0, 0);
        assert_eq!(id % 2, 1);
        l.entities[0].age = age;
        let viewer = point(-5, 0);
        w.set(2, Y - 1, 0, Block::InfestedStone);
        l.alarm(id, 42, viewer);
        ticks(&mut l, &mut w, viewer, 7);
        l.alarm(id, 42, viewer);
        l = reload(&l);
        ticks(&mut l, &mut w, viewer, expected - 8);
        assert_eq!(w.get(2, Y - 1, 0), Block::InfestedStone);
        ticks(&mut l, &mut w, viewer, 1);
        assert_eq!(w.get(2, Y - 1, 0), Block::Air, "age={age}");
        w.set(2, Y - 1, 0, Block::InfestedStone);
        ticks(&mut l, &mut w, viewer, 30);
        assert_eq!(w.get(2, Y - 1, 0), Block::InfestedStone);
    }
}

#[test]
fn silverfish_skip_cold_hosts_and_restore_the_block_without_griefing() {
    let (mut life, mut world) = arena();
    let cold = [-1, Y, 0];
    world.set(-1, Y, 0, Block::InfestedStone);
    world.unload(rustcraft_voxel::ChunkPos::at(-1, 0));
    for &occupied in Block::ALL {
        let Some(host) = occupied.infested_host() else {
            continue;
        };
        world.set(10, Y + 5, 10, occupied);
        life.wake_hosts(&mut world, [0, Y, 0], 0, false);
        assert_eq!(world.get(10, Y + 5, 10), host);
        assert!(life.entities.is_empty());
        assert_eq!(world.loaded_block(cold), None);
    }
    world.set(11, Y, 0, Block::InfestedStone);
    world.set(0, Y + 6, 0, Block::InfestedStone);
    life.wake_hosts(&mut world, [0, Y, 0], 1, true);
    assert_eq!(world.loaded_block(cold), None);
    assert!(life.entities.is_empty());
}

#[test]
fn silverfish_do_not_search_for_an_alternative_when_one_side_is_clear() {
    let (mut life, mut world) = arena();
    let id = add(&mut life, Silverfish, 0, 0);
    world.set(1, Y - 1, 0, Block::Stone);
    life.resolve_actions(&mut world, vec![Action::Burrow(id, [1, Y, 0])]);
    assert_eq!(world.get(1, Y - 1, 0), Block::Stone);
    assert_eq!(mob(&life, id).health, 20);
    world.set(1, Y, 0, Block::Stone);
    life.resolve_actions(&mut world, vec![Action::Burrow(id, [1, Y, 0])]);
    assert_eq!(world.get(1, Y, 0), Block::InfestedStone);
    assert!(life.entities.is_empty());
}

#[test]
fn silverfish_try_one_of_six_faces_only_on_idle_selector_ticks() {
    let (mut l, _) = arena();
    let id = add(&mut l, Silverfish, 0, 0);
    let e = &mut l.entities[0];
    e.age = 1;
    let mut cells = (0..30)
        .filter_map(|n| silverfish::burrow_site(e, n))
        .collect::<Vec<_>>();
    cells.sort_unstable();
    assert_eq!(
        cells,
        [
            [-1, Y, 0],
            [0, Y - 1, 0],
            [0, Y, -1],
            [0, Y, 1],
            [0, Y + 1, 0],
            [1, Y, 0]
        ]
    );
    for age in 2..=10 {
        e.age = age;
        assert_eq!(
            silverfish::burrow_site(e, 0).is_some(),
            (u64::from(age) + id).is_multiple_of(2)
        );
    }
}

#[test]
fn mob_griefing_survives_a_restart_and_gates_terrain_actions() {
    for enabled in [false, true] {
        let (mut life, mut world) = arena();
        let id = add(&mut life, Silverfish, 0, 0);
        let mut saved = serde_json::to_value(&life).unwrap();
        if enabled {
            saved["rules"]
                .as_object_mut()
                .unwrap()
                .remove("mob_griefing");
        } else {
            saved["rules"]["mob_griefing"] = false.into();
        }
        life = serde_json::from_value(saved).unwrap();
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        world.set(1, Y, 0, Block::Stone);
        world.set(5, Y, 0, Block::Leaves);
        life.resolve_actions(
            &mut world,
            vec![
                Action::Burrow(id, [1, Y, 0]),
                Action::Ravage(point(5, 0), true),
            ],
        );
        assert_eq!(world.get(1, Y, 0) == Block::InfestedStone, enabled);
        assert_eq!(world.get(5, Y, 0) == Block::Air, enabled);
        assert_eq!(life.entities.iter().any(|e| e.id == id), !enabled);
    }
}
