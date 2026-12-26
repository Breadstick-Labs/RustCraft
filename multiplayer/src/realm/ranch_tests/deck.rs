use super::harness::harness;
use super::*;

#[test]
fn dismounted_walker_holds_the_deck_and_preview_matches_the_host() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let [_, (_, mut view)] = join(&mut game)?;
    let id = pen(&mut game, Creature::HappyGhast, Block::Air);
    for who in [FIRST, SECOND] {
        game.online
            .get_mut(&who)
            .unwrap()
            .player
            .relocate([0.5, 116., 1.5]);
    }
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(harness(6));
    for who in [FIRST, FIRST, SECOND] {
        press(&mut game, &who, Command::Use)?;
        game.step();
    }
    assert_eq!(game.explorers[&SECOND].mount, Some(Ride::Horse(id)));
    press(&mut game, &SECOND, Command::Dismount)?;
    game.step();
    let start = game.online[&SECOND].player.feet;
    assert!(game.explorers[&SECOND].mount.is_none());
    let mut high = start[1];
    for t in 0..60 {
        let grounded = game.online[&SECOND].player.grounded();
        let before = Frame::from_scene(game.frame(&SECOND, &mut view)?.decode_scene()?).unwrap();
        let mut body = before.player;
        let walk = Input {
            movement: [i8::from(t < 4), 0],
            jump: t == 12,
            ..Default::default()
        };
        walk.step_player(
            &mut game.layers.get_mut(&Dimension::Overworld).unwrap().world,
            &mut body,
            &before.explorer,
        );
        game.input(
            &FIRST,
            Input {
                movement: [0, 1],
                jump: true,
                ..Default::default()
            },
        )?;
        game.input(&SECOND, walk)?;
        game.step();
        let player = game.online[&SECOND].player;
        assert!(player.feet[1] >= start[1], "t{t} {:?}", player.feet);
        // Ordinary peer poses carry positions, not the host's vertical velocity.
        // Compare prediction on the deck and at launch before free ascent.
        if t <= 12 || grounded && player.grounded() {
            assert_eq!(body.feet, player.feet);
        }
        high = high.max(player.feet[1]);
        assert_eq!(
            before.entities.iter().find(|e| e.id == id).unwrap().at,
            [start[0], start[1] - 4., start[2]]
        );
    }
    assert!(high > start[1] + 1.);
    assert!(game.online[&SECOND].player.feet[0] > start[0] + 0.7);
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "reloaded", None)?;
    join(&mut game)?;
    for _ in 0..40 {
        game.step();
        let player = game.online[&SECOND].player;
        assert_eq!(player.feet[1], start[1]);
        assert!(player.grounded());
    }
    for _ in 0..18 {
        game.input(
            &SECOND,
            Input {
                movement: [1, 0],
                ..Default::default()
            },
        )?;
        game.step();
    }
    assert!(game.online[&SECOND].player.feet[1] < start[1] - 0.5);
    Ok(())
}
