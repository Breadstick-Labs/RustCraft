#[test]
fn frost_named_archer_restarts_after_last_moment_rescue() {
    use rustcraft_survival::{
        alchemy::{Delivery, Formula, Grade, Kind},
        life::Weapon,
    };
    for interrupt in [false, true] {
        let mut g = Game::new(73);
        g.life.time = 3_600_000;
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
        g.life.set_world_time(17999);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Skeleton), 11);
        // A left-handed archer with an enchanted bow and golden boots.
        g.life.equip_raider(931, Creature::Skeleton);
        for (x, z) in [(8, 5), (7, 6), (9, 6), (8, 7)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 117, 5, Block::Stone);
        g.world.set(8, 118, 6, Block::Stone);
        // Stay behind cover during the long waits. The rear wall and
        // front opening let the same bucket fill and empty the pen.
        for z in 5..=10 {
            g.world.set(7, 117, z, Block::Stone);
        }
        g.actor.pack.items.belt[1] = stack(663, 1);
        g.actor.pack.items.belt[2] = stack(652, 1);
        let id = raid_tag(&mut g, "Frost");
        let kit = g.life.entities[0].kit;
        let bow = saved_equipment(&g, id, 0).unwrap();
        let boots = saved_equipment(&g, id, 4).unwrap();
        assert_eq!((bow.id, boots.id), (261, 317));
        assert!(kit.left_handed() && bow.spells().0 != 0 && boots.spells().0 != 0);
        let check = |g: &Game, kind, shaking| {
            let visible = g.life.visible(g.player.feet);
            let archer = visible.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(archer.body, Body::Creature(k) if k==kind));
            assert_eq!(archer.health, if kind == Creature::Stray { 20 } else { 11 });
            assert_eq!(archer.form == Form::Transforming, shaking);
            assert_eq!(archer.at.map(|v| v.floor() as i32), [8, 116, 6]);
            assert_eq!(archer.kit, kit);
            assert_eq!(archer.weapon(), Weapon::Bow);
            let view = g.life.village_view(g.player.feet, g.actor.owner, &visible);
            assert_eq!(view.name_for(id), Some("Frost"));
            assert_eq!(view.equipment_for(id).1, 17);
            assert_eq!(saved_equipment(g, id, 0), Some(bow));
            assert_eq!(saved_equipment(g, id, 4), Some(boots));
        };
        g.player.pitch = 0.03;
        assert_eq!(g.press(2, Command::Use).changed, Some([8, 117, 6]));
        let start = g.life.time;
        g.player.feet[0] = 5.5;
        g.wait(141);
        check(&g, Creature::Skeleton, false);
        g.wait(1);
        winter_checkpoint(&mut g);
        check(&g, Creature::Skeleton, true);
        g.wait(298);
        winter_checkpoint(&mut g);
        g.player.feet[0] = 8.5;
        g.player.pitch = 0.03;
        // Scoop after tick 441. The missing contact at 442 cancels the
        // pending change at 443, just before the fresh bucket goes in.
        if interrupt {
            assert_eq!(g.press(2, Command::Use).changed, Some([8, 117, 6]));
            assert_eq!(g.actor.pack.items.belt[2], stack(652, 1));
            g.wait(1);
            winter_checkpoint(&mut g);
            check(&g, Creature::Skeleton, true);
            assert_eq!(g.press(2, Command::Use).changed, Some([8, 117, 6]));
            check(&g, Creature::Skeleton, false);
            g.player.feet[0] = 5.5;
            g.wait(441);
            g.player.feet[0] = 8.5;
        } else {
            g.wait(1);
        }
        g.wait(1);
        winter_checkpoint(&mut g);
        check(&g, Creature::Skeleton, true);
        g.wait(1);
        winter_checkpoint(&mut g);
        check(&g, Creature::Stray, false);
        assert_eq!(g.life.time - start, if interrupt { 886 } else { 443 });
        assert_eq!(g.press(2, Command::Use).changed, Some([8, 117, 6]));
        g.player.pitch = -0.1;
        g.wait(1);
        for _ in 0..6 {
            g.press(1, Command::Attack);
            g.wait(14);
        }
        winter_checkpoint(&mut g);
        assert!(!g.life.entities.iter().any(|e| e.id == id));
        assert_eq!(g.life.name_for(id), None);
        assert_eq!(saved_equipment(&g, id, 0), None);
        assert_eq!(saved_equipment(&g, id, 4), None);
        let tipped = Formula::find(Kind::Slowness, Grade::Base)
            .unwrap()
            .stack(Delivery::Tipped);
        let drops = |item| {
            g.life
                .entities
                .iter()
                .filter_map(move |e| match e.body {
                    Body::Drop(stack) if stack.id == item => Some(stack),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(drops(tipped.id), [tipped]);
        let recovered = drops(boots.id);
        assert_eq!(recovered.len(), usize::from(interrupt));
        if interrupt {
            assert_eq!(recovered[0].spells(), boots.spells());
            assert!(recovered[0].damage() > 0);
        }
    }
}

#[test]
fn frost_arrow_coatings_survive_flight_and_expire_on_time() {
    use rustcraft_survival::alchemy::Dose;
    let peer_effect = |g: &Game| {
        let feet = [10.5, 116., 10.5];
        let visible = g.life.visible(feet);
        let view = g
            .life
            .elixir_view(feet, &visible, &Explorer::default(), [&g.actor]);
        assert!(view.valid(&visible, 1, g.life.time));
        view.peers[0].effect
    };
    for (kind, coating) in [
        (Creature::Skeleton, None),
        (Creature::Stray, Some((Effect::Slowness, 600))),
        (Creature::Parched, Some((Effect::Weakness, 600))),
        (Creature::Bogged, Some((Effect::Poison, 100))),
    ] {
        for (armor, guard, health) in [(false, false, 16), (true, false, 18), (false, true, 20)] {
            let mut g = Game::new(1093);
            g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
            g.life.set_world_time(15000);
            g.actor.owner = 1;
            g.player.feet = [8.5, 116., 12.5];
            g.player.pitch = -0.058;
            g.actor.pack.items.belt[0] = stack(700, 1);
            if armor {
                g.actor.gear.armor[1] = stack(311, 1);
            }
            g.life.entity([8.5, 116., 2.5], Body::Creature(kind), 16);
            g.wait(18);
            g.step(guard.then_some(Command::Use));
            g.wait(3);
            assert!(
                g.life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
            );
            // Active blocking is held input. Save the other shots during flight.
            if !guard {
                g.reload();
            }
            g.wait(3);
            assert_eq!(g.actor.vitals.health, 20);
            assert!(g.actor.gear.effects.is_empty());
            g.wait(1);
            assert_eq!(
                g.actor.vitals.health, health,
                "{kind:?} armor={armor} guard={guard}"
            );
            assert_eq!(
                g.actor.pack.items.belt[0].unwrap().damage(),
                if guard { 5 } else { 0 }
            );
            if armor {
                assert_eq!(g.actor.gear.armor[1].unwrap().damage(), 1);
            }
            let applied = coating.filter(|_| !guard);
            assert_eq!(peer_effect(&g), applied.map(|(effect, _)| effect));
            let Some((effect, ticks)) = applied else {
                assert!(g.actor.gear.effects.is_empty());
                continue;
            };
            let dose = Dose {
                effect,
                ticks,
                amplifier: 0,
                splash: false,
            };
            assert_eq!(g.actor.gear.effects, [dose]);
            // Shelter the player from subsequent shots while the first dose runs out.
            for y in 116..=118 {
                for x in 7..=9 {
                    for z in 11..=13 {
                        if x != 8 || z != 12 || y == 118 {
                            g.world.set(x, y, z, Block::Stone);
                        }
                    }
                }
            }
            g.reload();
            assert_eq!(peer_effect(&g), Some(effect));
            for elapsed in 0..ticks {
                assert_eq!(
                    g.actor.gear.effects,
                    [Dose {
                        ticks: ticks - elapsed,
                        ..dose
                    }]
                );
                if effect == Effect::Poison {
                    // The arrow's hurt window absorbs the first pulse.
                    let damage = [26, 51, 76].into_iter().filter(|&at| elapsed >= at).count() as u8;
                    assert_eq!(g.actor.vitals.health, health - damage);
                }
                g.wait(1);
            }
            assert!(g.actor.gear.effects.is_empty());
            assert_eq!(peer_effect(&g), None);
        }
    }
}

#[test]
fn frost_sheared_bogged_keeps_its_poison_but_cannot_pay_twice() {
    // A fresh cut on tick four still reaches the same animal. Cutting a tick
    // earlier must preclude that second payout even across the reload.
    for early in [false, true] {
        let mut g = Game::new(1);
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        g.life.set_world_time(15000);
        g.actor.owner = 1;
        g.player.pitch = -0.15;
        g.actor.pack.items.belt[0] = stack(359, 1);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Bogged), 16);
        let id = g.life.entities.last().unwrap().id;
        let coat = |g: &Game| {
            g.life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
                .form
                .shorn() as u8
        };
        g.wait(2);
        assert_eq!(coat(&g), 0);
        g.step(early.then_some(Command::Use));
        g.reload();
        assert_eq!(coat(&g), u8::from(early));
        assert_eq!(
            g.actor.pack.items.belt[0].unwrap().damage(),
            u16::from(early)
        );
        g.press(0, Command::Use);
        assert_eq!(coat(&g), 1);
        assert_eq!(g.actor.pack.items.belt[0].unwrap().damage(), 1);
        let mut caps = g
            .life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        caps.sort_by_key(|s| s.id);
        assert_eq!(
            caps,
            [Stack::one(39), Stack::one(if early { 40 } else { 39 })]
        );
        g.wait(17);
        assert!(g.actor.gear.effects.is_empty());
        g.wait(1);
        assert_eq!(g.actor.gear.active(Effect::Poison), Some(0));
        assert_eq!(g.actor.gear.effects[0].ticks, 100);
        assert_eq!(coat(&g), 1);
    }
}
