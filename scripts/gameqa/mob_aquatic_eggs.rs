#[test]
fn aquatic_eggs_keep_age_charge_and_identity_across_restart() {
    use Creature::*;
    for (meta, kind) in [
        (171, Frog),
        (172, Frog),
        (173, Turtle),
        (174, Axolotl),
        (175, Dolphin),
        (176, Nautilus),
        (177, ZombieNautilus),
        (178, Guardian),
        (179, ElderGuardian),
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
        let right_age = |body: &Body| {
            if meta == 172 {
                matches!(body, Body::Young(Frog))
            } else {
                matches!(body,Body::Creature(k) if *k==kind)
            }
        };
        if meta == 172 {
            assert_eq!(e.health, 6);
        }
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
fn aquatic_eggs_distinguish_a_tadpole_cage_from_an_adult_frog() {
    let mut g = Game::new(73);
    let p = [10, 116, 8];
    g.world.set(p[0], p[1], p[2], Block::EmptySpawner);
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    for meta in [171, 172, 171, 172, 90] {
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(egg);
        assert_eq!(g.press(0, Command::Use).changed, Some(p));
        assert!(g.actor.pack.items.belt[0].is_none());
        g.reload();
        let block = g.world.get(p[0], p[1], p[2]);
        assert_eq!(block, Block::EmptySpawner);
        let assigned = g.life.configured_egg(p, block).unwrap();
        assert_eq!(u64::from(assigned.meta), meta);
        assert_eq!(
            assigned.kind,
            if meta == 90 {
                Creature::Pig
            } else {
                Creature::Frog
            }
        );
        assert!(g.life.entities.is_empty());
    }
}

#[test]
fn aquatic_eggs_only_produce_offspring_on_matching_supported_parents() {
    use Creature::*;
    for (meta, kind) in [
        (171, Frog),
        (172, Frog),
        (173, Turtle),
        (174, Axolotl),
        (175, Dolphin),
        (176, Nautilus),
        (177, ZombieNautilus),
        (178, Guardian),
        (179, ElderGuardian),
    ] {
        let mut g = Game::new(1);
        g.player.pitch = -0.6;
        g.life.rules.spawn_animals = true;
        g.life.rules.spawn_monsters = true;
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
        g.press(0, Command::Use);
        assert_eq!(g.life.entities.len(), 1);
        let parent = g.life.entities[0].id;
        // Keep water animals submerged so a beach jump cannot take
        // the parent out of reach between the two uses.
        if !matches!(kind, Frog | Turtle) || meta == 172 {
            for x in 6..=10 {
                for z in 4..=7 {
                    for y in 116..=117 {
                        g.world.set(x, y, z, Block::Water);
                    }
                }
            }
        }
        g.reload();
        let other = Some(Stack {
            meta: if meta == 171 { 172 } else { 171 },
            ..egg
        });
        g.actor.pack.items.belt[1] = other;
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], other, "{meta}");
        assert_eq!(g.life.entities.len(), 1);
        g.press(0, Command::Use);
        g.reload();
        if matches!(kind, Turtle | Axolotl | Dolphin | Nautilus) {
            assert_eq!(g.life.entities.len(), 2, "{meta}");
            assert!(g.actor.pack.items.belt[0].is_none());
            let child = g.life.entities.iter().find(|e| e.id != parent).unwrap();
            assert!(
                matches!(child.body,Body::Young(k) if k==kind),
                "{meta} {:?} {:?}",
                child.body,
                g.life.entities.iter().map(|e| e.at).collect::<Vec<_>>()
            );
            assert_eq!(child.health, kind.species().health);
        } else {
            assert_eq!(g.life.entities.len(), 1, "{meta}");
            assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        }
    }
}
