#[test]
fn nether_guests_change_only_after_crossing() {
    use rustcraft_survival::{life::Weapon, travel::Dimension};
    use rustcraft_voxel::portals;

    let mut g = Game::new(73);
    let mut outside = Game::new(73);
    g.actor.journey.dimension = Dimension::Nether;
    g.world = World::with_generator(73, outside.world.generator().nether());
    for x in 3..=13 {
        for z in 2..=12 {
            g.world.set(x, 115, z, Block::Stone);
            for y in 116..=119 {
                g.world.set(x, y, z, Block::Air);
            }
        }
    }
    g.actor.gear.armor[0] = stack(314, 1);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Piglin), 7);
    let original = raid_tag(&mut g, "Hearth");
    g.actor.pack.items.belt[0] = stack(266, 1);
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], None);
    let gate = portals::build_gate(&mut g.world, [8, 116, 6]);
    g.life.gates.push(gate);
    g.player.relocate([9.5, 116., 6.5]);
    for step in 1..80 {
        g.wait(1);
        assert!(
            g.actor
                .journey
                .contact(&mut g.world, g.player.feet)
                .is_none()
        );
        if step == 40 {
            g.reload();
        }
    }
    // A Piglin in the next room must stay in its own realm.
    g.life
        .entity([4.5, 116., 8.5], Body::Creature(Creature::Piglin), 7);
    g.wait(1);
    let trip = g
        .actor
        .journey
        .contact(&mut g.world, g.player.feet)
        .unwrap();
    assert_eq!(trip.dest, Dimension::Overworld);
    // The destination has already issued this layer-local ID.
    outside
        .life
        .entity([12.5, 116., 11.5], Body::Creature(Creature::Cow), 10);
    assert_eq!(outside.life.entities[0].id, original);
    let exit = portals::build_gate(&mut outside.world, [8, 116, 6]);
    outside.life.gates.push(exit);
    assert!(
        outside
            .life
            .ensure_gate(&mut outside.world, trip, std::iter::empty())
    );
    g.life
        .depart_world(&mut g.world, &mut g.actor, g.player.feet);
    let group = g.life.gate_guests(&mut g.world, &g.actor, trip).unwrap();
    outside.life.bring_homes(g.life.take_homes(&g.actor));
    let feet = outside.life.arrive(&mut outside.world, &mut g.actor, trip);
    group.arrive(
        &mut g.life,
        &mut outside.life,
        &mut outside.world,
        feet,
        &[feet],
    );
    std::mem::swap(&mut outside.actor, &mut g.actor);
    outside.player.relocate(feet);
    g.actor.owner = 43;
    g.actor.journey.dimension = Dimension::Nether;
    g.actor.gear.armor[0] = stack(314, 1);
    Life::check_custody(
        [
            (Dimension::Nether, &g.life),
            (Dimension::Overworld, &outside.life),
        ]
        .into_iter(),
        [&g.actor, &outside.actor].into_iter(),
    )
    .unwrap();
    assert_eq!(g.life.name_for(original), None);
    let named = |g: &Game| {
        let mut all = g
            .life
            .visible(g.player.feet)
            .into_iter()
            .filter(|e| g.life.name_for(e.id) == Some("Hearth"));
        let one = all.next().unwrap();
        assert!(all.next().is_none());
        one
    };
    let guest = named(&outside);
    assert_ne!(guest.id, original);
    assert!(guest.kit.inspecting_gold());
    outside.reload();
    outside.wait(21);
    outside.reload();
    outside.wait(18);
    assert!(named(&outside).kit.inspecting_gold());
    outside.wait(1);
    assert!(!named(&outside).kit.inspecting_gold());
    let rewards: Vec<_> = outside
        .life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if e.at[1] >= 115. => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(rewards.len(), 1);
    assert_ne!(rewards[0].id, 266);
    outside.wait(100);
    outside.reload();
    outside.wait(159);
    assert!(matches!(
        named(&outside).body,
        Body::Creature(Creature::Piglin)
    ));
    outside.wait(1);
    outside.reload();
    let before = named(&outside);
    assert!(matches!(before.body, Body::Creature(Creature::Piglin)));
    assert_eq!(
        (before.id, before.health, before.form),
        (guest.id, 7, Form::Transforming)
    );
    outside.wait(1);
    outside.reload();
    let after = named(&outside);
    assert!(matches!(after.body, Body::Creature(Creature::Pigman)));
    assert_eq!(
        (after.id, after.health, after.form, after.weapon()),
        (guest.id, 20, Form::Natural, Weapon::Crossbow)
    );
    g.reload();
    g.wait(301);
    assert_eq!(
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Piglin)))
            .count(),
        1
    );
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Pigman)))
    );
}

