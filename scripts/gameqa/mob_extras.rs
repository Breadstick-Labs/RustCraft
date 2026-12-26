#[test]
fn extras_audit_ocelot_accepts_food_beyond_its_trust_radius() {
    for (distance, trusts) in [(2.65, true), (3.4, false)] {
        let mut g = Game::new(64);
        g.life.entity(
            [8.5, 116., 8.5 - distance],
            Body::Creature(Creature::Ocelot),
            10,
        );
        g.actor.pack.items.belt[0] = stack(349, 1);
        face_mount(&mut g, 1, 0.35);
        g.press(0, Command::Use);
        g.inventory(&[]);
        g.reload();
        assert_eq!(g.life.visible(g.player.feet)[0].bonded(), trusts);
        let state = serde_json::to_value(&g.life).unwrap();
        assert_eq!(state["environment"]["love"]["1"].is_null(), trusts);
        assert!(state["environment"]["owner"]["1"].is_null());
        face_mount(&mut g, 1, 0.35);
        g.press(0, Command::Use);
        assert_eq!(g.life.visible(g.player.feet)[0].bonded(), trusts);
        assert!(serde_json::to_value(&g.life).unwrap()["environment"]["sitting"]["1"].is_null());
    }
}

#[test]
fn extras_audit_only_owner_can_repair_a_sitting_wolfs_dyed_armor() {
    let mut g = Game::new(64);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Wolf), 8);
    let coat = |wear: u64| {
        Some(Stack {
            meta: (0x12_3457 << 13) | wear,
            ..Stack::one(703)
        })
    };
    g.actor.pack.items.belt[0] = stack(352, 1);
    g.actor.pack.items.belt[1] = coat(20);
    g.actor.pack.items.belt[2] = stack(702, 4);
    let mut guest = Explorer::default();
    guest.owner = 71;
    guest.pack.items.belt[2] = stack(702, 1);
    let care = |g: &mut Game, slot| {
        face_mount(g, 1, 0.45);
        g.press(slot, Command::Use);
    };
    let armor = |g: &Game| {
        let visible = g.life.visible(g.player.feet);
        assert!(visible[0].bonded());
        g.life
            .village_view(g.player.feet, g.actor.owner, &visible)
            .wolf_armor(1)
    };
    care(&mut g, 0);
    assert_eq!(armor(&g), None);
    care(&mut g, 1);
    assert_eq!(armor(&g), coat(20));
    // First ask the wolf to stand. A scute then makes it sit without paying for a repair.
    care(&mut g, 3);
    care(&mut g, 2);
    g.reload();
    assert_eq!(armor(&g), coat(20));
    g.inventory(&[None, None, stack(702, 4)]);
    std::mem::swap(&mut g.actor, &mut guest);
    care(&mut g, 2);
    assert_eq!(armor(&g), coat(20));
    g.inventory(&[None, None, stack(702, 1)]);
    std::mem::swap(&mut g.actor, &mut guest);
    for (wear, stock) in [(12, 3), (4, 2), (0, 1), (0, 1)] {
        care(&mut g, 2);
        g.reload();
        assert_eq!(armor(&g), coat(wear));
        g.inventory(&[None, None, stack(702, stock)]);
    }
}

#[test]
fn extras_audit_mushroom_follow_detours_around_a_pillar_but_stops_at_a_wall() {
    for sealed in [false, true] {
        let mut g = Game::new(25);
        g.life.set_world_time(18_000);
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::ZombieHorse), 25);
        g.player.feet = [8.5, 116., 12.5];
        g.actor.pack.items.belt[0] = stack(40, 1);
        let span = if sealed { 0..=15 } else { 8..=8 };
        for x in span {
            for y in 116..=119 {
                g.world.set(x, y, 7, Block::Stone);
            }
        }
        let mut outside = false;
        for tick in 1..=180 {
            g.wait(1);
            let [x, y, z] = g.life.entities[0].at;
            assert_eq!(y, 116.);
            if (6.31..8.69).contains(&z) {
                assert!(!sealed && (x - 8.5).abs() > 1.18);
                outside = true;
            }
            if tick == 45 {
                g.reload();
            }
        }
        let z = g.life.entities[0].at[2];
        assert_eq!(outside, !sealed);
        assert!(if sealed { z <= 6.31 } else { z > 10. });
        g.inventory(&[stack(40, 1)]);
    }
}

