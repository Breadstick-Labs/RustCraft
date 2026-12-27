#[test]
fn mount_audit_camel_rejects_extra_riders_and_promotes_the_rear() {
    use Creature::{Camel, CamelHusk};
    for kind in [Camel, CamelHusk] {
        for blocked in [false, true] {
            let mut g = Game::new(25);
            g.life.set_world_time(18_000);
            g.life.entity([8.5, 116., 6.5], Body::Creature(kind), 32);
            if blocked {
                g.world.set(8, 119, 5, Block::Stone);
            }
            g.actor.pack.items.belt[0] = stack(329, 1);
            let board = |g: &mut Game| {
                face_mount(g, 1, 0.8);
                g.press(0, Command::Use).teleport
            };
            assert_eq!(board(&mut g), None);
            g.inventory(&[]);
            let front = board(&mut g).unwrap();
            let mut driver = Explorer::default();
            driver.owner = 71;
            std::mem::swap(&mut g.actor, &mut driver);
            let rear = board(&mut g);
            assert_eq!(rear.is_none(), blocked);
            g.reload();
            let mut third = Explorer::default();
            third.owner = 77;
            std::mem::swap(&mut g.actor, &mut third);
            assert_eq!(board(&mut g), None);
            assert!(g.actor.mount.is_none());
            std::mem::swap(&mut g.actor, &mut third);
            assert_eq!(g.life.camel_seat(&driver), Some(front));
            assert_eq!(g.life.camel_seat(&g.actor), rear);
            assert!(g.life.valid_horses());
            std::mem::swap(&mut g.actor, &mut driver);
            g.player.relocate(front);
            g.press(0, Command::Dismount);
            assert!(g.actor.mount.is_none());
            std::mem::swap(&mut g.actor, &mut driver);
            g.reload();
            if blocked {
                assert!(g.actor.mount.is_none());
                continue;
            }
            let promoted = g.life.camel_seat(&g.actor).unwrap();
            assert_eq!(promoted, front);
            assert_ne!(Some(promoted), rear);
            g.player.relocate(promoted);
            g.player.yaw = 0.;
            let z = g.life.entities[0].at[2];
            for _ in 0..5 {
                g.life
                    .control_mount(&g.actor, &g.player, Some(([0., 1.], false)), false);
                let next = g.step(None).teleport.unwrap();
                g.player.relocate(next);
            }
            assert!(g.life.entities[0].at[2] < z);
        }
    }
}

#[test]
fn mount_audit_zombie_horse_lure_is_distinct_from_healing() {
    for (distance, item, follows) in [(10., 40, true), (10.01, 40, false), (10., 39, false)] {
        let mut g = Game::new(25);
        g.life.set_world_time(18_000);
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::ZombieHorse), 17);
        g.player.feet[2] = 2.5 + distance;
        g.actor.pack.items.belt[0] = stack(item, 1);
        g.wait(1);
        g.reload();
        let snapshot = serde_json::to_value(&g.life).unwrap();
        let plan = &snapshot["brains"]["1"]["plan"];
        assert_eq!(plan["goal"] == "Follow", follows);
        if follows {
            assert_eq!(plan["destination"], serde_json::json!(g.player.feet));
        }
        g.wait(8);
        g.inventory(&[stack(item, 1)]);
        assert_eq!(g.life.entities[0].health, 17);
        if follows {
            assert!(g.life.entities[0].at[2] > 2.75);
        }
        let [x, y, z] = g.life.entities[0].at;
        g.player.feet = [x, y, z + 2.];
        face_mount(&mut g, 1, 0.8);
        g.press(0, Command::Use);
        g.reload();
        assert_eq!(g.life.entities[0].health, if item == 40 { 20 } else { 17 });
        assert_eq!(
            g.actor.pack.items.belt[0],
            (item != 40).then(|| Stack::one(item))
        );
        assert!(serde_json::to_value(&g.life).unwrap()["environment"]["love"]["1"].is_null());
    }
}

