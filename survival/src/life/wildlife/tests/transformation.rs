use super::*;
use Creature::*;

fn prepare(l: &mut Life, w: &mut World, count: u64) {
    for _ in 0..count {
        l.time += 1;
        l.prepare_mobs(w, &[Observer::at(point(7, 0))], l.night());
    }
}

fn fill(w: &mut World, b: Block) {
    for y in Y..=Y + 2 {
        w.set(0, y, 0, b);
    }
}

fn check_pair(l: &Life, kind: Creature) {
    assert_eq!(l.entities.len(), 2);
    assert!(matches!(l.entities[0].body,Body::Creature(k) if k==kind));
    assert!(matches!(l.entities[1].body,Body::Young(k) if k==kind));
}

#[test]
fn retained_sharpness_and_enchanted_armor_survive_powder_snow() {
    for seed in [17, 76, 435, 805] {
        let (mut l, mut w) = arena();
        fill(&mut w, Block::PowderSnow);
        l.time = 3_600_000;
        l.rules.difficulty = Difficulty::Hard;
        l.entity(point(0, 0), Body::Creature(Zombie), 20);
        l.equip_raider(seed, Zombie);
        let id = l.entities[0].id;
        let before =
            serde_json::to_value(&l).unwrap()["recovery"]["scavengers"][id.to_string()].clone();
        assert!(
            before["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| !x.is_null())
        );
        prepare(&mut l, &mut w, 440);
        assert!(l.valid_scavengers());
        prepare(&mut l, &mut w, 1);
        assert!(matches!(l.entities[0].body, Body::Creature(Frostbite)));
        let copy: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(copy.valid_scavengers(), "seed {seed}");
        assert_eq!(
            serde_json::to_value(&copy).unwrap()["recovery"]["scavengers"][id.to_string()],
            before
        );
    }
}

#[test]
fn first_exposure_waits_for_activation_even_after_reload() {
    for (medium, shake, result) in [
        (Block::Water, 600, Drowned),
        (Block::PowderSnow, 140, Frostbite),
    ] {
        for delay in [0, 1, 30] {
            let (mut l, mut w) = arena();
            fill(&mut w, medium);
            for body in [Body::Creature(Zombie), Body::Young(Zombie)] {
                l.entity(point(0, 0), body, 20);
            }
            for _ in 0..delay {
                l.time += 1;
                l.prepare_mobs(&mut w, &[], l.night());
            }
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            prepare(&mut l, &mut w, shake - 1);
            assert!(l.entities.iter().all(|e| !e.undead_shaking()));
            prepare(&mut l, &mut w, 1);
            assert!(l.entities.iter().all(Entity::undead_shaking));
            let e = &l.entities[0];
            assert_eq!(l.alchemy.physical_hit(e, 1, &mut l.recovery), (0, true));
            prepare(&mut l, &mut w, 300);
            check_pair(&l, Zombie);
            assert!(l.alchemy.potion_wounded(&l.entities[0], 20));
            prepare(&mut l, &mut w, 1);
            check_pair(&l, result);
            assert!(!l.alchemy.potion_wounded(&l.entities[0], 20));
        }
    }
}

#[test]
fn water_and_powder_conversion_preserve_age_and_equipment_through_reload() {
    for (medium, duration, from, to) in [
        (Block::Water, 901, Zombie, Drowned),
        (Block::Water, 901, Husk, Zombie),
        (Block::Water, 901, Frostbite, Zombie),
        (Block::PowderSnow, 441, Zombie, Frostbite),
        (Block::PowderSnow, 441, Drowned, Zombie),
        (Block::PowderSnow, 441, Husk, Zombie),
    ] {
        let (mut l, mut w) = arena();
        fill(&mut w, medium);
        let kit = MobKit::default()
            .with_weapon(Weapon::IronShovel)
            .with_left_handed(true)
            .with_armor(0, ArmorMaterial::Iron);
        for body in [Body::Creature(from), Body::Young(from)] {
            l.entity(point(0, 0), body, 7);
            l.entities.last_mut().unwrap().kit = kit;
        }
        prepare(&mut l, &mut w, duration - 302);
        for e in &l.entities {
            assert_eq!(e.fleece, 0);
        }
        prepare(&mut l, &mut w, 1);
        for e in &l.entities {
            assert_ne!(e.fleece, 0, "{from:?} {medium:?}");
            assert!(e.zombie_villager().is_none());
        }
        let mut saved: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for state in [&mut l, &mut saved] {
            prepare(state, &mut w, 300);
            check_pair(state, from);
            prepare(state, &mut w, 1);
            check_pair(state, to);
            for e in &state.entities {
                assert_eq!((e.fleece, e.kit, e.health), (0, kit, to.max_hp()));
            }
        }
    }
}

#[test]
fn submersion_uses_eyes_and_skips_patients_pigmen_and_drowned() {
    let (mut l, mut w) = arena();
    fill(&mut w, Block::Water);
    for k in [Zombie, Zombie, Pigman, Drowned] {
        add(&mut l, k, 0, 0);
    }
    l.entities[1].fleece = 3;
    for b in [Body::Creature(Zombie), Body::Young(Zombie)] {
        l.entity(point(3, 0), b, 7);
    }
    w.set(3, Y, 0, Block::Water);
    prepare(&mut l, &mut w, 901);
    assert!(matches!(l.entities[0].body, Body::Creature(Drowned)));
    assert!(l.entities[1].zombie_villager().is_some());
    assert!(matches!(l.entities[2].body, Body::Creature(Pigman)));
    assert!(matches!(l.entities[3].body, Body::Creature(Drowned)));
    assert!(matches!(l.entities[4].body, Body::Creature(Zombie)));
    assert!(matches!(l.entities[5].body, Body::Young(Drowned)));
}

#[test]
fn dry_contact_cancels_even_the_final_tick_and_distance_pauses_conversion() {
    for (medium, duration, to) in [
        (Block::Water, 901, Drowned),
        (Block::PowderSnow, 441, Frostbite),
    ] {
        let (mut l, mut w) = arena();
        add(&mut l, Zombie, 0, 0);
        fill(&mut w, medium);
        prepare(&mut l, &mut w, duration - 1);
        fill(&mut w, Block::Air);
        prepare(&mut l, &mut w, 1);
        assert_eq!(l.entities[0].fleece, 0);
        fill(&mut w, medium);
        prepare(&mut l, &mut w, duration);
        for _ in 0..4 {
            l.time += 1;
            l.prepare_mobs(&mut w, &[], true);
        }
        assert!(matches!(l.entities[0].body, Body::Creature(Zombie)));
        prepare(&mut l, &mut w, 1);
        assert!(matches!(l.entities[0].body,Body::Creature(k) if k==to));
    }
}

#[test]
fn leather_in_any_slot_blocks_snow_but_does_not_prevent_drowning() {
    let (mut l, mut w) = arena();
    fill(&mut w, Block::PowderSnow);
    for slot in 0..4 {
        add(&mut l, Zombie, 0, 0);
        l.entities[slot].kit = MobKit::default().with_armor(slot, ArmorMaterial::Leather);
    }
    prepare(&mut l, &mut w, 500);
    for e in &l.entities {
        assert_eq!(e.fleece, 0);
        assert!(matches!(e.body, Body::Creature(Zombie)));
    }
    fill(&mut w, Block::Water);
    prepare(&mut l, &mut w, 902);
    for (slot, e) in l.entities.iter().enumerate() {
        assert!(matches!(e.body, Body::Creature(Drowned)));
        assert_eq!(e.kit.armor(slot), ArmorMaterial::Leather);
    }
}

#[test]
fn the_eye_check_uses_the_current_height_inside_the_cell() {
    let (mut l, mut w) = arena();
    add(&mut l, Zombie, 0, 0);
    let me = Mob::snapshot(&l.entities[0], &l.environment, true, 0).unwrap();
    for level in 0..=7 {
        w.set(0, Y + 1, 0, Block::water(level));
        assert_eq!(me.eyes_underwater(&w), level <= 1);
    }
    w.set(0, Y + 2, 0, Block::Water);
    assert!(me.eyes_underwater(&w));

    // Raise the eyes between the surface of an open source and the top
    // face of a water column. A waterlogged cap continues that column.
    let mut high = me;
    high.at[1] += 0.1875;
    w.set(0, Y + 1, 0, Block::Water);
    for top in [
        Block::Air,
        Block::Water,
        Block::WetLight,
        Block::WetOakSign,
        Block::WetConduit,
        Block::Stone,
    ] {
        w.set(0, Y + 2, 0, top);
        assert_eq!(high.eyes_underwater(&w), top != Block::Air, "{top:?}");
    }
}

fn submerged_pen() -> (Life, World) {
    let (l, mut w) = arena();
    for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for y in Y..=Y + 2 {
            w.set(x, y, z, Block::Stone);
        }
    }
    fill(&mut w, Block::Water);
    w.set(0, Y + 3, 0, Block::Stone);
    (l, w)
}

