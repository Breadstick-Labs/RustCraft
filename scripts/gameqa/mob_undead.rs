#[test]
fn undead_audit_saved_trident_can_be_reclaimed_once_only_by_its_thrower() {
    for (wear, delay, launched) in [(248, 8, false), (249, 9, false), (248, 9, true)] {
        let mut g = Game::new(7);
        g.world.set(8, 117, 6, Block::Stone);
        let trident = |meta| {
            Some(Stack {
                meta,
                ..Stack::one(531)
            })
        };
        g.actor.pack.items.belt[0] = trident(wear);
        let mut visitor = Explorer::default();
        visitor.owner = 71;
        g.press(0, Command::Use);
        g.wait(delay);
        g.press(0, Command::ReleaseWeapon);
        winter_checkpoint(&mut g);
        if !launched {
            assert_eq!(
                g.actor.pack.items.belt[0],
                trident(wear),
                "negative {wear} {delay}"
            );
            g.inventory(&[trident(wear)]);
            assert!(g.life.entities.is_empty());
            continue;
        }
        g.inventory(&[]);
        assert_eq!(g.life.entities.len(), 1);
        g.wait(2);
        std::mem::swap(&mut visitor, &mut g.actor);
        g.player.feet = [8.5, 116., 7.4];
        g.wait(10);
        winter_checkpoint(&mut g);
        g.inventory(&[]);
        std::mem::swap(&mut visitor, &mut g.actor);
        g.wait(2);
        assert_eq!(
            g.actor.pack.items.belt[0],
            trident(wear + 1),
            "first claim {:?}",
            serde_json::to_value(&g.life).unwrap()["tridents"]
        );
        g.inventory(&[trident(wear + 1)]);
        winter_checkpoint(&mut g);
        g.press(0, Command::Use);
        g.wait(12);
        g.press(0, Command::ReleaseWeapon);
        g.inventory(&[trident(wear + 1)]);
        assert!(g.life.entities.is_empty());
    }
}