#[test]
fn mount_audit_tame_shell_accepts_visitors_but_requires_saddle_to_steer() {
    for kind in [Creature::Nautilus, Creature::ZombieNautilus] {
        for saddle in [false, true] {
            let mut g = Game::new(7);
            g.life.set_world_time(18_000);
            for x in 6..=10 {
                for z in 3..=8 {
                    for y in 116..=119 {
                        g.world.set(x, y, z, Block::Water);
                    }
                }
            }
            g.life.entity([8.5, 116., 6.5], Body::Creature(kind), 15);
            g.actor.pack.items.belt[0] = stack(518, 12);
            for _ in 0..12 {
                face_mount(&mut g, 1, 0.55);
                g.press(0, Command::Use);
                if g.notice() == Some(Feedback::Tamed) {
                    break;
                }
            }
            assert!(g.life.visible(g.player.feet)[0].bonded());
            let mut owner = Explorer::default();
            owner.owner = 71;
            owner.pack.items.belt[0] = stack(419, 1);
            owner.pack.items.belt[1] = stack(529, 1);
            if saddle {
                owner.pack.items.belt[2] = stack(329, 1);
            }
            std::mem::swap(&mut g.actor, &mut owner);
            let mount = |g: &mut Game, slot| {
                face_mount(g, 1, 0.55);
                g.press(slot, Command::Use).teleport
            };
            // Horse armor cannot occupy the shell slot.
            if let Some(pos) = mount(&mut g, 0) {
                let old = g.player.feet;
                g.player.relocate(pos);
                g.press(3, Command::Dismount);
                g.player.relocate(old);
            }
            assert_eq!(g.actor.pack.items.belt[0], stack(419, 1));
            assert!(g.life.horse_tack(1).and_then(|t| t.armor).is_none());
            assert_eq!(mount(&mut g, 1), None);
            if saddle {
                assert_eq!(mount(&mut g, 2), None);
            }
            g.inventory(&[stack(419, 1)]);
            let seat = mount(&mut g, 3).unwrap();
            g.player.relocate(seat);
            g.player.pitch = 0.;
            g.reload();
            let visible = g.life.visible(g.player.feet);
            let view = g
                .life
                .horse_view(g.player.feet, &visible, &owner, [&g.actor]);
            assert!(view.valid(&visible, &owner, 1));
            let shell = view.animal(1).unwrap();
            assert_eq!(shell.rider, Some(1));
            assert_eq!(shell.tack.armor, stack(529, 1));
            assert_eq!(shell.tack.saddle, saddle.then(|| Stack::one(329)));
            g.life
                .control_horse(&g.actor, &g.player, Some(([0., 1.], true)));
            let next = g.step(None).teleport.unwrap();
            g.player.relocate(next);
            let visible = g.life.visible(g.player.feet);
            let view = g
                .life
                .horse_view(g.player.feet, &visible, &g.actor, [&owner]);
            assert!(view.valid(&visible, &g.actor, 1));
            assert_eq!(view.animal(1).unwrap().charge, u8::from(saddle));
        }
    }
}

