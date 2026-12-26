#[test]
fn raid_event_tipped_arrows_against_a_witch() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};
    for tipped in [false, true] {
        let mut g = Game::new(39);
        g.life
            .entity([8.5, 116., 4.5], Body::Creature(Creature::Witch), 26);
        let id = g.life.entities[0].id;
        let hp = |g: &Game| g.life.entities.iter().find(|e| e.id == id).unwrap().health;
        let arrow = if tipped {
            Formula::find(Kind::Harming, Grade::Strong)
                .unwrap()
                .stack(Delivery::Tipped)
        } else {
            Stack::one(262)
        };
        g.actor.pack.items.belt[0] = stack(532, 1);
        g.actor.pack.items.belt[1] = Some(Stack { count: 2, ..arrow });
        g.player.pitch = -0.09;
        // Unmodified shots deal seven and ten. Only the two coatings together reach a whole point.
        for (shot, delay) in [3, 1].into_iter().enumerate() {
            g.wait(delay);
            g.press(0, Command::Use);
            g.wait(24);
            g.press(0, Command::ReleaseWeapon);
            assert_eq!(
                g.actor.pack.items.belt[0].unwrap().loaded_arrow(),
                Some(arrow)
            );
            let before = hp(&g);
            assert_eq!(g.actor.pack.items.belt[1], (shot == 0).then_some(arrow));
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0].unwrap().loaded_arrow(), None);
            g.wait(1);
            assert_eq!(hp(&g), before);
            assert!(
                g.life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Thrown { item: 262, .. }))
            );
            g.reload();
            g.wait(2);
            let expected = if shot == 0 {
                19
            } else if tipped {
                8
            } else {
                9
            };
            assert_eq!(hp(&g), expected);
            g.reload();
            assert_eq!(hp(&g), expected);
        }
    }
}

#[test]
fn raid_event_pillager_reload_and_shield() {
    use rustcraft_survival::{
        Difficulty,
        life::{MobSignal, combat::SHIELD},
    };
    for case in 0..3 {
        let mut g = Game::new(64);
        g.life.rules.difficulty = Difficulty::Hard;
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::Pillager), 24);
        let id = g.life.entities[0].id;
        let pose = |g: &Game| {
            g.life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
                .mob_signal()
        };
        g.world.set(8, 116, 5, Block::Stone);
        g.world.set(9, 116, 5, Block::Stone);
        g.actor.pack.items.belt[0] = stack(1, 1);
        g.actor.pack.items.belt[1] = stack(SHIELD, 1);
        g.wait(17);
        assert_eq!(pose(&g), MobSignal::Draw(9));
        g.player.pitch = -0.204;
        g.player.yaw = if case == 0 { 0. } else { (1.0_f32 / 3.).atan() };
        assert_eq!(
            g.press(0, Command::Use).changed,
            Some([if case == 0 { 8 } else { 9 }, 117, 5])
        );
        g.reload();
        g.player.pitch = 0.;
        g.player.yaw = if case == 2 { std::f32::consts::PI } else { 0. };
        g.wait(1);
        let mut releases = Vec::new();
        for t in 20..=78 {
            if t == 51 {
                g.press(1, Command::Use);
            } else {
                g.wait(1);
            }
            if t == 30 {
                assert_eq!(pose(&g), MobSignal::Draw(20));
                g.reload();
            }
            if t == 31 {
                assert_eq!(pose(&g), MobSignal::Draw(20));
            }
            if pose(&g) == MobSignal::Strike(0) {
                releases.push(t);
                assert!(
                    g.life
                        .entities
                        .iter()
                        .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
                );
            }
        }
        let (shots, hp, wear): (&[u64], _, _) = match case {
            0 => (&[], 20, 0),   // solid cover
            1 => (&[62], 20, 7), // facing the shooter
            _ => (&[62], 14, 0),
        };
        assert_eq!(releases, shots);
        assert_eq!(g.actor.vitals.health, hp);
        g.inventory(&[
            None,
            Some(Stack {
                meta: wear,
                ..Stack::one(SHIELD)
            }),
        ]);
    }
}

