#[test]
fn raid_event_a_witch_chooses_its_drink_after_a_hot_floor_hit() {
    use rustcraft_survival::life::MobSignal;
    // The first healing check misses, then the next turn can grant Fire Resistance.
    // Strike a tick earlier to replace the hot injury before that decision.
    for (hot, early) in [(false, false), (true, true), (true, false)] {
        let mut g = Game::new(2);
        if hot {
            g.world.set(8, 115, 6, Block::MagmaBlock);
        }
        g.life
            .entity([8.5, 116., 6.2], Body::Creature(Creature::Witch), 26);
        let id = g.life.entities[0].id;
        let witch = |g: &Game| {
            g.life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
        };
        let effect = |g: &Game| {
            let visible = g.life.visible(g.player.feet);
            g.life
                .elixir_view(g.player.feet, &visible, &g.actor, [])
                .creature(id)
                .effect
        };
        g.wait(9);
        assert_eq!(witch(&g).health, 26);
        if early {
            g.press(0, Command::Attack);
        } else {
            g.wait(1);
        }
        let hp = 26 - u16::from(hot);
        assert_eq!(witch(&g).health, hp - u16::from(early));
        assert!(!matches!(witch(&g).mob_signal(), MobSignal::Drink(_)));
        g.reload();
        if early {
            g.wait(1);
        } else {
            g.press(0, Command::Attack);
        }
        assert_eq!(witch(&g).health, hp - 1);
        assert!(witch(&g).at[2] < 6.);
        let drinks = hot && !early;
        if drinks {
            assert_eq!(witch(&g).mob_signal(), MobSignal::Drink(0));
        } else {
            assert!(!matches!(witch(&g).mob_signal(), MobSignal::Drink(_)));
        }
        g.wait(32);
        g.reload();
        assert_eq!(effect(&g), None);
        if drinks {
            assert_eq!(witch(&g).mob_signal(), MobSignal::Drink(31));
        }
        assert_eq!(witch(&g).health, hp - 1);
        g.wait(1);
        let expected = drinks.then_some(Effect::FireResistance);
        assert_eq!(effect(&g), expected);
        g.reload();
        assert_eq!(effect(&g), expected);
    }
}
#[test]
fn raid_event_healing_clears_only_the_resisted_damage_it_pays() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};
    // Resistance III leaves a fraction of the first bolt's damage. With four
    // points missing, strong healing covers that fraction. With five missing,
    // the same full-looking health bar still hides damage from the first hit.
    for (missing, healed, second) in [(0, 24, 21), (4, 24, 21), (5, 24, 20), (6, 23, 19)] {
        let mut g = Game::new(39);
        g.life.entity(
            [8.5, 116., 4.5],
            Body::Creature(Creature::Pillager),
            24 - missing,
        );
        let id = g.life.entities[0].id;
        let hp = |g: &Game| g.life.entities.iter().find(|e| e.id == id).unwrap().health;
        let arrow = Formula::find(Kind::Healing, Grade::Strong)
            .unwrap()
            .stack(Delivery::Tipped);
        g.actor.pack.items.belt[0] = stack(532, 1);
        g.actor.pack.items.belt[1] = Some(arrow);
        g.actor.pack.items.belt[2] = Some(
            Formula::find(Kind::TurtleMaster, Grade::Base)
                .unwrap()
                .stack(Delivery::Splash),
        );
        g.actor.pack.items.belt[3] = Some(Stack::charged_crossbow());
        g.player.pitch = -0.09;
        g.press(2, Command::Use);
        g.wait(2);
        g.press(0, Command::Use);
        g.wait(24);
        g.press(0, Command::ReleaseWeapon);
        assert_eq!(
            g.actor.pack.items.belt[0].unwrap().loaded_arrow(),
            Some(arrow)
        );
        assert_eq!(g.actor.pack.items.belt[1], None);
        assert_eq!(hp(&g), 24 - missing);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0].unwrap().loaded_arrow(), None);
        g.wait(2);
        g.reload();
        assert_eq!(hp(&g), healed);
        g.wait(16);
        g.press(3, Command::Use);
        assert_eq!(g.actor.pack.items.belt[3].unwrap().loaded_arrow(), None);
        g.wait(4);
        g.reload();
        assert_eq!(hp(&g), second, "missing {missing}");
    }
}

