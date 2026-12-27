#[test]
fn pack_eggs_keep_age_charge_and_identity_across_restart() {
    use Creature::*;
    for (meta, kind) in [
        (180, Donkey),
        (181, Mule),
        (182, Llama),
        (183, TraderLlama),
        (184, WanderingTrader),
        (185, Camel),
        (186, CamelHusk),
        (187, SkeletonHorse),
        (188, ZombieHorse),
        (189, HappyGhast),
    ] {
        let mut g = Game::new(33);
        g.player.pitch = -0.48;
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
        let right_age = |body: &Body| matches!(body,Body::Creature(k) if *k==kind);
        assert!(right_age(&e.body), "{meta}");
        let expected = (e.id, e.at, e.health, e.kit, e.weapon());
        assert!(e.health > 0);
        g.reload();
        let e = &g.life.entities[0];
        assert!(right_age(&e.body), "{meta}");
        assert_eq!(
            (e.id, e.at, e.health, e.kit, e.weapon()),
            expected,
            "{kind:?}"
        );
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
    }
}

#[test]
fn pack_eggs_distinguish_same_species_children_and_refusals() {
    use Creature::*;
    for (meta, kind) in [
        (180, Donkey),
        (181, Mule),
        (182, Llama),
        (183, TraderLlama),
        (184, WanderingTrader),
        (185, Camel),
        (186, CamelHusk),
        (187, SkeletonHorse),
        (188, ZombieHorse),
        (189, HappyGhast),
    ] {
        let mut g = Game::new(1);
        g.life.rules.spawn_animals = true;
        g.life.rules.spawn_monsters = true;
        g.life.set_world_time(15000);
        g.player.pitch = -0.48;
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
        g.press(0, Command::Use);
        assert_eq!(g.life.entities.len(), 1, "{kind:?}");
        let parent = g.life.entities[0].id;
        g.reload();
        let wrong = Some(Stack { meta: 90, ..egg });
        g.actor.pack.items.belt[1] = wrong;
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], wrong, "{kind:?}");
        assert_eq!(g.life.entities.len(), 1, "{kind:?}");
        g.press(0, Command::Use);
        g.reload();
        let a = g.life.entities.iter().find(|e| e.id == parent).unwrap();
        assert!(matches!(a.body, Body::Creature(k) if k==kind));
        if matches!(kind, WanderingTrader | CamelHusk) {
            assert_eq!(g.actor.pack.items.belt[0], Some(egg), "{kind:?}");
            assert_eq!(g.life.entities.len(), 1);
            continue;
        }
        assert_eq!(g.actor.pack.items.belt[0], None, "{kind:?}");
        assert_eq!(g.life.entities.len(), 2, "{kind:?}");
        let b = g.life.entities.iter().find(|e| e.id != parent).unwrap();
        assert!(matches!(b.body,Body::Young(k) if k==kind), "{kind:?}");
        assert!(b.health > 0);
        if matches!(kind, Camel | HappyGhast) {
            let gap = (a.at[0] - b.at[0]).abs().max((a.at[2] - b.at[2]).abs());
            assert!(
                gap >= if kind == Camel { 1.325 } else { 2.475 },
                "{kind:?} {gap}"
            );
        }
    }
}
