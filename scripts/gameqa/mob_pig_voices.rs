#[test]
fn pig_voice_and_coat_survive_saddle_changes_and_reload() {
    use Creature::Pig;
    assert_eq!(Pig.voices(), &["Classic", "Big", "Mini"]);
    for (voice, name) in Pig.voices().iter().enumerate() {
        for coat in 0..3 {
            let mut g = Game::new(31);
            g.life.entity([8.5, 116., 6.5], Body::Creature(Pig), 10);
            let id = g.life.entities[0].id;
            let code = ((voice as u8) << 5) | coat;
            g.life.entities[0].fleece = code;
            let check = |g: &Game, saddled: bool| {
                let pig = g.life.entities.iter().find(|e| e.id == id).unwrap();
                assert_eq!(pig.fleece, code, "{name}, coat {coat}");
                assert!(matches!(pig.body, Body::Creature(Pig)));
                let view = g.life.visible(g.player.feet);
                let shown = view.iter().find(|e| e.id == id).unwrap();
                assert_eq!(shown.fleece, code, "{name}, coat {coat}");
                assert!(
                    matches!(
                        (saddled, shown.body),
                        (true, Body::SaddledPig) | (false, Body::Creature(Pig))
                    ),
                    "{name} {coat} saddled={saddled} tick={} shown={:?}",
                    g.life.time,
                    shown.body
                );
            };
            let interact = |g: &mut Game| {
                face_mount(g, id, 0.45);
                mount_step(g, 0, Some(Command::Use));
            };
            g.actor.pack.items.belt[0] = stack(329, 1);
            interact(&mut g);
            check(&g, true);
            interact(&mut g);
            assert!(g.actor.mount.is_some());
            g.reload();
            check(&g, true);
            assert!(g.actor.mount.is_some());
            mount_step(&mut g, 0, Some(Command::Dismount));
            assert!(g.actor.mount.is_none());
            g.actor.pack.items.belt[0] = stack(359, 1);
            interact(&mut g);
            check(&g, false);
            g.reload();
            check(&g, false);
            interact(&mut g);
            check(&g, false);
            assert_eq!(g.actor.journal.used[&359], 1);
            assert_eq!(
                g.life
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(329)))
                    .count(),
                1
            );
        }
    }
}
