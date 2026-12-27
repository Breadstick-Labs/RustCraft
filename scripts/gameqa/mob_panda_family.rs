// Only the first two animals and their genes are fixtures. Players
// supply all bamboo, with the second feeder approaching from the right.
fn panda_reload(g: &mut Game) {
    g.reload();
    g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
}

#[test]
fn panda_family_inherits_hidden_traits_across_two_feeders() {
    use serde_json::{json, to_value};
    for side in [-1, 1] {
        for distance in [3, 4, 7, 8] {
            let mut g = Game::new(if side < 0 { 42 } else { 33 });
            let parents = [(7.5, 42), (9.5, 99)];
            for (x, _) in parents {
                g.life
                    .entity([x, 116., 6.5], Body::Creature(Creature::Panda), 20);
            }
            let mut save = to_value(&g.life).unwrap();
            save["families"]["pandas"] = json!({"1":["Brown","Playful"],"2":["Weak","Aggressive"]});
            g.life = serde_json::from_value(save).unwrap();
            panda_reload(&mut g);
            for (i, (x, owner)) in parents.into_iter().enumerate() {
                g.actor.owner = owner;
                g.player.feet[0] = x;
                face_mount(&mut g, i as u64 + 1, 0.6);
                g.actor.pack.items.belt[0] = Some(Stack::one(203));
                g.press(0, Command::Use);
                assert!(g.actor.pack.items.belt[0].is_none());
            }
            let stalk = 8 + side * (distance + 1);
            g.world.set(stalk, 115, 6, Block::Dirt);
            g.world.set(stalk, 116, 6, Block::Bamboo);
            g.wait(1);
            let paired = !to_value(&g.life).unwrap()["families"]["pairs"]
                .as_object()
                .unwrap()
                .is_empty();
            assert_eq!(paired, distance < 8, "side={side} distance={distance}");
            assert!(g.life.entities.iter().take(2).all(|e| e.form.coat() == 0));
            if !paired {
                assert!(
                    g.life
                        .entities
                        .iter()
                        .all(|e| !matches!(e.body, Body::Young(_)))
                );
                continue;
            }
            // Keep a stalk within range when the parents walk closer.
            g.world.set(8, 115, 4, Block::Dirt);
            g.world.set(8, 116, 4, Block::Bamboo);
            g.wait(24);
            panda_reload(&mut g);
            g.wait(27);
            let cub = g
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Young(Creature::Panda)))
                .expect("one cub");
            let (id, coat) = (cub.id, cub.form.coat());
            let genes = to_value(&g.life).unwrap()["families"]["pandas"][id.to_string()].clone();
            // In one cross the recessive first allele masks a playful
            // second allele. In the other it is the playful gene that leads.
            if side < 0 {
                assert_eq!(genes, json!(["Weak", "Playful"]));
                assert_eq!(coat, 0);
            } else {
                assert_eq!(genes, json!(["Playful", "Aggressive"]));
                assert_eq!(coat, 3);
            }
            panda_reload(&mut g);
            assert_eq!(
                to_value(&g.life).unwrap()["families"]["pandas"][id.to_string()],
                genes
            );
            let mut save = to_value(&g.life).unwrap();
            let baby = save["entities"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|e| e["id"] == id)
                .unwrap();
            baby["age"] = 23999.into();
            g.life = serde_json::from_value(save).unwrap();
            g.wait(1);
            let grown = g.life.entities.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(grown.body, Body::Creature(Creature::Panda)));
            assert_eq!((grown.form.coat(), grown.health), (coat, 20));
            assert_eq!(
                to_value(&g.life).unwrap()["families"]["pandas"][id.to_string()],
                genes
            );
        }
    }
    let mut g = Game::new(5);
    g.life
        .entity([8.5, 116., 6.5], Body::Young(Creature::Panda), 20);
    face_mount(&mut g, 1, 0.3);
    g.actor.pack.items.belt[0] = Some(Stack::one(203));
    g.press(0, Command::Use);
    assert!(g.actor.pack.items.belt[0].is_none());
    panda_reload(&mut g);
    assert_eq!(to_value(&g.life.entities[0]).unwrap()["age"], 2381);
}

