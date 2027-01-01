#[test]
fn cage_reassignment_keeps_the_animal_after_a_reload() {
    let mut g = Game::new(73);
    let p = [10, 116, 8];
    g.world.set(p[0], p[1], p[2], Block::EmptySpawner);
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    for (meta, kind) in [
        (132, Creature::Armadillo),
        (133, Creature::Ocelot),
        (134, Creature::PolarBear),
        (135, Creature::Rabbit),
        (136, Creature::Cat),
        (137, Creature::Parrot),
        (138, Creature::Goat),
        (139, Creature::Bat),
        (140, Creature::Fox),
        (141, Creature::Panda),
        (90, Creature::Pig),
    ] {
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        assert!(egg.valid_for_transfer(), "egg {meta}");
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
        assert_eq!(g.press(0, Command::Use).changed, Some(p));
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        g.reload();
        let block = g.world.get(p[0], p[1], p[2]);
        let lookup = g.life.configured_egg(p, block).unwrap();
        assert_eq!((lookup.kind, u64::from(lookup.meta)), (kind, meta));
        assert!(g.press(0, Command::Use).changed.is_none());
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        assert!(g.life.entities.is_empty());
    }
}

#[test]
fn companion_eggs_follow_the_parent_and_leave_parrots_alone() {
    for (meta, kind) in [
        (135, Creature::Rabbit),
        (136, Creature::Cat),
        (137, Creature::Parrot),
        (138, Creature::Goat),
    ] {
        let mut g = Game::new(73);
        g.life.rules.spawn_animals = true;
        g.player.pitch = -0.6;
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 3, ..egg });
        g.press(0, Command::Use);
        let pair = Some(Stack { count: 2, ..egg });
        assert_eq!(g.actor.pack.items.belt[0], pair, "{kind:?}");
        assert_eq!(g.life.entities.len(), 1);
        let adult = &g.life.entities[0];
        assert!(matches!(adult.body, Body::Creature(k) if k == kind));
        let (id, coat) = (adult.id, adult.form);
        g.reload();
        assert_eq!((g.life.entities[0].id, g.life.entities[0].form), (id, coat));
        // Aim through the mob at the floor. A mismatched egg must not
        // find another landing spot on the far side of the target.
        let other = Some(Stack { meta: 90, ..egg });
        g.actor.pack.items.belt[1] = other;
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], other, "{kind:?}");
        assert_eq!(g.life.entities.len(), 1);
        g.press(0, Command::Use);
        g.reload();
        if kind == Creature::Parrot {
            assert_eq!(g.life.entities.len(), 1);
            assert_eq!(g.actor.pack.items.belt[0], pair);
        } else {
            assert_eq!(g.actor.pack.items.belt[0], Some(egg), "{kind:?}");
            assert_eq!(g.life.entities.len(), 2);
            let child = g.life.entities.iter().find(|e| e.id != id).unwrap();
            assert!(matches!(child.body,Body::Young(k) if k==kind));
            assert_eq!(
                child.form.coat(),
                if kind == Creature::Goat {
                    0
                } else {
                    coat.coat()
                }
            );
        }
    }
}

#[test]
fn egg_on_a_seated_pet_keeps_its_family_but_not_its_orders() {
    use serde_json::json;
    for (meta, kind, health) in [(136, Creature::Cat, 10), (95, Creature::Wolf, 40)] {
        for tame in [true, false] {
            let mut g = Game::new(73);
            g.life.rules.spawn_animals = true;
            g.player.pitch = -0.6;
            let egg = Stack {
                meta,
                ..Stack::one(383)
            };
            g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], Some(egg));
            let parent = g.life.entities[0].id;
            g.life.entities[0].paint(3);
            if tame {
                // Load a seated pet with a blue collar belonging to someone
                // other than the person using the egg.
                g.life.entities[0].health = health;
                let mut save = serde_json::to_value(&g.life).unwrap();
                save["environment"]["owner"] = json!({(parent.to_string()): 71});
                save["environment"]["sitting"] = json!([parent]);
                save["families"]["collars"] = json!({(parent.to_string()): 4});
                g.life = serde_json::from_value(save).unwrap();
            }
            g.reload();
            g.press(0, Command::Use);
            assert!(g.actor.pack.items.belt[0].is_none(), "{kind:?} {tame}");
            g.reload();
            assert_eq!(g.life.entities.len(), 2);
            let child = g.life.entities.iter().find(|e| e.id != parent).unwrap();
            assert!(matches!(child.body, Body::Young(k) if k==kind));
            let save = serde_json::to_value(&g.life).unwrap();
            let id = child.id.to_string();
            let owners = &save["environment"]["owner"];
            let collars = &save["families"]["collars"];
            if tame {
                assert_eq!(owners[parent.to_string()], 71);
                assert_eq!(owners[&id], 71, "{kind:?}");
                assert_eq!(collars[&id], 4);
                assert_eq!(save["environment"]["sitting"], json!([parent]));
                assert_eq!(child.health, health);
            } else {
                assert!(owners[&id].is_null());
                assert!(collars[&id].is_null());
            }
            assert_eq!(child.form.coat(), 3);
        }
    }
}