#[test]
fn nether_gate_preserves_hurt_time() {
    use rustcraft_survival::travel::Dimension;
    use rustcraft_voxel::portals;

    for clock in [0, 1, 3, 4, 9, 10, 79, 81, 516] {
        let mut g = Game::new(73);
        let mut outside = Game::new(73);
        g.actor.journey.dimension = Dimension::Nether;
        g.world = World::with_generator(73, outside.world.generator().nether());
        g.actor.gear.armor[0] = stack(314, 1);
        g.life
            .gates
            .push(portals::build_gate(&mut g.world, [8, 116, 6]));
        g.player.relocate([9.5, 116., 6.5]);
        g.wait(76);
        for _ in 0..76 {
            assert!(
                g.actor
                    .journey
                    .contact(&mut g.world, g.player.feet)
                    .is_none()
            );
        }
        g.player.relocate([8.5, 116., 8.5]);
        g.life
            .entity([8.5, 116., 6.8], Body::Creature(Creature::Piglin), 7);
        let id = g.life.entities.last().unwrap().id;
        face_mount(&mut g, id, 0.7);
        g.press(0, Command::Attack);
        let health = |g: &Game| g.life.entities.iter().find(|e| e.id == id).unwrap().health;
        assert_eq!(health(&g), 6);
        g.player.relocate([9.5, 116., 6.5]);
        for _ in 0..3 {
            assert!(
                g.actor
                    .journey
                    .contact(&mut g.world, g.player.feet)
                    .is_none()
            );
            g.wait(1);
        }
        let trip = g
            .actor
            .journey
            .contact(&mut g.world, g.player.feet)
            .unwrap();
        outside.wait(clock);
        outside
            .life
            .gates
            .push(portals::build_gate(&mut outside.world, [8, 116, 6]));
        assert!(
            outside
                .life
                .ensure_gate(&mut outside.world, trip, std::iter::empty())
        );
        g.life
            .depart_world(&mut g.world, &mut g.actor, g.player.feet);
        let group = g.life.gate_guests(&mut g.world, &g.actor, trip).unwrap();
        outside.life.bring_homes(g.life.take_homes(&g.actor));
        let feet = outside.life.arrive(&mut outside.world, &mut g.actor, trip);
        group.arrive(
            &mut g.life,
            &mut outside.life,
            &mut outside.world,
            feet,
            &[feet],
        );
        std::mem::swap(&mut outside.actor, &mut g.actor);
        outside.player.relocate(feet);
        outside.reload();
        assert_eq!(health(&outside), 6);
        face_mount(&mut outside, id, 0.7);
        outside.press(0, Command::Attack);
        assert_eq!(health(&outside), 6, "arrival at {clock}");
        outside.wait(2);
        outside.reload();
        outside.wait(2);
        face_mount(&mut outside, id, 0.7);
        outside.press(0, Command::Attack);
        assert_eq!(health(&outside), 6, "ninth tick at {clock}");
        outside.reload();
        face_mount(&mut outside, id, 0.7);
        outside.press(0, Command::Attack);
        assert_eq!(health(&outside), 5, "after recovery at {clock}");
    }
}

