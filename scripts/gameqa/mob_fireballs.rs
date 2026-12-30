// Hold the caster in a flight corridor without moving either actor by hand.
fn fireball_lane(kind: Creature) -> Game {
    let mut g = Game::new(1905);
    for x in 5..=11 {
        for z in -15..=12 {
            for y in 115..=120 {
                let wall = matches!(y, 115 | 120) || matches!(x, 5 | 11);
                g.world
                    .set(x, y, z, if wall { Block::Stone } else { Block::Air });
            }
        }
    }
    g.life.entity(
        [8.5, 116., -7.5],
        Body::Creature(kind),
        if kind == Creature::Ghast { 10 } else { 20 },
    );
    g
}

#[test]
fn ghast_fireball_credits_only_a_direct_return_after_restart() {
    use rustcraft_survival::{life::ShotKind, progress::Goal};
    for (yaw, wall) in [(1., false), (0., true), (0., false)] {
        let mut g = fireball_lane(Creature::Ghast);
        g.wait(19);
        let shot = |g: &Game| {
            g.life.entities.iter().find_map(|e| match e.body {
                Body::Shot {
                    kind: ShotKind::Fireball,
                    velocity,
                } => Some((e.id, velocity)),
                _ => None,
            })
        };
        assert_eq!(shot(&g), None);
        g.wait(1);
        let (id, v) = shot(&g).unwrap();
        assert!((0.098..0.1).contains(&v[2]));
        g.wait(14);
        g.reload();
        g.player.yaw = yaw;
        g.press(0, Command::Attack);
        let (return_id, v) = shot(&g).unwrap();
        assert_eq!(return_id, id);
        assert_eq!(v[2] < 0., yaw == 0.);
        if wall {
            g.world.set(8, 117, 1, Block::Stone);
        }
        g.reload();
        g.wait(15);
        let kill = yaw == 0. && !wall;
        assert_eq!(shot(&g), None);
        assert_eq!(g.actor.vitals.health, if yaw == 0. { 20 } else { 14 });
        assert_eq!(
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::Ghast))),
            !kill
        );
        g.reload();
        g.wait(2);
        assert_eq!(g.actor.journal.kills, u32::from(kill));
        // A return in the Overworld needs no earlier Nether visit.
        assert!(!g.actor.journal.has(Goal::Nether));
        for goal in [Goal::ReturnFire, Goal::UneasyAlliance, Goal::Enemy] {
            assert_eq!(g.actor.journal.has(goal), kill, "{goal:?}");
        }
        assert_eq!(g.actor.journal.count(Goal::Monsters), u32::from(kill));
    }
}

#[test]
fn ghast_arrow_return_uses_the_archers_aim_at_impact() {
    use rustcraft_survival::{life::ShotKind, progress::Goal};
    for turn in [false, true] {
        let mut g = fireball_lane(Creature::Ghast);
        g.actor.pack.items.belt[0] = Some(Stack::one(261));
        g.actor.gear.offhand = Some(Stack::one(262));
        g.player.pitch = 0.11;
        g.wait(8);
        g.press(0, Command::Use);
        g.wait(19);
        g.press(0, Command::ReleaseWeapon);
        g.reload();
        assert!(g.actor.gear.offhand.is_none());
        g.player.pitch = 0.;
        if turn {
            g.player.yaw = std::f32::consts::FRAC_PI_2;
        }
        let shot = |g: &Game| {
            g.life.entities.iter().find_map(|e| match e.body {
                Body::Shot {
                    kind: ShotKind::Fireball,
                    velocity,
                } => Some(velocity),
                _ => None,
            })
        };
        assert!(shot(&g).unwrap()[2] > 0.);
        let mut returned = false;
        for _ in 0..5 {
            g.wait(1);
            let v = shot(&g).unwrap();
            if v[2] < 0. || v[0].abs() > 1. {
                assert_eq!(v[0].abs() > 1., turn);
                let arrow = g
                    .life
                    .entities
                    .iter()
                    .find_map(|e| match e.body {
                        Body::Thrown {
                            item: 262,
                            velocity,
                        } => Some(velocity),
                        _ => None,
                    })
                    .unwrap();
                assert!((0.2..0.31).contains(&arrow[2]));
                returned = true;
                break;
            }
        }
        assert!(returned);
        g.reload();
        g.wait(15);
        assert_eq!(shot(&g), None);
        assert_eq!(g.actor.journal.kills, u32::from(!turn));
        assert_eq!(g.actor.journal.has(Goal::ReturnFire), !turn);
        assert_eq!(g.actor.journal.has(Goal::UneasyAlliance), !turn);
        assert!(!g.actor.journal.has(Goal::Nether));
    }
}

#[test]
fn blaze_next_volley_waits_for_clear_recovery_across_restarts() {
    use rustcraft_survival::life::ShotKind;
    for (covered, next) in [(false, 239), (true, 248)] {
        let mut g = fireball_lane(Creature::Blaze);
        let mut shots = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for t in 1..=next {
            if covered && matches!(t, 74 | 88) {
                for x in 6..=10 {
                    for y in 116..=119 {
                        g.world
                            .set(x, y, 4, if t == 74 { Block::Stone } else { Block::Air });
                    }
                }
            }
            g.wait(1);
            if matches!(t, 74 | 178) {
                g.reload();
            }
            for e in &g.life.entities {
                if matches!(
                    e.body,
                    Body::Shot {
                        kind: ShotKind::SmallFireball,
                        ..
                    }
                ) && seen.insert(e.id)
                {
                    shots.push(t);
                }
            }
        }
        assert_eq!(shots, [61, 67, 73, next]);
        assert!(g.actor.vitals.health > 0);
    }
}

#[test]
fn ghast_fireball_breaks_a_glass_screen_and_can_light_the_floor() {
    use rustcraft_survival::life::ShotKind;
    for wall in [Block::Stone, Block::Glass] {
        let mut g = fireball_lane(Creature::Ghast);
        g.wait(20);
        let flight = |g: &Game| {
            g.life.entities.iter().any(|e| {
                matches!(
                    e.body,
                    Body::Shot {
                        kind: ShotKind::Fireball,
                        ..
                    }
                )
            })
        };
        assert!(flight(&g));
        for x in 6..=10 {
            for y in 116..=119 {
                g.world.set(x, y, 5, wall);
            }
        }
        g.reload();
        for _ in 0..20 {
            g.wait(1);
            if !flight(&g) {
                break;
            }
        }
        assert!(!flight(&g));
        assert_eq!(g.actor.vitals.health, 20);
        g.reload();
        let broken = g.world.get(8, 117, 5) != wall;
        assert_eq!(broken, wall == Block::Glass);
        let lit = (6..=10).any(|x| (3..=7).any(|z| g.world.get(x, 116, z) == Block::Fire));
        assert_eq!(lit, wall == Block::Glass);
        assert_eq!(g.actor.journal.kills, 0);
    }
}
