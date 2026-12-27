#[test]
fn nether_egg_hands_and_ages_survive_a_restart() {
    use Creature::*;
    use rustcraft_survival::life::Weapon::*;
    for (seed, meta, kind, young, hp, hand) in [
        (3, 142, Piglin, true, 16, Bare),
        (1, 142, Piglin, false, 16, Crossbow),
        (7, 142, Piglin, false, 16, GoldenSword),
        (9, 143, PiglinBrute, false, 50, GoldenAxe),
        (9, 144, Hoglin, true, 40, Bare),
        (9, 145, Zoglin, true, 40, Bare),
        (9, 146, WitherSkeleton, false, 20, StoneSword),
        (9, 147, Strider, false, 20, Bare),
    ] {
        let mut g = Game::new(seed);
        g.player.pitch = -0.6;
        g.life.rules.spawn_animals = true;
        g.life.rules.spawn_monsters = true;
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        assert_eq!(g.life.entities.len(), 1, "{kind:?}");
        let id = g.life.entities[0].id;
        let kit = g.life.entities[0].kit;
        g.reload();
        let e = &g.life.entities[0];
        assert_eq!(
            (e.id, e.kit, e.health, e.weapon()),
            (id, kit, hp, hand),
            "{kind:?} {seed}"
        );
        assert!(matches!(e.body,Body::Creature(k)|Body::Young(k) if k==kind));
        assert_eq!(matches!(e.body, Body::Young(_)), young, "{kind:?} {seed}");
    }
}

#[test]
fn nether_egg_on_a_parent_checks_species_and_age_support() {
    use Creature::*;
    for (meta, kind) in [
        (142, Piglin),
        (143, PiglinBrute),
        (144, Hoglin),
        (145, Zoglin),
        (146, WitherSkeleton),
        (147, Strider),
    ] {
        let mut g = Game::new(1);
        g.player.pitch = -0.6;
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
        // Disabling the relevant population prevents placement, even on a clear floor.
        g.press(0, Command::Use);
        assert!(g.life.entities.is_empty());
        assert_eq!(g.actor.pack.items.belt[0].unwrap().count, 2);
        g.life.rules.spawn_animals = true;
        g.life.rules.spawn_monsters = true;
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        assert!(matches!(g.life.entities[0].body,Body::Creature(k) if k==kind));
        g.reload();
        let other = Some(Stack { meta: 90, ..egg });
        g.actor.pack.items.belt[1] = other;
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], other);
        assert_eq!(g.life.entities.len(), 1);
        g.press(0, Command::Use);
        g.reload();
        if matches!(kind, PiglinBrute | WitherSkeleton) {
            assert_eq!(g.actor.pack.items.belt[0], Some(egg), "{kind:?}");
            assert_eq!(g.life.entities.len(), 1);
        } else {
            assert!(g.actor.pack.items.belt[0].is_none(), "{kind:?}");
            assert_eq!(g.life.entities.len(), 2);
            let child = &g.life.entities[1];
            assert!(matches!(child.body,Body::Young(k) if k==kind), "{kind:?}");
            assert_eq!(child.weapon(), rustcraft_survival::life::Weapon::Bare);
        }
    }
}
