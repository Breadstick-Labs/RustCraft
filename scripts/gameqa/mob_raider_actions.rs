// Replacing a Survival player with a Creative observer keeps the area
// active while taking away the Pillager's attack target.
#[test]
fn raider_action_interrupted_crossbow() {
    use rustcraft_survival::{Difficulty, life::MobSignal, progress::Mode};

    for (lost, changed_owner) in [(12, false), (35, false), (35, true)] {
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
        for t in 1..lost {
            g.wait(1);
            if t >= 5 {
                assert_eq!(pose(&g), MobSignal::Draw(((t - 5) * 4 / 5).min(20)));
            }
        }
        g.reload();
        let mut defender = std::mem::take(&mut g.actor);
        g.actor.owner = 55;
        g.actor.mode = Mode::Creative;
        for t in lost..=73 {
            g.wait(1);
            if t == 52 {
                g.reload();
            }
            assert!(!matches!(
                pose(&g),
                MobSignal::Draw(_) | MobSignal::Strike(_)
            ));
            assert_eq!(raider_missiles(&g), 0);
        }
        if changed_owner {
            defender.owner += 1;
        }
        g.actor = defender;
        let retained = lost == 35 && !changed_owner;
        let mut shots = vec![];
        for t in 74..=214 {
            g.wait(1);
            if t == 74 {
                assert_eq!(pose(&g) == MobSignal::Draw(20), retained);
                g.reload();
            }
            if pose(&g) == MobSignal::Strike(0) {
                assert_eq!(raider_missiles(&g), 1);
                shots.push(t);
                g.reload();
            }
        }
        assert_eq!(shots, if retained { [101, 156] } else { [140, 190] });
        assert_eq!(g.actor.vitals.health, 8);
    }
}

fn raider_missiles(g: &Game) -> usize {
    g.life
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
        .count()
}

#[test]
fn raider_action_crossbow_recovery() {
    use rustcraft_survival::{Difficulty, life::Weapon};
    // Align the final strike with the same successful equipment roll.
    for (age, leader, armed) in [
        (29, true, true),
        (30, true, true),
        (51, true, true),
        (30, false, true),
        (30, true, false),
    ] {
        let mut g = Game::new(64);
        g.life.rules.difficulty = Difficulty::Hard;
        g.life.time = 79 - age;
        g.life
            .entity([8.5, 116., 6.], Body::Creature(Creature::Pillager), 1);
        let e = &mut g.life.entities[0];
        if leader {
            e.form = Form::Captain;
        }
        if !armed {
            e.kit = e.kit.with_weapon(Weapon::Bare);
        }
        g.wait(age - 1);
        g.reload();

        // A disarmed captain can wander during the wait.
        let [x, _, z] = g.life.entities[0].at;
        g.player.yaw = (x - g.player.feet[0]).atan2(g.player.feet[2] - z);
        g.player.pitch = -0.1;
        g.press(0, Command::Attack);
        g.reload();
        assert_eq!(g.life.time, 79);
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::Pillager)))
        );
        assert_eq!(raider_missiles(&g), usize::from(age == 51));
        let drops = g.life.entities.iter().filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        });
        let banners = drops
            .clone()
            .filter(|s| *s == Stack::ominous_banner())
            .count();
        let bottles = drops
            .clone()
            .filter(|s| s.omen_amplifier().is_some())
            .count();
        assert_eq!(banners, usize::from(leader));
        assert_eq!(bottles, usize::from(leader));
        let mut weapons = drops.filter(|s| s.id == 532);
        let weapon = weapons.next();
        assert!(weapons.next().is_none());
        assert_eq!(weapon.is_some(), armed);
        if let Some(item) = weapon {
            assert!(item.valid_for_transfer() && item.damage() > 0);
            assert_eq!(item.loaded_arrow(), (age == 30).then_some(Stack::one(262)));
            g.player.feet[2] = 5.5;
            g.wait(20);
            g.reload();
            let slot = g
                .actor
                .pack
                .items
                .belt
                .iter()
                .position(|s| *s == Some(item))
                .unwrap();
            g.press(slot, Command::Use);
            g.reload();
            let used = g.actor.pack.items.belt[slot].unwrap();
            assert_eq!(used.loaded_arrow(), None);
            let loaded = age == 30;
            assert_eq!(used.damage(), item.damage() + u16::from(loaded));
            assert_eq!(
                g.life
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Thrown { item: 262, .. }))
                    .count(),
                usize::from(loaded)
            );
        }
    }
}

#[test]
fn raider_action_blocked_bite_after_reload() {
    use rustcraft_survival::{
        Difficulty,
        life::{MobSignal, combat::SHIELD},
    };

    // The starting clock selects whether blocking the first bite stuns the beast.
    for (offset, guarding, followups) in [
        (0, false, &[(48, 8, 13)][..]),
        (0, true, &[(48, 20, 26)]),
        (2, false, &[(68, 14, 13), (98, 2, 13)]),
        (2, true, &[(68, 20, 20), (98, 20, 33)]),
    ] {
        let mut g = Game::new(64);
        g.life.rules.difficulty = Difficulty::Normal;
        g.life.time = offset;
        g.life
            .entity([8.5, 116., 2.6], Body::Creature(Creature::Ravager), 100);
        let id = g.life.entities[0].id;
        g.actor.pack.items.belt[0] = stack(SHIELD, 1);
        let mut previous = (20, 0);
        let mut strikes = Vec::new();
        let mut changes = Vec::new();
        for t in 1..=followups.last().unwrap().0 {
            if t == 24 {
                g.reload();
                if !guarding {
                    g.player.slot = 1;
                }
            }
            if t == 1 || (t == 24 && guarding) {
                g.press(0, Command::Use);
            } else {
                g.wait(1);
            }
            let signal = g
                .life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
                .mob_signal();
            if signal == MobSignal::Strike(0) {
                strikes.push(t);
            }
            let hp = g.actor.vitals.health;
            let wear = g.actor.pack.items.belt[0].unwrap().damage();
            if (hp, wear) != previous {
                changes.push((t, hp, wear));
                previous = (hp, wear);
            }
        }
        let mut expected = vec![(19, 20, 13)];
        expected.extend_from_slice(followups);
        assert_eq!(changes, expected);
        assert!(strikes.into_iter().eq(expected.iter().map(|hit| hit.0)));
    }
}
