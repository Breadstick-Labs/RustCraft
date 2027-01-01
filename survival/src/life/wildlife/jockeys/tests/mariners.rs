use super::*;
use rustcraft_voxel::climate::Habitat;

const REEF: Cell = [894, 57, -3649];

fn water(w: &mut World, [x, y, z]: Cell) {
    for x in x - 2..=x + 2 {
        for z in z - 2..=z + 2 {
            for y in y - 1..=y + 4 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
}

#[test]
fn reef_pack_pairs_only_the_selected_adult_trident_and_preserves_the_offhand() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    water(&mut w, REEF);
    assert_eq!(w.habitat(894, 57, -3649), Habitat::WarmOcean);
    for (roll, hand, shell, mounted) in [
        (51_478, Weapon::FishingRod, false, false),
        (583_437, Weapon::Trident, false, false),
        (119_078, Weapon::Trident, false, true),
        (2_618_197, Weapon::Trident, true, true),
    ] {
        let mut l = Life::default();
        l.set_world_time(18000);
        assert!(l.try_group(&mut w, REEF, Drowned, roll), "{roll}");
        let e = &l.entities[0];
        assert!(matches!(e.body, Body::Creature(Drowned)));
        assert_eq!(e.weapon(), hand);
        assert_eq!(e.carries_shell(), shell);
        assert_eq!(l.jockeys.len(), usize::from(mounted), "{roll}");
        assert_eq!(l.entities.len(), 1 + usize::from(mounted));
        if mounted {
            let j = l.jockeys[0];
            assert_eq!(j.rider, e.id);
            assert_eq!(at(&l, j.rider), above(at(&l, j.mount), 0.4375));
            let mount = unique(&l.entities, j.mount).unwrap();
            assert!(matches!(mount.body, Body::Creature(ZombieNautilus)));
            assert_eq!(mount.form.coat(), 1);
            assert_eq!(load(&l).jockeys, [j]);
        }
    }
    let mut w = World::with_generator(3_905_553, Generator::Watersheds);
    let river = [-320, 57, -4096];
    water(&mut w, river);
    assert_eq!(w.habitat(-320, 57, -4096), Habitat::River);
    let mut l = Life::default();
    l.set_world_time(18000);
    assert!(l.try_group(&mut w, river, Drowned, 116_193));
    assert_eq!(l.entities[0].weapon(), Weapon::Trident);
    assert!(l.entities[0].carries_shell());
    assert!(l.jockeys.is_empty());
}

fn candidate(w: &World) -> Life {
    let mut l = Life::default();
    l.set_world_time(18000);
    l.admit_natural(w, SITE, Drowned, 680498103063501880);
    assert_eq!(l.entities[0].weapon(), Weapon::Trident);
    l
}

fn cave(w: &mut World) -> (Life, Jockey) {
    water(w, cell(SITE));
    let mut l = candidate(w);
    l.try_nautilus_jockey(w, 2);
    let [j] = l.jockeys[..] else {
        panic!("missing passenger")
    };
    assert_eq!(unique(&l.entities, j.mount).unwrap().form.coat(), 0);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    (l, j)
}

#[test]
fn trident_roll_is_independent_of_gear_and_respects_both_bodies() {
    let mut w = pen();
    water(&mut w, cell(SITE));
    let before = w.loaded_count();
    let mut count = 0;
    let base = candidate(&w);
    for draw in 0..4096 {
        let mut l = base.clone();
        l.try_nautilus_jockey(&mut w, draw);
        count += l.jockeys.len();
    }
    assert_eq!(count, 2033);
    for (body, weapon) in [
        (Body::Young(Drowned), Weapon::Trident),
        (Body::Creature(Drowned), Weapon::Bare),
        (Body::Creature(Zombie), Weapon::Trident),
    ] {
        let mut l = base.clone();
        let e = &mut l.entities[0];
        e.body = body;
        e.kit = e.kit.with_weapon(weapon);
        l.try_nautilus_jockey(&mut w, 2);
        assert!(l.jockeys.is_empty());
    }
    for i in 0..4 {
        let mut l = base.clone();
        match i {
            0 => l.growth_players.push(SITE),
            1 => l.rules.spawn_monsters = false,
            2 => {
                w.set(6, 111, 6, Block::Stone);
            }
            _ => {
                w.set(6, 111, 6, Block::Water);
                w.set(6, 109, 6, Block::Stone);
            }
        }
        l.try_nautilus_jockey(&mut w, 2);
        assert!(l.jockeys.is_empty());
        assert_eq!(l.next_id, 1);
        assert_eq!(l.entities[0].at, SITE);
    }
    assert_eq!(w.loaded_count(), before);
    let mut empty = World::new(25);
    let mut l = base;
    l.try_nautilus_jockey(&mut empty, 2);
    assert!(l.jockeys.is_empty());
    assert_eq!(empty.loaded_count(), 0);
}

#[test]
fn wild_seat_preserves_loot_identity_and_releases_each_survivor() {
    let mut w = pen();
    let (base, j) = cave(&mut w);
    assert!(base.wild_since.contains_key(&j.mount));
    assert!(base.wild_since.contains_key(&j.rider));
    for id in [j.mount, j.rider] {
        let mut l = load(&base);
        let rider = unique(&l.entities, j.rider).unwrap().clone();
        let e = l
            .entities
            .remove(l.entities.iter().position(|e| e.id == id).unwrap());
        assert_eq!(l.jockey_vehicle(&rider), Some(ZombieNautilus));
        l.finish_creature(&mut w, e, 0);
        l = load(&l);
        assert!(l.jockeys.is_empty());
        assert_eq!(l.jockey_vehicle(&rider), None);
        assert!(unique(&l.entities, if id == j.rider { j.mount } else { j.rider }).is_some());
    }
    for reverse in [false, true] {
        for touched in [false, true] {
            let mut l = load(&base);
            if reverse {
                l.entities.reverse()
            }
            if touched {
                let mut viewer = Explorer {
                    owner: 11,
                    ..Default::default()
                };
                let aim = Aim {
                    feet: [6.5, 109., 8.5],
                    direction: [0., -0.52, -0.854],
                    hit: None,
                    slot: 0,
                    can_place: false,
                };
                l.act(&mut w, &mut viewer, aim, false, Some(Command::Use));
                assert!(!l.wild_since.contains_key(&j.mount));
                assert!(viewer.mount.is_none());
            }
            l = load(&l);
            l.tick(&mut w, &[[136., 109., 6.5]]);
            l = load(&l);
            assert_eq!(l.jockeys.contains(&j), touched);
            l.tick(&mut w, &[[136., 109., 6.5]]);
            l = load(&l);
            assert_eq!(l.entities.len(), if touched { 2 } else { 0 });
        }
    }
    let mut l = base;
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[SITE]);
    l = load(&l);
    assert!(l.jockeys.is_empty());
    assert!(unique(&l.entities, j.mount).is_some());
    assert!(unique(&l.entities, j.rider).is_none());
}

