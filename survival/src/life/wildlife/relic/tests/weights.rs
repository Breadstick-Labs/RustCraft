use super::*;
use rustcraft_voxel::Generator;

#[test]
fn fields_food_chances_and_quantities_follow_the_complete_vault_pools() {
    const RUNS: u64 = 100_000;
    for ominous in [false, true] {
        let mut bottles = 0;
        let mut honey = [0; 3];
        let mut honey_openings = 0;
        let mut carrots = [0; 3];
        let mut apples = 0;
        let mut enchanted = 0;
        for seed in 0..RUNS {
            let rewards = loot::payout(seed, ominous, loot::Table::Fields);
            assert!(!rewards.is_empty() && rewards.len() <= 5);
            assert!(rewards.iter().all(|s| s.valid()));
            let mut has_honey = false;
            let mut has_bottle = false;
            for item in rewards {
                match item.id {
                    677 => {
                        assert_eq!(item.count, 1);
                        has_bottle = true;
                    }
                    620 => {
                        has_honey = true;
                        honey[item.count as usize] += 1;
                    }
                    584 => carrots[item.count as usize] += 1,
                    322 => apples += 1,
                    701 => enchanted += 1,
                    4317 => assert!(ominous),
                    _ => (),
                }
            }
            honey_openings += u64::from(has_honey);
            bottles += u64::from(has_bottle);
        }

        // One to three common rolls plus a 1/5 chance of an extra roll.
        let chance = |tickets: f64| {
            let miss = 1. - tickets;
            1. - (1. - tickets / 5.) * (miss + miss.powi(2) + miss.powi(3)) / 3.
        };
        let check = |actual: u64, expected: f64| {
            let rate = actual as f64 / RUNS as f64;
            assert!(
                (rate - expected).abs() < 0.005,
                "{ominous} {rate} vs {expected}"
            );
        };
        if ominous {
            check(bottles, chance(1. / 15.));
            assert_eq!((honey, carrots), ([0; 3], [0; 3]));
            check(apples, 0.8 * 3. / 29.);
            check(enchanted, 0.75 * 3. / 10.);
        } else {
            check(bottles, chance(2. / 25.));
            check(honey_openings, chance(3. / 25.));
            for size in 1..=2 {
                check(honey[size], 2.2 * 3. / 25. / 2.);
                check(carrots[size], 0.8 * 2. / 23. / 2.);
            }
            check(apples, 0.25 * 4. / 12.);
            assert_eq!(enchanted, 0);
        }
    }
}

#[test]
fn only_new_fields_payments_restore_the_gear_and_wind_charge_tickets() {
    for generator in [
        Generator::Trials,
        Generator::Watersheds,
        Generator::Fields,
        Generator::FieldsWilderness,
    ] {
        for (owner, ominous, before, after) in [
            // Armor occupies the earlier carrot slot, leaving the bottle second.
            (
                3,
                false,
                vec![reward(584, 2, 0), Stack::one(677)],
                vec![gear(307, &[(3, 1)]), Stack::one(677)],
            ),
            (
                297,
                false,
                vec![reward(388, 2, 0), reward(620, 2, 0)],
                vec![reward(723, 2, 0)],
            ),
            (
                647,
                true,
                vec![Stack::one(144), reward(677, 1, 4)],
                vec![
                    Stack::one(144),
                    reward(723, 11, 0),
                    Stack::one(crate::trim::FLOW),
                ],
            ),
            // Both formerly empty tickets now have rewards.
            (
                811,
                false,
                vec![reward(584, 2, 0), reward(620, 2, 0)],
                vec![gear(258, &[(34, 1), (32, 1)]), reward(723, 7, 0)],
            ),
            // The unique reward follows the rare and common rolls.
            (
                2368,
                true,
                vec![Stack::one(322), reward(677, 1, 2)],
                vec![gear(279, &[(34, 1)]), reward(723, 12, 0), Stack::one(2272)],
            ),
        ] {
            let (mut l, mut w) = (Life::default(), World::with_generator(64, generator));
            let idle = Block::vault(0, ominous, 0);
            assert!(l.change(&mut w, P, idle));
            step(&mut l, &mut w, &[observer(owner)]);
            let mut a = player(owner);
            a.pack.items.belt[0] = Some(Stack::one(if ominous { 676 } else { 675 }));
            assert_eq!(
                l.act(&mut w, &mut a, aim(), false, Some(Command::Use))
                    .changed,
                Some(P)
            );
            assert!(a.pack.items.belt[0].is_none());
            let expected = match generator {
                Generator::Fields | Generator::FieldsWilderness => after,
                _ => before,
            };
            reload(&mut l, &mut w);
            assert_eq!(l.vault_display(P, at(&mut w, P)), Some(expected[0]));
            for _ in 0..100 {
                step(&mut l, &mut w, &[]);
            }
            assert_eq!(drops(&l), expected, "{generator:?} {owner}");
            assert_eq!(at(&mut w, P), idle);
            assert!(l.relics.claimed(P, owner));
        }
    }
}

