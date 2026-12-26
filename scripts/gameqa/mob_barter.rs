#[test]
fn soul_speed_book_to_trail() {
    use rustcraft_survival::{stonecutting::Target, workshop::Kind};

    for (levels, surface) in [
        (7, Block::SoulSoil),
        (8, Block::SoulSoil),
        (8, Block::Stone),
    ] {
        let mut g = Game::new(39);
        for z in 2..=9 {
            g.world.set(8, 115, z, surface);
        }
        g.world.set(10, 116, 8, Block::Anvil);
        let boots = stack(309, 1);
        let book = Some(Stack {
            meta: 384,
            ..Stack::one(403)
        });
        g.actor.gear.levels = levels;
        g.actor.pack.items.belt[..2].copy_from_slice(&[boots, book]);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(3, Command::Use);
        assert_eq!(
            g.actor.station,
            Station::Workshop([10, 116, 8], Kind::Anvil)
        );
        for slot in 0..=1 {
            g.press(3, Command::QuickMove(Slot::Belt(slot)));
        }
        let quote = g.actor.workshop().unwrap();
        assert_eq!(quote.levels, 8);
        assert_eq!(quote.result.soul_speed_boots(), 2);
        g.press(3, quote.command(Target::Inventory));
        if levels < 8 {
            assert_eq!(g.actor.gear.levels, levels);
            assert_eq!(g.actor.workshop(), Some(quote));
            g.press(3, Command::Close);
            g.reload();
            g.inventory(&[boots, book]);
            assert_eq!(g.actor.gear.armor[3], None);
            continue;
        }
        assert_eq!(g.actor.gear.levels, 0);
        g.press(3, Command::Close);
        g.inventory(&[Some(quote.result)]);
        g.press(3, Command::Inventory);
        g.press(3, Command::QuickMove(Slot::Belt(0)));
        g.press(3, Command::Close);
        g.reload();
        g.inventory(&[]);
        assert_eq!(g.actor.gear.armor[3], Some(quote.result));
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        let start = g.player.feet[2];
        for _ in 0..12 {
            for _ in 0..3 {
                g.actor
                    .move_player(&mut g.world, &mut g.player, [0., 1.], false, false, false)
                    .apply(&mut g.actor);
            }
            g.wait(1);
        }
        let distance = start - g.player.feet[2];
        let speed = if surface == Block::SoulSoil { 1.51 } else { 1. };
        assert!(
            (distance - 0.6 * 4.317 * speed).abs() < 0.001,
            "{surface:?}: {distance}"
        );
        g.reload();
        assert_eq!(g.actor.gear.armor[3].unwrap().soul_speed_boots(), 2);
        g.inventory(&[]);
    }
}

fn gold_market(customer: Body) -> (Game, u64) {
    let mut g = Game::new(77);
    g.actor.gear.armor[0] = stack(314, 1);
    g.actor.pack.items.belt[0] = stack(266, 2);
    g.life.entity([8.5, 116., 5.5], customer, 16);
    let id = g.life.entities.last().unwrap().id;
    face_mount(&mut g, id, 0.5);
    (g, id)
}

fn market_drops(g: &Game) -> Vec<Stack> {
    g.life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if e.at[1] >= 115. => Some(s),
            _ => None,
        })
        .collect()
}

fn check_market_hands(g: &Game, id: u64, looking: bool, kept: bool) {
    let e = g
        .life
        .visible(g.player.feet)
        .into_iter()
        .find(|e| e.id == id)
        .unwrap();
    assert_eq!(e.kit.inspecting_gold(), looking);
    assert_eq!(e.kit.keeping_gold(), kept);
}

#[test]
fn piglin_inspects_one_ingot_before_paying() {
    for armor in [false, true] {
        let (mut g, id) = gold_market(Body::Creature(Creature::Piglin));
        if !armor {
            g.actor.gear.armor[0] = None;
        }
        g.press(0, Command::Use);
        g.inventory(&[stack(266, 1)]);
        g.wait(58);
        g.reload();
        face_mount(&mut g, id, 0.5);
        g.press(0, Command::Use);
        g.inventory(&[stack(266, 1)]);
        g.wait(60);
        g.reload();
        assert_eq!(g.life.time, 120);
        check_market_hands(&g, id, true, false);
        assert!(market_drops(&g).is_empty());
        g.wait(1);
        check_market_hands(&g, id, false, false);
        let reward = market_drops(&g);
        assert_eq!(reward.len(), 1);
        assert_ne!(reward[0].id, 266);
        assert!(reward[0].valid());
        g.reload();
        g.wait(5);
        assert_eq!(g.actor.pack.items.belt[0], stack(266, 1));
        assert_eq!(market_drops(&g), reward);
    }
}

