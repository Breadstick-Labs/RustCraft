use super::super::sunlight::chance;
use super::*;
use Creature::*;

#[test]
fn daylight_edges_mirror_across_midnight_and_respect_the_world_clock() {
    for (t, tickets) in [
        (12_030, 40_000),
        (12_031, 25_185),
        (12_195, 14_603),
        (12_359, 6_667),
        (12_523, 0),
    ] {
        for time in [t, 36_000 - t] {
            assert_eq!(chance(time), tickets);
            assert_eq!(chance(time + DAY), tickets);
        }
    }
}

fn expose(l: &mut Life, w: &mut World) {
    l.time += 1;
    l.prepare_mobs(w, &[Observer::at(point(7, 0))], l.night());
}

#[test]
fn ignition_is_per_creature_and_intermittent_even_at_full_brightness() {
    let (mut l, mut w) = arena();
    l.set_world_time(6000);
    for i in 0..256 {
        add(&mut l, if i % 2 == 0 { Skeleton } else { Zombie }, 0, 0);
    }
    let mut ignitions = 0;
    for _ in 0..64 {
        expose(&mut l, &mut w);
        ignitions += l.burning.len();
        l.burning.clear();
    }
    assert!((540..=770).contains(&ignitions), "{ignitions}/16384");
}

#[test]
fn equipped_helmet_lasts_through_its_final_check_and_wear_survives_a_reload() {
    let (mut l, mut w) = arena();
    l.set_world_time(1000);
    let id = add(&mut l, Skeleton, 0, 0);
    let kit = MobKit::default()
        .with_armor(0, ArmorMaterial::Leather)
        .with_armor(1, ArmorMaterial::Gold)
        .with_weapon(Weapon::Bow)
        .with_left_handed(true);
    l.entities[0].kit = kit;
    for _ in 0..1200 {
        expose(&mut l, &mut w);
    }
    assert_eq!(mob(&l, id).kit, kit);
    let mut reloaded: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    for _ in 1200..6000 {
        expose(&mut l, &mut w);
        expose(&mut reloaded, &mut w);
        let after = mob(&l, id).kit;
        assert_eq!(mob(&reloaded, id).kit, after);
        assert_eq!(l.burning, reloaded.burning);
        if after != kit {
            assert_eq!(after, kit.with_armor(0, ArmorMaterial::None));
            assert!(l.burning.is_empty());
            for _ in 0..200 {
                expose(&mut l, &mut w);
                if l.burning.contains_key(&id) {
                    return;
                }
            }
            panic!("unprotected skeleton never ignited");
        }
    }
    panic!("helmet never broke");
}

#[test]
fn daylight_distinguishes_sensitive_mounts_from_desert_and_fireproof_creatures() {
    let (mut l, mut w) = arena();
    l.set_world_time(800);
    let ids = [
        ZombieHorse,
        ZombieNautilus,
        Phantom,
        Husk,
        Parched,
        WitherSkeleton,
    ]
    .map(|k| add(&mut l, k, 0, 0));
    for _ in 0..150 {
        expose(&mut l, &mut w);
    }
    assert_eq!(
        ids.map(|id| l.burning.contains_key(&id)),
        [true, true, true, false, false, false]
    );
}
