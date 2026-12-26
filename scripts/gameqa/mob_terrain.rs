#[test]
fn mob_griefing_changes_the_crater_without_changing_the_hit() {
    for griefing in [true, false] {
        let mut g = Game::new(37);
        g.life.rules.mob_griefing = griefing;
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        g.world.set(9, 116, 5, Block::Glass);
        g.life
            .entity([8.5, 116., 5.75], Body::Creature(Creature::Creeper), 20);
        let id = g.life.entities[0].id;
        g.wait(19);
        g.reload();
        g.wait(10);
        assert_eq!(g.actor.vitals.health, 20);
        assert_eq!(g.world.get(9, 116, 5), Block::Glass);
        g.wait(2);
        assert_eq!(g.actor.vitals.health, 2);
        assert!(!g.life.entities.iter().any(|e| e.id == id));
        g.reload();
        assert_eq!(g.life.rules.mob_griefing, griefing);
        assert_eq!(g.world.get(9, 116, 5) == Block::Glass, !griefing);
    }
}

#[test]
fn mob_griefing_protects_glass_from_ghast_fireballs_on_reload() {
    let mut g = fireball_lane(Creature::Ghast);
    g.life.rules.mob_griefing = false;
    g.wait(20);
    let live = |g: &Game| {
        g.life.entities.iter().any(|e| {
            matches!(
                e.body,
                Body::Shot {
                    kind: rustcraft_survival::life::ShotKind::Fireball,
                    ..
                }
            )
        })
    };
    assert!(live(&g));
    for x in 6..=10 {
        for y in 116..=119 {
            g.world.set(x, y, 5, Block::Glass);
        }
    }
    g.reload();
    g.wait(20);
    assert!(!live(&g));
    assert_eq!(g.actor.vitals.health, 20);
    g.reload();
    for x in 6..=10 {
        for y in 116..=119 {
            assert_eq!(g.world.get(x, y, 5), Block::Glass);
        }
        assert!((3..=7).all(|z| g.world.get(x, 116, z) != Block::Fire));
    }
}

#[test]
fn mob_griefing_preserves_blocks_but_spends_the_cube_and_its_payload() {
    for enabled in [true, false] {
        let (mut g, id) = sulfur_pen(false);
        g.life.rules.mob_griefing = enabled;
        g.actor.pack.items.belt[..2].copy_from_slice(&[stack(46, 1), stack(259, 1)]);
        g.press(0, Command::Use);
        g.press(1, Command::Use);
        g.wait(119);
        let [x, y, z] = g
            .life
            .entities
            .iter()
            .find(|e| e.id == id && e.health > 0)
            .unwrap()
            .at
            .map(|n| n.floor() as i32);
        g.world.set(x + 1, y, z, Block::Glass);
        g.reload();
        g.wait(1);
        assert!(g.life.entities.iter().any(|e| e.id == id));
        g.wait(1);
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| e.id == id || matches!(e.body,Body::Drop(s) if s.id==46))
        );
        assert!(g.actor.vitals.health < 20);
        assert_eq!(g.world.get(x + 1, y, z) == Block::Glass, !enabled);
    }
}