#[test]
fn juvenile_gold_follows_conversion() {
    for paid in [false, true] {
        let (mut g, id) = gold_market(Body::Young(Creature::Piglin));
        let command = if paid { Command::Toss } else { Command::Use };
        if paid {
            g.player.pitch = -0.1;
        }
        g.press(0, command);
        g.wait(210);
        g.reload();
        check_market_hands(&g, id, false, paid);
        let remaining = stack(266, if paid { 1 } else { 2 });
        g.inventory(&[remaining]);
        g.wait(89);
        assert_eq!(g.life.time, 300);
        let child = |g: &Game, kind| {
            g.life
                .entities
                .iter()
                .any(|e| e.id == id && matches!(e.body, Body::Young(k) if k==kind))
        };
        assert!(child(&g, Creature::Piglin));
        g.reload();
        g.wait(1);
        g.reload();
        assert!(child(&g, Creature::Pigman));
        check_market_hands(&g, id, false, paid);
        face_mount(&mut g, id, 0.5);
        g.press(0, Command::Use);
        g.wait(121);
        g.reload();
        check_market_hands(&g, id, false, paid);
        g.inventory(&[remaining]);
    }
}

#[test]
fn nether_guests_wait_for_a_ready_partner() {
    use rustcraft_survival::travel::Dimension;
    use rustcraft_voxel::portals;

    // A paid Piglin in the Overworld enters a gate without a player trip.
    let (mut outside, id) = gold_market(Body::Creature(Creature::Piglin));
    outside.press(0, Command::Use);
    outside.inventory(&[stack(266, 1)]);
    let gate = portals::build_gate(&mut outside.world, [8, 116, 5]);
    outside.life.gates.push(gate);
    let mut home = Game::new(77);
    home.world = World::with_generator(77, outside.world.generator().nether());
    home.actor.journey.dimension = Dimension::Nether;
    home.actor.owner = 43;
    let cross = |outside: &mut Game, home: &mut Game| {
        outside.wait(1);
        let groups = outside.life.walking_guests(&outside.world);
        assert_eq!(groups.len(), 1);
        for group in groups {
            assert_eq!(group.destination(), Dimension::Nether);
            group.arrive_loaded(
                &mut outside.life,
                &mut home.life,
                &mut home.world,
                &[home.player.feet],
            );
        }
    };
    let before = home.world.loaded_count();
    cross(&mut outside, &mut home);
    assert_eq!(home.world.loaded_count(), before);
    assert!(home.life.entities.is_empty());
    outside.reload();
    check_market_hands(&outside, id, true, false);

    let partner = portals::build_gate(&mut home.world, [8, 116, 5]);
    home.life.gates.push(partner);
    home.world.set(9, 118, 5, Block::Air);
    cross(&mut outside, &mut home);
    assert!(home.life.entities.is_empty());
    check_market_hands(&outside, id, true, false);
    home.world.set(9, 118, 5, Block::NetherPortal);
    // A persisted gate alone cannot wake its destination.
    home.reload();
    assert_eq!(home.world.loaded_count(), 0);
    cross(&mut outside, &mut home);
    assert!(home.life.entities.is_empty());
    assert_eq!(home.world.loaded_count(), 0);
    check_market_hands(&outside, id, true, false);
    outside.reload();
    assert_eq!(home.world.get(9, 118, 5), Block::NetherPortal);
    cross(&mut outside, &mut home);
    assert_eq!(outside.actor.journey.dimension, Dimension::Overworld);
    assert!(!outside.life.entities.iter().any(|e| e.id == id));
    assert_eq!(home.life.entities.len(), 1);
    home.reload();
    assert_eq!(home.life.entities[0].form, Form::Natural);
    check_market_hands(&home, id, true, false);
    home.actor.gear.armor[0] = stack(314, 1);
    home.wait(60);
    home.reload();
    home.wait(55);
    check_market_hands(&home, id, true, false);
    home.wait(1);
    check_market_hands(&home, id, false, false);
    assert_eq!(market_drops(&home).len(), 1);
    assert!(market_drops(&outside).is_empty());
}
