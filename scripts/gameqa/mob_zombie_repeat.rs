fn juvenile_swings(distance: f32, retreat: bool, restore: bool) -> Vec<(u64, u8)> {
    use rustcraft_survival::life::MobSignal;
    let mut g = zombie_route_arena(true, distance);
    let id = g.life.entities[0].id;
    let mut swings = Vec::new();
    for tick in 1..=200 {
        if restore && (150..=151).contains(&tick) {
            g.reload();
        }
        if let Some(&(first, _)) = swings.first() {
            g.player.feet[2] = if !retreat {
                13.5
            } else if tick <= first + 8 {
                16.5
            } else {
                12.5
            };
            if restore && (tick == first + 1 || (first + 9..=first + 10).contains(&tick)) {
                g.reload();
            }
        }
        g.wait(1);
        let zombie = g
            .life
            .visible(g.player.feet)
            .into_iter()
            .find(|m| m.id == id)
            .unwrap();
        if zombie.mob_signal() == MobSignal::Strike(0) {
            swings.push((tick, g.actor.vitals.health));
            if swings.len() == 3 {
                break;
            }
        }
    }
    swings
}

#[test]
fn zombie_repeat_changing_destination_after_the_short_path_keeps_recovery() {
    for retreat in [false, true] {
        for restore in [false, true] {
            assert_eq!(
                juvenile_swings(35., retreat, restore),
                [(151, 17), (171, 14), (191, 11)],
                "retreat={retreat} restore={restore}"
            );
        }
    }
}

#[test]
fn zombie_repeat_arrival_in_reach_can_still_restart_after_moving() {
    // The same final node can instead be reached inside striking distance.
    // Its first hit belongs to the old pursuit.
    assert_eq!(
        juvenile_swings(34.501, false, true),
        [(149, 17), (159, 14), (179, 11)]
    );
}

#[test]
fn zombie_repeat_turning_back_and_immune_contacts_survive_a_checkpoint() {
    for restore in [false, true] {
        // The earlier restart is inside hurt immunity. Returning across
        // the same approach instead gives the zombie time to turn around.
        assert_eq!(
            juvenile_swings(10., false, restore),
            [(56, 17), (65, 17), (85, 14)]
        );
        assert_eq!(
            juvenile_swings(10., true, restore),
            [(56, 17), (73, 14), (93, 11)]
        );
        // Here the step that spends the old goal's attack also finishes
        // the short route, just before a new decision and a moving target.
        assert_eq!(
            juvenile_swings(34.75, false, restore),
            [(150, 17), (155, 17), (171, 14)]
        );
        assert_eq!(
            juvenile_swings(34.75, true, restore),
            [(150, 17), (159, 17), (171, 14)]
        );
    }
}

#[test]
fn zombie_repeat_cover_on_arrival_denies_the_saved_swing() {
    let mut g = zombie_route_arena(true, 35.);
    g.wait(150);
    let gap = g.player.feet[2] - g.life.entities[0].at[2];
    assert!((1.35..1.36).contains(&gap));
    assert_eq!(g.actor.vitals.health, 20);

    g.player.feet[2] += 1.;
    for x in 5..=11 {
        for y in 116..=119 {
            g.world.set(x, y, 12, Block::Stone);
        }
    }
    g.reload();
    g.wait(40);
    assert_eq!(g.actor.vitals.health, 20);
    assert!(g.life.entities[0].at[2] < 12.);
    for x in 5..=11 {
        for y in 116..=119 {
            g.world.set(x, y, 12, Block::Air);
        }
    }
    g.reload();
    g.wait(60);
    assert!(g.actor.vitals.health < 20);
}
