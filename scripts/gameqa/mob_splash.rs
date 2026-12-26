#[test]
fn raid_event_splash_from_the_ground() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};
    // Both doses land beyond four blocks. Only the nearer one still overlaps the player.
    for (pitch, z, ticks) in [(-0.14, 4.0833, 138), (-0.12, 4.0068, 0)] {
        let mut g = Game::new(39);
        let dose = Formula::find(Kind::Slowness, Grade::Base)
            .unwrap()
            .stack(Delivery::Splash);
        g.actor.pack.items.belt[0] = Some(dose);
        g.player.pitch = pitch;
        g.press(0, Command::Use);
        g.inventory(&[]);
        g.wait(2);
        assert!(g.actor.gear.effects.is_empty());
        assert!(
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Thrown { item: 373, .. }))
        );
        g.reload();
        let (time, impact) = loop {
            g.wait(1);
            assert!(g.life.time <= 30);
            if let Some(hit) = g.life.impacts.iter().find(|h| h.item == 373) {
                break (g.life.time, hit.at);
            }
        };
        assert_eq!(time, 11);
        assert!((impact[1] - 116.).abs() < 0.001 && (impact[2] - z).abs() < 0.001);
        let effect = |g: &Game| match g.actor.gear.effects.as_slice() {
            [] => 0,
            [dose] if dose.effect == Effect::Slowness && dose.amplifier == 0 && dose.splash => {
                dose.ticks
            }
            other => panic!("unexpected effects {other:?}"),
        };
        assert_eq!(effect(&g), ticks);
        g.reload();
        g.wait(1);
        assert_eq!(effect(&g), ticks.saturating_sub(1));
    }
}

#[test]
fn moving_thrower_can_catch_only_one_splash_after_reload() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};
    for order in [false, true] {
        for (position, duration) in [(8.5, 3352), (8.375, 3239), (5.125, 314), (4.5, 0)] {
            let mut g = Game::new(39);
            let mut guest = Explorer::default();
            guest.owner = 56;
            let mut other = Player::new(39);
            other.feet = [9.5, 116., 8.5];
            g.player.yaw = std::f32::consts::FRAC_PI_2;
            g.player.pitch = 0.;
            g.actor.pack.items.belt[0] = Some(
                Formula::find(Kind::Swiftness, Grade::Base)
                    .unwrap()
                    .stack(Delivery::Splash),
            );
            g.press(0, Command::Use);
            g.inventory(&[]);
            g.reload();
            g.player.feet[0] = position;
            let pair = [(&g.actor, &g.player), (&guest, &other)];
            if order {
                g.life.tick_players(&mut g.world, pair.into_iter().rev());
            } else {
                g.life.tick_players(&mut g.world, pair);
            }
            g.life
                .tick_actor(&mut g.world, &mut guest, other.feet, false);
            g.life
                .tick_actor(&mut g.world, &mut g.actor, g.player.feet, false);
            let hit = &g.life.impacts[0];
            assert_eq!(
                (g.life.impacts.len(), hit.owner, hit.item),
                (1, Some(42), 373)
            );
            assert!((hit.at[0] - 9.2).abs() < 0.001);
            assert_eq!(guest.gear.effects[0].ticks, 3599);
            let ticks = |g: &Game| match g.actor.gear.effects.as_slice() {
                [] => 0,
                [dose] => dose.ticks,
                _ => panic!("duplicate dose"),
            };
            assert_eq!(ticks(&g), duration);
            g.reload();
            g.wait(2);
            assert_eq!(ticks(&g), duration.saturating_sub(2));
            assert_eq!(
                g.life
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Thrown { item: 373, .. }))
                    .count(),
                0
            );
        }
    }
}
