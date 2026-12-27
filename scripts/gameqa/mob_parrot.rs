#[test]
fn parrot_disc_boundary() {
    let mut g = Game::new(7);
    let box_at = [8, 117, 6];
    g.world.set(8, 117, 6, Block::Jukebox);
    let at = |radius: f32| [8.5 + radius, 117.5, 6.5];
    g.life.entity(at(3.45), Body::Creature(Creature::Parrot), 6);
    let bird = g.life.entities[0].id;
    let dancing = |g: &Game| {
        g.life
            .visible(g.player.feet)
            .into_iter()
            .find(|e| e.id == bird)
            .unwrap()
            .parrot_dancing()
    };
    let move_bird = |g: &mut Game, r| {
        g.life
            .entities
            .iter_mut()
            .find(|e| e.id == bird)
            .unwrap()
            .at = at(r)
    };
    g.player.pitch = -0.06;
    g.actor.pack.items.belt[0] = stack(2256, 1);
    g.actor.pack.items.belt[1] = stack(2257, 1);
    g.press(0, Command::Use);
    assert_eq!(g.life.furnishings.records[&box_at].disc, 2256);
    move_bird(&mut g, 3.45);
    g.wait(1);
    assert!(dancing(&g));
    g.reload();
    g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
    for (r, expected) in [(3.01, true), (3.47, false), (2.99, false)] {
        move_bird(&mut g, r);
        g.wait(1);
        assert_eq!(dancing(&g), expected);
    }
    g.press(0, Command::Use);
    assert!(!g.life.furnishings.records.contains_key(&box_at));
    g.press(1, Command::Use);
    let playing = g.life.furnishings.records[&box_at];
    assert_eq!(playing.disc, 2257);
    move_bird(&mut g, 2.99);
    g.wait(1);
    assert!(dancing(&g));
    // Advance to the last tick of the second record, then run both sides.
    g.life.time = playing.started + 2538;
    move_bird(&mut g, 2.99);
    g.wait(1);
    assert!(dancing(&g));
    move_bird(&mut g, 2.99);
    g.wait(1);
    assert!(!dancing(&g));
}

#[test]
fn parrot_cookie_credit() {
    use rustcraft_survival::progress::Mode;
    for mode in [Mode::Survival, Mode::Creative] {
        for tame in [false, true] {
            let mut g = Game::new(37);
            g.actor.mode = mode;
            g.actor.pack.items.belt[0] = stack(357, 2);
            g.actor.vitals.food = 20;
            g.player.pitch = -0.52;
            g.life
                .entity([8.5, 116., 6.5], Body::Creature(Creature::Parrot), 6);
            let bird = g.life.entities[0].id;
            if tame {
                let mut saved = serde_json::to_value(&g.life).unwrap();
                saved["environment"]["owner"] = serde_json::json!({bird.to_string():g.actor.owner});
                g.life = serde_json::from_value(saved).unwrap();
            }
            g.press(0, Command::Use);
            let expected = stack(357, if mode == Mode::Creative { 2 } else { 1 });
            assert_eq!(g.actor.pack.items.belt[0], expected);
            let e = g
                .life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == bird)
                .unwrap();
            assert_eq!(e.health, 0);
            assert_eq!(e.parrot_poison_age(), Some(0));
            assert_eq!(g.notice(), tame.then_some(Feedback::ParrotLost));
            g.player.feet[0] = 12.5;
            g.wait(1);
            let loot = |g: &Game| {
                g.life
                    .entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) if s.id == 288 => Some(s.count),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let feathers = loot(&g);
            assert!(matches!(&feathers[..], [1 | 2]));
            assert_eq!(g.life.encounter.view(g.player.feet).rewards.len(), 1);
            g.reload();
            assert_eq!(g.notice(), None);
            g.player.feet[0] = 8.5;
            g.press(0, Command::Use);
            assert_eq!(g.actor.journal.used.get(&357), Some(&1));
            assert_eq!(g.actor.journal.kills, 1);
            assert_eq!(g.actor.journal.deaths, 0);
            assert_eq!(g.actor.pack.items.belt[0], expected);
            assert_eq!(
                g.notice(),
                (mode == Mode::Survival).then_some(Feedback::Full),
                "{mode:?} {tame}"
            );
            assert_eq!(loot(&g), feathers);
            assert!(g.life.entities.iter().all(|e| e.id != bird));
        }
    }
}

#[test]
fn parrot_shoulders_release() {
    for cause in ["damage", "water", "bed", "quiet"] {
        let mut g = Game::new(7);
        g.life.set_world_time(15000);
        g.world.set(8, 116, 6, Block::BedFootNorth);
        g.world.set(8, 116, 5, Block::BedHeadNorth);
        for _ in 0..2 {
            g.life
                .entity(g.player.feet, Body::Creature(Creature::Parrot), 6);
        }
        let mut saved = serde_json::to_value(&g.life).unwrap();
        saved["environment"]["owner"] = serde_json::json!({"1":g.actor.owner,"2":g.actor.owner});
        g.life = serde_json::from_value(saved).unwrap();
        for _ in 0..101 {
            for e in &mut g.life.entities {
                e.at = g.player.feet;
            }
            g.wait(1);
        }
        let check = |g: &Game, perched: bool| {
            for id in [1, 2] {
                let frame = g.life.visible(g.player.feet);
                let mut birds = frame.iter().filter(|e| e.id == id);
                assert_eq!(
                    birds.next().unwrap().parrot_shoulder(),
                    perched.then_some(id == 1),
                    "{cause} id{id}"
                );
                assert!(birds.next().is_none());
                assert_eq!(
                    g.life.entities.iter().filter(|e| e.id == id).count(),
                    usize::from(!perched)
                );
            }
        };
        check(&g, true);
        g.reload();
        g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
        g.wait(21);
        check(&g, true);
        match cause {
            "damage" => g.actor.vitals.hit(1),
            "water" => {
                g.world.set(8, 116, 8, Block::Water);
            }
            "bed" => {
                g.player.pitch = -0.55;
                g.press(0, Command::Use);
                assert!(g.actor.interaction.resting());
            }
            _ => {}
        }
        g.wait(1);
        check(&g, cause == "quiet");
        g.reload();
        g.wait(1);
        check(&g, cause == "quiet");
    }
}
