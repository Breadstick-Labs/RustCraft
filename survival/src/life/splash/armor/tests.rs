use super::*;

fn zombie() -> Life {
    let mut l = Life::default();
    l.entity([0.; 3], Body::Creature(Creature::Zombie), 20);
    l
}

#[test]
fn material_and_resistance_give_exact_repeat_damage_and_respect_immunity() {
    for (level, hits, expected) in [(None, 50, 47), (Some(0), 125, 94), (Some(4), 50, 0)] {
        let mut l = zombie();
        let id = l.entities[0].id;
        if let Some(amplifier) = level {
            l.alchemy.absorb(
                id,
                Dose {
                    effect: Effect::Resistance,
                    amplifier,
                    ticks: 200,
                    splash: false,
                },
                true,
            );
        }
        l.entities[0].health = 100;
        for n in 0..hits {
            let e = &mut l.entities[0];
            let (amount, landed) = l.alchemy.physical_hit(e, 1, &mut l.recovery);
            assert_eq!(landed, expected != 0);
            if n == 0 {
                assert_eq!(amount, 0);
            }
            e.health -= amount;
            if n == 1 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
        }
        assert_eq!(l.entities[0].health, 100 - expected);
        assert!(l.alchemy.armor_wounds.is_empty());
    }
}

#[test]
fn a_missing_fraction_is_health_and_survives_magic_but_not_overhealing() {
    let mut l = zombie();
    let e = &mut l.entities[0];
    assert_eq!(l.alchemy.physical_hit(e, 1, &mut l.recovery), (0, true));
    assert_eq!(l.alchemy.magical_hit(e, 6), Some(6));
    e.health -= 6;
    l.alchemy.potion_heal(e, 6, 20);
    assert!(l.alchemy.potion_wounded(e, 20));
    l.alchemy.potion_heal(e, 1, 20);
    assert!(!l.alchemy.potion_wounded(e, 20));
    assert_eq!(l.alchemy.physical_hit(e, 1, &mut l.recovery), (0, true));
    assert_eq!(l.alchemy.physical_hit(e, 1, &mut l.recovery), (1, true));
}

#[test]
fn legacy_missing_fractions_and_removed_or_unallocated_identities_are_clean() {
    let mut l = zombie();
    let old = serde_json::to_value(&l).unwrap();
    let mut legacy: Life = serde_json::from_value(old).unwrap();
    let id = l.entities[0].id;
    assert_eq!(
        legacy
            .alchemy
            .physical_hit(&legacy.entities[0], 1, &mut legacy.recovery),
        (0, true)
    );
    for (key, amount) in [(id, 0), (id, HP), (0, 1)] {
        let mut state = serde_json::to_value(&legacy).unwrap();
        state["alchemy"][1]["armor_wounds"] = serde_json::json!({(key.to_string()): amount});
        assert!(serde_json::from_value::<Life>(state).is_err());
    }
    l.alchemy.armor_wounds.insert(id + 1, HP - 1);
    l.entity([1.; 3], Body::Creature(Creature::Zombie), 20);
    assert_eq!(l.entities[1].id, id + 1);
    assert!(l.alchemy.armor_wounds.is_empty());
    legacy.alchemy.finish_step(&[], 20);
    assert!(legacy.alchemy.armor_wounds.is_empty());
    let e = l.entities.remove(0);
    assert_eq!(l.alchemy.physical_hit(&e, 1, &mut l.recovery), (0, true));
    l.finish_creature(&mut World::new(1), e, 0);
    assert!(l.alchemy.armor_wounds.is_empty());
}

#[test]
fn fractional_punch_credits_its_attacker_and_starts_hurt_recovery() {
    let mut l = zombie();
    let mut w = World::new(12);
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [0., 116., 2.],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    let e = &mut l.entities[0];
    e.at = [0., 116., 0.];
    let id = e.id;
    l.time = 40;
    assert!(l.attack(&mut w, aim, 0, &mut actor, 0));
    assert_eq!(l.entities[0].health, 20);
    assert!(l.recent_hits.take(id, l.time));
    assert_eq!(l.creature_recovery[&id].1, 1);
    assert_eq!(l.alchemy.armor_wounds[&id], HP * 47 / 50);
    assert!(!l.attack(&mut w, aim, 0, &mut actor, 0));
    assert!(!l.recent_hits.take(id, l.time));
    assert_eq!(l.alchemy.armor_wounds[&id], HP * 47 / 50);
}

#[test]
fn rescue_shield_spill_still_lands_after_the_last_piece_breaks() {
    use crate::life::ArmorMaterial;

    let mut l = Life::default();
    l.entity([0.; 3], Body::Creature(Creature::Skeleton), 1);
    let e = &mut l.entities[0];
    let id = e.id;
    e.kit = e.kit.with_armor(0, ArmorMaterial::Iron);
    l.alchemy.revive(e);
    // Of eight temporary points, the helmet leaves 0.128 unspent.
    assert_eq!(l.alchemy.physical_hit(e, 8, &mut l.recovery), (0, false));
    assert!(!l.alchemy.armor_wounds.contains_key(&id));
    e.kit = e.kit.with_armor(0, ArmorMaterial::None);
    let saved = serde_json::to_vec(&l).unwrap();
    for immune in [false, true] {
        let mut l: Life = serde_json::from_slice(&saved).unwrap();
        let e = &l.entities[0];
        if immune {
            l.alchemy.absorb(
                id,
                Dose {
                    effect: Effect::Resistance,
                    amplifier: 4,
                    ticks: 100,
                    splash: false,
                },
                true,
            );
        }
        assert_eq!(l.alchemy.physical_hit(e, 1, &mut l.recovery), (0, !immune));
        if immune {
            assert!(!l.alchemy.armor_wounds.contains_key(&id));
            assert_eq!(
                l.alchemy.conditions[&id].hearts.unwrap().fraction,
                HP * 872 / 1000
            );
        } else {
            assert_eq!(l.alchemy.armor_wounds[&id], HP * 872 / 1000);
            assert!(l.alchemy.conditions[&id].hearts.is_none());
            assert_eq!(l.alchemy.physical_hit(e, 1, &mut l.recovery), (1, true));
        }
    }
}
