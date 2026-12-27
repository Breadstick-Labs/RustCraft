fn wither_state(g: &Game) -> Option<(u64, u16, u8)> {
    g.life.visible(g.player.feet).iter().find_map(|e| {
        matches!(e.body, Body::Creature(Creature::Wither)).then_some((
            e.id,
            e.health,
            e.form.spawn_ticks(),
        ))
    })
}

#[test]
fn wither_frame_charges_then_blasts_once() {
    use rustcraft_survival::{Difficulty, progress::Mode};
    for (base, difficulty, blocked) in [
        (Block::Dirt, Difficulty::Normal, false),
        (Block::SoulSand, Difficulty::Normal, true),
        (Block::SoulSoil, Difficulty::Peaceful, false),
        (Block::SoulSand, Difficulty::Normal, false),
        (Block::SoulSoil, Difficulty::Hard, false),
    ] {
        let mut g = Game::new(146);
        g.life.rules.difficulty = difficulty;
        g.life.rules.mob_griefing = false;
        for x in 7..=9 {
            g.world.set(
                x,
                115,
                5,
                if x == 8 {
                    base
                } else if blocked {
                    Block::Dirt
                } else {
                    Block::Air
                },
            );
            g.world.set(x, 116, 5, Block::SoulSoil);
            if x != 8 {
                g.world.set(x, 117, 5, Block::WitherSkeletonSkullN);
            }
        }
        g.actor.pack.items.belt[0] = stack(4325, 1);
        g.player.pitch = -0.205;
        assert_eq!(g.press(0, Command::Use).changed, Some([8, 117, 5]));
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.reload();
        if base == Block::Dirt || difficulty == Difficulty::Peaceful || blocked {
            assert_eq!(wither_state(&g), None);
            assert_eq!(g.world.get(8, 115, 5), base);
            assert_eq!(g.world.get(8, 117, 5).launch_id(), 4325);
            continue;
        }
        let (id, hp, charge) = wither_state(&g).unwrap();
        assert_eq!((hp, charge), (100, 220));
        for x in 7..=9 {
            for y in 115..=117 {
                assert_eq!(g.world.get(x, y, 5), Block::Air);
            }
        }
        g.actor.pack.items.belt[0] = stack(276, 1);
        g.player.pitch = 0.;
        g.press(0, Command::Attack);
        assert_eq!(wither_state(&g), Some((id, 100, 219)));
        g.wait(9);
        assert_eq!(wither_state(&g), Some((id, 110, 210)));
        g.wait(209);
        assert_eq!(wither_state(&g), Some((id, 300, 1)));
        assert!(g.life.blasts().is_empty());
        let creative = difficulty == Difficulty::Hard;
        if creative {
            g.actor.mode = Mode::Creative;
        }
        g.reload();
        g.wait(1);
        assert_eq!(g.life.blasts().len(), 1);
        assert_eq!(g.life.blasts()[0].power, 7.);
        assert_eq!(g.actor.vitals.health == 20, creative);
        g.reload();
        g.wait(1);
        assert_eq!(wither_state(&g), Some((id, 300, 0)));
        assert!(g.life.blasts().is_empty());
    }
}

#[test]
fn wither_armor_opens_to_melee() {
    for hp in [149, 150, 151] {
        let mut g = Game::new(212);
        g.life.rules.mob_griefing = false;
        for z in 4..=6 {
            g.world.set(8, 120, z, Block::Stone);
        }
        g.life
            .entity([8.5, 116., 5.9], Body::Creature(Creature::Wither), hp);
        g.actor.pack.items.belt[..3].copy_from_slice(&[
            stack(261, 1),
            stack(262, 1),
            stack(276, 1),
        ]);
        g.press(0, Command::Use);
        g.wait(9);
        g.press(0, Command::ReleaseWeapon);
        assert_eq!(g.actor.pack.items.belt[1], None);
        g.reload();
        g.wait(3);
        let (id, after, _) = wither_state(&g).unwrap();
        assert_eq!(after < hp, hp > 150, "start {hp}, after arrow {after}");
        if hp > 150 {
            continue;
        }
        g.player.slot = 2;
        g.wait(10);
        g.press(2, Command::Attack);
        assert!(wither_state(&g).unwrap().1 < after);
        g.reload();
        assert_eq!(wither_state(&g).unwrap().0, id);
    }
    let mut g = Game::new(213);
    g.life
        .entity([8.5, 116., 5.9], Body::Creature(Creature::Wither), 1);
    g.actor.pack.items.belt[0] = stack(276, 1);
    g.wait(10);
    g.press(0, Command::Attack);
    for _ in 0..2 {
        g.reload();
        g.wait(1);
        assert_eq!(wither_state(&g), None);
        assert_eq!(
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s.id==689 && s.count==1))
                .count(),
            1
        );
    }
}

