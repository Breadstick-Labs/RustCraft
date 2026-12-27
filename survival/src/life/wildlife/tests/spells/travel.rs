use super::*;
use crate::travel::{Dimension, Travel};

#[test]
fn old_local_timestamps_cannot_overrun_the_arrival_frame() {
    let (a, _) = player(827, 6);
    let mut source = Life {
        time: 80_000,
        ..Default::default()
    };
    source.afflictions.disable(a.owner, source.time);
    let mut saved = serde_json::to_value(&source).unwrap();
    for key in ["blind", "dim", "tired", "shield"] {
        saved["afflictions"]["827"][key] = u64::MAX.into();
    }
    let mut source: Life = serde_json::from_value(saved).unwrap();
    let mut dest = Life::default();
    dest.bring_homes(source.take_homes(&a));
    assert_eq!(remaining(&dest, a.owner), [400, 260, 6000]);
    assert!(dest.afflictions.disabled(a.owner, 99));
    assert!(!dest.afflictions.disabled(a.owner, 100));
}

fn remaining(l: &Life, owner: u64) -> [u16; 3] {
    [
        l.blindness(owner),
        l.darkness(owner),
        l.mining_fatigue(owner),
    ]
}

#[test]
fn the_traveller_keeps_each_curse_across_independent_world_clocks() {
    let (mut source, mut w) = arena();
    let first = add(&mut source, Warden, 0, 0);
    assert_eq!(add(&mut source, ElderGuardian, 0, 3), first + 1);
    let (a, p) = player(827, 6);
    source.time = 1198 - first;
    for _ in 0..2 {
        source.tick_players(&mut w, [(&a, &p)]);
    }
    source.afflictions.blind(a.owner, source.time);
    source.afflictions.disable(a.owner, source.time);
    source.afflictions.blind(828, source.time);
    reload(&mut source);
    assert_eq!(remaining(&source, a.owner), [400, 260, 5999]);
    for start in [0, source.time, 80000] {
        let mut old = source.clone();
        let (mut dest, mut world) = arena();
        dest.time = start;
        dest.afflictions.disable(829, start);
        dest.bring_homes(old.take_homes(&a));
        assert_eq!(remaining(&old, a.owner), [0; 3]);
        assert!(!old.afflictions.disabled(a.owner, old.time));
        assert_eq!(remaining(&old, 828), [400, 0, 0]);
        assert_eq!(remaining(&dest, 828), [0; 3]);
        assert!(dest.afflictions.disabled(829, start));
        assert_eq!(remaining(&dest, a.owner), [400, 260, 5999]);
        // Repeating an already consumed handoff cannot cancel the arrival.
        dest.bring_homes(old.take_homes(&a));
        reload(&mut dest);
        let (observer, _) = player(829, 7);
        let residents = dest.visible(p.feet);
        let effects = dest.elixir_view(p.feet, &residents, &a, [&observer]);
        assert!(effects.valid(&residents, 1, start));
        assert_eq!(
            [effects.blindness, effects.darkness, effects.mining_fatigue],
            [400, 260, 5999]
        );
        assert!(dest.afflictions.disabled(a.owner, start + 99));
        assert!(!dest.afflictions.disabled(a.owner, start + 100));
        dest.tick_players(&mut world, [(&a, &p)]);
        assert_eq!(remaining(&dest, a.owner), [399, 259, 5998]);
        old.time += 9000;
        old.bring_homes(dest.take_homes(&a));
        reload(&mut old);
        assert_eq!(remaining(&dest, a.owner), [0; 3]);
        assert_eq!(remaining(&old, a.owner), [399, 259, 5998]);
        assert!(old.afflictions.disabled(a.owner, old.time + 98));
        assert!(!old.afflictions.disabled(a.owner, old.time + 99));
        old.time += 399;
        assert_eq!(remaining(&old, a.owner), [0, 0, 5599]);
    }
}

#[test]
fn landing_uses_the_departing_clock_and_discards_parked_residue() {
    let mut end = World::with_generator(79, Dimension::End.generator());
    for age in [None, Some(399), Some(400), Some(401)] {
        let (mut a, _) = player(827, 6);
        let (mut source, _) = arena();
        let (mut dest, _) = arena();
        if let Some(ticks) = age {
            source.afflictions.blind(a.owner, source.time);
            source.time += ticks;
        }
        dest.afflictions.blind(a.owner, dest.time);
        dest.afflictions.disable(a.owner, dest.time);
        reload(&mut dest);
        let active = age == Some(399);
        a.visible_blindness(u16::from(!active));
        a.journey.teleported(Dimension::End);
        dest.bring_homes(source.take_homes(&a));
        dest.arrive(
            &mut end,
            &mut a,
            Travel {
                dest: Dimension::End,
                from: [0, 119, 0],
                return_home: false,
            },
        );
        assert_eq!(dest.blindness(a.owner), u16::from(active));
        assert_eq!(a.sprinting(true, 1., false), !active);
        assert!(!dest.afflictions.disabled(a.owner, dest.time));
        reload(&mut dest);
        dest.tick(&mut end, &[]);
        assert_eq!(dest.blindness(a.owner), 0);
    }
}
