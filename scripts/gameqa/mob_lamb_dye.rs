#[test]
fn lambs_keep_their_new_color_through_growth_and_first_shearing() {
    use rustcraft_survival::progress::Mode;
    for mode in [Mode::Survival, Mode::Creative] {
        for wool in 0..16u8 {
            let mut g = Game::new(3113);
            g.actor.mode = mode;
            g.life
                .entity([8.5, 116., 6.5], Body::Young(Creature::Sheep), 8);
            let id = g.life.entities[0].id;
            let mut saved = serde_json::to_value(&g.life).unwrap();
            saved["entities"][0]["age"] = 23_994.into();
            g.life = serde_json::from_value(saved).unwrap();
            g.life.entities[0].paint(15 - wool);
            let mut item = Stack::dye(15 - wool).unwrap();
            item.count = 2;
            g.actor.pack.items.belt[0] = Some(item);
            g.actor.pack.items.belt[1] = Some(Stack::one(359));
            let meal = Some(Stack {
                meta: 15,
                ..Stack::one(351)
            });
            g.actor.pack.items.belt[2] = meal;
            let use_on = |g: &mut Game, slot| {
                face_mount(g, id, 0.47);
                g.press(slot, Command::Use);
            };
            let check = |g: &Game, young: bool, dye, shorn| {
                let expected = Form::Wool { dye, shorn };
                let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
                let verify = |b: Body| match b {
                    Body::Young(Creature::Sheep) => assert!(young),
                    Body::Creature(Creature::Sheep) => assert!(!young),
                    _ => panic!("lost sheep"),
                };
                verify(e.body);
                assert_eq!((e.form, e.health), (expected, 8));
                for observer in [g.player.feet, [7.5, 116., 5.5]] {
                    let visible = g
                        .life
                        .visible(observer)
                        .into_iter()
                        .find(|e| e.id == id)
                        .unwrap();
                    verify(visible.body);
                    assert_eq!(visible.form, expected);
                }
            };

            use_on(&mut g, 1);
            assert_eq!(g.notice(), Some(Feedback::NeedsAdult));
            assert_eq!(g.actor.pack.items.belt[1], Some(Stack::one(359)));
            check(&g, true, 15 - wool, false);
            use_on(&mut g, 0);
            assert_eq!(g.notice(), Some(Feedback::Dyed));
            if mode == Mode::Survival {
                item.count -= 1;
            }
            assert_eq!(g.actor.pack.items.belt[0], Some(item));
            g.reload();
            check(&g, true, wool, false);
            use_on(&mut g, 0);
            assert_eq!(g.notice(), Some(Feedback::SameDye));
            assert_eq!(g.actor.pack.items.belt[0], Some(item));
            use_on(&mut g, 2);
            assert_eq!(g.actor.pack.items.belt[2], meal);
            check(&g, true, wool, false);
            g.wait(1);
            check(&g, true, wool, false);
            g.reload();
            g.wait(1);
            check(&g, false, wool, false);
            use_on(&mut g, 1);
            assert_eq!(g.notice(), Some(Feedback::Sheared));
            assert_eq!(
                g.actor.pack.items.belt[1].unwrap().damage(),
                u16::from(mode == Mode::Survival)
            );
            check(&g, false, wool, true);
            let drops = |g: &Game| {
                g.life
                    .entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) if s.id == 35 => {
                            assert_eq!(s.meta, wool as u64);
                            Some(s.count)
                        }
                        _ => None,
                    })
                    .sum::<u8>()
            };
            let first = drops(&g);
            assert!((1..=3).contains(&first));
            g.reload();
            g.actor.pack.items.belt[0] = Stack::dye(wool);
            use_on(&mut g, 0);
            assert_eq!(g.notice(), Some(Feedback::NeedsGrass));
            assert_eq!(g.actor.pack.items.belt[0], Stack::dye(wool));
            assert_eq!(drops(&g), first);
            check(&g, false, wool, true);
        }
    }
}