#[test]
fn wild_pair_counts_once_until_interaction_and_rejects_invalid_save_fields() {
    use super::super::super::spawn::{Area, Category};
    let mut w = pen();
    let (mut l, j) = cave(&mut w);
    assert_eq!(l.jockey_on(j.mount), Some(j.rider));
    for i in 0..2 {
        let mut bad = load(&l);
        if i == 0 {
            bad.entities[0].health = 101;
        } else {
            bad.entities[1].form = Form::Hanging;
        }
        assert!(!bad.valid_horses());
    }
    let a = Area::new(&w, &[SITE]);
    for _ in 0..68 {
        l.entity(SITE, Body::Creature(Zombie), 20);
    }
    assert!(a.room(&l, &w, cell(SITE), Category::Monster));
    l.entity(SITE, Body::Creature(Zombie), 20);
    assert!(!a.room(&l, &w, cell(SITE), Category::Monster));
    l.wild_since.remove(&j.mount);
    assert!(a.room(&load(&l), &w, cell(SITE), Category::Monster));
}

#[test]
fn swimmer_steers_casts_and_keeps_the_seat_in_either_order() {
    let mut w = pen();
    let (base, j) = cave(&mut w);
    for z in 6..=20 {
        water(&mut w, [6, 109, z]);
    }
    for reverse in [false, true] {
        let mut l = load(&base);
        if reverse {
            l.entities.reverse();
        }
        let mut cast = false;
        for t in 0..220 {
            if t == 35 {
                l = load(&l);
            }
            l.tick(&mut w, &[[6.5, 109., 19.5]]);
            assert!(j.linked(&l.entities));
            if l.entities.iter().any(|e| {
                matches!(
                    e.body,
                    Body::Shot {
                        kind: ShotKind::Trident,
                        ..
                    }
                )
            }) {
                cast = true;
                break;
            }
        }
        assert!(at(&l, j.mount)[2] > SITE[2] + 1.);
        assert!(cast);
    }
}

#[test]
fn a_lead_on_a_drowned_controlled_mount_is_an_invalid_save() {
    let (l, j) = cave(&mut pen());
    let mut save = serde_json::to_value(&l).unwrap();
    save["leads"] = serde_json::json!([{
        "subject": {"Mob": j.mount},
        "holder": {"Player": 42},
        "last": SITE,
        "paid": true
    }]);
    let mut bad: Life = serde_json::from_value(save).unwrap();
    assert!(bad.leads[0].holds(j.mount));
    assert!(!bad.valid_horses());
    bad.jockeys.clear();
    assert!(bad.valid_horses());
}

#[test]
fn a_released_lead_counts_as_interacting_with_a_freed_mount() {
    let mut w = pen();
    let (mut l, j) = cave(&mut w);
    let mut a = Explorer {
        owner: 11,
        ..Default::default()
    };
    let aim = Aim {
        feet: [6.5, 109., 8.5],
        direction: [0., -0.52, -0.854],
        hit: None,
        slot: 0,
        can_place: false,
    };
    let rider = l
        .entities
        .remove(l.entities.iter().position(|e| e.id == j.rider).unwrap());
    l.finish_creature(&mut w, rider, 0);
    assert!(l.wild_since.contains_key(&j.mount));
    for attached in [true, false] {
        a.pack.items.belt[0] = Some(crate::Stack::one(420));
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        l = load(&l);
        assert_eq!(l.leads.iter().any(|link| link.holds(j.mount)), attached);
        assert!(!l.wild_since.contains_key(&j.mount));
    }
    l.tick(&mut w, &[[136., 109., 6.5]]);
    assert!(unique(&l.entities, j.mount).is_some());
}
