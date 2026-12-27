mod courser {
    use super::*;
    use rustcraft_survival::life::{
        ActorView, Ride,
        horses::{Appearance, Armor, Coat, SEAT, Tack},
    };

    fn horse(g: &Game, id: u64) -> &ActorView {
        g.life.entities.iter().find(|e| e.id == id).unwrap()
    }

    fn approach(g: &mut Game, id: u64) {
        let [x, y, z] = horse(g, id).at;
        g.player.feet = [x, y, z + 2.];
        face_mount(g, id, 1.);
    }

    fn view(g: &Game, id: u64) -> Appearance {
        let nearby = g.life.visible(g.player.feet);
        let mounts = g.life.horse_view(g.player.feet, &nearby, &g.actor, []);
        assert!(g.life.valid_horses() && mounts.valid(&nearby, &g.actor, 0));
        *mounts.animal(id).unwrap()
    }

    fn train(g: &mut Game, id: u64) {
        assert!(!view(g, id).tame);
        for _ in 0..10 {
            approach(g, id);
            g.press(0, Command::Use);
        }
        approach(g, id);
        mount_step(g, 1, Some(Command::Use));
        assert_eq!(g.actor.mount, Some(Ride::Horse(id)));
        for _ in 0..600 {
            mount_step(g, 1, None);
            if view(g, id).tame {
                break;
            }
        }
        assert!(view(g, id).tame);
        mount_step(g, 1, Some(Command::Dismount));
        assert_eq!(g.actor.mount, None);
    }

    #[test]
    fn a_horse_needs_a_saddle_to_steer_after_reload() {
        let saddle = stack(329, 1);
        let armor = stack(Armor::Diamond as u16, 1);
        for saddled in [false, true] {
            let mut g = Game::new(63);
            g.life
                .entity([8.5, 116., 6.5], Body::Creature(Creature::Horse), 15);
            let supplies = [stack(322, 10), None, saddle, armor];
            g.actor.pack.items.belt[..supplies.len()].copy_from_slice(&supplies);
            for slot in [2, 3] {
                approach(&mut g, 1);
                g.press(slot, Command::Use);
            }
            g.inventory(&supplies);
            assert_eq!(view(&g, 1).tack, Tack::default());

            train(&mut g, 1);
            approach(&mut g, 1);
            g.press(3, Command::Use);
            approach(&mut g, 1);
            if saddled {
                g.press(2, Command::Use);
            } else {
                g.wait(1);
            }
            let gear = Tack {
                armor,
                saddle: if saddled { saddle } else { None },
            };
            let remaining = [None, None, if saddled { None } else { saddle }];
            g.inventory(&remaining);
            assert_eq!(view(&g, 1).tack, gear);
            approach(&mut g, 1);
            mount_step(&mut g, 1, Some(Command::Use));
            g.reload();
            let ridden = view(&g, 1);
            assert!(ridden.tame);
            assert_eq!(ridden.rider, Some(0));
            assert_eq!(ridden.tack, gear);
            assert_eq!(g.actor.mount, Some(Ride::Horse(1)));

            let start = horse(&g, 1).at;
            g.player.yaw = 0.;
            for _ in 0..3 {
                g.life
                    .control_horse(&g.actor, &g.player, Some(([0., 1.], false)));
                g.player.feet = g.step(None).teleport.expect("attached rider");
                let [x, y, z] = horse(&g, 1).at;
                assert_eq!(g.player.feet, [x, y + SEAT, z]);
            }
            if saddled {
                assert!(horse(&g, 1).at[2] < start[2] - 1.);
            } else {
                assert_eq!(horse(&g, 1).at, start);
            }
            mount_step(&mut g, 1, Some(Command::Dismount));
            g.reload();
            assert_eq!(g.actor.mount, None);
            assert_eq!(view(&g, 1).rider, None);
            assert_eq!(view(&g, 1).tack, gear);
            g.inventory(&remaining);
        }
    }

    fn coat(g: &Game, id: u64) -> Coat {
        Coat::from_code(horse(g, id).fleece).unwrap()
    }

    fn foals(g: &Game) -> Vec<u64> {
        g.life
            .entities
            .iter()
            .filter_map(|e| matches!(e.body, Body::Young(Creature::Horse)).then_some(e.id))
            .collect()
    }

    #[test]
    fn two_horses_pass_color_and_markings_to_one_foal() {
        for second in [1, 2] {
            let mut g = Game::new(7);
            for x in [7.75, 9.25] {
                g.life
                    .entity([x, 116., 6.5], Body::Creature(Creature::Horse), 15);
            }
            let left = coat(&g, 1);
            let right = coat(&g, 2);
            assert_ne!(left.color, right.color);
            assert_ne!(left.marking, right.marking);
            g.actor.pack.items.belt[0] = stack(322, 22);
            train(&mut g, 1);
            train(&mut g, 2);
            g.inventory(&[stack(322, 2)]);
            // An already courted adult cannot take its partner's meal.
            approach(&mut g, 1);
            g.press(0, Command::Use);
            assert_eq!(g.notice(), Some(Feedback::Fed));
            g.inventory(&[stack(322, 1)]);
            approach(&mut g, second);
            g.press(0, Command::Use);
            let remaining = if second == 1 { stack(322, 1) } else { None };
            g.inventory(&[remaining]);
            g.wait(25);
            g.reload();
            g.wait(24);
            assert!(foals(&g).is_empty());
            g.wait(1);
            let born = foals(&g);
            assert_eq!(born.len(), usize::from(second == 2));
            // This seed draws the second parent's color and the first parent's markings.
            let inherited = Coat {
                color: right.color,
                marking: left.marking,
            };
            if let [id] = born[..] {
                assert_eq!(coat(&g, id), inherited);
            }
            g.reload();
            g.wait(55);
            assert_eq!(foals(&g), born);
            g.inventory(&[remaining]);
            assert_eq!([coat(&g, 1), coat(&g, 2)], [left, right]);
            for id in [1, 2] {
                assert!(matches!(
                    horse(&g, id).body,
                    Body::Creature(Creature::Horse)
                ));
                assert!(view(&g, id).tame);
            }
            if let [id] = born[..] {
                assert_eq!(coat(&g, id), inherited);
                let young = view(&g, id);
                assert!(!young.tame);
                assert_eq!(young.tack, Tack::default());
                assert_eq!(young.rider, None);
                assert_eq!(horse(&g, id).health, young.max_health);
                approach(&mut g, id);
                face_mount(&mut g, id, 0.5);
                mount_step(&mut g, 1, Some(Command::Use));
                assert_eq!(g.notice(), Some(Feedback::NeedsAdult));
                assert_eq!(g.actor.mount, None);
            }
        }
    }
}
