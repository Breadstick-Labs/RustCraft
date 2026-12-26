mod mounted_loot {
    use super::*;
    use Creature::*;
    use rustcraft_survival::life::{Jockey, Weapon};

    pub(super) fn pair(mount: Creature, kind: Creature, young: bool) -> Game {
        let mut g = Game::new(25);
        g.life.set_world_time(18_000);
        g.actor.pack.items.belt[0] = stack(276, 1);
        let (lift, z) = match mount {
            Chicken => (0.5125, 6.5),
            ZombieHorse => (if young { 1.13125 } else { 0.61875 }, 6.5),
            CamelHusk => (if young { 1.8125 } else { 1.3 }, 7.0),
            _ => unreachable!(),
        };
        g.life.entity([8.5, 116., 6.5], Body::Creature(mount), 1);
        let body = if young {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        };
        g.life.entity([8.5, 116. + lift, z], body, 1);
        let rider = g.life.entities.last_mut().unwrap();
        rider.kit = rider.kit.with_weapon(Weapon::IronSpear);
        let seat = Jockey { mount: 1, rider: 2 };
        let mut data = serde_json::to_value(&g.life).unwrap();
        data["jockeys"] = serde_json::json!([seat]);
        if mount == Chicken {
            data["recovery"] = serde_json::json!({"patients":{},"grateful":{},"dizzy":{},"cages":[],"jockey_chickens":[1]});
        }
        g.life = serde_json::from_value(data).unwrap();
        assert!(g.life.valid_horses());
        assert_eq!(g.life.jockeys(), [seat]);
        g
    }

    // One point against innate armor leaves a fractional wound. Confirm the
    // intended passenger was hit and stayed seated without paying out early.
    pub(super) fn reload_wounded_rider(g: &mut Game, id: u64) {
        let seats = g.life.jockeys().to_vec();
        assert!(seats.iter().any(|j| j.rider == id));
        let wound = |g: &Game| {
            let save = serde_json::to_value(&g.life).unwrap();
            save["alchemy"][1]["armor_wounds"][id.to_string()]
                .as_u64()
                .expect("first blow must leave a wound on the intended rider")
        };
        let damage = wound(g);
        assert!(damage > 0);
        g.reload();
        assert_eq!(wound(g), damage);
        assert_eq!(
            g.life.entities.iter().find(|e| e.id == id).unwrap().health,
            1
        );
        assert_eq!(g.life.jockeys(), seats);
        assert_eq!(g.actor.journal.kills, 0);
        assert!(g.life.encounter.view(g.player.feet).rewards.is_empty());
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_)))
        );
    }

    fn charge_for_rider(g: &mut Game) {
        // Give the sword time to recharge out of reach. Rider 2 has a positive
        // horse and camel draw on tick 21, regardless of which body died first.
        g.player.feet = [8.5, 116., 14.5];
        g.wait(20 - g.life.time);
    }

    pub(super) fn kill_seated_rider(g: &mut Game, mount: Creature) {
        let (lift, pitch) = match mount {
            Chicken => (0., -0.27),
            ZombieHorse => (0., 0.21),
            CamelHusk => (1., 0.),
            _ => unreachable!(),
        };
        let strike = |g: &mut Game| {
            assert_eq!(g.life.jockeys(), [Jockey { mount: 1, rider: 2 }]);
            let [x, y, z] = g.life.entities.iter().find(|e| e.id == 1).unwrap().at;
            g.player.feet = [x, y + lift, z + 2.];
            g.player.pitch = pitch;
            g.press(0, Command::Attack);
        };
        strike(g);
        reload_wounded_rider(g, 2);
        charge_for_rider(g);
        strike(g);
        assert_eq!(g.life.time, 21);
        assert!(!g.life.entities.iter().any(|e| e.id == 2));
    }

    fn payout(g: &Game, expected: Option<u16>) {
        assert!(g.life.jockeys().is_empty());
        assert!(g.life.valid_horses());
        let items: Vec<_> = g
            .life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if matches!(s.id, 40 | 586) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(items.as_slice(), expected.map(Stack::one).as_slice());
    }

    fn collect_experience(g: &mut Game) -> u32 {
        let world = serde_json::to_value(&g.life.encounter).unwrap();
        let rewards = world["rewards"].as_array().unwrap();
        assert_eq!(rewards.len(), 1);
        let xp = rewards[0]["xp"].as_u64().unwrap() as u32;
        g.player.feet = g.life.encounter.view(g.player.feet).rewards[0];
        g.wait(1);
        assert!(g.life.encounter.view(g.player.feet).rewards.is_empty());
        xp
    }

    #[test]
    fn rider_reward_depends_on_the_seat_at_death_across_restarts() {
        for (mount, kind, item) in [(ZombieHorse, Zombie, 40), (CamelHusk, Husk, 586)] {
            for young in [true, false] {
                for rider_first in [false, true] {
                    let mut g = pair(mount, kind, young);
                    g.reload();
                    eprintln!("{mount:?} young={young} rider_first={rider_first}");
                    if rider_first {
                        kill_seated_rider(&mut g, mount);
                    } else {
                        g.player.pitch = -0.55;
                        g.press(0, Command::Attack);
                    }
                    let survivor = if rider_first { 1 } else { 2 };
                    assert_eq!(g.actor.journal.kills, 1);
                    assert!(g.life.entities.iter().any(|e| e.id == survivor));
                    let expected = rider_first.then_some(item);
                    payout(&g, expected);
                    let rider_xp = if young { 13..=15 } else { 6..=8 };
                    let mount_xp = 1..=3;
                    g.reload();
                    let first = collect_experience(&mut g);
                    assert!(if rider_first { &rider_xp } else { &mount_xp }.contains(&first));
                    if rider_first {
                        g.wait(3);
                    } else {
                        charge_for_rider(&mut g);
                    }
                    let at = g
                        .life
                        .entities
                        .iter()
                        .find(|e| e.id == survivor)
                        .unwrap()
                        .at;
                    g.player.feet = [at[0], at[1], at[2] + 2.];
                    g.player.pitch = -0.48;
                    g.press(0, Command::Attack);
                    if !rider_first {
                        assert_eq!(g.life.time, 21);
                    }
                    assert_eq!(g.actor.journal.kills, 2, "{:?} {:?}", at, g.life.entities);
                    g.reload();
                    payout(&g, expected);
                    let second = collect_experience(&mut g);
                    assert!(if rider_first { &mount_xp } else { &rider_xp }.contains(&second));
                    let mut xp = Explorer::default().gear;
                    xp.gain(first + second);
                    g.reload();
                    g.wait(1);
                    assert_eq!(
                        (g.actor.gear.levels, g.actor.gear.progress),
                        (xp.levels, xp.progress)
                    );
                    payout(&g, expected);
                }
            }
        }
    }

    #[test]
    fn a_chicken_passenger_does_not_earn_the_horse_or_camel_drop() {
        for kind in [Zombie, Husk] {
            let mut g = pair(Chicken, kind, true);
            g.reload();
            kill_seated_rider(&mut g, Chicken);
            g.reload();
            assert_eq!(g.actor.journal.kills, 1);
            assert!(g.life.entities.iter().any(|e| e.id == 1));
            assert!((13..=15).contains(&collect_experience(&mut g)));
            payout(&g, None);
        }
    }

    #[test]
    fn a_single_jab_can_kill_both_without_losing_the_riders_drop() {
        for both in [true, false] {
            let mut g = pair(ZombieHorse, Zombie, false);
            g.actor.pack.items.belt[0] = stack(536, 1);
            g.player.feet = [8.5, 116., 10.5];
            g.player.pitch = if both { -0.1 } else { -0.36 };
            g.press(0, Command::Attack);
            assert_eq!(g.actor.journal.kills, if both { 2 } else { 1 });
            g.reload();
            assert!(!g.life.entities.iter().any(|e| e.id == 1));
            assert_eq!(g.life.entities.iter().any(|e| e.id == 2), !both);
            payout(&g, both.then_some(40));
        }
    }
}
