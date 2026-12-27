#[test]
fn hostile_eggs_check_population_and_keep_the_hand_after_a_reload() {
    use Creature::*;
    use rustcraft_survival::life::Weapon::*;
    for (meta, kind, hand) in [
        (148, Husk, None),
        (149, Stray, Some(Bow)),
        (150, Bogged, Some(Bow)),
        (151, Parched, Some(Bow)),
        (152, Frostbite, None),
        (153, Drowned, None),
        (154, Phantom, Some(Bare)),
        (155, Pillager, Some(Crossbow)),
        (156, Vindicator, Some(IronAxe)),
        (157, Evoker, Some(Bare)),
        (158, Ravager, Some(Bare)),
        (159, Witch, Some(Potion)),
        (160, Vex, Some(IronSword)),
        (161, Breeze, Some(Bare)),
    ] {
        let mut g = Game::new(17);
        g.player.pitch = -0.6;
        g.life.set_world_time(15000);
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        let pair = Stack { count: 2, ..egg };
        g.actor.pack.items.belt[0] = Some(pair);
        g.press(0, Command::Use);
        assert!(g.life.entities.is_empty(), "{kind:?}");
        assert_eq!(g.actor.pack.items.belt[0], Some(pair), "{kind:?}");
        g.life.rules.spawn_monsters = true;
        g.press(0, Command::Use);
        assert_eq!(g.life.entities.len(), 1, "{kind:?}");
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        let e = &g.life.entities[0];
        let expected = (e.id, e.kit, e.weapon(), matches!(e.body, Body::Young(_)));
        if let Some(hand) = hand {
            assert_eq!(e.weapon(), hand, "{kind:?}");
        }
        g.reload();
        let e = &g.life.entities[0];
        assert!(matches!(e.body,Body::Creature(k)|Body::Young(k) if k==kind));
        assert_eq!(
            (e.id, e.kit, e.weapon(), matches!(e.body, Body::Young(_))),
            expected,
            "{kind:?}"
        );
    }
}
