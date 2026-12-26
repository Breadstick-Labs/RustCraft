use super::*;
use Creature::{Enderman, Endermite};
use brain::Focus;

#[test]
fn endermite_hunter_requires_a_loaded_path_of_sight_through_the_inclusive_boundary() {
    for (distance, blocked, cold, visible) in [
        (63.9, false, false, true),
        (64., false, false, true),
        (64.001, false, false, false),
        (64., true, false, false),
        (64., false, true, false),
    ] {
        let (mut life, mut w) = arena();
        for x in -32..=32 {
            w.set(x, Y - 1, 0, Block::Stone);
            for y in Y..=Y + 3 {
                w.set(x, y, 0, Block::Air);
            }
        }
        let hunter = add(&mut life, Enderman, -32, 0);
        let mite = add(&mut life, Endermite, 32, 0);
        life.entities[1].at[0] = life.entities[0].at[0] + distance;
        if blocked {
            for y in Y..=Y + 3 {
                w.set(-12, y, 0, Block::Glass);
            }
        }
        let gap = rustcraft_voxel::ChunkPos { x: -1, z: 0 };
        if cold {
            w.unload(gap);
        }
        life.time = 1;
        life.wildlife_step(&mut w, &[Observer::at(point(4, -5))]);
        assert_eq!(
            life.brains[&hunter].quarry_report().map(|p| p.0),
            visible.then_some(Focus::Creature(mite)),
            "d={distance} blocked={blocked} cold={cold}"
        );
        assert_ne!(
            life.brains[&mite].quarry_report().map(|p| p.0),
            Some(Focus::Creature(hunter))
        );
        assert_eq!(w.loaded(gap).is_none(), cold);
    }
}

#[test]
fn endermite_clock_uses_loaded_ticks_even_far_from_players() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Endermite, 0, 0);
    life.entities[0].age = 2396;
    ticks(&mut life, &mut w, point(200, 0), 2);
    assert_eq!(mob(&life, id).age, 2398);
    let pos = rustcraft_voxel::ChunkPos { x: 0, z: 0 };
    w.unload(pos);
    ticks(&mut life, &mut w, point(-4, -4), 1);
    assert!(w.loaded(pos).is_none());
    assert_eq!(mob(&life, id).age, 2398);
    w.set(0, Y - 1, 0, Block::Stone);
    w.set(0, Y, 0, Block::Air);
    ticks(&mut life, &mut w, point(-4, -4), 1);
    assert_eq!(mob(&life, id).age, 2399);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    ticks(&mut life, &mut w, point(-4, -4), 1);
    assert!(life.entities.is_empty());
    assert!(!life.brains.contains_key(&id));
}

#[test]
fn endermite_roll_requires_the_correct_owner_of_an_actual_pearl() {
    for owner in [None, Some(7), Some(42)] {
        let (mut life, mut w) = arena_on(World::new(24));
        life.rules.spawn_monsters = true;
        for y in Y..Y + 3 {
            w.set(8, y, 4, Block::Stone);
        }
        let (mut explorer, mut player) = player(42, 8);
        player.feet = point(8, 8);
        life.time = 1;
        life.throw_item([8.5, Y as f32 + 1.62, 8.05], [0., 0., -1.], 368, owner);
        for _ in 0..5 {
            life.tick_players(&mut w, [(&explorer, &player)]);
        }
        assert_eq!(
            life.impacts.iter().find(|e| e.item == 368).map(|e| e.owner),
            Some(owner)
        );
        let aim = Aim {
            feet: player.feet,
            ..aim(8.5)
        };
        let out = life.act(&mut w, &mut explorer, aim, false, None);
        assert_eq!(out.teleport.is_some(), owner == Some(42));
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Endermite)))
                .count(),
            usize::from(owner == Some(42))
        );
    }
}

#[test]
fn endermite_survivor_and_idle_neighbors_defend_only_after_contact() {
    let (mut life, w) = arena();
    let hunter = add(&mut life, Enderman, -1, 0);
    let target = add(&mut life, Endermite, 0, 0);
    let helpers = [
        (2., true),
        (-16.19, true),
        (-16.21, false),
        (17.19, true),
        (17.21, false),
    ]
    .map(|(gap, alerted)| {
        let ally = add(&mut life, Endermite, 0, 0);
        life.entities.last_mut().unwrap().at[0] += gap;
        (ally, gap, alerted)
    });
    for e in &life.entities {
        let me = Mob::snapshot(e, &life.environment, true, life.time).unwrap();
        life.brains.insert(e.id, Brain::new(me, life.time));
    }
    let source = Mob::snapshot(mob(&life, hunter), &life.environment, true, life.time).unwrap();
    life.creature_strike(&w, target, source);
    for (ally, gap, alerted) in helpers {
        assert_eq!(
            life.brains[&ally].defend.map(|p| p.0),
            alerted.then_some(hunter),
            "gap {gap}"
        );
    }
}

#[test]
fn endermite_strikes_back_after_reload() {
    let (mut life, mut w) = arena();
    let (mut viewer, observer) = player(42, 9);
    viewer.mode = crate::progress::Mode::Creative;
    let hunter = add(&mut life, Enderman, -1, 0);
    let target = add(&mut life, Endermite, 0, 0);
    life.entities[1].health = 8;
    let ally = add(&mut life, Endermite, 2, 0);
    life.tick_players(&mut w, [(&viewer, &observer)]);
    assert_eq!(mob(&life, target).health, 1);
    assert_eq!(mob(&life, hunter).health, 20);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.tick_players(&mut w, [(&viewer, &observer)]);
    assert_eq!(
        life.brains[&target].quarry_report().map(|p| p.0),
        Some(Focus::Creature(hunter))
    );
    assert_eq!(mob(&life, hunter).health, 18);
    assert_eq!(
        life.brains[&ally].quarry_report().map(|p| p.0),
        Some(Focus::Creature(hunter))
    );
}