#[test]
fn undead_audit_drowned_shell_and_rod_survive_a_saved_splash_once() {
    use rustcraft_survival::{
        alchemy::{Delivery, Formula, Grade, Kind},
        life::Weapon,
    };
    for young in [false, true] {
        for shell in [false, true] {
            let mut g = Game::new(7);
            g.life.set_world_time(15_000);
            g.life.time = 109;
            let kind = Creature::Drowned;
            g.life.entity(
                [8.5, 116., 6.5],
                if young {
                    Body::Young(kind)
                } else {
                    Body::Creature(kind)
                },
                1,
            );
            let drowned = &mut g.life.entities[0];
            drowned.kit = drowned
                .kit
                .with_weapon(Weapon::FishingRod)
                .with_shell(shell);
            g.actor.pack.items.belt[0] = Some(
                Formula::find(Kind::Healing, Grade::Base)
                    .unwrap()
                    .stack(Delivery::Splash),
            );
            g.player.pitch = (-0.4f32).asin();
            g.press(0, Command::Use);
            g.inventory(&[]);
            winter_checkpoint(&mut g);
            assert_eq!(
                g.life
                    .visible(g.player.feet)
                    .iter()
                    .find(|e| e.id == 1)
                    .unwrap()
                    .kit
                    .has_shell(),
                shell
            );
            g.player.feet = [8.5, 116., 11.5];
            g.wait(3);
            assert!(!g.life.entities.iter().any(|e| e.id == 1));
            for _ in 0..2 {
                winter_checkpoint(&mut g);
                let rewards = &serde_json::to_value(&g.life.encounter).unwrap()["rewards"];
                assert_eq!(rewards.as_array().unwrap().len(), 1);
                assert_eq!(rewards[0]["xp"], if young { 13 } else { 6 });
                let dropped = |id| {
                    g.life
                        .entities
                        .iter()
                        .filter_map(|e| match e.body {
                            Body::Drop(s) if s.id == id => Some(s),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                assert_eq!(dropped(691).len(), usize::from(shell));
                assert_eq!(
                    dropped(346),
                    [Stack {
                        meta: 27,
                        ..Stack::one(346)
                    }]
                );
                g.wait(2);
            }
        }
    }
}

#[test]
fn undead_audit_last_hit_expires_after_a_hundred_ticks_in_the_magma_pen() {
    for strike in [None, Some(100), Some(101)] {
        let mut g = Game::new(7);
        g.life.time = 99;
        g.life.set_world_time(15_000);
        g.life
            .entity([8.5, 116., 5.5], Body::Creature(Creature::Zombie), 11);
        g.world.set(8, 115, 5, Block::MagmaBlock);
        for (x, z) in [(7, 5), (9, 5), (8, 4), (8, 6)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 118, 5, Block::Stone);
        g.player.feet[2] = 8.2;
        g.player.pitch = -0.1;
        // The punch takes less than one HP, so death still needs eleven
        // floor pulses from tick 100 through 200. Keep the death roll fixed.
        for t in 100..=101 {
            g.step((strike == Some(t)).then_some(Command::Attack));
        }
        assert_eq!(g.life.entities[0].health, 10);
        g.player.feet[2] = 11.5;
        winter_checkpoint(&mut g);
        g.wait(98);
        assert_eq!(g.life.entities[0].health, 1);
        winter_checkpoint(&mut g);
        g.wait(1);
        assert_eq!(g.life.time, 200);
        assert!(!g.life.entities.iter().any(|e| e.id == 1));
        for _ in 0..2 {
            let credited = strike == Some(101);
            let rare = g
                .life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(Stack { id: 585, .. })))
                .count();
            assert_eq!(rare, usize::from(credited), "{strike:?}");
            let rewards = &serde_json::to_value(&g.life.encounter).unwrap()["rewards"];
            assert_eq!(rewards.as_array().unwrap().len(), usize::from(credited));
            winter_checkpoint(&mut g);
            g.wait(1);
        }
    }
}

#[test]
fn undead_audit_each_rescue_requires_a_fresh_totem() {
    for supplies in [1, 2] {
        let mut g = winter_zombie(2);
        g.life.entities[0].health = 1;
        for (x, z) in [(7, 5), (9, 5), (8, 4), (8, 6)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 118, 5, Block::Stone);
        g.actor.pack.items.belt[..supplies].fill(stack(705, 1));
        g.actor.pack.items.belt[2] = stack(276, 1);
        let health = |g: &Game| g.life.entities.iter().find(|e| e.id == 1).map(|e| e.health);
        let rewards = |g: &Game| {
            serde_json::to_value(&g.life.encounter).unwrap()["rewards"]
                .as_array()
                .unwrap()
                .len()
        };
        for slot in 0..supplies {
            g.player.feet[2] = 7.7;
            g.player.pitch = 0.;
            g.press(slot, Command::Toss);
            g.player.feet[2] = 8.2;
            g.wait(49);
            winter_checkpoint(&mut g);
            assert!(g.actor.pack.items.belt[slot].is_none());
            assert_eq!(saved_equipment(&g, 1, 0), stack(705, 1));
            g.player.pitch = -0.1;
            g.player.slot = 2;
            g.wait(13); // A just-switched sword no longer takes a whole point.
            g.press(2, Command::Attack);
            winter_checkpoint(&mut g);
            assert_eq!(health(&g), Some(1));
            assert_eq!(saved_equipment(&g, 1, 0), None);
            assert_eq!(rewards(&g), 0);
            g.wait(101);
            assert_eq!(health(&g), Some(1));
            assert_eq!(rewards(&g), 0);
        }
        g.press(2, Command::Attack);
        winter_checkpoint(&mut g);
        assert_eq!(health(&g), None);
        assert_eq!(rewards(&g), 1);
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(Stack { id: 705, .. })))
        );
    }
}
