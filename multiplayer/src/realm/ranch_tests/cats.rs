use super::*;
use rustcraft_voxel::ChunkPos;

#[test]
fn both_guests_see_one_resident_and_their_hatched_cat_across_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "64", None)?;
    let mut views = join(&mut game)?;
    for (id, x) in [(FIRST, -2967.5), (SECOND, -2968.5)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 66., 1050.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.seed(), 64);
    layer.world.column(ChunkPos::at(-2968, 1048));
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.spawn_animals = true;
    layer.life.set_world_time(30_000);

    let mut expected = Vec::new();
    for t in 1..=21 {
        if t == 3 {
            game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack {
                meta: 136,
                ..Stack::one(383)
            });
            game.input(
                &FIRST,
                Input {
                    command: Some(Command::Use),
                    pitch: -0.67,
                    ..Default::default()
                },
            )?;
        }
        if t == 4 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        game.step();
        if !matches!(t, 1 | 3 | 4 | 21) {
            continue;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            let mut cats = scene
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Cat)))
                .map(|e| (e.id, (e.form.coat(), e.form.voice())))
                .collect::<Vec<_>>();
            cats.sort_unstable();
            assert_eq!(cats.len(), if t == 1 { 1 } else { 2 }, "t{t}");
            assert!(cats.iter().all(|(_, (coat, _))| *coat == 1));
            if *id == FIRST && (t == 1 || t == 3) {
                assert!(cats.starts_with(&expected));
                expected = cats;
            } else {
                assert_eq!(cats, expected);
            }
        }
        assert!(game.explorers[&FIRST].pack.items.belt[0].is_none());
    }
    Ok(())
}
