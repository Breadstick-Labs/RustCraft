#[test]
fn contact_heat_spends_one_held_totem_before_any_death_or_drops() {
    for source in [Block::Fire, Block::SoulFire, Block::Lava] {
        for protected in [false, true] {
            let mut g = winter_zombie(2);
            g.life.entities[0].health = 1;
            for (x, z) in [(7, 5), (9, 5), (8, 4), (8, 6)] {
                g.world.set(x, 116, z, Block::Stone);
            }
            g.world.set(8, 118, 5, Block::Stone);
            if protected {
                g.actor.pack.items.belt[0] = stack(705, 1);
                g.player.feet[2] = 7.7;
                g.press(0, Command::Toss);
                g.player.feet[2] = 8.2;
                g.wait(49);
                assert_eq!(saved_equipment(&g, 1, 0), stack(705, 1));
            }
            if source == Block::SoulFire {
                g.world.set(8, 115, 5, Block::SoulSoil);
            }
            g.world.set(8, 116, 5, source);
            winter_checkpoint(&mut g);
            g.wait(1);
            winter_checkpoint(&mut g);
            let living = |g: &Game| g.life.entities.iter().find(|e| e.id == 1).map(|e| e.health);
            assert_eq!(
                living(&g),
                protected.then_some(1),
                "{source:?} protected={protected}"
            );
            assert_eq!(saved_equipment(&g, 1, 0), None);
            g.wait(11);
            winter_checkpoint(&mut g);
            assert_eq!(living(&g).is_some(), protected);
            assert_eq!(g.actor.journal.kills, 0);
            assert!(
                !g.life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s.id == 705))
            );
        }
    }
}

#[test]
fn contact_heat_restarts_inside_the_hurt_window_without_a_second_pulse() {
    for (block, damage) in [
        (Block::Fire, 1),
        (Block::SoulFire, 2),
        (Block::Lava, 4),
        (Block::Campfire, 1),
        (Block::SoulCampfire, 2),
        (Block::Campfire.with_campfire_lit(false), 0),
        (Block::SoulCampfire.with_campfire_lit(false), 0),
    ] {
        let mut g = Game::new(37);
        for (x, z) in [(7, 5), (9, 5), (8, 4), (8, 6)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 118, 5, Block::Stone);
        g.world.set(
            8,
            115,
            5,
            if block == Block::SoulFire {
                Block::SoulSoil
            } else {
                Block::Netherrack
            },
        );
        g.world.set(8, 116, 5, block);
        let y = if block.is_campfire() { 116.4375 } else { 116. };
        g.life
            .entity([8.5, y, 5.5], Body::Creature(Creature::Cow), 10);
        let id = g.life.entities[0].id;
        for tick in 1..=11 {
            g.wait(1);
            if tick == 5 {
                g.reload();
            }
            let hp = g.life.entities.iter().find(|e| e.id == id).unwrap().health;
            assert_eq!(
                hp,
                10 - damage * if tick < 11 { 1 } else { 2 },
                "{block:?} t{tick}"
            );
        }
    }
}

#[test]
fn contact_heat_cooks_the_drop_but_only_pays_for_a_recent_hit() {
    use rustcraft_survival::progress::Goal;
    for strike in [false, true] {
        let mut g = Game::new(7);
        g.life.entity(
            [8.5, 116., 5.5],
            Body::Creature(Creature::Pig),
            1 + u16::from(strike),
        );
        let id = g.life.entities[0].id;
        g.player.feet[2] = 8.0;
        g.player.pitch = -0.32;
        g.step(strike.then_some(Command::Attack));
        assert_eq!(g.life.entities[0].health, 1);
        for (x, z) in [(7, 5), (9, 5), (8, 4), (8, 6)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 115, 5, Block::Netherrack);
        g.world.set(8, 117, 5, Block::Stone);
        g.player.feet[2] = 11.5;
        g.world.set(8, 116, 5, Block::Fire);
        g.reload();
        if strike {
            g.wait(9);
            assert!(g.life.entities.iter().any(|e| e.id == id && e.health == 1));
            g.reload();
        }
        // Start the contact tick with the pen streamed back in.
        assert_eq!(g.world.get(8, 116, 5), Block::Fire);
        assert!(!g.actor.journal.has(Goal::Adventure));
        g.wait(1);
        assert_eq!(g.actor.journal.has(Goal::Adventure), strike);
        assert!(!g.actor.journal.has(Goal::Enemy));
        assert!(
            !g.life.entities.iter().any(|e| e.id == id),
            "strike={strike} t={} {:?} {:?}",
            g.life.time,
            g.life.entities,
            g.world.get(8, 116, 5)
        );
        g.world.set(8, 116, 5, Block::Air);
        for _ in 0..2 {
            let has = |item| {
                g.life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s.id == item))
            };
            assert!(has(320));
            assert!(!has(319));
            let rewards = &serde_json::to_value(&g.life.encounter).unwrap()["rewards"];
            assert_eq!(rewards.as_array().unwrap().len(), usize::from(strike));
            g.reload();
            assert_eq!(g.actor.journal.has(Goal::Adventure), strike);
            g.wait(1);
        }
    }
}