#[test]
fn poison_spends_the_last_fractional_heart_before_touching_health() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};

    fn consume(g: &mut Game, slot: usize) {
        g.press(slot, Command::Eat);
        assert!(g.actor.interaction.eating());
        g.wait(31);
        g.press(slot, Command::EndMeal);
        assert!(!g.actor.interaction.eating());
    }

    for (turtle, fifths) in [(false, 4_u64), (true, 2)] {
        let mut g = Game::new(42);
        g.life.rules.natural_regeneration = false;
        let drink = |kind| {
            Some(
                Formula::find(kind, Grade::Long)
                    .unwrap()
                    .stack(Delivery::Drink),
            )
        };
        g.actor.pack.items.belt[0] = stack(701, 1);
        g.actor.pack.items.belt[1] = drink(Kind::TurtleMaster);
        g.actor.pack.items.belt[2] = drink(Kind::Poison);
        g.actor.pack.items.belt[3] = drink(Kind::TurtleMaster);
        consume(&mut g, 0);
        assert_eq!(g.actor.gear.absorption(), 16);
        if turtle {
            consume(&mut g, 1);
        }
        consume(&mut g, 2);
        assert_eq!(g.actor.gear.active(Effect::Poison), Some(0));

        // Resistance I or III spends four or two fifths per poison pulse.
        // Renew the stronger potion without skipping any of the 25-tick pulses.
        let pulses = 80 / fifths;
        for tick in 1..=25 * pulses + 1 {
            match tick {
                500 if turtle => {
                    g.press(3, Command::Eat);
                }
                532 if turtle => {
                    g.press(3, Command::EndMeal);
                }
                _ => g.wait(1),
            }
            if tick % 25 != 1 {
                continue;
            }
            let n = 1 + tick / 25;
            assert_eq!(
                g.actor.gear.active(Effect::Resistance),
                Some(if turtle { 2 } else { 0 })
            );
            let left = 80_u64.saturating_sub(n * fifths);
            assert_eq!(
                u64::from(g.actor.gear.absorption()),
                left.div_ceil(5),
                "pulse {n}"
            );
            if n <= pulses {
                assert_eq!(g.actor.vitals.exact_health(), 20., "pulse {n}");
                if n >= pulses - 1 {
                    g.reload();
                }
            } else {
                let expected = 20. - fifths as f32 / 5.;
                assert!((g.actor.vitals.exact_health() - expected).abs() < 1e-5);
            }
        }
    }
}

#[test]
fn witch_harming_reports_only_a_fatal_splash_after_reload() {
    use rustcraft_survival::life::ShotKind;
    for hp in [7, 3] {
        let mut g = Game::new(0);
        g.actor.vitals.health = hp;
        g.life
            .entity([8.5, 116., 3.5], Body::Creature(Creature::Witch), 26);
        let in_flight = |g: &Game| {
            g.life.entities.iter().any(|e| {
                matches!(
                    e.body,
                    Body::Shot {
                        kind: ShotKind::Potion,
                        ..
                    }
                )
            })
        };
        g.wait(61);
        assert!(in_flight(&g));
        g.reload();
        g.wait(6);
        assert!(in_flight(&g));
        assert_eq!(g.actor.vitals.health, hp);
        g.wait(1);
        assert!(!in_flight(&g));
        for _ in 0..2 {
            assert_eq!(g.actor.vitals.health, hp.saturating_sub(6));
            assert_eq!(
                g.actor.vitals.death_message() == "Killed by a witch's potion",
                hp <= 6
            );
            g.reload();
        }
    }
}

#[test]
fn self_splash_never_attributes_a_witch() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};
    let mut g = Game::new(0);
    g.actor.vitals.health = 1;
    g.actor.pack.items.belt[0] = Some(
        Formula::find(Kind::Harming, Grade::Base)
            .unwrap()
            .stack(Delivery::Splash),
    );
    g.player.pitch = -1.55;
    g.press(0, Command::Use);
    g.wait(10);
    g.reload();
    assert_eq!(g.actor.vitals.health, 0);
    assert_eq!(
        g.actor.vitals.death_message(),
        "Killed by a Potion of Harming"
    );
}