#[test]
fn a_rabbit_egg_inherits_the_parent_coat_without_breeding_credit() {
    use rustcraft_survival::progress::Goal;
    for start in [1, 8] {
        let mut g = Game::new(73);
        g.life.rules.spawn_animals = true;
        g.player.pitch = -0.6;
        let egg = Stack {
            meta: 135,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
        g.press(0, Command::Use);
        // The second clock would select a local coat for a courting
        // pair. Using a matching egg on this rabbit is a separate event.
        g.life.entities[0].paint(4);
        g.life.time = start;
        g.reload();
        g.press(0, Command::Use);
        g.reload();
        assert_eq!(g.life.entities.len(), 2);
        assert_eq!(g.life.entities[0].form.coat(), 4);
        assert!(matches!(
            g.life.entities[1].body,
            Body::Young(Creature::Rabbit)
        ));
        assert_eq!(g.life.entities[1].form.coat(), 4);
        assert!(!g.actor.journal.has(Goal::Breed));
        assert_eq!(g.actor.journal.count(Goal::BreedAll), 0);
        assert!(g.actor.pack.items.belt[0].is_none());
    }
}

#[test]
fn bat_egg_on_the_ceiling_keeps_its_perch_only_under_cover() {
    for roof in [Block::Stone, Block::Glass] {
        let mut g = Game::new(73);
        g.life.rules.spawn_animals = true;
        g.world.set(8, 120, 8, roof);
        g.player.pitch = 1.56;
        g.actor.pack.items.belt[0] = Some(Stack {
            meta: 139,
            ..Stack::one(383)
        });
        g.press(0, Command::Use);
        assert!(g.actor.pack.items.belt[0].is_none());
        assert_eq!(g.life.entities.len(), 1);
        let id = g.life.entities[0].id;
        g.player.feet[0] += 5.;
        g.reload();
        g.wait(1);
        let bat = |g: &Game| {
            let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(e.body, Body::Creature(Creature::Bat)));
            (e.form == Form::Hanging, e.at)
        };
        let (pose, at) = bat(&g);
        assert_eq!(pose, roof == Block::Stone);
        if roof == Block::Stone {
            assert!((at[1] - 119.1).abs() < 0.001);
            g.reload();
            g.wait(4);
            assert_eq!(bat(&g), (pose, at));
            g.world.set(8, 120, 8, Block::Air);
            g.wait(1);
            assert!(!bat(&g).0);
        }
    }
}

#[test]
fn forest_eggs_keep_ancestry_and_leave_the_parents_goods_alone() {
    for (meta, kind) in [(140, Creature::Fox), (141, Creature::Panda)] {
        let mut g = Game::new(73);
        g.life.rules.spawn_animals = true;
        g.player.pitch = -0.6;
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        assert!(egg.valid_for_transfer());
        g.actor.pack.items.belt[0] = Some(Stack { count: 3, ..egg });
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], Some(Stack { count: 2, ..egg }));
        assert_eq!(g.life.entities.len(), 1);
        let parent = &mut g.life.entities[0];
        assert!(matches!(parent.body, Body::Creature(k) if k==kind));
        let id = parent.id;
        let mut save = serde_json::to_value(&g.life).unwrap();
        if kind == Creature::Fox {
            // A snow coat and a single found emerald belong to the adult.
            save["entities"][0]["form"] = serde_json::to_value(Form::breed(kind, 1, 0)).unwrap();
            save["families"]["carried"][id.to_string()] =
                serde_json::to_value(Stack::one(388)).unwrap();
        } else {
            save["entities"][0]["form"] = serde_json::to_value(Form::breed(kind, 4, 0)).unwrap();
            save["families"]["pandas"][id.to_string()] = serde_json::json!(["Brown", "Brown"]);
        }
        g.life = serde_json::from_value(save).unwrap();
        g.reload();
        g.life.rules.spawn_animals = false;
        g.press(0, Command::Use);
        assert_eq!(g.life.entities.len(), 1);
        assert_eq!(g.actor.pack.items.belt[0].unwrap().count, 2);
        g.life.rules.spawn_animals = true;
        g.press(0, Command::Use);
        g.reload();
        assert_eq!(g.life.entities.len(), 2, "{kind:?}");
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        let child = g.life.entities.iter().find(|e| e.id != id).unwrap();
        assert!(matches!(child.body,Body::Young(k) if k==kind));
        let families = &serde_json::to_value(&g.life).unwrap()["families"];
        if kind == Creature::Fox {
            assert_eq!(child.form.coat(), 1);
            assert_eq!(families["carried"].as_object().unwrap().len(), 1);
            assert_eq!(
                families["carried"][id.to_string()],
                serde_json::to_value(Stack::one(388)).unwrap()
            );
        } else {
            assert_eq!(child.form.coat(), 4);
            assert_eq!(
                families["pandas"][child.id.to_string()],
                serde_json::json!(["Brown", "Brown"])
            );
        }
    }
}
