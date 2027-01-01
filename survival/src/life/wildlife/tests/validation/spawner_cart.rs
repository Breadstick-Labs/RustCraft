use super::*;
use rustcraft_voxel::vehicles::VehicleKind;

#[test]
fn only_creative_operators_can_summon_a_spawner_cart_on_an_open_rail() {
    let (mut life, mut w) = arena();
    let (mut a, mut p) = player(3, 0);
    p.yaw = 0.;
    p.pitch = -0.68;
    let command = "/logic summon spawner_minecart zombie_villager";
    assert!(life.owner_logic(&mut w, &mut a, &p, command).is_err());
    a.mode = Mode::Creative;
    assert!(life.owner_logic(&mut w, &mut a, &p, command).is_err());
    w.set(0, Y, -2, Block::Rail);
    a.mode = Mode::Survival;
    assert!(life.owner_logic(&mut w, &mut a, &p, command).is_err());
    a.mode = Mode::Creative;
    life.owner_logic(&mut w, &mut a, &p, command).unwrap();
    assert!(life.owner_logic(&mut w, &mut a, &p, command).is_err());
    let mut life = reload(&life);
    let cart = life.fleet.views().next().unwrap();
    assert_eq!(cart.kind, VehicleKind::SpawnerCart { egg: Some(27) });
    assert_eq!(life.fleet.spawner_clocks().next().unwrap().cell, [0, Y, -2]);
    let ray = Aim {
        feet: p.feet,
        direction: p.forward().to_array(),
        ..aim(0.)
    };
    life.act(&mut w, &mut a, ray, false, Some(Command::PickBlock));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(328)));
    assert_eq!(life.fleet.views().count(), 1);
    for key in ["tadpole", "ender_dragon", "pig"] {
        assert!(logic::Edit::parse(&format!("summon spawner_minecart {key}")).is_some());
    }
    for key in ["mannequin", "?", "pig extra", "0"] {
        assert!(logic::Edit::parse(&format!("summon spawner_minecart {key}")).is_none());
    }
}

#[test]
fn moving_spawners_follow_the_rail_and_never_overwrite_a_replacement_cart_timer() {
    let (mut life, mut w) = arena();
    for x in -2..=6 {
        w.set(x, Y, 0, Block::Rail);
    }
    let kind = VehicleKind::SpawnerCart { egg: Some(172) };
    let east = [1., 0., 0.];
    let site = [0, Y, 0];
    let id = life.fleet.launch(&mut w, kind, site, east).unwrap();
    assert!(!life.fleet.fuel(id, east));
    assert!(life.fleet.board_cart(&mut w, id, 0).is_none());
    let initial = life.fleet.spawner_clocks().next().unwrap();
    assert_eq!(initial.cell, site);
    life.fleet.set_spawn_delay(initial, 11);
    for t in 0..8 {
        let [x, y, z] = life.fleet.views().next().unwrap().at;
        life.fleet.push_carts([x - 0.8, y, z], [x - 0.5, y, z]);
        life.fleet
            .tick(&mut w, &mut life.machines, &[point(0, 2)], t);
    }
    let moved = life.fleet.spawner_clocks().next().unwrap();
    assert!(moved.cell[0] > 0);
    assert_eq!(moved.egg, initial.egg);
    assert_eq!(moved.delay, 11);
    life.fleet.break_vehicle(id);
    life.fleet.launch(&mut w, kind, site, east).unwrap();
    life.fleet.set_spawn_delay(moved, 400);
    assert_eq!(life.fleet.spawner_clocks().next().unwrap().delay, 20);
}

#[test]
fn malformed_spawner_cargo_clocks_and_occupants_cannot_be_restored() {
    let (mut life, mut w) = arena();
    w.set(0, Y, 0, Block::Rail);
    let kind = VehicleKind::SpawnerCart { egg: Some(172) };
    life.fleet
        .launch(&mut w, kind, [0, Y, 0], [1., 0., 0.])
        .unwrap();
    let saved = serde_json::to_value(&life).unwrap();
    for (key, bad) in [("fuel", json!(800)), ("cargo", json!([[1, 0, 1]]))] {
        let mut state = saved.clone();
        state["fleet"]["crafts"][0][key] = bad;
        assert!(serde_json::from_value::<Life>(state).is_err());
    }
    let mut state = saved;
    state["fleet"]["crafts"][0]["view"]["kind"]["SpawnerCart"]["egg"] = json!(65535);
    assert!(serde_json::from_value::<Life>(state).is_err());
    let mut view = life.visible(point(0, 1)).into_iter().next().unwrap();
    assert!(view.valid_for_play());
    view.body = Body::Vehicle(
        VehicleKind::SpawnerCart {
            egg: Some(u16::MAX),
        },
        0.,
    );
    assert!(!view.valid_for_play());
}
