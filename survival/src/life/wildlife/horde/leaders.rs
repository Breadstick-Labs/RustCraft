use super::{tests::*, *};
use Creature::*;

#[test]
fn leaders_and_ordinary_door_breakers_have_distinct_regional_rolls() {
    let mut l = Life::default();
    for kind in [Zombie, Pigman, Drowned, Husk, Frostbite] {
        l.spawn_creature(HERE, kind);
        let base = kind.max_hp();
        let mut mob = l.entities.last().unwrap().clone();
        for difficulty in [1.5, 2., 2.25, 4., 6.] {
            let (mut leaders, mut doors, mut sum) = (0, 0, 0u64);
            let (mut low, mut high) = (u16::MAX, 0);
            for seed in 0..4096 {
                let mut h = Horde::default();
                mob.health = base;
                h.arrival(&mut mob, seed, difficulty, false);
                let m = &h.members[&mob.id];
                let mut ordinary = Horde::default();
                ordinary.arrival(&mut mob.clone(), seed, 2., false);
                let chance = ordinary.members[&mob.id].chance;
                sum += u64::from(chance);
                assert!(chance < 100_000);
                if let Some(cap) = m.leader_hp {
                    assert!(m.doors);
                    assert_eq!(mob.health, cap);
                    assert!((base * 2..=base * 5).contains(&cap));
                    assert!((500_000..750_000).contains(&(m.chance - chance)));
                    leaders += 1;
                    low = low.min(cap);
                    high = high.max(cap);
                } else {
                    assert_eq!(mob.health, base);
                    assert_eq!(m.chance, chance);
                    doors += usize::from(m.doors);
                }
            }
            eprintln!(
                "{kind:?} strength {difficulty}: {leaders} leaders ({low}..{high}), {doors} ordinary doors, mean {} ppm",
                sum / 4096
            );
            if kind == Pigman {
                assert_eq!(sum, 0);
            } else {
                assert!((48_000..52_000).contains(&(sum / 4096)));
            }
            if difficulty <= 2. {
                assert_eq!((leaders, doors), (0, 0));
            } else if difficulty == 2.25 {
                assert!((10..45).contains(&leaders));
                assert!((25..80).contains(&doors));
            } else {
                assert!((160..260).contains(&leaders));
                assert!((325..450).contains(&doors));
            }
        }
    }
}

#[test]
fn leadership_survives_damage_save_and_healing_while_conversion_avoids_a_free_heal() {
    use crate::alchemy::{Delivery, Formula, Kind};
    let mut w = arena();
    let (seed, mut l) = (0..4096)
        .map(|s| (s, start(&w, s)))
        .find(|(_, l)| l.entities[0].health > 20)
        .unwrap();
    let cap = l.entities[0].health;
    assert!(l.horde.fits_health(&l.entities[0], 20));
    for bad in [39, 101, u16::MAX] {
        let mut forged = l.horde.clone();
        forged.members.get_mut(&1).unwrap().leader_hp = Some(bad);
        assert!(!forged.fits_health(&l.entities[0], 20));
    }
    let chance = l.horde.members[&1].chance;
    l.entities[0].health -= 1;
    l.roll_horde(seed + 1);
    assert_eq!(l.entities[0].health, cap - 1);
    l = reload(&l);
    assert_eq!(l.horde.members[&1].chance, chance);
    assert!(l.horde.members[&1].doors);
    assert_eq!(l.horde.cap(&l.entities[0], 20), cap);
    let (mut a, p) = player();
    a.pack.items.belt[0] = Some(
        Formula::all()
            .into_iter()
            .find(|f| f.kind() == Kind::Harming)
            .unwrap()
            .stack(Delivery::Splash),
    );
    l.act(
        &mut w,
        &mut a,
        Aim {
            feet: p.feet,
            direction: [0., -0.5, -0.8660254],
            slot: 0,
            hit: None,
            can_place: false,
        },
        false,
        Some(Command::Use),
    );
    for _ in 0..5 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(l.entities[0].health, cap);
    assert_eq!(l.entities.iter().filter(|e| e.zombie_family()).count(), 1);
    let e = &mut l.entities[0];
    e.health = 18;
    e.body = Body::Creature(Drowned);
    l.horde.convert(e, seed, 2.25);
    assert_eq!(e.health, 18);
    assert_eq!(l.horde.cap(e, 20), cap);
    e.body = Body::Creature(Villager);
    assert_eq!(l.horde.cap(e, 20), 20);
    l.horde.observe(e, &l.brains, l.rules);
    assert!(l.horde.empty());
    let mut easy = Life::default();
    easy.rules.difficulty = Difficulty::Easy;
    easy.admit_natural(&w, HERE, Zombie, seed);
    assert_eq!(easy.entities[0].health, 20);
    assert!(!easy.horde.members[&1].doors);
    let mut old = serde_json::to_value(start(&w, seed)).unwrap();
    let original = old["horde"]["members"]["1"].as_object_mut().unwrap();
    original.remove("leader_hp");
    original.remove("doors");
    let old: Life = serde_json::from_value(old).unwrap();
    assert_eq!(old.horde.cap(&old.entities[0], 20), 20);
    assert!(!old.horde.members[&1].doors);
}