// Wait for the caster to launch. Align only the last segment, preserving
// the original shooter across the checkpoint.
fn wither_approach(
    kind: rustcraft_survival::life::ShotKind,
    at: [f32; 3],
    velocity: [f32; 3],
) -> Game {
    let mut g = fireball_lane(Creature::Wither);
    g.life.rules.mob_griefing = false;
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
    g.life.entities[0].health = 200;
    for _ in 0..90 {
        g.wait(1);
        if g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Shot { .. }))
        {
            break;
        }
    }
    let e = g
        .life
        .entities
        .iter_mut()
        .find(|e| matches!(e.body, Body::Shot { .. }))
        .unwrap();
    e.at = at;
    e.body = Body::Shot { kind, velocity };
    g
}

fn wither_dropped_roses(g: &Game) -> usize {
    let flower = placement::pick(Block::WitherRose).unwrap();
    g.life
        .entities
        .iter()
        .filter(|e| matches!(e.body,Body::Drop(s) if s==flower))
        .count()
}

#[test]
fn wither_skulls_and_the_last_attacker() {
    use rustcraft_survival::life::ShotKind;
    for kind in [ShotKind::Skull, ShotKind::BlueSkull] {
        for hp in [1, 9, 10] {
            let mut g = wither_approach(kind, [7.5, 116.7, 6.5], [2.2, 0., 0.]);
            let (_, before, _) = wither_state(&g).unwrap();
            g.world.set(9, 115, 6, Block::Grass);
            g.life
                .entity([9.5, 116., 6.5], Body::Creature(Creature::Cow), hp);
            g.reload();
            g.wait(1);
            assert_eq!(g.life.blasts().len(), 1);
            assert!(g.life.blasts()[0].broken.is_empty());
            assert_eq!(
                wither_state(&g).unwrap().1,
                before + if hp == 1 { 5 } else { 0 }
            );
            let cow = |g: &Game| {
                g.life.entities.iter().find_map(|e| {
                    matches!(e.body, Body::Creature(Creature::Cow)).then_some(e.health)
                })
            };
            assert_eq!(cow(&g), (hp > 1).then(|| hp - 8));
            g.reload();
            assert_eq!(g.world.get(9, 116, 6), Block::Air);
            assert_eq!(wither_dropped_roses(&g), usize::from(hp == 1));
            if hp == 1 {
                continue;
            }
            g.wait(20);
            assert_eq!(cow(&g), Some(hp - 8));
            g.reload();
            g.wait(1);
            assert_eq!(cow(&g), (hp == 10).then_some(1));
            assert_eq!(wither_dropped_roses(&g), usize::from(hp == 9));
        }
    }
}

#[test]
fn wither_dispenser_preserves_the_last_attacker() {
    use rustcraft_survival::life::ShotKind;
    for kind in [ShotKind::Skull, ShotKind::BlueSkull] {
        for hit in [false, true] {
            for (item, remaining) in [(262, 1), (262, 2), (582, 1), (590, 1), (723, 1)] {
                let mut g = if hit {
                    wither_approach(kind, [8.5, 117., 6.6], [0., 0., 2.2])
                } else {
                    // Fire the same shot into a distant wall instead.
                    wither_approach(kind, [6.5, 117., 0.5], [-2.2, 0., 0.])
                };
                g.actor.vitals.health = remaining + if hit { 8 } else { 0 };
                g.reload();
                g.wait(1);
                assert_eq!(g.life.blasts().len(), 1);
                assert_eq!(g.actor.vitals.health, remaining);
                g.reload();
                g.wait(8);
                let dispenser = [8, 117, 10];
                let lever = [8, 118, 10];
                for (p, block) in [(dispenser, Block::Dispenser), (lever, Block::Lever)] {
                    g.world.set(p[0], p[1], p[2], block);
                    g.life
                        .machines
                        .edit(&mut g.world, p, [0., 0., -1.], [0, -1, 0]);
                }
                assert!(
                    g.life
                        .machines
                        .load_dispenser(&mut g.world, dispenser, item, 0, 64)
                );
                g.life.machines.interact(&mut g.world, lever, g.life.time);
                g.wait(3);
                g.reload();
                g.wait(1);
                assert_eq!(g.actor.vitals.health, remaining);
                g.wait(1);
                assert_eq!(g.actor.vitals.health, 0);
                g.reload();
                assert_eq!(
                    wither_dropped_roses(&g),
                    usize::from(hit),
                    "{kind:?} hp={remaining} item={item}"
                );
            }
        }
    }
}