#[test]
fn mount_audit_llama_parents_keep_tack_and_have_one_untamed_calf() {
    use Creature::{Llama, TraderLlama};
    for (first, second, child) in [
        (Llama, TraderLlama, Llama),
        (TraderLlama, Llama, Llama),
        (TraderLlama, TraderLlama, TraderLlama),
        (Llama, Llama, Llama),
    ] {
        let mut g = Game::new(63);
        for (kind, x) in [(first, 7.75), (second, 9.25)] {
            g.life.entity([x, 116., 6.5], Body::Creature(kind), 15);
        }
        let belt = &mut g.actor.pack.items.belt;
        belt[0] = stack(4099, 12);
        belt[1] = stack(54, 2);
        belt[2] = stack(171, 2);
        let approach = |g: &mut Game, id| {
            let [x, y, z] = g.life.entities.iter().find(|e| e.id == id).unwrap().at;
            g.player.feet = [x, y, z + 2.];
            face_mount(g, id, 1.);
        };
        for id in [1, 2] {
            for _ in 0..5 {
                approach(&mut g, id);
                g.press(0, Command::Use);
            }
            approach(&mut g, id);
            mount_step(&mut g, 3, Some(Command::Use));
            assert!(g.actor.mount.is_some());
            for _ in 0..600 {
                mount_step(&mut g, 3, None);
                if g.life
                    .horse_view(g.player.feet, &g.life.visible(g.player.feet), &g.actor, [])
                    .animal(id)
                    .unwrap()
                    .tame
                {
                    break;
                }
            }
            mount_step(&mut g, 3, Some(Command::Dismount));
            for slot in [1, 2] {
                approach(&mut g, id);
                g.press(slot, Command::Use);
            }
        }
        g.inventory(&[stack(4099, 2)]);
        for id in [1, 2] {
            approach(&mut g, id);
            g.press(0, Command::Use);
        }
        g.inventory(&[]);
        let calves = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Young(k) => Some((e.id, k)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        g.wait(25);
        g.reload();
        assert!(calves(&g).is_empty());
        g.wait(35);
        g.reload();
        g.wait(25);
        let offspring = calves(&g);
        assert_eq!(offspring.len(), 1, "{first:?} + {second:?}");
        assert_eq!(offspring[0].1, child);
        let visible = g.life.visible(g.player.feet);
        let view = g.life.horse_view(g.player.feet, &visible, &g.actor, []);
        assert!(view.valid(&visible, &g.actor, 0));
        for id in [1, 2] {
            let parent = view.animal(id).unwrap();
            assert!(parent.tame && parent.cargo_slots >= 3);
            assert_eq!(parent.tack.armor, stack(171, 1));
        }
        let calf = view.animal(offspring[0].0).unwrap();
        assert!(!calf.tame);
        assert_eq!(calf.cargo_slots, 0);
        assert_eq!(calf.tack, Default::default());
    }
}

#[test]
fn mount_audit_grown_strider_steers_from_upper_seat_and_survives_separation() {
    use rustcraft_survival::life::Jockey;
    for victim in [1, 2] {
        for offhand in [false, true] {
            let mut g = Game::new(77);
            for x in 5..=11 {
                for z in 3..=7 {
                    g.world.set(x, 115, z, Block::Lava);
                }
            }
            // A wild pair on its last two childhood ticks, one already injured.
            g.life.entity(
                [8.5, 116., 6.5],
                Body::Creature(Creature::Strider),
                if victim == 1 { 1 } else { 20 },
            );
            g.life.entity(
                [8.5, 117.7, 6.5],
                Body::Young(Creature::Strider),
                if victim == 2 { 1 } else { 20 },
            );
            let mut saved = serde_json::to_value(&g.life).unwrap();
            saved["entities"][1]["age"] = 23_998.into();
            saved["jockeys"] = serde_json::json!([Jockey { mount: 1, rider: 2 }]);
            g.life = serde_json::from_value(saved).unwrap();
            let belt = &mut g.actor.pack.items.belt;
            belt[0] = stack(329, 1);
            belt[1] = stack(329, 1);
            belt[2] = stack(707, 1);
            let mut guest = Explorer::default();
            guest.owner = 71;
            guest.pack.items.belt[0] = stack(276, 1);
            g.wait(1);
            g.reload();
            assert_eq!(g.life.jockey_on(1), Some(2));
            assert!(matches!(
                g.life.entities[1].body,
                Body::Young(Creature::Strider)
            ));
            g.wait(1);
            assert!(matches!(
                g.life.entities[1].body,
                Body::Creature(Creature::Strider)
            ));
            if offhand {
                g.press(3, Command::Inventory);
                g.press(3, Command::MoveStack(Slot::Belt(2), Slot::Offhand));
                g.press(3, Command::Close);
                assert_eq!(g.actor.gear.offhand, stack(707, 1));
            }
            for (id, slot) in [(1, 0), (2, 1)] {
                face_mount(&mut g, id, 0.7);
                g.press(slot, Command::Use);
                assert_eq!(g.life.horse_tack(id).and_then(|t| t.saddle), stack(329, 1));
                face_mount(&mut g, id, 0.7);
                mount_step(&mut g, 3, Some(Command::Use));
                assert_eq!(g.actor.mount.is_some(), id == 2);
            }
            g.reload();
            let rod = |g: &Game| {
                if offhand {
                    g.actor.gear.offhand
                } else {
                    g.actor.pack.items.belt[2]
                }
            };
            let slot = if offhand { 3 } else { 2 };
            for _ in 0..2 {
                mount_step(&mut g, slot, Some(Command::Use));
                assert_eq!(rod(&g).unwrap().meta, 1);
            }
            // A second player strikes either link, leaving the other alive.
            let seat = g.player.feet;
            std::mem::swap(&mut g.actor, &mut guest);
            g.player.feet = [8.5, 116., 8.5];
            face_mount(&mut g, victim, 0.7);
            g.press(0, Command::Attack);
            g.wait(1);
            std::mem::swap(&mut g.actor, &mut guest);
            g.player.relocate(seat);
            g.life.validate_ride(&mut g.actor);
            g.reload();
            assert_eq!(g.life.jockey_on(1), None);
            assert!(!g.life.entities.iter().any(|e| e.id == victim));
            assert!(
                g.life
                    .entities
                    .iter()
                    .any(|e| e.id == 3 - victim && e.health == 20)
            );
            assert_eq!(g.actor.mount.is_some(), victim == 1);
            assert_eq!(rod(&g).unwrap().meta, 1);
            assert!(g.life.valid_horses());
        }
    }
}