#[test]
fn panda_family_one_warning_or_repeat_bites() {
    use rustcraft_survival::Difficulty;
    for (coat, difficulty, meal, hits) in [
        (0, Difficulty::Normal, None, 1),
        (6, Difficulty::Normal, None, 3),
        (6, Difficulty::Peaceful, None, 0),
        (6, Difficulty::Normal, Some(203), 0),
        (6, Difficulty::Normal, Some(296), 3),
    ] {
        let mut g = Game::new(111);
        g.life.rules.difficulty = difficulty;
        g.wait(19);
        g.life
            .entity([8.5, 116., 7.25], Body::Creature(Creature::Panda), 20);
        g.life.entities[0].paint(coat);
        face_mount(&mut g, 1, 0.6);
        g.press(0, Command::Attack);
        assert_eq!(g.life.entities[0].health, 19);
        g.wait(12);
        panda_reload(&mut g);
        assert_eq!(g.actor.vitals.health, 20);
        if let Some(item) = meal {
            face_mount(&mut g, 1, 0.6);
            g.actor.pack.items.belt[0] = Some(Stack::one(item));
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0].is_none(), item == 203);
            panda_reload(&mut g);
        }
        g.wait(53);
        assert_eq!(
            g.actor.vitals.health,
            20 - 6 * hits,
            "coat={coat} {difficulty:?}"
        );
    }
}

#[test]
fn panda_family_play_rest_and_thunder() {
    use rustcraft_survival::{environment::Weather, life::PandaPose::*};
    let pose = |g: &Game| {
        g.life
            .visible(g.player.feet)
            .into_iter()
            .find(|e| e.id == 1)
            .unwrap()
            .panda_pose()
    };
    for (seed, coat, expected) in [
        (15, 3, Some(Rolling(0))),
        (175, 1, Some(OnBack)),
        (15, 0, None),
        (175, 0, None),
    ] {
        let mut g = Game::new(seed);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Panda), 20);
        g.life.entities[0].paint(coat);
        g.wait(1);
        assert_eq!(pose(&g), expected, "seed={seed} coat={coat}");
        panda_reload(&mut g);
        assert_eq!(pose(&g), expected);
        if coat == 3 {
            g.wait(31);
            assert_eq!(pose(&g), Some(Rolling(15)));
            assert_ne!(g.life.entities[0].at, [8.5, 116., 6.5]);
            g.wait(1);
            assert_eq!(pose(&g), None);
        }
    }
    for (seed, coat, drops) in [(581781, 5, 1), (94, 5, 0), (581781, 0, 0)] {
        let mut g = Game::new(seed);
        g.player.feet[0] = 12.5;
        g.life.entity(
            [8.5, 116., 6.5],
            Body::Young(Creature::Panda),
            if coat == 5 { 10 } else { 20 },
        );
        g.life.entities[0].paint(coat);
        g.life
            .entity([5.5, 116., 6.5], Body::Creature(Creature::Panda), 20);
        g.wait(20);
        assert_eq!(pose(&g), (coat == 5).then_some(Sneezing(5)));
        panda_reload(&mut g);
        g.wait(2);
        assert_eq!(pose(&g), None);
        assert_eq!(g.life.entities[1].at[1] > 116., coat == 5);
        panda_reload(&mut g);
        g.wait(2);
        assert_eq!(
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(341)))
                .count(),
            drops
        );
    }
    let mut g = Game::new(20);
    g.wait(1);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Panda), 20);
    g.life.entities[0].paint(2);
    g.life.environment.weather = Weather::Thunder;
    g.wait(1);
    assert_eq!(pose(&g), Some(Hiding));
    panda_reload(&mut g);
    g.life.environment.weather = Weather::Clear;
    g.wait(1);
    assert_eq!(pose(&g), None);
}