#[test]
fn extras_audit_cat_can_reach_through_a_gate_that_stops_arrows() {
    for block in [Block::Air, Block::OpenGate, Block::FenceGate, Block::Stone] {
        let mut g = Game::new(2201);
        g.world.set(8, 116, 7, block);
        g.life
            .entity([8.5, 116., 8.05], Body::Creature(Creature::Cat), 10);
        g.life
            .entity([8.5, 116., 6.95], Body::Creature(Creature::Rabbit), 3);
        // Stay out of view so flight does not override hunting.
        for y in 116..=117 {
            g.world.set(11, y, 8, Block::Stone);
        }
        g.player.feet = [12.5, 116., 8.5];
        g.reload();
        g.wait(1);
        let alive = g.life.entities.iter().any(|e| e.id == 2 && e.health > 0);
        assert_eq!(alive, block == Block::Stone, "{block:?}");

        let mut bow = Game::new(2201);
        bow.world.set(8, 116, 7, block);
        bow.player.feet = [8.5, 116., 10.5];
        // Leave a clear block between the gate and the target during the draw.
        bow.life
            .entity([8.5, 116., 5.5], Body::Creature(Creature::Cow), 10);
        bow.actor.pack.items.belt[0] = stack(261, 1);
        bow.actor.pack.items.belt[1] = stack(262, 1);
        face_mount(&mut bow, 1, 0.35);
        bow.press(0, Command::Use);
        bow.wait(14);
        bow.press(0, Command::ReleaseWeapon);
        assert!(bow.actor.pack.items.belt[1].is_none());
        bow.reload();
        assert!(
            bow.life
                .visible(bow.player.feet)
                .iter()
                .any(|e| e.arrow_sample().is_some())
        );
        assert_eq!(bow.world.get(8, 116, 7), block);
        bow.wait(5);
        assert_eq!(
            bow.life
                .entities
                .iter()
                .any(|e| e.id == 1 && e.health == 10),
            matches!(block, Block::FenceGate | Block::Stone),
            "{block:?}"
        );
    }
}

#[test]
fn extras_audit_only_an_open_shell_can_copy_after_its_own_shot_returns() {
    use rustcraft_survival::life::ShulkerShell;
    let origin = [8.5, 116., 8.5];
    for (returning, shelter, damage) in [(false, false, 0), (true, true, 1), (true, false, 4)] {
        let mut g = Game::new(7);
        for x in 0..16 {
            for z in 0..16 {
                for floor in [106, 109, 112, 115, 118, 121, 124] {
                    g.world.set(x, floor, z, Block::Stone);
                    g.world.set(x, floor + 1, z, Block::Air);
                    g.world.set(x, floor + 2, z, Block::Air);
                }
            }
        }
        if shelter {
            for y in 116..=117 {
                g.world.set(5, y, 8, Block::Stone);
            }
        }
        g.player.feet = [13.5, 116., 8.5];
        g.life.entity(origin, Body::Creature(Creature::Shulker), 30);
        g.life.entities[0].fleece = ShulkerShell {
            face: 0,
            open: false,
            dye: Some(9),
        }
        .encode();
        let bullet = |g: &Game| {
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::ShulkerBullet { .. }))
        };
        g.wait(19);
        assert!(!bullet(&g));
        g.wait(1);
        assert!(bullet(&g));
        g.reload();
        g.wait(9);
        assert!(bullet(&g));
        assert_eq!(g.life.entities[0].health, 30);
        if returning {
            g.player.feet = [2.5, 116., 8.5];
        }
        g.wait(3);
        assert_eq!(
            ShulkerShell::decode(g.life.entities[0].fleece).open,
            !shelter
        );
        g.reload();
        for _ in 0..30 {
            if !bullet(&g) {
                break;
            }
            g.wait(1);
        }
        assert!(!bullet(&g));
        g.reload();
        let visible = g.life.visible(g.player.feet);
        let shells = visible
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Shulker)))
            .collect::<Vec<_>>();
        assert_eq!(
            shells.iter().find(|e| e.id == 1).unwrap().health,
            30 - damage
        );
        assert!(
            shells
                .iter()
                .all(|e| ShulkerShell::decode(e.fleece).dye == Some(9))
        );
        assert_eq!(shells.len(), if damage == 4 { 2 } else { 1 });
        if damage == 4 {
            let calf = shells.iter().find(|e| e.id != 1).unwrap();
            assert_eq!(calf.at, origin);
            assert_eq!(calf.health, 30);
        }
        assert_eq!(g.actor.vitals.health < 20, !returning);
    }
}