#[test]
fn contact_heat_magma_needs_ground_contact_to_hurt_or_prime_a_cube() {
    for gap in [0., 0.125, 0.1875, 0.25] {
        for cargo in [None, Some(46), Some(5)] {
            let (mut g, id) = sulfur_pen(false);
            if let Some(item) = cargo {
                g.actor.pack.items.belt[0] = stack(item, 1);
                g.press(0, Command::Use);
                assert!(g.actor.pack.items.belt[0].is_none());
            }
            g.life.entities.iter_mut().find(|e| e.id == id).unwrap().at = [8.5, 116. + gap, 6.5];
            g.world.set(8, 115, 6, Block::MagmaBlock);
            g.reload();
            // Measure the first active turn, after streaming the pen.
            assert_eq!(g.world.get(8, 115, 6), Block::MagmaBlock);
            g.wait(1);
            g.reload();
            let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
            let saved = serde_json::to_value(&g.life).unwrap();
            let fuse = saved["families"]["primer"][id.to_string()].as_u64();
            assert_eq!(
                fuse,
                (gap == 0. && cargo == Some(46)).then_some(120),
                "gap {gap}, cargo {cargo:?}"
            );
            assert_eq!(
                e.health,
                8 - u16::from(gap == 0. && cargo.is_none()),
                "gap {gap}, cargo {cargo:?}"
            );
        }
    }
}

#[test]
fn contact_heat_leaves_a_warden_unharmed_and_unlit() {
    for block in [Block::Fire, Block::SoulFire, Block::Lava, Block::Campfire] {
        let mut g = Game::new(37);
        g.life.rules.spawn_monsters = true;
        g.world.set(
            8,
            115,
            5,
            if block == Block::SoulFire {
                Block::SoulSoil
            } else {
                Block::Netherrack
            },
        );
        g.world.set(8, 116, 5, block);
        let y = if block.is_campfire() { 116.4375 } else { 116. };
        g.life
            .entity([8.5, y, 5.5], Body::Creature(Creature::Warden), 500);
        let id = g.life.entities[0].id;
        g.reload();
        assert_eq!(g.world.get(8, 116, 5), block);
        g.wait(1);
        g.reload();
        let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.health, 500, "{block:?}");
        let saved = serde_json::to_value(&g.life).unwrap();
        assert!(saved["burning"][id.to_string()].is_null(), "{block:?}");
    }
}

#[test]
fn soul_fire_ignition_respects_its_base_after_restart() {
    for id in [259, 385] {
        for (base, top, lights) in [
            (Block::SoulSand, 116.875, true),
            (Block::SoulSoil, 117., true),
            (Block::Slab, 116.5, false),
        ] {
            let mut g = Game::new(42);
            g.world.set(8, 116, 6, base);
            g.actor.pack.items.belt[0] = stack(id, 1);
            g.player.pitch = (top - g.player.eye().y).atan2(2.);
            g.reload();

            // Both the recessed sand and the lower slab must be valid targets.
            let held = g.actor.pack.items.belt[0];
            let target = placement::target(&mut g.world, &g.player, held).unwrap();
            let site = [8, 117, 6];
            assert_eq!(target.hit, ([8, 116, 6], site), "{base:?}");
            assert!(target.clear_of(&g.player));
            let outcome = g.press(0, Command::Use);
            assert_eq!(
                outcome.changed,
                lights.then_some(site),
                "{base:?} with {id}"
            );

            g.reload();
            g.wait(5);
            assert_eq!(g.world.get(8, 116, 6), base);
            let above = g.world.get(8, 117, 6);
            assert_eq!(above, if lights { Block::SoulFire } else { Block::Air });
            let left = g.actor.pack.items.belt[0];
            if !lights {
                assert_eq!(left, held);
            } else if id == 259 {
                assert_eq!(left.unwrap().damage(), 1);
            } else {
                assert_eq!(left, None);
            }
        }
    }
}
