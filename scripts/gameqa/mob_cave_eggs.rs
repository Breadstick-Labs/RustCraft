#[test]
fn cave_eggs_obey_population_limits_and_restore_adult_arrivals() {
    use Creature::*;
    for (meta, kind) in [
        (162, CopperGolem),
        (163, IronGolem),
        (164, Creaking),
        (165, SulfurCube),
        (166, Allay),
        (167, Sniffer),
        (168, Warden),
        (169, Endermite),
        (170, Shulker),
    ] {
        let mut g = Game::new(33);
        g.player.pitch = -0.6;
        g.life.set_world_time(15000);
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        let two = Stack { count: 2, ..egg };
        g.actor.pack.items.belt[0] = Some(two);
        g.life.rules.spawn_monsters = !kind.monster();
        g.life.rules.spawn_animals = kind.monster();
        g.press(0, Command::Use);
        assert!(g.life.entities.is_empty(), "{kind:?}");
        assert_eq!(g.actor.pack.items.belt[0], Some(two), "{kind:?}");
        g.life.rules.spawn_monsters = kind.monster();
        g.life.rules.spawn_animals = !kind.monster();
        g.press(0, Command::Use);
        assert_eq!(g.life.entities.len(), 1, "{kind:?}");
        assert_eq!(g.actor.pack.items.belt[0], Some(egg), "{kind:?}");
        let e = &g.life.entities[0];
        assert!(matches!(e.body, Body::Creature(k) if k==kind), "{kind:?}");
        let expected = (e.id, e.at, e.health, e.kit, e.weapon());
        assert!(e.health > 0);
        g.reload();
        let e = &g.life.entities[0];
        assert!(matches!(e.body,Body::Creature(k) if k==kind));
        assert_eq!(
            (e.id, e.at, e.health, e.kit, e.weapon()),
            expected,
            "{kind:?}"
        );
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
    }
}

#[test]
fn cave_eggs_return_from_an_allay_sample_without_hatching() {
    for meta in [90, 166] {
        let mut g = Game::new(7);
        g.life.rules.spawn_animals = true;
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        let id = allay_offer(&mut g, egg);
        g.reload();
        assert_eq!(allay_view(&g, id), Some(egg));
        assert!(g.actor.pack.items.belt[0].is_none());
        g.press(0, Command::Use);
        assert_eq!(allay_view(&g, id), None);
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        g.reload();
        assert_eq!(g.life.entities.len(), 1);
        assert_eq!(allay_view(&g, id), None);
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
    }
}

#[test]
fn cave_eggs_give_a_snifflet_clearance_beside_the_parent() {
    let mut g = Game::new(1);
    g.life.rules.spawn_animals = true;
    g.player.pitch = -0.6;
    let egg = Stack {
        meta: 167,
        ..Stack::one(383)
    };
    g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
    g.press(0, Command::Use);
    assert_eq!(g.life.entities.len(), 1);
    let parent = g.life.entities[0].id;
    g.reload();
    let wrong = Some(Stack { meta: 90, ..egg });
    g.actor.pack.items.belt[1] = wrong;
    g.press(1, Command::Use);
    assert_eq!(g.actor.pack.items.belt[1], wrong);
    assert_eq!(g.life.entities.len(), 1);
    g.press(0, Command::Use);
    assert!(g.actor.pack.items.belt[0].is_none());
    g.reload();
    assert_eq!(g.life.entities.len(), 2);
    let a = g.life.entities.iter().find(|e| e.id == parent).unwrap();
    let b = g.life.entities.iter().find(|e| e.id != parent).unwrap();
    assert!(matches!(a.body, Body::Creature(Creature::Sniffer)));
    assert!(matches!(b.body, Body::Young(Creature::Sniffer)));
    assert_eq!(b.health, 14);
    assert!((a.at[0] - b.at[0]).abs().max((a.at[2] - b.at[2]).abs()) >= 1.425);
}
