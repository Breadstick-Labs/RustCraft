mod families {
    use super::*;
    use Creature::*;

    fn pair(kind: Creature) -> Game {
        let mut g = Game::new(18);
        for x in [7.9, 9.1] {
            g.life
                .entity([x, 116., 6.5], Body::Creature(kind), kind.species().health);
        }
        g
    }

    fn feed(g: &mut Game, id: u64, height: f32) {
        face_mount(g, id, height);
        g.press(0, Command::Use);
        assert_eq!(g.notice(), Some(Feedback::Fed));
    }

    fn young(g: &Game, kind: Creature) -> Vec<u64> {
        g.life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Young(k) if e.health > 0 => {
                    assert_eq!(k, kind);
                    Some(e.id)
                }
                _ => None,
            })
            .collect()
    }

    // The pair is already close enough. Restart halfway through the 50
    // courtship ticks, then again with the child present or the pair blocked.
    fn court(g: &mut Game, kind: Creature, birth: bool) -> Option<u64> {
        g.wait(25);
        g.reload();
        g.wait(24);
        assert!(young(g, kind).is_empty(), "{kind:?} early birth");
        g.wait(1);
        let ids = young(g, kind);
        assert_eq!(ids.len(), usize::from(birth), "{kind:?}");
        assert_eq!(g.notice() == Some(Feedback::Born), birth, "{kind:?}");
        g.reload();
        g.wait(51);
        assert_eq!(young(g, kind), ids, "{kind:?}");
        ids.first().copied()
    }

    #[test]
    fn feeding_the_same_parent_twice_cannot_replace_a_second_meal() {
        for (kind, food, height) in [
            (Cow, 296, 0.8),
            (Chicken, 295, 0.3),
            (Pig, 585, 0.45),
            (Rabbit, 585, 0.16),
            (Sheep, 296, 0.58),
            (Mooshroom, 296, 0.7),
            (Goat, 296, 0.6),
        ] {
            for second_parent in [false, true] {
                let mut g = pair(kind);
                g.actor.pack.items.belt[0] = stack(food, 2);
                feed(&mut g, 1, height);
                g.reload();
                g.inventory(&[stack(food, 1)]);
                if second_parent {
                    feed(&mut g, 2, height);
                } else {
                    face_mount(&mut g, 1, height);
                    g.press(0, Command::Use);
                    assert_eq!(g.notice(), Some(Feedback::Ready), "{kind:?}");
                }
                let visible = g.life.visible(g.player.feet);
                let ready = g.life.courting_animals(&visible);
                assert_eq!(ready, if second_parent { vec![1, 2] } else { vec![1] });
                court(&mut g, kind, second_parent);
                if second_parent {
                    g.inventory(&[]);
                } else {
                    g.inventory(&[stack(food, 1)]);
                }
            }
        }
    }

    #[test]
    fn a_seated_cat_can_be_courted_but_a_seated_wolf_cannot() {
        for (kind, tame, food) in [(Cat, 349, 349), (Wolf, 352, 319)] {
            for standing in 0..=2 {
                let mut g = pair(kind);
                g.actor.pack.items.belt[0] = stack(food, 2);
                g.actor.pack.items.belt[1] = stack(tame, 2);
                // On turns one and two, the animals with matching IDs tame immediately.
                for id in 1..=2 {
                    face_mount(&mut g, id, 0.35);
                    g.press(1, Command::Use);
                    assert_eq!(g.notice(), Some(Feedback::Tamed));
                }
                g.inventory(&[stack(food, 2)]);
                // Stand the second animal first. A seated cat can receive
                // a visit from a standing mate but cannot initiate one.
                for id in (1..=2).rev().take(standing) {
                    face_mount(&mut g, id, 0.35);
                    g.press(1, Command::Use);
                }
                for id in 1..=2 {
                    face_mount(&mut g, id, 0.35);
                    g.press(0, Command::Use);
                    let expected = if kind == Wolf && id as usize <= 2 - standing {
                        Feedback::FedSittingWolf
                    } else {
                        Feedback::Fed
                    };
                    assert_eq!(g.notice(), Some(expected));
                }
                g.inventory(&[]);
                g.reload();
                let pets = g.life.visible(g.player.feet);
                for id in 1..=2 {
                    let parent = pets.iter().find(|e| e.id == id).unwrap();
                    assert!(parent.bonded());
                    assert_eq!(parent.seated(), id as usize <= 2 - standing);
                }
                let birth = standing == 2 || (kind == Cat && standing == 1);
                if let Some(child) = court(&mut g, kind, birth) {
                    let after = g.life.visible(g.player.feet);
                    let pet = after.iter().find(|e| e.id == child).unwrap();
                    assert!(pet.bonded() && !pet.seated());
                    let saved = serde_json::to_value(&g.life).unwrap();
                    assert_eq!(
                        saved["environment"]["owner"][child.to_string()],
                        g.actor.owner
                    );
                }
            }
        }
    }

    #[test]
    fn a_fox_kit_trusts_its_feeders_without_becoming_a_pet() {
        for second in [None, Some(42), Some(47)] {
            let mut g = pair(Fox);
            g.player.sneaking = true;
            g.actor.pack.items.belt[0] = stack(199, 2);
            feed(&mut g, 1, 0.3);
            g.inventory(&[stack(199, 1)]);
            g.reload();
            if let Some(owner) = second {
                // Change the active feeder identity for the two-owner case.
                g.actor.owner = owner;
                feed(&mut g, 2, 0.3);
                g.inventory(&[]);
            } else {
                g.wait(1);
            }
            let child = court(&mut g, Fox, second.is_some());
            let saved = serde_json::to_value(&g.life).unwrap();
            if let (Some(child), Some(owner)) = (child, second) {
                let kit = g
                    .life
                    .visible(g.player.feet)
                    .into_iter()
                    .find(|e| e.id == child)
                    .unwrap();
                assert!(kit.bonded() && !kit.seated());
                let key = child.to_string();
                assert_eq!(
                    saved["families"]["trust"][&key],
                    serde_json::json!([42, owner])
                );
                assert!(saved["environment"]["owner"][&key].is_null());
            } else {
                g.inventory(&[stack(199, 1)]);
                assert!(saved["families"]["trust"].is_null());
            }
        }
    }

    fn drops(g: &Game) -> Vec<Stack> {
        let mut items = g
            .life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if e.health > 0 && e.at[1] >= 115. => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        items.sort_unstable_by_key(|s| (s.id, s.meta, s.count));
        items
    }

    #[test]
    fn adult_loot_and_young_exclusions_survive_a_restart() {
        for kind in [
            Pig, Chicken, Cow, Sheep, Mooshroom, Rabbit, Goat, Wolf, Fox, Ocelot, Cat, Parrot,
        ] {
            // Ordinary, unenchanted kill. Each row gives item, variant and total count range.
            let rolls: &[(u16, u64, u8, u8)] = match kind {
                Pig => &[(319, 0, 1, 3)],
                Chicken => &[(288, 0, 0, 2), (365, 0, 1, 1)],
                Cow | Mooshroom => &[(334, 0, 0, 2), (363, 0, 1, 3)],
                Sheep => &[(35, 4, 1, 1), (423, 0, 1, 2)],
                Rabbit => &[(415, 0, 0, 1), (411, 0, 1, 1), (586, 0, 0, 1)],
                Goat | Wolf | Fox | Ocelot => &[],
                Cat => &[(287, 0, 0, 2)],
                Parrot => &[(288, 0, 1, 2)],
                _ => unreachable!(),
            };
            for juvenile in [false, true] {
                if juvenile && kind == Parrot {
                    continue;
                }
                let mut g = Game::new(53);
                let body = if juvenile {
                    Body::Young(kind)
                } else {
                    Body::Creature(kind)
                };
                g.life.entity([8.5, 116., 6.5], body, 1);
                if kind == Sheep {
                    g.life.entities[0].paint(4);
                }
                g.actor.pack.items.belt[0] = stack(276, 1);
                g.reload();
                face_mount(&mut g, 1, 0.14);
                g.press(0, Command::Attack);
                assert_eq!(g.actor.journal.kills, 1, "{kind:?} young={juvenile}");
                let loot = drops(&g);
                let expected = if juvenile { &[][..] } else { rolls };
                assert!(
                    loot.iter().all(|s| expected
                        .iter()
                        .any(|&(id, meta, _, _)| (id, meta) == (s.id, s.meta))),
                    "{kind:?} young={juvenile} {loot:?}"
                );
                for &(id, meta, min, max) in expected {
                    let n = loot
                        .iter()
                        .filter(|s| s.id == id && s.meta == meta)
                        .map(|s| s.count)
                        .sum::<u8>();
                    assert!((min..=max).contains(&n), "{kind:?} {id} {loot:?}");
                }
                let rewards = |g: &Game| g.life.encounter.view(g.player.feet).rewards.len();
                assert_eq!(
                    rewards(&g),
                    usize::from(!juvenile),
                    "{kind:?} young={juvenile}"
                );
                g.reload();
                assert_eq!(
                    rewards(&g),
                    usize::from(!juvenile),
                    "{kind:?} young={juvenile}"
                );
                assert_eq!(drops(&g), loot);
                assert_eq!(g.actor.gear.progress, 0);
                g.wait(1);
                assert_eq!(rewards(&g), 0);
                let xp = g.actor.gear.progress;
                let range = if juvenile { 0..=0 } else { 1..=3 };
                assert!(range.contains(&xp), "{kind:?} young={juvenile} xp={xp}");
                g.wait(1);
                assert_eq!((g.actor.gear.levels, g.actor.gear.progress), (0, xp));
                assert_eq!(drops(&g), loot);
                assert_eq!(g.actor.journal.kills, 1);
            }
        }
    }
}