#[test]
fn raid_event_ravager_shoulder_collision() {
    use rustcraft_survival::life::combat::SHIELD;
    for x in [9, 10] {
        let mut g = Game::new(64);
        g.life
            .entity([8.5, 116., 2.6], Body::Creature(Creature::Ravager), 100);
        let at = |g: &Game| {
            g.life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Ravager)))
                .unwrap()
                .at
        };
        // The first column catches the shoulder without blocking sight.
        for y in 116..=119 {
            g.world.set(x, y, 4, Block::PlacedLeaves);
        }
        g.actor.pack.items.belt[0] = stack(SHIELD, 1);
        g.press(0, Command::Use);
        g.reload();
        assert_eq!(g.world.get(x, 116, 4), Block::PlacedLeaves);
        g.wait(2);
        let before = at(&g);
        assert!((2.97..2.99).contains(&before[2]));
        for y in 116..=119 {
            assert_eq!(g.world.get(x, y, 4), Block::PlacedLeaves);
        }
        g.wait(1);
        if x == 9 {
            assert_eq!(at(&g), before);
        } else {
            assert!(at(&g)[2] > 3.1);
        }
        for restored in [false, true] {
            if restored {
                g.reload();
            }
            for y in 116..=119 {
                let leaf = if x == 9 && y < 119 {
                    Block::Air
                } else {
                    Block::PlacedLeaves
                };
                assert_eq!(g.world.get(x, y, 4), leaf);
            }
        }
    }
}

#[test]
fn raid_event_omen_and_milk() {
    use rustcraft_survival::encounter::RaidView;
    for milk in [false, true] {
        let mut g = Game::new(710);
        // A resident stays within reach of one bed throughout admission.
        g.life.rules.spawn_monsters = true;
        for x in 0..16 {
            for z in 0..16 {
                g.world.set(x, 115, z, Block::Stone);
            }
        }
        g.world.set(8, 116, 10, Block::Bed);
        for x in 7..=10 {
            for z in 9..=11 {
                if x == 7 || x == 10 || z == 9 || z == 11 {
                    for y in 116..=117 {
                        g.world.set(x, y, z, Block::Stone);
                    }
                }
            }
        }
        g.life
            .entity([9.5, 116., 10.5], Body::Creature(Creature::Villager), 20);
        g.actor.pack.items.belt[0] = stack(677, 1);
        g.actor.pack.items.belt[1] = stack(335, 1);
        let meter = |g: &Game| {
            g.life
                .encounter_view(&g.world, g.player.feet, &g.actor)
                .raid
        };
        let wave = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| {
                    matches!(
                        e.body,
                        Body::Creature(Creature::Pillager | Creature::Vindicator)
                    )
                })
                .map(|e| {
                    (
                        e.id,
                        matches!(e.body, Body::Creature(Creature::Vindicator)),
                        e.raid_captain(),
                    )
                })
                .collect::<Vec<_>>()
        };
        g.press(0, Command::Use);
        g.wait(31);
        g.inventory(&[stack(677, 1), stack(335, 1)]);
        g.wait(1);
        g.inventory(&[None, stack(335, 1)]);
        g.wait(66);
        if milk {
            g.press(1, Command::Use);
        } else {
            g.wait(1);
        }
        g.wait(32);
        g.inventory(&[None, stack(if milk { 325 } else { 335 }, 1)]);
        // One tick before Raid Omen expires.
        g.wait(501);
        assert_eq!(g.life.time, 633);
        assert_eq!(meter(&g), None);
        g.reload();
        assert_eq!(g.world.get(8, 116, 10), Block::Bed);
        g.wait(1);
        assert_eq!(meter(&g), (!milk).then_some(RaidView::Ongoing(0)));
        g.wait(299);
        assert_eq!(
            meter(&g),
            (!milk).then_some(RaidView::Ongoing((299 * u32::from(u16::MAX) / 300) as u16))
        );
        assert!(wave(&g).is_empty());
        g.reload();
        // Restored columns stream on demand. Load the landing area before the first wave.
        for x in -1..=1 {
            for z in -1..=1 {
                g.world.get(x * 16, 115, z * 16);
            }
        }
        g.wait(1);
        let group = wave(&g);
        assert_eq!(meter(&g), (!milk).then_some(RaidView::Ongoing(u16::MAX)));
        if milk {
            assert!(group.is_empty());
        } else {
            assert_eq!(group.len(), 6);
            assert_eq!(
                group
                    .iter()
                    .filter(|(_, axe, captain)| *axe && *captain)
                    .count(),
                1
            );
            assert_eq!(
                group
                    .iter()
                    .filter(|(_, axe, captain)| !axe && !captain)
                    .count(),
                5
            );
        }
        g.reload();
        g.world.get(8, 116, 10);
        g.wait(1);
        assert_eq!(wave(&g), group);
        assert_eq!(meter(&g), (!milk).then_some(RaidView::Ongoing(u16::MAX)));
    }
}

