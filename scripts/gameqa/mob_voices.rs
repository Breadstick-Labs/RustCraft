#[test]
fn pasture_voices_breeding_passes_the_coat_but_not_the_call() {
    for (kind, food, hp, height) in [
        (Creature::Cow, 296, 10, 0.8),
        (Creature::Chicken, 295, 4, 0.35),
    ] {
        for bank in [0, 1] {
            let mut coats = [false; 2];
            for seed in 0..12 {
                let mut g = Game::new(seed);
                let parents = [(7.9, 1), (9.1, 2)].map(|(x, coat)| {
                    g.life.entity([x, 116., 6.5], Body::Creature(kind), hp);
                    let e = g.life.entities.last_mut().unwrap();
                    e.form = Form::breed(kind, coat, bank);
                    (e.id, e.form)
                });
                g.actor.pack.items.belt[0] = stack(food, 2);
                // Only one parent has eaten, even across a restart.
                face_mount(&mut g, parents[0].0, height);
                g.press(0, Command::Use);
                assert_eq!(g.actor.pack.items.belt[0], stack(food, 1));
                g.reload();
                g.wait(55);
                assert!(
                    !g.life
                        .entities
                        .iter()
                        .any(|e| matches!(e.body, Body::Young(_)))
                );
                face_mount(&mut g, parents[1].0, height);
                g.press(0, Command::Use);
                assert_eq!(g.actor.pack.items.belt[0], None);
                g.wait(25);
                g.reload();
                g.wait(35);
                g.reload();
                let visible = g.life.visible(g.player.feet);
                for (id, coat) in parents {
                    let e = visible.iter().find(|e| e.id == id).unwrap();
                    assert!(matches!(e.body, Body::Creature(k) if k == kind));
                    assert_eq!(e.form, coat);
                }
                let mut children = visible
                    .iter()
                    .filter(|e| matches!(e.body, Body::Young(k) if k == kind));
                let child = children.next().unwrap();
                assert!(children.next().is_none());
                assert_eq!(child.health, hp);
                assert_eq!(child.form.voice(), 0);
                assert!(matches!(child.form.coat(), 1 | 2));
                coats[usize::from(child.form.coat() - 1)] = true;
            }
            assert_eq!(coats, [true; 2]);
        }
    }
}

#[test]
fn pasture_voices_survive_an_attack_and_restart() {
    for (kind, meta, height) in [(Creature::Cow, 92, 0.8), (Creature::Chicken, 93, 0.35)] {
        let mut heard = [false; 2];
        for seed in 0..12 {
            let mut g = Game::new(seed);
            g.life.rules.spawn_animals = true;
            g.player.pitch = -0.6;
            let egg = Some(Stack {
                meta,
                ..Stack::one(383)
            });
            g.actor.pack.items.belt[0] = egg;
            g.press(1, Command::Use);
            assert!(g.life.entities.is_empty());
            assert_eq!(g.actor.pack.items.belt[0], egg);
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], None);
            let [adult] = g.life.entities.as_slice() else {
                panic!("expected one animal")
            };
            assert!(matches!(adult.body, Body::Creature(k) if k == kind));
            let (id, coat, hp) = (adult.id, adult.form, adult.health);
            heard[usize::from(coat.voice())] = true;
            g.reload();
            face_mount(&mut g, id, height);
            g.press(1, Command::Attack);
            g.reload();
            let visible = g.life.visible(g.player.feet);
            let hurt = visible.iter().find(|e| e.id == id).unwrap();
            assert!(hurt.health < hp && hurt.health > 0);
            assert_eq!(hurt.form, coat);
        }
        assert_eq!(heard, [true; 2]);
    }
}

#[test]
fn pasture_egg_copies_the_parents_coat_without_copying_its_call() {
    for (kind, egg, hp, height) in [
        (Creature::Cow, 92, 10, 0.85),
        (Creature::Chicken, 93, 4, 0.35),
    ] {
        for coat in 0..=2 {
            for voice in [0, 1] {
                let mut g = Game::new(103 + u64::from(coat));
                g.life.rules.spawn_animals = true;
                g.life.entity([8.5, 116., 6.5], Body::Creature(kind), hp);
                g.life.entities[0].form = Form::breed(kind, coat, voice);
                let parent = g.life.entities[0].id;
                let supply = Stack {
                    meta: egg,
                    ..Stack::one(383)
                };
                g.actor.pack.items.belt[0] = Some(supply);
                g.reload();
                face_mount(&mut g, parent, height);
                g.press(1, Command::Use);
                assert_eq!(g.actor.pack.items.belt[0], Some(supply));
                assert_eq!(g.life.entities.len(), 1);
                face_mount(&mut g, parent, height);
                g.press(0, Command::Use);
                g.reload();
                assert!(g.actor.pack.items.belt[0].is_none());
                assert_eq!(g.life.entities.len(), 2);
                let adult = g.life.entities.iter().find(|e| e.id == parent).unwrap();
                assert_eq!(adult.form, Form::breed(kind, coat, voice));
                let child = g.life.entities.iter().find(|e| e.id != parent).unwrap();
                assert!(matches!(child.body, Body::Young(k) if k == kind));
                assert_eq!(child.form.voice(), 0);
                assert_eq!(child.form.coat(), coat, "{kind:?}, voice={voice}");
            }
        }
    }
}