#[test]
fn piglin_juveniles_take_only_dropped_gold() {
    for body in [
        Body::Young(Creature::Piglin),
        Body::Creature(Creature::PiglinBrute),
    ] {
        let (mut g, _) = gold_market(body);
        g.press(0, Command::Use);
        g.inventory(&[stack(266, 2)]);
        g.reload();
        g.inventory(&[stack(266, 2)]);
    }
    for adult in [true, false] {
        let body = if adult {
            Body::Creature(Creature::Piglin)
        } else {
            Body::Young(Creature::Piglin)
        };
        let (mut g, id) = gold_market(body);
        g.player.pitch = -0.1;
        g.press(0, Command::Toss);
        g.wait(30);
        assert_eq!(g.actor.pack.items.belt[0], stack(266, 1));
        assert_eq!(market_drops(&g), [Stack::one(266)]);
        g.wait(45);
        g.reload();
        g.inventory(&[stack(266, 1)]);
        assert!(market_drops(&g).is_empty());
        check_market_hands(&g, id, true, false);
        let results = |g: &Game| {
            market_drops(g).len() + g.actor.pack.items.belt[1..].iter().flatten().count()
        };
        g.wait(75);
        assert_eq!(results(&g), 0);
        g.wait(60);
        g.reload();
        check_market_hands(&g, id, false, !adult);
        assert_eq!(results(&g), usize::from(adult));
        assert_eq!(g.actor.pack.items.belt[0], stack(266, 1));
    }
}

#[test]
fn piglin_witnesses_a_successful_storage_open() {
    for (station, blocked, hidden, busy) in [
        (Block::Chest, false, false, false),
        (Block::Chest, true, false, false),
        (Block::Chest, false, true, false),
        (Block::Chest, false, false, true),
        (Block::Furnace, false, false, false),
    ] {
        let (mut g, _) = gold_market(Body::Creature(Creature::Piglin));
        if busy {
            g.press(0, Command::Use);
            g.inventory(&[stack(266, 1)]);
        }
        g.world.set(10, 116, 8, station);
        if blocked {
            g.world.set(10, 117, 8, Block::Stone);
        }
        if hidden {
            g.world.set(8, 117, 7, Block::Stone);
        }
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(1, Command::Use);
        assert_eq!(
            matches!(g.actor.station, Station::Chest(_)),
            station == Block::Chest && !blocked
        );
        g.press(1, Command::Close);
        g.reload();
        if hidden {
            g.world.set(8, 117, 7, Block::Air);
        }
        g.wait(90);
        assert_eq!(
            g.actor.vitals.health < 20,
            station == Block::Chest && !blocked && !hidden && !busy,
            "{station:?} blocked={blocked} hidden={hidden} busy={busy}"
        );
        if busy {
            g.wait(28);
            assert_eq!(g.life.time, 121);
            assert_eq!(market_drops(&g).len(), 1);
            g.wait(70);
            assert_eq!(g.actor.vitals.health, 20);
        }
    }
}

#[test]
fn a_fatal_first_hit_returns_the_inspected_ingot() {
    for weapon in [261, 536] {
        for lethal in [true, false] {
            let (mut g, id) = gold_market(Body::Creature(Creature::Piglin));
            if lethal {
                g.life
                    .entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap()
                    .health = 1;
            }
            g.actor.pack.items.belt[1] = stack(weapon, 1);
            if weapon == 261 {
                g.actor.pack.items.belt[2] = stack(262, 1);
            }
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], stack(266, 1));
            g.reload();
            face_mount(&mut g, id, 1.);
            if weapon == 261 {
                g.press(1, Command::Use);
                g.wait(12);
                g.press(1, Command::ReleaseWeapon);
                g.reload();
                g.wait(4);
                assert_eq!(g.actor.pack.items.belt[2], None);
            } else {
                g.player.slot = 1;
                // Loading starts the spear's full 19-tick recharge.
                assert!(g.press(1, Command::Attack).thrust.is_none());
                g.wait(18);
                face_mount(&mut g, id, 1.);
                assert!(g.press(1, Command::Attack).thrust.is_some());
            }
            g.reload();
            let target = g.life.entities.iter().find(|e| e.id == id);
            assert_eq!(target.is_none(), lethal, "weapon={weapon}");
            if let Some(e) = target {
                assert!((1..16).contains(&e.health), "weapon={weapon}");
            }
            let recovered: Vec<_> = market_drops(&g)
                .into_iter()
                .filter(|s| s.id == 266)
                .collect();
            assert_eq!(
                recovered,
                vec![Stack::one(266); usize::from(lethal)],
                "weapon={weapon}"
            );
            assert_eq!(g.actor.pack.items.belt[0], stack(266, 1));
        }
    }
}
