#[test]
fn summoned_dragon_stays_near_the_egg_and_outside_the_end_fight() {
    use rustcraft_survival::progress::Mode;
    let mut g = Game::new(816);
    let grant = "/give @s 383:191";
    assert!(
        g.life
            .owner_logic(&mut g.world, &mut g.actor, &g.player, grant)
            .is_err()
    );
    assert!(
        rustcraft_survival::creative::search("Ender Dragon Spawn Egg")
            .next()
            .is_none()
    );
    g.actor.mode = Mode::Creative;
    g.life
        .owner_logic(&mut g.world, &mut g.actor, &g.player, grant)
        .unwrap();
    let egg = Stack {
        meta: 191,
        ..Stack::one(383)
    };
    assert_eq!(g.actor.pack.items.belt[0], Some(egg));
    g.player.pitch = -0.6;
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], Some(egg));
    assert!(g.life.encounter.view(g.player.feet).summons.is_empty());
    g.life.rules.spawn_monsters = true;
    g.press(0, Command::Use);
    g.reload();
    g.wait(210);
    let view = g.life.encounter.view(g.player.feet);
    assert!(view.dragon.is_none());
    assert_eq!(view.summons.len(), 1);
    let dragon = &view.summons[0];
    assert_eq!((dragon.health, dragon.crystals), (200, 0));
    assert!((dragon.position[1] - 116.).abs() < 1.);
}

#[test]
fn summoned_dragon_cage_never_turns_into_a_pig_after_reload() {
    use rustcraft_survival::progress::Mode;
    let mut g = Game::new(38);
    g.actor.mode = Mode::Creative;
    let p = [10, 116, 8];
    g.world.set(10, 116, 8, Block::EmptySpawner);
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    for meta in [191, 90, 191] {
        g.actor.pack.items.belt[0] = Some(Stack {
            meta,
            ..Stack::one(383)
        });
        assert_eq!(g.press(0, Command::Use).changed, Some(p));
        g.reload();
        let b = g.world.get(10, 116, 8);
        assert_eq!(b, Block::EmptySpawner);
        assert_eq!(
            g.life.configured_egg(p, b).map(|e| e.kind),
            (meta == 90).then_some(Creature::Pig)
        );
        assert!(g.actor.pack.items.belt[0].is_none());
    }
    g.life.rules.spawn_animals = true;
    g.life.rules.spawn_monsters = true;
    g.wait(50);
    assert!(
        g.life
            .entities
            .iter()
            .all(|e| !matches!(e.body, Body::Creature(Creature::Pig)))
    );
    let view = g.life.encounter.view(g.player.feet);
    assert!(view.dragon.is_none());
    assert!(!view.summons.is_empty());
}

// The End fountain's coordinates also exist in every other dimension.
// A hovering dragon there must not inherit a perched boss's arrow immunity.
#[test]
fn summoned_dragon_at_the_fountain_coordinates_can_be_shot_after_reload() {
    use rustcraft_survival::progress::{Goal, Mode};
    for covered in [false, true] {
        let mut g = Game::new(816);
        let y = rustcraft_voxel::realms::EXIT[1] + 3;
        for x in -3..=3 {
            for z in -2..=10 {
                g.world.set(x, y - 1, z, Block::Stone);
                for v in y..=y + 5 {
                    g.world.set(x, v, z, Block::Air);
                }
            }
        }
        g.actor.mode = Mode::Creative;
        g.life
            .owner_logic(&mut g.world, &mut g.actor, &g.player, "/give @s 383:191")
            .unwrap();
        g.life.rules.spawn_monsters = true;
        g.player.relocate([0.5, y as f32, 2.5]);
        g.player.pitch = -0.6;
        g.press(0, Command::Use);
        let view = g.life.encounter.view(g.player.feet);
        assert!(view.dragon.is_none());
        assert_eq!(view.summons[0].position, [0.5, y as f32, 0.5]);
        g.actor.mode = Mode::Survival;
        g.player.relocate([0.5, y as f32, 8.5]);
        g.player.pitch = 0.;
        g.actor.pack.items.belt[0] = Some(Stack::one(261));
        g.actor.gear.offhand = Some(Stack::one(262));
        g.press(0, Command::Use);
        g.wait(14);
        if covered {
            for v in y..=y + 3 {
                g.world.set(0, v, 7, Block::Stone);
            }
        }
        g.press(0, Command::ReleaseWeapon);
        assert!(g.actor.gear.offhand.is_none());
        assert!(!g.actor.journal.has(Goal::ShootArrow));
        g.reload();
        g.wait(4);
        let dragon = &g.life.encounter.view(g.player.feet).summons[0];
        assert_eq!(dragon.health, if covered { 200 } else { 198 });
        assert_eq!(g.actor.journal.has(Goal::ShootArrow), !covered);
        assert!(!g.actor.journal.has(Goal::DragonKill));
    }
}