#[test]
fn raid_event_a_portal_keeps_the_travellers_remaining_effects() {
    use rustcraft_survival::travel::Dimension;
    for gate in [false, true] {
        let mut g = Game::new(7);
        g.life.time = 1197;
        if gate {
            g.world.set(8, 116, 8, Block::EndPortal);
        }
        g.life
            .entity([6.5, 116., 7.5], Body::Creature(Creature::Warden), 500);
        g.life.entity(
            [6.5, 116., 10.5],
            Body::Creature(Creature::ElderGuardian),
            80,
        );
        g.wait(2);
        g.reload();
        let owner = g.actor.owner;
        let effects = |l: &Life| (l.darkness(owner), l.mining_fatigue(owner));
        assert_eq!(effects(&g.life), (260, 5999));
        let travel = g.actor.journey.contact(&mut g.world, g.player.feet);
        assert_eq!(travel.is_some(), gate);
        if let Some(trip) = travel {
            assert_eq!(trip.dest, Dimension::End);
            let mut origin = std::mem::take(&mut g.life);
            g.life.rules.spawn_animals = false;
            g.life.rules.spawn_monsters = false;
            g.world = World::with_generator(7, trip.dest.generator());
            g.life.bring_homes(origin.take_homes(&g.actor));
            let at = g.life.arrive(&mut g.world, &mut g.actor, trip);
            g.player.relocate(at);
            assert_eq!(effects(&origin), (0, 0));
            assert_eq!(effects(&g.life), (260, 5999));
            g.reload();
        }
        g.wait(1);
        assert_eq!(effects(&g.life), (259, 5998));
    }
}

#[test]
fn raid_event_powder_snow_uses_the_creatures_own_turns() {
    for snowy in [false, true] {
        let mut g = Game::new(7);
        for x in 5..=7 {
            for z in 6..=8 {
                for y in 116..=118 {
                    let block = if x != 6 || z != 7 || y == 118 {
                        Block::Stone
                    } else if snowy {
                        Block::PowderSnow
                    } else {
                        Block::Air
                    };
                    g.world.set(x, y, z, block);
                }
            }
        }
        g.life
            .entity([6.5, 116., 7.5], Body::Creature(Creature::Cow), 10);
        let id = g.life.entities[0].id;
        let health = |g: &Game| g.life.entities.iter().find(|e| e.id == id).unwrap().health;
        g.wait(159);
        assert_eq!(health(&g), 10);
        g.reload();
        g.wait(1);
        assert_eq!(health(&g), 10 - u16::from(snowy));
        g.wait(39);
        assert_eq!(health(&g), 10 - u16::from(snowy));
        g.reload();
        g.wait(1);
        assert_eq!(health(&g), 10 - 2 * u16::from(snowy));
    }
}
