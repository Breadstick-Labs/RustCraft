use rustcraft_survival::life::{Explorer, Life};
use rustcraft_voxel::{Block::*, Generator, World, player::Player};

// A 60 Hz controller can cross the chunk boundary between landing on the
// last plot of one row and the next 20 Hz survival tick.
fn approach() -> (World, Player, Life, Explorer) {
    let mut world = World::with_generator(77, Generator::End);
    for x in 13..=17 {
        world.set(x, 87, 0, Stone);
        world.set(x, 88, 0, Farmland);
    }
    let mut player = Player::new(77);
    player.yaw = 0.;
    player.relocate([14.2432, 90.9375, 0.5]);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    for frame in 1..=60 {
        player.step(&mut world, [1., 0.].into(), false, 1. / 60.);
        if player.grounded() {
            assert_eq!(player.feet[0].floor(), 15.);
            assert_eq!(player.feet[1], 88.9375);
            return (world, player, life, actor);
        }
        if frame % 3 == 1 {
            life.time += 1;
            life.tick_avatar(&mut world, &mut actor, &mut player, true);
        }
    }
    panic!("missed the field");
}

#[test]
fn walking_across_a_chunk_boundary_after_landing_only_tramples_the_first_plot() {
    for delay in [0, 1, 2, 5] {
        let (mut world, mut player, mut life, mut actor) = approach();
        for _ in 0..delay {
            player.step(&mut world, [1., 0.].into(), false, 1. / 60.);
        }
        if delay != 0 {
            assert_eq!(player.feet[0].floor(), 16.);
        }
        if delay == 2 {
            player = serde_json::from_slice(&serde_json::to_vec(&player).unwrap()).unwrap();
        }
        life.time += 1;
        life.tick_avatar(&mut world, &mut actor, &mut player, true);
        assert_eq!(world.get(15, 88, 0), Dirt, "delay {delay}");
        assert_eq!(world.get(16, 88, 0), Farmland);
        // A player who has walked entirely off the first plot needs no lift.
        assert_eq!(player.feet[1], if delay == 5 { 88.9375 } else { 89. });
        assert!(!player.obstructed_by_edit(&world));
        world.set(15, 88, 0, Farmland);
        life.time += 1;
        life.tick_avatar(&mut world, &mut actor, &mut player, false);
        assert_eq!(world.get(15, 88, 0), Farmland);
        assert_eq!(world.get(16, 88, 0), Farmland);
    }
}

#[test]
fn a_missing_or_distant_saved_landing_cannot_target_the_current_row() {
    for old_save in [false, true] {
        let (mut world, player, mut life, mut actor) = approach();
        let mut saved = serde_json::to_value(player).unwrap();
        let descent = saved["descent"].as_object_mut().unwrap();
        if old_save {
            descent.remove("field_landing");
        } else {
            descent.insert("field_landing".into(), serde_json::json!([13, 0]));
        }
        let mut player = serde_json::from_value(saved).unwrap();
        life.tick_avatar(&mut world, &mut actor, &mut player, false);
        assert_eq!(world.get(15, 88, 0), Farmland);
        assert_eq!(world.get(13, 88, 0), Farmland);
    }
}

#[test]
fn only_the_landing_plot_loses_its_crop_and_drops_one_harvest() {
    use rustcraft_survival::life::Body;
    let (mut world, mut player, mut life, mut actor) = approach();
    for x in 15..=16 {
        world.set(x, 89, 0, Wheat);
        world.set(x, 89, 1, Glowstone);
    }
    player.step(&mut world, [1., 0.].into(), false, 1. / 60.);
    assert_eq!(player.feet[0].floor(), 16.);
    for _ in 0..3 {
        life.tick_players(&mut world, [(&actor, &player)]);
        life.tick_avatar(&mut world, &mut actor, &mut player, false);
    }
    assert_eq!(world.get(15, 89, 0), Air);
    assert_eq!(world.get(16, 89, 0), Wheat);
    let mut harvest = 0;
    for entity in &life.entities {
        if let Body::Drop(stack) = entity.body
            && stack.id == 296
        {
            harvest += u16::from(stack.count);
        }
    }
    assert_eq!(harvest, 1);
}

#[test]
fn the_nearest_supporting_plot_wins_even_when_the_center_is_over_air() {
    for (x, z, cells, expected) in [
        (16.15, 0.5, &[(15, 0, Farmland)][..], Some([15, 0])),
        (15.85, 0.5, &[(16, 0, Farmland)], Some([16, 0])),
        (16.15, -0.15, &[(15, 0, Farmland)], Some([15, 0])),
        (16.3, 0.5, &[(15, 0, Farmland)], None),
        (
            15.95,
            0.5,
            &[(15, 0, Farmland), (16, 0, Farmland)],
            Some([15, 0]),
        ),
        // At a seam, ties prefer larger Z, then larger X.
        (
            16.,
            0.5,
            &[(15, 0, Farmland), (16, 0, Farmland)],
            Some([16, 0]),
        ),
        (
            16.,
            0.,
            &[(15, 0, Farmland), (16, -1, Farmland)],
            Some([15, 0]),
        ),
        // An equally high path may win even with a plot underfoot.
        (
            16.,
            0.5,
            &[(15, 0, Farmland), (16, 0, DirtPath)],
            Some([16, 0]),
        ),
        (
            16.15,
            0.5,
            &[(15, 0, Farmland), (16, 0, DirtPath)],
            Some([16, 0]),
        ),
        (
            16.15,
            0.5,
            &[(15, 0, DirtPath), (16, 0, Farmland)],
            Some([16, 0]),
        ),
    ] {
        let mut world = World::with_generator(77, Generator::Void);
        for &(cx, cz, block) in cells {
            world.set(cx, 88, cz, block);
        }
        let mut player = Player::new(77);
        player.relocate([x, 90.9375, z]);
        let mut actor = Explorer::default();
        let mut life = Life::default();
        for _ in 0..24 {
            player.step(&mut world, Default::default(), false, 0.05);
            life.time += 1;
            life.tick_avatar(&mut world, &mut actor, &mut player, false);
            if player.grounded() {
                break;
            }
        }
        assert_eq!(player.grounded(), expected.is_some(), "{x},{z}");
        assert!(!player.obstructed_by_edit(&world), "{x},{z}");
        for &(cx, cz, block) in cells {
            let trampled = block == Farmland && expected == Some([cx, cz]);
            assert_eq!(
                world.get(cx, 88, cz),
                if trampled { Dirt } else { block },
                "{x},{z} at {cx},{cz}"
            );
        }
    }
}