#[test]
fn extras_audit_natural_piglin_pack_keeps_adult_gear_but_its_young_drop_no_weapon() {
    use rustcraft_survival::life::{ArmorMaterial, Weapon};
    use rustcraft_voxel::{ChunkPos, Column, Generator, climate::Habitat};
    let mut g = Game::new(77);
    g.world = World::with_generator(77, Generator::RegionalNether);
    let base = 32;
    assert_eq!(g.world.habitat(base, 65, 0), Habitat::NetherWastes);
    let center = ChunkPos::at(base, 0);
    for x in center.x - 4..=center.x + 4 {
        for z in -4..=4 {
            g.world
                .install(ChunkPos { x, z }, Column::empty_for(g.world.generator()));
        }
    }
    for x in base - 61..=base + 61 {
        for z in -61..=61 {
            g.world.set(x, 64, z, Block::Netherrack);
        }
    }
    g.player.feet = [base as f32 + 0.5, 65., 0.5];
    g.actor.owner = 29;
    g.actor.pack.items.belt[0] = stack(276, 1);
    // A single natural admission turn with two adults and two young.
    g.life.rules.spawn_monsters = true;
    g.life.time = 1399;
    g.life.set_world_time(17_999);
    g.wait(1);
    assert_eq!(
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(Creature::Piglin)))
            .count(),
        2
    );
    let young = g
        .life
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Young(Creature::Piglin)))
        .unwrap()
        .id;
    let adults = g
        .life
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::Piglin)))
        .map(|e| (e.id, e.kit))
        .collect::<Vec<_>>();
    assert_eq!(adults.len(), 2);
    g.reload();
    for (id, kit) in adults {
        let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.kit, kit);
        assert_eq!(e.weapon(), Weapon::Crossbow);
    }
    let e = g.life.entities.iter().find(|e| e.id == young).unwrap();
    assert_eq!(e.weapon(), Weapon::Bare);
    assert!((0..4).all(|i| e.kit.armor(i) == ArmorMaterial::None));
    for _ in 0..4 {
        let Some(e) = g.life.entities.iter().find(|e| e.id == young) else {
            break;
        };
        let [x, y, z] = e.at;
        g.player.feet = [x, y, z + 1.9];
        face_mount(&mut g, young, 0.45);
        g.press(0, Command::Attack);
        g.wait(13);
    }
    g.reload();
    assert!(!g.life.entities.iter().any(|e| e.id == young));
    assert!(!g.life.entities.iter().any(|e| matches!(
        e.body,
        Body::Drop(Stack {
            id: 283 | 314..=317 | 532 | 537,
            ..
        })
    )));
    assert!(g.actor.pack.items.belt[0].unwrap().meta > 0);
    assert!(
        g.actor
            .pack
            .items
            .bag
            .iter()
            .chain(&g.actor.pack.items.belt[1..])
            .all(Option::is_none)
    );
}
