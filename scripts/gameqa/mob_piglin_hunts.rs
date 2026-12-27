fn piglin_pen(body: Body) -> Game {
    // One of the shortest natural delays, with no ambient spawns or exposed lava.
    let mut g = Game::new(467);
    g.world = World::with_generator(467, rustcraft_voxel::Generator::RegionalNether);
    g.player.feet = [7.5, 109., 29.5];
    for x in 2..=13 {
        for z in (3..=11).chain(28..=30) {
            for y in 108..=113 {
                let wall = x == 2 || x == 13 || z == 3 || z == 11;
                g.world.set(
                    x,
                    y,
                    z,
                    if wall || y == 108 {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
        }
    }
    g.life.entity([6.5, 109., 7.5], body, 16);
    g
}

#[test]
fn piglin_hunts_wait_through_a_restart_and_spare_calves() {
    use Body::{Creature as Adult, Young};
    use rustcraft_survival::life::{Creature::*, Weapon};
    for (hunter, weapon, prey, attacked) in [
        (Adult(Piglin), Weapon::GoldenSword, Adult(Hoglin), true),
        (Adult(Piglin), Weapon::Crossbow, Adult(Hoglin), true),
        (Adult(Piglin), Weapon::GoldenSword, Young(Hoglin), false),
        (Young(Piglin), Weapon::Bare, Adult(Hoglin), false),
        (Adult(PiglinBrute), Weapon::GoldenAxe, Adult(Hoglin), false),
    ] {
        let mut g = piglin_pen(hunter);
        let e = &mut g.life.entities[0];
        e.kit = e.kit.with_weapon(weapon);
        g.life.entity([10.5, 109., 7.5], prey, 40);
        g.wait(599);
        g.reload();
        let health = |g: &Game| g.life.entities.iter().find(|e| e.id == 2).unwrap().health;
        assert_eq!(health(&g), 40);
        for _ in 0..160 {
            g.wait(1);
            if health(&g) < 40 {
                break;
            }
        }
        assert_eq!(
            health(&g) < 40,
            attacked,
            "{hunter:?} {weapon:?} vs {prey:?}"
        );
    }
}

#[test]
fn piglin_hunts_flee_visible_undead_and_only_lit_soul_campfires() {
    use Body::{Creature as Adult, Young};
    use rustcraft_survival::life::{Creature::*, MobSignal};
    for (kind, threat, fire, wall, retreats) in [
        (Adult(Piglin), Some(Pigman), Block::Air, false, true),
        (Adult(Piglin), Some(Pigman), Block::Air, true, false),
        (Adult(Piglin), Some(Zoglin), Block::Air, false, true),
        (Young(Piglin), Some(Pigman), Block::Air, false, true),
        (Young(Piglin), Some(WitherSkeleton), Block::Air, false, true),
        (
            Adult(Piglin),
            Some(WitherSkeleton),
            Block::Air,
            false,
            false,
        ),
        (Adult(PiglinBrute), Some(Pigman), Block::Air, false, false),
        (Adult(Piglin), None, Block::SoulCampfire, false, true),
        (Adult(Piglin), None, Block::UnlitSoulCampfire, false, false),
        (Adult(Piglin), None, Block::Campfire, false, false),
    ] {
        let mut g = piglin_pen(kind);
        if let Some(undead) = threat {
            g.life.entity([10.5, 109., 7.5], Body::Creature(undead), 40);
        }
        g.world.set(10, 109, 7, fire);
        if wall {
            for y in 109..=112 {
                g.world.set(8, y, 7, Block::Stone);
            }
        }
        g.wait(1);
        g.reload();
        g.wait(1);
        let view = g.life.visible(g.player.feet);
        let e = view.iter().find(|e| e.id == 1).unwrap();
        assert_eq!(
            e.mob_signal() == MobSignal::Flee,
            retreats,
            "{kind:?} {threat:?} {fire:?} wall={wall}"
        );
        if retreats {
            assert!(e.at[0] < 6.5);
        }
    }
}

#[test]
fn pigman_alarm_requires_a_surviving_hit() {
    use Creature::Pigman;
    for victim in [Body::Creature(Pigman), Body::Young(Pigman)] {
        for bow in [false, true] {
            for hp in [1, 20] {
                let mut g = Game::new(95);
                let young = matches!(victim, Body::Young(_));
                if bow {
                    g.actor.pack.items.belt[0] = stack(261, 1);
                    g.actor.gear.offhand = Some(Stack::one(262));
                    g.press(0, Command::Use);
                    g.wait(9);
                } else {
                    g.actor.pack.items.belt[0] = stack(276, 1);
                }
                g.life.entity([8.5, 116., 6.5], victim, hp);
                g.life.entity([11.5, 116., 8.5], Body::Creature(Pigman), 20);
                g.player.pitch = if young { -0.52 } else { -0.25 };
                if bow {
                    g.press(0, Command::ReleaseWeapon);
                    g.reload();
                    g.wait(3);
                } else {
                    g.press(0, Command::Attack);
                }
                let left = g.life.entities.iter().find(|e| e.id == 1).map(|e| e.health);
                assert!(
                    matches!((hp, left), (1, None) | (20, Some(1..=19))),
                    "{victim:?} bow={bow} hp={hp} left={left:?}"
                );
                g.reload();
                g.wait(36);
                let witness = g.life.entities.iter().find(|e| e.id == 2).unwrap();
                assert_eq!(
                    witness.at[0] < 9.5,
                    hp == 20,
                    "{victim:?} bow={bow} hp={hp}"
                );
                assert_eq!(g.actor.vitals.health < 20, hp == 20);
            }
        }
    }
}

// The victim is behind a waist-high wall. A second gate at the end of
// the passage lets a witness see the player without reaching them.
fn pigman_passage(end: i32) -> Game {
    let mut g = Game::new(95);
    for x in 7..=end + 1 {
        for z in 5..=9 {
            for y in 115..=118 {
                g.world.set(x, y, z, Block::Stone);
            }
        }
    }
    for y in 116..=117 {
        g.world.set(8, y, 6, Block::Air);
        for x in 8..=end {
            g.world.set(x, y, 8, Block::Air);
        }
    }
    g.world.set(8, 117, 7, Block::Air);
    g.world.set(end - 1, 116, 8, Block::Stone);
    let body = Body::Creature(Creature::Pigman);
    g.life.entity([8.5, 116., 6.5], body, 20);
    g.actor.pack.items.belt[0] = stack(276, 1);
    g.player.pitch = -0.25;
    g
}

fn open_pigman_gate(g: &mut Game, x: i32, z: i32) -> bool {
    assert_eq!(g.actor.vitals.health, 20);
    g.reload();
    for y in 116..=117 {
        g.world.set(x, y, z, Block::Air);
    }
    for _ in 0..160 {
        g.wait(1);
        if g.actor.vitals.health < 20 {
            return true;
        }
    }
    false
}

#[test]
fn pigman_witnesses_keep_watch_until_sight_is_lost() {
    for (end, covered, wait, attacks) in [
        (28, false, 10, true),
        (12, false, 620, true),
        (28, false, 620, true),
        (28, true, 100, true),
        (28, true, 1200, false),
    ] {
        let mut g = pigman_passage(end);
        g.life.entity(
            [end as f32 + 0.5, 116., 8.5],
            Body::Creature(Creature::Pigman),
            20,
        );
        g.press(0, Command::Attack);
        assert!((1..20).contains(&g.life.entities.iter().find(|e| e.id == 1).unwrap().health));
        g.wait(6);
        if covered {
            // Hide from both. A caller with sight can recruit again.
            g.world.set(8, 117, 7, Block::Stone);
            g.world.set(end - 1, 117, 8, Block::Stone);
        }
        g.wait(wait / 2);
        g.reload();
        g.wait(wait / 2);
        let hurt = open_pigman_gate(&mut g, end - 1, 8);
        let witness = g.life.entities.iter().find(|e| e.id == 2).unwrap();
        assert_eq!(
            hurt, attacks,
            "end={end} covered={covered} wait={wait} at={:?}",
            witness.at
        );
        if attacks {
            assert!(witness.at[0] < 10.);
        }
    }
}

#[test]
fn pigman_calls_reach_late_arrivals_while_the_attacker_is_visible() {
    for (hit, covered, attacks) in [
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ] {
        let mut g = pigman_passage(12);
        if hit {
            g.press(0, Command::Attack);
            assert!((1..20).contains(&g.life.entities.iter().find(|e| e.id == 1).unwrap().health));
        }
        g.wait(10);
        if covered {
            g.world.set(8, 117, 7, Block::Stone);
        }
        // The original hit never saw this witness. Keep restoring before
        // one call interval to reject a countdown reset on every load.
        // A juvenile can slip over the lower half of the gate.
        g.world.set(11, 117, 8, Block::Stone);
        g.life
            .entity([12.5, 116., 8.5], Body::Young(Creature::Pigman), 20);
        for _ in 0..3 {
            g.wait(50);
            g.reload();
        }
        g.world.set(8, 117, 7, Block::Stone);
        assert_eq!(
            open_pigman_gate(&mut g, 11, 8),
            attacks,
            "hit={hit} covered={covered}"
        );
    }
}

#[test]
fn pigman_remembers_a_direct_hit_longer_than_a_witness_report() {
    // A struck Pigman retains the attacker for 300 ticks behind cover
    // before its 400..=780 tick forgiveness interval starts counting down.
    for (wait, attacks) in [(1600, false), (620, true)] {
        let mut g = pigman_passage(12);
        g.press(0, Command::Attack);
        g.wait(10);
        g.world.set(8, 117, 7, Block::Stone);
        g.wait(180);
        g.reload();
        g.wait(wait - 180);
        assert_eq!(open_pigman_gate(&mut g, 8, 7), attacks, "wait={wait}");
    }
}

#[test]
fn pigman_witnesses_investigate_a_call_around_a_pillar() {
    for body in [
        Body::Creature(Creature::Pigman),
        Body::Young(Creature::Pigman),
    ] {
        for (hit, route) in [(false, true), (true, false), (true, true)] {
            let mut g = pigman_passage(12);
            // A two-block pillar hides the attacker from the witness. Open
            // one side to let it investigate the report and regain sight.
            for y in 116..=117 {
                g.world.set(10, y, 8, Block::Stone);
                g.world.set(11, y, 8, Block::Air);
                if route {
                    for x in 8..=12 {
                        g.world.set(x, y, 9, Block::Air);
                        g.world.set(x, y, 10, Block::Stone);
                    }
                }
            }
            g.life.entity([12.5, 116., 8.5], body, 20);
            if hit {
                g.press(0, Command::Attack);
            }
            g.reload();
            for _ in 0..75 {
                g.wait(1);
                if g.actor.vitals.health < 20 {
                    break;
                }
            }
            assert_eq!(
                g.actor.vitals.health < 20,
                hit && route,
                "{body:?} hit={hit} route={route}"
            );
        }
    }
}
