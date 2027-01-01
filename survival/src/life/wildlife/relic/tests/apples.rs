use super::*;
use rustcraft_voxel::Generator;

#[test]
fn ominous_apples_preserve_core_tickets_and_every_non_apple_prize() {
    let mut regular = 0;
    for seed in 0..12_000 {
        assert_eq!(
            loot::payout(seed, false, loot::Table::Apples),
            loot::vault(seed, false)
        );
        let old = loot::vault(seed, true);
        let new = loot::payout(seed, true, loot::Table::Apples);
        let other = |s: &&Stack| !matches!(s.id, 322 | 701);
        assert!(old.iter().filter(other).eq(new.iter().filter(other)));
        assert!(!new.is_empty() && new.iter().all(|s| s.valid()));
        assert_eq!(new.contains(&Stack::one(4317)), seed % 40 < 3);
        assert_eq!(
            new.contains(&Stack::one(701)),
            (3..12).contains(&(seed % 40))
        );
        if new.contains(&Stack::one(322)) {
            assert!(old.contains(&Stack::one(322)));
            regular += 1;
        }
    }
    // 8/10 choose rare and 3/29 hit a regular apple. The previous pool
    // supplied about 2,200 apples in this many ominous openings.
    assert!((860..=1_120).contains(&regular));
}

#[test]
fn pending_save_without_a_table_marker_keeps_its_exact_tail() {
    let (mut l, mut w) = (
        Life::default(),
        World::with_generator(64, Generator::Fields),
    );
    let paying = Block::vault(3, true, 3);
    let seed = draw(P, 64 ^ 133, 1);
    let old = loot::vault(seed, true);
    assert_eq!(old[0], Stack::one(322));
    assert_ne!(old[1..], loot::payout(seed, true, loot::Table::Apples)[1..]);
    assert!(l.change(&mut w, P, paying));
    let pending = serde_json::json!({"seed":seed, "index":1, "next":1});
    l.relics
        .vaults
        .insert(P, serde_json::from_value(pending).unwrap());
    reload(&mut l, &mut w);
    assert_eq!(l.vault_display(P, paying), Some(old[1]));
    for _ in 0..100 {
        step(&mut l, &mut w, &[]);
    }
    assert_eq!(drops(&l), old[1..]);
    assert_eq!(at(&mut w, P), Block::vault(3, true, 0));
}

#[test]
fn paid_display_matches_ejected_items_before_and_after_rejoining() {
    for (generator, owner) in [
        (Generator::Watersheds, 133),
        (Generator::Fields, 133),
        (Generator::Fields, 3),
        (Generator::Fields, 94),
    ] {
        let (mut l, mut w) = (Life::default(), World::with_generator(64, generator));
        let idle = Block::vault(3, true, 0);
        let active = Block::vault(3, true, 1);
        assert!(l.change(&mut w, P, idle));
        assert_eq!(step(&mut l, &mut w, &[observer(owner)]), active);
        assert_eq!(
            l.vault_display(P, active),
            Life::vault_preview(P, active, l.time)
        );
        let mut actor = player(owner);
        actor.pack.items.belt[0] = Some(Stack::one(676));
        assert_eq!(
            l.act(&mut w, &mut actor, aim(), false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert!(actor.pack.items.belt[0].is_none());
        let legacy = loot::vault(l.relics.vaults[&P].seed, true);
        assert_eq!(legacy[0], Stack::one(322));
        let expected = match (generator, owner) {
            (Generator::Fields, 133) => vec![
                gear(279, &[(34, 2), (32, 2)]),
                reward(388, 9, 0),
                reward(581, 10, 19),
                Stack::one(701),
            ],
            (Generator::Fields, 3) => vec![Stack::one(322), reward(264, 2, 0), Stack::one(701)],
            (Generator::Fields, 94) => {
                // The breastplate keeps the bottle in the second slot.
                assert_eq!(l.relics.vaults[&P].seed % 40, 25);
                vec![gear(311, &[(1, 1)]), reward(677, 1, 2), Stack::one(768)]
            }
            _ => legacy,
        };
        reload(&mut l, &mut w);
        assert_eq!(l.vault_display(P, at(&mut w, P)), Some(expected[0]));
        for _ in 0..14 {
            step(&mut l, &mut w, &[]);
        }
        for (i, &stack) in expected.iter().enumerate() {
            assert_eq!(l.vault_display(P, at(&mut w, P)), Some(stack));
            for _ in 0..20 {
                step(&mut l, &mut w, &[]);
            }
            assert_eq!(drops(&l), expected[..=i]);
            reload(&mut l, &mut w);
        }
        assert_eq!(l.vault_display(P, at(&mut w, P)), None);
        for _ in 0..21 {
            step(&mut l, &mut w, &[observer(owner)]);
        }
        assert_eq!(at(&mut w, P), idle);
        assert!(l.relics.claimed(P, owner));
        assert_eq!(drops(&l), expected);
    }
}
