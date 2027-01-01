use super::*;

fn count(l: &Life, item: u16) -> u8 {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == item => Some(s.count),
            _ => None,
        })
        .sum()
}

fn mounted_rolls(l: &Life, id: u64, item: u16) {
    let victim = unique(&l.entities, id).unwrap().clone();
    let mut life = l.clone();
    life.entities.retain(|e| e.id != id);
    let remaining = life.entities.len();
    for level in 0..=3 {
        let mut counts = [0u32; 5];
        for time in 0..4096 {
            life.time = time;
            life.creature_loot(&victim, level);
            counts[count(&life, item) as usize] += 1;
            life.entities.truncate(remaining);
        }
        // A uniform 0–1 roll plus a rounded uniform Looting bonus.
        let expected = match level {
            0 => [6, 6, 0, 0, 0],
            1 => [3, 6, 3, 0, 0],
            2 => [1, 3, 3, 1, 0],
            _ => [1, 3, 4, 3, 1],
        };
        for (n, w) in counts.into_iter().zip(expected) {
            if w == 0 {
                assert_eq!(n, 0);
            } else {
                assert!(
                    n.abs_diff(4096 * w / expected.iter().sum::<u32>()) < 160,
                    "{item} {level} {counts:?}"
                );
            }
        }
    }
}

#[test]
fn both_ages_use_their_own_mount_and_looting_draw() {
    let mut plains = horsemen::plains();
    let mut desert = camels::desert();
    for child in [false, true] {
        let (horse, j) = horsemen::horseman(&mut plains, child);
        mounted_rolls(&horse, j.rider, 40);
        let camel = camels::pack(&mut desert, if child { 27_711 } else { 424 });
        mounted_rolls(&camel, camel.jockeys[0].rider, 586);
    }
}

#[test]
fn a_chicken_never_qualifies_for_the_horse_or_camel_ingredient() {
    let mut w = pen();
    for k in [Zombie, Husk] {
        let (mut life, j) = pair(&mut w, Some(false));
        life.entities
            .iter_mut()
            .find(|e| e.id == j.rider)
            .unwrap()
            .body = Body::Young(k);
        let mut life = load(&life);
        let victim = unique(&life.entities, j.rider).unwrap().clone();
        for time in 0..64 {
            life.time = time;
            life.creature_loot(&victim, 3);
        }
        assert_eq!((count(&life, 40), count(&life, 586)), (0, 0));
    }
}

#[test]
fn simultaneous_environmental_deaths_keep_the_seat_until_loot_in_both_orders() {
    let mut w = horsemen::plains();
    let (base, j) = horsemen::horseman(&mut w, false);
    for reversed in [false, true] {
        let mut life = base.clone();
        if reversed {
            life.entities.reverse();
        }
        for e in &mut life.entities {
            e.health = 0;
        }
        life.tick(&mut w, &[]);
        assert_eq!(count(&life, 40), 1);
        assert!(life.jockeys.is_empty());
        assert!(life.encounter.consume_creature_reward(j.rider).is_none());
        assert!(life.encounter.consume_creature_reward(j.mount).is_none());
        let mut life = load(&life);
        life.tick(&mut w, &[]);
        assert_eq!(count(&life, 40), 1);
    }
}

#[test]
fn a_lethal_charge_keeps_the_impact_seat_but_a_survivor_is_unseated() {
    let mut w = horsemen::plains();
    let (base, j) = horsemen::horseman(&mut w, false);
    let aim = Aim {
        feet: [520.5, 116., 523.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    for damage in [0, 4, 100] {
        let mut life = load(&base);
        life.time = 1;
        let mut player = Explorer::default();
        let i = life.entities.iter().position(|e| e.id == j.rider).unwrap();
        let contact = combat::spear::Impact {
            damage,
            push: true,
            unseat: true,
        };
        life.attack_with(&mut w, aim, 536, &mut player, i, Some(contact));
        let saved = load(&life);
        assert!(saved.jockeys.is_empty());
        assert_eq!(count(&saved, 40), u8::from(damage == 100));
        assert_eq!(unique(&saved.entities, j.rider).is_none(), damage == 100);
    }
}

#[test]
fn lava_chicken_ignores_heat_and_looting_and_needs_recent_credit() {
    let mut w = pen();
    for age in [None, Some(false), Some(true)] {
        let (base, seat) = pair(&mut w, age);
        let victim = unique(&base.entities, seat.rider).unwrap().clone();
        for level in 0..=3 {
            for burning in [false, true] {
                let mut l = load(&base);
                if burning {
                    l.burning.insert(seat.rider, l.time + 80);
                }
                l.player_loot(&victim, level);
                assert_eq!(count(&l, 2269), 1);
            }
        }
        for ticks in [None, Some(99), Some(100)] {
            for reverse in [false, true] {
                let mut l = load(&base);
                l.time = 18000;
                if let Some(delay) = ticks {
                    l.recent_hits.remember(seat.rider, l.time + 1 - delay);
                }
                let mut l = load(&l);
                if reverse {
                    l.entities.reverse();
                }
                for e in &mut l.entities {
                    e.health = 0;
                }
                l.tick(&mut w, &[]);
                assert!(l.jockeys.is_empty());
                let mut l = load(&l);
                l.tick(&mut w, &[]);
                assert_eq!(
                    count(&l, 2269),
                    u8::from(ticks == Some(99)),
                    "{age:?} {ticks:?} reversed={reverse}"
                );
            }
        }
    }
}

#[test]
fn a_young_zombie_villager_is_not_a_lava_chicken_source() {
    let (mut life, seat) = pair(&mut pen(), None);
    let rider = life
        .entities
        .iter_mut()
        .find(|e| e.id == seat.rider)
        .unwrap();
    rider.form = Form::Infected(crate::life::villagers::Outfit::from_code(1, false));
    rider.at[1] += 0.0625;
    assert!(rider.zombie_villager().is_some());
    let mut life = load(&life);
    let victim = unique(&life.entities, seat.rider).unwrap().clone();
    life.player_loot(&victim, 3);
    assert_eq!(count(&life, 2269), 0);
}
