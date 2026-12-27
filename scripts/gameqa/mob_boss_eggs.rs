#[test]
fn boss_eggs_require_a_grant_and_keep_the_summoning_ritual_separate() {
    use rustcraft_survival::progress::Mode;
    let mut g = Game::new(41);
    g.life.rules.spawn_monsters = true;
    g.life.set_world_time(15000);
    g.player.pitch = -0.6;
    let grant = "/give @s 383:190";
    assert!(
        g.life
            .owner_logic(&mut g.world, &mut g.actor, &g.player, grant)
            .is_err()
    );
    assert!(
        rustcraft_survival::creative::search("Wither Spawn Egg")
            .next()
            .is_none()
    );
    g.actor.mode = Mode::Creative;
    assert!(
        g.life
            .owner_logic(&mut g.world, &mut g.actor, &g.player, "/give @s 383:90")
            .is_err()
    );
    g.life
        .owner_logic(&mut g.world, &mut g.actor, &g.player, grant)
        .unwrap();
    let egg = Stack {
        meta: 190,
        ..Stack::one(383)
    };
    assert_eq!(g.actor.pack.items.belt[0], Some(egg));
    g.reload();
    g.actor.mode = Mode::Survival;
    g.life.rules.spawn_monsters = false;
    g.press(0, Command::Use);
    assert!(g.life.entities.is_empty());
    assert_eq!(g.actor.pack.items.belt[0], Some(egg));
    g.life.rules.spawn_monsters = true;
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], None);
    g.reload();
    assert_eq!(g.life.entities.len(), 1);
    let e = &g.life.entities[0];
    assert!(matches!(e.body, Body::Creature(Creature::Wither)));
    assert_eq!((e.health, e.form.spawn_ticks()), (300, 0));
}
#[test]
fn boss_eggs_keep_the_cage_assignment_through_pig_changes() {
    let mut g = Game::new(73);
    let p = [10, 116, 8];
    g.world.set(p[0], p[1], p[2], Block::EmptySpawner);
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    for meta in [190, 90, 190] {
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(egg);
        assert_eq!(g.press(0, Command::Use).changed, Some(p));
        assert!(g.actor.pack.items.belt[0].is_none());
        g.reload();
        let block = g.world.get(p[0], p[1], p[2]);
        let assigned = g.life.configured_egg(p, block).unwrap();
        assert_eq!(u64::from(assigned.meta), meta);
        assert_eq!(
            assigned.kind,
            if meta == 90 {
                Creature::Pig
            } else {
                Creature::Wither
            }
        );
        assert!(g.life.entities.is_empty());
    }
}

#[test]
fn boss_eggs_charge_only_for_an_actual_creative_cage_change() {
    use rustcraft_survival::progress::Mode;
    for meta in [190, 91] {
        let mut g = Game::new(41);
        g.life.rules.spawn_monsters = true;
        g.life.rules.spawn_animals = true;
        g.actor.mode = Mode::Creative;
        g.player.pitch = -0.6;
        let pair = Stack {
            meta,
            count: 2,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(pair);
        g.press(0, Command::Use);
        assert_eq!(g.life.entities.len(), 1);
        assert_eq!(g.actor.pack.items.belt[0], Some(pair));
        let mut g = Game::new(73);
        g.actor.mode = Mode::Creative;
        g.actor.pack.items.belt[0] = Some(pair);
        let p = [10, 116, 8];
        g.world.set(10, 116, 8, Block::EmptySpawner);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        assert_eq!(g.press(0, Command::Use).changed, Some(p));
        g.reload();
        let remaining = Some(Stack { count: 1, ..pair });
        assert_eq!(g.actor.pack.items.belt[0], remaining);
        assert_eq!(g.press(0, Command::Use).changed, None);
        assert_eq!(g.actor.pack.items.belt[0], remaining);
    }
}