#[test]
fn only_an_uninterrupted_dive_converts_an_adult_zombie() {
    for interrupted in [false, true] {
        let (mut l, mut w) = submerged_pen();
        let id = add(&mut l, Zombie, 0, 0);
        for t in 1..=1200 {
            if interrupted && t == 401 {
                fill(&mut w, Block::Air);
            }
            l.tick(&mut w, &[point(6, 0)]);
            let e = mob(&l, id);
            let expected = if interrupted || t < 901 {
                Zombie
            } else {
                Drowned
            };
            assert!(
                matches!(e.body, Body::Creature(k) if k == expected),
                "t={t}"
            );
            assert_eq!(e.undead_shaking(), !interrupted && (600..=900).contains(&t));
        }
    }
}

#[test]
fn an_enclosed_husk_passes_through_two_full_submersion_cycles() {
    let (mut l, mut w) = submerged_pen();
    let id = add(&mut l, Husk, 0, 0);
    for t in 1..=1802 {
        l.tick(&mut w, &[point(6, 0)]);
        let e = mob(&l, id);
        let expected = match t {
            1..=900 => Husk,
            901..=1801 => Zombie,
            _ => Drowned,
        };
        assert!(
            matches!(e.body,Body::Creature(k) if k==expected),
            "{t}: {e:?}"
        );
        assert_eq!(e.undead_shaking(), matches!(t,600..=900|1501..=1801), "{t}");
        if t == 680 || t == 1342 {
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        }
    }
}

#[test]
fn conversion_changes_throwing_ability_even_when_the_weapon_stays() {
    for kind in [Drowned, Zombie, Husk, Frostbite] {
        for (weapon, shot, owner) in [
            (Weapon::Trident, ShotKind::Trident, Drowned),
            (Weapon::IceBall, ShotKind::IceBall, Frostbite),
        ] {
            for body in [Body::Creature(kind), Body::Young(kind)] {
                let (mut l, mut w) = arena();
                l.rules.difficulty = Difficulty::Normal;
                l.entity(point(10, 0), body, 20);
                l.entities[0].kit = MobKit::default().with_weapon(weapon);
                let (a, p) = player(11, 0);
                let mut fired = false;
                for n in 1..=60 {
                    if n == 25 {
                        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                    }
                    l.entities[0].at = point(10, 0);
                    l.tick_players(&mut w, [(&a, &p)]);
                    fired |= l
                        .entities
                        .iter()
                        .any(|e| matches!(e.body,Body::Shot{kind,..} if kind==shot));
                }
                assert_eq!(fired, kind == owner, "{body:?} holding {weapon:?}");
            }
        }
    }
}