#[test]
fn pending_levelled_rewards_keep_their_exact_tail_on_reload() {
    for (owner, ominous, expected) in [
        (3, false, Stack::one(677)),
        (297, false, reward(620, 2, 0)),
        (647, true, reward(677, 1, 4)),
    ] {
        let (mut l, mut w) = (
            Life::default(),
            World::with_generator(64, Generator::Fields),
        );
        let paying = Block::vault(0, ominous, 3);
        assert!(l.change(&mut w, P, paying));
        let pending = serde_json::json!({
            "seed": draw(P, 64 ^ owner, 1), "index": 1, "next": 1,
            "fields_rewards": ominous, "bottle_levels": true,
        });
        l.relics
            .vaults
            .insert(P, serde_json::from_value(pending).unwrap());
        reload(&mut l, &mut w);
        assert_eq!(l.vault_display(P, paying), Some(expected));
        for _ in 0..25 {
            step(&mut l, &mut w, &[]);
        }
        assert_eq!(drops(&l), [expected]);
        assert_eq!(at(&mut w, P), Block::vault(0, ominous, 0));
    }
}

#[test]
fn saved_trial_prizes_finish_with_the_pool_that_rolled_them() {
    use crate::orchard::BAKED_POTATO;
    for ominous in [false, true] {
        for phase in [3, 4] {
            for current in [false, true] {
                let (mut l, mut w) = (Life::default(), World::new(64));
                let cage = Block::TrialBreezeSpawner;
                assert!(l.change(&mut w, P, cage.trial_pose(ominous, phase)));
                l.next_id = 2;
                let mut pending = serde_json::json!({
                    "players":[42], "living":[], "spawned":2, "next":1,
                    "cooldown":36000,"reward":27
                });
                if current {
                    pending["potato_rewards"] = true.into();
                }
                l.relics
                    .waves
                    .insert(P, serde_json::from_value(pending).unwrap());
                reload(&mut l, &mut w);
                l.prepare_cages(&w, false).unwrap();
                for _ in 0..64 {
                    step(&mut l, &mut w, &[]);
                }
                let expected = if current {
                    reward(BAKED_POTATO, if ominous { 3 } else { 2 }, 0)
                } else {
                    Stack::one(if ominous { 364 } else { 366 })
                };
                assert_eq!(drops(&l), [expected]);
                assert_eq!(at(&mut w, P), cage.trial_pose(ominous, 5));
            }
        }
    }
}

#[test]
fn vault_designs_fill_the_unique_pool_only_for_new_claims() {
    for (ominous, residue, divisor, template) in [
        (false, 4..7, 48, crate::trim::BOLT),
        (true, 12..21, 40, crate::trim::FLOW),
        (false, 7..9, 48, crate::stations::GUSTER),
        (true, 21..27, 40, crate::stations::FLOW),
        (false, 9..11, 48, 2277),
        (false, 11..12, 48, 531),
        (true, 27..30, 40, 2272),
    ] {
        for seed in 0..divisor * 10 {
            let rewards = loot::payout(seed, ominous, loot::Table::Designs);
            let before = loot::payout(seed, ominous, loot::Table::Fields);
            assert_eq!(
                rewards.contains(&Stack::one(template)),
                residue.contains(&(seed % divisor))
            );
            assert_eq!(
                rewards.contains(&Stack::one(4317)),
                before.contains(&Stack::one(4317))
            );
            assert!(rewards.len() <= 5 && rewards.iter().all(|item| item.valid()));
        }
        let seed = residue.start;
        let old = loot::payout(seed, ominous, loot::Table::Fields);
        let mut opening: Vault = serde_json::from_value(serde_json::json!({
            "seed": seed, "index": old.len(), "next": 5, "weighted_rewards": true,
        }))
        .unwrap();
        assert_eq!(opening.current(ominous), None);
        opening.design_rewards = true;
        opening.index = loot::payout(seed, ominous, loot::Table::Designs).len() - 1;
        let restored: Vault =
            serde_json::from_slice(&serde_json::to_vec(&opening).unwrap()).unwrap();
        assert_eq!(restored.current(ominous), Some(Stack::one(template)));
    }
}

#[test]
fn pending_fields_payments_keep_their_weighted_rows_and_original_bottle_levels() {
    for (owner, ominous, expected) in [
        (3, false, vec![reward(677, 1, 1)]),
        (297, false, vec![reward(388, 2, 0)]),
        (647, true, vec![Stack::one(144)]),
        (811, false, vec![reward(388, 4, 0)]),
    ] {
        let mut opening: Vault = serde_json::from_value(serde_json::json!({
            "seed": draw(P, 64 ^ owner, 1), "index": 0, "next": 5,
            "fields_rewards": ominous, "weighted_rewards": true, "bottle_levels": true,
        }))
        .unwrap();
        for item in expected {
            let saved = serde_json::to_vec(&opening).unwrap();
            opening = serde_json::from_slice(&saved).unwrap();
            assert_eq!(opening.current(ominous), Some(item));
            opening.index += 1;
        }
        assert_eq!(opening.current(ominous), None);
    }
}
