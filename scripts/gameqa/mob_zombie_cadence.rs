fn zombie_approach(young: bool, distance: f32) -> Game {
    use rustcraft_survival::Difficulty;
    let mut g = Game::new(11241);
    g.life.rules.difficulty = Difficulty::Normal;
    g.life.rules.advance_time = false;
    g.life.set_world_time(15_000);
    g.player.relocate([8.5, 116., 12.5]);
    let body = if young {
        Body::Young(Creature::Zombie)
    } else {
        Body::Creature(Creature::Zombie)
    };
    g.life.entity([8.5, 116., 12.5 - distance], body, 20);
    g
}

fn zombie_encounter(young: bool, distance: f32, restore: bool) -> Vec<(u64, u8)> {
    use rustcraft_survival::life::MobSignal;
    let mut g = zombie_approach(young, distance);
    let id = g.life.entities[0].id;
    let mut strikes = Vec::new();
    let mut arrived = false;
    while g.life.time < 180 {
        let at = g.life.entities[0].at;
        g.wait(1);
        let zombie = g
            .life
            .visible(g.player.feet)
            .into_iter()
            .find(|e| e.id == id)
            .unwrap();
        if zombie.mob_signal() == MobSignal::Strike(0) {
            strikes.push((g.life.time, g.actor.vitals.health));
            if strikes.len() == 3 {
                break;
            }
        }
        if restore && !arrived && (at[2] - g.player.feet[2]).abs() < 0.45 {
            arrived = true;
            g.reload();
            assert_eq!(strikes.len(), 1);
        }
    }
    assert!(arrived || !restore);
    assert_eq!(strikes.len(), 3);
    strikes
}

#[test]
fn zombie_cadence_restarts_at_the_end_of_a_long_approach() {
    for restore in [false, true] {
        assert_eq!(
            zombie_encounter(false, 10., restore),
            [(96, 17), (107, 14), (127, 11)]
        );
    }
}

#[test]
fn zombie_cadence_short_route_and_juvenile_hurt_recovery() {
    let close = zombie_encounter(false, 1., false);
    assert_eq!(close[1].0 - close[0].0, 20);
    assert_eq!(close[2].0 - close[1].0, 20);
    for restore in [false, true] {
        let young = zombie_encounter(true, 10., restore);
        assert!(young[1].0 - young[0].0 < 10, "{young:?}");
        assert_eq!(young[0].1, 17);
        assert_eq!(young[1].1, 17);
        assert_eq!(young[2], (young[1].0 + 20, 14));
    }
}

#[test]
fn zombie_cadence_sidestep_keeps_the_route_open() {
    use rustcraft_survival::life::MobSignal;
    let mut g = zombie_approach(false, 10.);
    g.wait(96);
    assert_eq!(g.actor.vitals.health, 17);
    let loaded = g.world.loaded_count();
    for _ in 0..12 {
        g.player.step(&mut g.world, [1., 0.].into(), false, 0.05);
        g.wait(1);
        assert_ne!(
            g.life.visible(g.player.feet)[0].mob_signal(),
            MobSignal::Strike(0)
        );
    }
    assert!(g.player.feet[0] > 10.5);
    assert_eq!(g.actor.vitals.health, 17);
    assert_eq!(g.world.loaded_count(), loaded);
    g.reload();
    g.wait(25);
    assert_eq!(g.actor.vitals.health, 14);
}
