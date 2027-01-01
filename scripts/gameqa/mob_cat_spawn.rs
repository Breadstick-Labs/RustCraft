#[test]
fn cat_spawn_needs_five_claims_and_a_free_place_before_rolling_the_moon() {
    use rustcraft_voxel::ChunkPos;

    // At tick 1200 seed 30 samples (-12, +9) from the player's feet.
    // The same draw selects black on day zero and a different coat on day one.
    for (beds, residents, cats, day, added) in [
        (4, 5, 4, 0, None),
        (5, 4, 4, 0, None),
        (5, 5, 5, 0, None),
        (5, 5, 4, 0, Some(1)),
        (5, 5, 4, 1, Some(9)),
        (5, 5, 4, 8, Some(1)),
    ] {
        let mut g = Game::new(30);
        g.life.rules.spawn_animals = true;
        g.life.time = 1198;
        g.life.set_world_time(day * 24000 + 5998);
        g.player.relocate([12.5, 116., -8.5]);
        for x in 0..=5 {
            for z in -4..=5 {
                g.world.set(x, 115, z, Block::Grass);
            }
        }
        for x in 1..=beds {
            g.world.set(x, 116, 4, Block::BedHeadNorth);
            g.world.set(x, 116, 5, Block::BedFootNorth);
        }
        for x in 1..=residents {
            g.life.entity(
                [x as f32 + 0.5, 116., 3.5],
                Body::Creature(Creature::Villager),
                20,
            );
        }
        for x in 1..=cats {
            let body = if x == 1 {
                Body::Young(Creature::Cat)
            } else {
                Body::Creature(Creature::Cat)
            };
            g.life.entity([x as f32 + 0.5, 116., -3.5], body, 10);
        }
        let coats = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| {
                    matches!(
                        e.body,
                        Body::Creature(Creature::Cat) | Body::Young(Creature::Cat)
                    )
                })
                .map(|e| (e.id, e.form))
                .collect::<Vec<_>>()
        };
        g.wait(1);
        let prior = coats(&g);
        assert_eq!(prior.len(), cats);
        g.reload();
        for x in [-1, 0] {
            for z in [-1, 0] {
                g.world.column(ChunkPos { x, z });
            }
        }
        g.wait(1);
        let after = coats(&g);
        assert_eq!(g.life.time, 1200);
        assert_eq!(&after[..cats], &prior);
        assert_eq!(
            after.get(cats).map(|&(_, coat)| coat.coat()),
            added,
            "{beds} {residents} {cats} {day}"
        );
        assert_eq!(after.len(), cats + usize::from(added.is_some()));
        g.reload();
        assert_eq!(coats(&g), after);
    }
}

fn swamp_cat_game() -> Game {
    let mut g = Game::new(64);
    g.world = World::with_generator(64, rustcraft_voxel::Generator::Watersheds);
    g.world.column(rustcraft_voxel::ChunkPos::at(-2968, 1048));
    g.player.relocate([-2967.5, 66., 1050.5]);
    g.life.rules.spawn_animals = true;
    g.life.set_world_time(30_000);
    g
}

#[test]
fn cat_spawn_eggs_distinguish_a_workroom_from_an_imitation_floor() {
    for hut in [false, true] {
        let mut g = swamp_cat_game();
        g.life.time = 2;
        if !hut {
            g.world = World::with_generator(64, rustcraft_voxel::Generator::WatershedsWilderness);
            for z in 1046..=1051 {
                g.world.set(-2968, 65, z, Block::SprucePlanks);
                for y in 66..=69 {
                    g.world.set(-2968, y, z, Block::Air);
                }
            }
        }
        g.actor.pack.items.belt[0] = Some(Stack {
            meta: 136,
            ..Stack::one(383)
        });
        g.player.pitch = -0.67;
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.reload();
        assert_eq!(g.life.entities.len(), 1);
        let cat = &g.life.entities[0];
        assert_eq!(cat.at, [-2967.5, 66., 1048.5]);
        assert!(matches!(cat.body, Body::Creature(Creature::Cat)));
        assert_eq!(cat.form.coat() == 1, hut);
    }
}

#[test]
fn cat_spawn_replaces_a_lost_resident_only_on_a_loaded_return() {
    use rustcraft_voxel::ChunkPos;
    let mut g = swamp_cat_game();
    let cats = |g: &Game| {
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Cat)))
            .map(|e| (e.id, e.form))
            .collect::<Vec<_>>()
    };
    // Sharpness V settles the encounter with one fully charged hit.
    let mut sword = Stack::one(276);
    sword.enchant(rustcraft_survival::enchant::Enchantments(5 << 21));
    assert_eq!(sword.spells().level(16), 5);
    g.actor.pack.items.belt[0] = Some(sword);
    g.wait(1);
    let resident = cats(&g);
    assert_eq!(resident.len(), 1);
    let (id, coat) = resident[0];
    assert_eq!(coat.coat(), 1);
    g.reload();
    g.wait(19);
    assert_eq!(cats(&g), resident);

    let [x, y, z] = g.life.entities.iter().find(|e| e.id == id).unwrap().at;
    g.player.relocate([x - 1.5, y, z]);
    face_mount(&mut g, id, 0.35);
    g.press(0, Command::Attack);

    assert!(cats(&g).is_empty());
    g.reload();
    g.wait(39);
    assert_eq!(g.life.time, 60);
    assert!(cats(&g).is_empty());
    // At the scheduled attempt the same seed selects (-22,-26).
    g.player.relocate([-2945.5, 66., 1074.5]);
    g.life.time = 1199;
    g.reload();
    g.wait(1);
    assert!(cats(&g).is_empty());
    // The second attempt samples (+13,+13). Now the whole hut is streamed.
    g.player.relocate([-2980.5, 66., 1035.5]);
    g.life.time = 2399;
    for x in -187..=-185 {
        for z in 64..=66 {
            g.world.column(ChunkPos { x, z });
        }
    }
    g.wait(1);
    let replacement = cats(&g);
    assert_eq!(replacement.len(), 1);
    assert_ne!(replacement[0].0, id);
    assert_eq!(replacement[0].1.coat(), 1);
    g.reload();
    g.wait(20);
    assert_eq!(cats(&g), replacement);
}
