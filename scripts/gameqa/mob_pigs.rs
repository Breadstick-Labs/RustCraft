#[test]
fn pig_boost_uses_the_steering_hand_once() {
    for (off, spent) in [(false, 0), (true, 0), (false, 21), (true, 24)] {
        let mut g = Game::new(31);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Pig), 10);
        let id = g.life.entities[0].id;
        g.actor.pack.items.belt[0] = stack(329, 1);
        for _ in 0..2 {
            face_mount(&mut g, id, 0.45);
            g.press(0, Command::Use);
        }
        assert!(g.actor.mount.is_some());
        let stick = Some(Stack {
            meta: spent,
            ..Stack::one(643)
        });
        if off {
            g.actor.gear.offhand = stick;
        } else {
            g.actor.pack.items.belt[0] = stick;
        }
        let hand = |g: &Game| {
            if off {
                g.actor.gear.offhand
            } else {
                g.actor.pack.items.belt[0]
            }
        };
        g.player.pitch = 0.;
        g.press(0, Command::Use);
        let expected = if spent + 7 >= 25 {
            stack(346, 1)
        } else {
            Some(Stack {
                meta: spent + 7,
                ..Stack::one(643)
            })
        };
        assert_eq!(hand(&g), expected, "off={off}, spent={spent}");
        assert_eq!(g.actor.journal.used[&643], 1);
        g.reload();
        if spent == 0 {
            g.press(0, Command::Use);
            assert_eq!(hand(&g), expected);
            assert_eq!(g.actor.journal.used[&643], 1);
            g.press(0, Command::Dismount);
            g.press(0, Command::Use);
            assert_eq!(hand(&g), expected);
        }
    }
}

#[test]
fn pig_boost_returns_the_repaired_rod_with_its_anvil_history() {
    use rustcraft_survival::stonecutting::Target;
    for off in [false, true] {
        let mut g = Game::new(31);
        g.world.set(10, 116, 8, Block::Anvil);
        let stick = Some(Stack {
            meta: 21,
            ..Stack::one(643)
        });
        g.actor.gear.levels = 4;
        g.actor.pack.items.belt[..2].copy_from_slice(&[stick, stick]);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(3, Command::Use);
        for i in 0..=1 {
            g.press(3, Command::QuickMove(Slot::Belt(i)));
        }
        let quote = g.actor.workshop().unwrap();
        g.press(3, quote.command(Target::Inventory));
        g.press(3, Command::Close);
        g.inventory(&[Some(quote.result)]);
        assert_eq!(quote.result.damage(), 14);
        assert!(quote.result.meta > 8191);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Pig), 10);
        g.actor.pack.items.belt[1] = stack(329, 1);
        if off {
            g.press(2, Command::Inventory);
            g.press(2, Command::MoveStack(Slot::Belt(0), Slot::Offhand));
            g.press(2, Command::Close);
        }
        let id = g
            .life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::Pig)))
            .unwrap()
            .id;
        for _ in 0..2 {
            face_mount(&mut g, id, 0.45);
            if let Some(p) = g.press(1, Command::Use).teleport {
                g.player.relocate(p);
            }
        }
        let hand = |g: &Game| {
            if off {
                g.actor.gear.offhand.unwrap()
            } else {
                g.actor.pack.items.belt[0].unwrap()
            }
        };
        assert!(g.actor.mount.is_some());
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        if let Some(p) = g.press(0, Command::Use).teleport {
            g.player.relocate(p);
        }
        g.reload();
        let end = serde_json::to_value(&g.life).unwrap()["brains"][format!("{id}")]["boost_until"]
            .as_u64()
            .unwrap();
        assert_eq!(hand(&g).meta, quote.result.meta + 7);
        while g.life.time < end {
            g.player.yaw = (g.life.time / 10 % 4) as f32 * std::f32::consts::FRAC_PI_2;
            let p = g.step(None).teleport.unwrap();
            g.player.relocate(p);
        }
        g.press(0, Command::Use);
        g.reload();
        let r = hand(&g);
        assert_eq!(r.meta, quote.result.meta - u64::from(quote.result.damage()));
        assert!(r.valid_for_transfer());
        assert_eq!(r.id, 346);
        assert_eq!(r.damage(), 0);
        assert_eq!(g.actor.journal.used[&643], 2);
    }
}
