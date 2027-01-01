use super::*;
use Creature::*;

fn discs(l: &Life) -> Vec<u16> {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if crate::furnishings::Record::DISCS.contains(&s.id) => {
                assert_eq!(s.count, 1);
                assert!(s.valid());
                Some(s.id)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn all_twelve_records_can_drop_and_fit_the_current_palette() {
    let (mut l, w) = arena();
    let mut pool = std::collections::BTreeSet::new();
    for id in 1..=256 {
        l.creeper_record(&w, id, point(0, 0), SkeletonHorse);
        let records = discs(&l);
        assert_eq!(records.len(), 1);
        pool.insert(records[0]);
        l.entities.clear();
    }
    assert!(pool.into_iter().eq(2256..=2267));
    let last = Stack::one(2267);
    assert!(last.requires_block_palette());
    assert!(!Stack { meta: 1, ..last }.valid());
    assert!(!Stack { count: 2, ..last }.valid());
}

#[test]
fn lethal_missiles_keep_their_actual_shooter_through_reload() {
    for (kind, qualifies) in [
        (Skeleton, true),
        (Stray, true),
        (Bogged, true),
        (Parched, true),
        (Pillager, false),
        (Piglin, false),
    ] {
        for charged in [false, true] {
            let (mut l, mut w) = arena();
            let shooter = add(&mut l, kind, -4, 0);
            let target = add(&mut l, Creeper, 0, 0);
            l.entities.last_mut().unwrap().health = 1;
            if charged {
                l.creepers.entry(target).or_default().powered = true;
            }
            let arrow = || Action::Missile(above(point(-1, 0), 1.), [1.4, 0., 0.], true, shooter);
            l.resolve_actions(&mut w, vec![arrow(), arrow()]);
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.tick(&mut w, &[point(10, 0)]);
            assert!(!l.entities.iter().any(|e| e.id == target), "{kind:?}");
            assert_eq!(
                discs(&l).len(),
                usize::from(qualifies),
                "{kind:?} charged={charged}"
            );
        }
    }
}

#[test]
fn only_a_skeleton_family_killing_blow_earns_one_record() {
    for (kind, qualifies) in [(WitherSkeleton, true), (Skeleton, true), (Zombie, false)] {
        let (mut l, w) = arena();
        let attacker = add(&mut l, kind, 0, 0);
        let target = add(&mut l, Creeper, 1, 0);
        let source = Mob::snapshot(mob(&l, attacker), &l.environment, true, l.time).unwrap();
        l.creature_strike(&w, target, source);
        assert!(mob(&l, target).health > 0 && mob(&l, target).health < 20);
        assert!(discs(&l).is_empty());
        l.entities
            .iter_mut()
            .find(|e| e.id == target)
            .unwrap()
            .health = 1;
        l.creature_strike(&w, target, source);
        l.creature_strike(&w, target, source);
        assert_eq!(mob(&l, target).health, 0);
        assert_eq!(discs(&l).len(), usize::from(qualifies), "{kind:?}");
    }
}

#[test]
fn special_records_validate_as_singles_and_set_jukebox_signals() {
    for (disc, level) in [
        (2267, 12),
        (2268, 10),
        (2269, 9),
        (2270, 15),
        (2271, 8),
        (2272, 12),
        (2273, 11),
        (2274, 7),
        (2275, 14),
        (2276, 13),
        (2277, 13),
        (2278, 14),
    ] {
        let stack = Stack::one(disc);
        assert!(stack.requires_block_palette() && stack.valid_for_transfer());
        assert!(!Stack { count: 2, ..stack }.valid_for_transfer());
        assert!(!Stack { meta: 1, ..stack }.valid_for_transfer());
        assert_eq!(
            crate::furnishings::Record { disc, started: 1 }.signal(),
            level
        );
    }
}
