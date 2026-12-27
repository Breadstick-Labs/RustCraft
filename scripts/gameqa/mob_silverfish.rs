#[test]
fn silverfish_call_only_if_they_survive_the_hit() {
    for (hp, delay) in [(1, 0), (8, 0), (8, 1)] {
        let mut g = Game::new(113);
        let home = [10, 115, 6];
        g.world.set(10, 115, 6, Block::InfestedStone);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Silverfish), hp);
        let id = g.life.entities[0].id;
        g.player.pitch = -0.68;
        g.wait(delay);
        g.press(0, Command::Attack);
        let bugs = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| e.health > 0 && matches!(e.body, Body::Creature(Creature::Silverfish)))
                .count()
        };
        let survived = hp > 1;
        assert_eq!(bugs(&g), usize::from(survived));
        if survived {
            let hit = g.life.entities.iter().find(|e| e.id == id).unwrap();
            assert!(hit.health < hp);
        }
        g.wait(9);
        g.reload();
        g.wait(10 - delay);
        assert_eq!(g.world.loaded_block(home), Some(Block::InfestedStone));
        g.wait(1);
        assert_eq!(
            g.world.loaded_block(home),
            Some(if survived {
                Block::Air
            } else {
                Block::InfestedStone
            })
        );
        g.reload();
        g.wait(8);
        assert_eq!(bugs(&g), if survived { 2 } else { 0 });
    }
}

#[test]
fn silverfish_mining_checks_silk_touch_before_releasing_a_resident() {
    for silk in [true, false] {
        let mut g = Game::new(99);
        g.world.set(8, 116, 6, Block::InfestedStone);
        let mut pick = Stack::one(278);
        if silk {
            pick.enchant(
                (0..2048)
                    .filter_map(|s| rustcraft_survival::enchant::roll(278, 30, s))
                    .find(|effects| effects.level(33) == 1)
                    .unwrap(),
            );
        }
        g.actor.pack.items.belt[0] = Some(pick);
        g.player.pitch = -0.5;
        g.reload();
        for _ in 0..10 {
            g.press(0, Command::Attack);
            if g.world.get(8, 116, 6) == Block::Air {
                break;
            }
        }
        assert_eq!(g.world.get(8, 116, 6), Block::Air);
        g.reload();
        let n = g
            .life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Silverfish)))
            .count();
        assert_eq!(n, usize::from(!silk));
        assert_eq!(
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(1))),
            silk
        );
    }
}

#[test]
fn silverfish_alarm_waits_for_simulation_to_resume() {
    let mut g = Game::new(113);
    g.world.set(10, 115, 6, Block::InfestedStone);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Silverfish), 8);
    g.player.pitch = -0.68;
    g.press(0, Command::Attack);
    g.wait(4);
    g.reload();
    let near = g.player.feet;
    g.player.feet[0] += 105.;
    g.wait(31);
    g.reload();
    g.player.feet = near;
    g.wait(15);
    assert_eq!(g.world.get(10, 115, 6), Block::InfestedStone);
    g.wait(1);
    assert_eq!(g.world.get(10, 115, 6), Block::Air);
}

#[test]
fn silverfish_burrow_only_in_available_hosts_before_a_player_can_be_seen() {
    use rustcraft_survival::progress::Mode;
    for (floor, protected, hidden, burrows) in [
        (Block::Stone, false, true, true),
        (Block::Andesite, false, true, false),
        (Block::Stone, true, true, false),
        (Block::Stone, false, false, false),
    ] {
        let mut g = Game::new(7);
        g.actor.mode = if hidden {
            Mode::Creative
        } else {
            Mode::Survival
        };
        g.life.rules.mob_griefing = !protected;
        g.life.set_world_time(15000);
        g.world.set(8, 115, 5, floor);
        g.life
            .entity([8.5, 116., 5.5], Body::Creature(Creature::Silverfish), 8);
        let id = g.life.entities[0].id;
        g.wait(6);
        assert!(g.life.entities.iter().any(|e| e.id == id));
        assert_eq!(g.world.get(8, 115, 5), floor);
        g.reload();
        g.wait(1);
        g.reload();
        assert_eq!(
            g.life.entities.iter().any(|e| e.id == id),
            !burrows,
            "{floor:?} protected={protected} hidden={hidden}"
        );
        assert_eq!(
            g.world.get(8, 115, 5),
            if burrows { Block::InfestedStone } else { floor }
        );
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_)))
        );
        assert_eq!(g.actor.journal.kills, 0);
    }
}
