fn warning_cavern() -> Game {
    let mut game = Game::new(3905553);
    game.world = World::with_generator(3905553, rustcraft_voxel::Generator::Watersheds);
    assert_eq!(game.world.get(38, -37, 100), Block::SculkShrieker);
    assert!(game.world.edited_block([38, -37, 100]).is_none());
    for x in 32..=44 {
        for z in 94..=106 {
            game.world.set(x, -38, z, Block::Stone);
            for y in -37..=-29 {
                if [x, y, z] != [38, -37, 100] {
                    game.world.set(x, y, z, Block::Air);
                }
            }
        }
    }
    game.player.feet = [38.5, -36.5, 100.5];
    game
}

#[test]
fn fourth_warning_survives_a_restart() {
    let mut game = warning_cavern();
    let count = |g: &Game| {
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Warden)))
            .count()
    };
    for rank in 1..=4 {
        game.wait(1);
        assert!(game.world.get(38, -37, 100).sculk_active());
        if rank == 1 || rank == 4 {
            game.reload();
            assert!(game.world.get(38, -37, 100).sculk_active());
            game.world.get(38, -37, 94);
        }
        game.wait(89);
        assert!(game.world.get(38, -37, 100).sculk_active());
        assert_eq!(count(&game), 0);
        game.wait(1);
        assert!(!game.world.get(38, -37, 100).sculk_active());
        assert_eq!(game.life.darkness(game.actor.owner), 260);
        assert_eq!(count(&game), usize::from(rank == 4));
        if rank < 4 {
            game.wait(109);
            assert!(!game.world.get(38, -37, 100).sculk_active());
        }
    }
}

#[test]
fn replacing_a_shrieker_cannot_inherit_warnings() {
    let mut game = warning_cavern();
    game.wait(91);
    assert_eq!(game.life.darkness(game.actor.owner), 260);
    let p = [38, -37, 100];
    game.actor.mode = rustcraft_survival::progress::Mode::Creative;
    game.player.feet = [38.5, -37., 102.5];
    game.player.pitch = -0.51;
    assert_eq!(game.press(0, Command::Attack).changed, Some(p));
    game.actor.pack.items.belt[0] = stack(4333, 1);
    game.player.pitch = -0.68;
    assert_eq!(game.press(0, Command::Use).changed, Some(p));
    game.actor.mode = rustcraft_survival::progress::Mode::Survival;
    game.player.feet = [38.5, -36.5, 100.5];
    game.reload();
    game.world.get(38, -37, 100);
    game.wait(1);
    assert!(game.world.get(38, -37, 100).sculk_active());
    game.wait(660);
    assert_eq!(game.life.darkness(game.actor.owner), 0);
    assert!(
        !game
            .life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Warden)))
    );
}

#[test]
fn only_a_present_player_can_relay_a_warning() {
    for (wool, change_owner) in [(false, false), (true, false), (false, true)] {
        let mut game = warning_cavern();
        game.world.set(40, -37, 100, Block::SculkSensor);
        if wool {
            game.world.set(39, -37, 100, Block::BlackWool);
        }
        game.player.feet = [42.5, -37., 100.5];
        game.player.pitch = -0.65;
        game.actor.pack.items.belt[0] = stack(1, 1);
        assert!(game.press(0, Command::Use).changed.is_some());
        game.wait(2);
        assert!(game.world.get(40, -37, 100).sculk_active());
        game.reload();
        if change_owner {
            game.actor.owner = 77;
        }
        game.world.get(38, -37, 100);
        game.wait(2);
        let heard = !wool && !change_owner;
        assert_eq!(game.world.get(38, -37, 100).sculk_active(), heard);
        game.wait(90);
        assert_eq!(
            game.life.darkness(game.actor.owner),
            if heard { 260 } else { 0 }
        );
    }
}

#[test]
fn a_blast_finishes_a_pending_warning_before_its_deadline() {
    for active in [false, true] {
        let mut g = warning_cavern();
        g.world.set(38, -37, 101, Block::Tnt);
        let ignition = [38.5, -37., 103.5];
        if !active {
            g.player.feet = ignition;
        }
        g.wait(1);
        g.player.feet = ignition;
        g.player.pitch = -0.5;
        g.actor.pack.items.belt[0] = stack(259, 1);
        assert_eq!(g.press(0, Command::Use).changed, Some([38, -37, 101]));
        g.player.feet = [43.5, -37., 105.5];
        g.wait(79);
        g.reload();
        assert_eq!(g.world.get(38, -37, 100).sculk_active(), active);
        assert_eq!(g.life.darkness(g.actor.owner), 0);
        g.wait(1);
        assert_eq!(g.world.get(38, -37, 100), Block::Air);
        assert_eq!(g.life.darkness(g.actor.owner), if active { 260 } else { 0 });
        g.reload();
        g.wait(9);
        assert_eq!(g.life.darkness(g.actor.owner), if active { 251 } else { 0 });
    }
}
