use super::*;
use rustcraft_voxel::Generator;
use std::collections::BTreeSet;

fn restore(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}
fn center_at(p: Cell) -> Point {
    let [x, y, z] = p;
    [x as f32 + 0.5, y as f32, z as f32 + 0.5]
}

#[test]
fn a_live_hut_has_two_distinct_persistent_residents_and_honors_both_switches() {
    for (seed, p @ [x, y, z]) in [(3_905_553, [-2024, 67, -408]), (64, [-2968, 66, 1048])] {
        let mut w = World::with_generator(seed, Generator::Watersheds);
        let mut l = Life::default();
        let a = center_at([x + 14, y, z]);
        let b = center_at([x - 11, y, z]);
        l.hut_residents(&mut w, a, &[a, b]);
        assert_eq!(w.loaded_count(), 0);
        w.column(ChunkPos::at(x, z));
        assert_eq!(workroom(&w, p), Some(p));
        let cat = center_at([x + 1, y, z]);
        l.rules.spawn_monsters = false;
        l.hut_residents(&mut w, a, &[cat, b]);
        assert!(l.entities.is_empty());
        l.rules.spawn_monsters = true;
        l.rules.spawn_animals = false;
        w.set(x - 1, y + 1, z, Block::Glass);
        l.hut_residents(&mut w, b, &[a, b]);
        assert!(l.entities.is_empty());
        w.set(x - 1, y + 1, z, Block::Air);
        l.hut_residents(&mut w, b, &[a, b]);
        assert_eq!(l.entities.len(), 1);
        assert!(matches!(l.entities[0].body, Body::Creature(Witch)));
        let mut l = restore(&l);
        l.rules.spawn_monsters = false;
        l.rules.spawn_animals = true;
        l.hut_residents(&mut w, a, &[b, a]);
        assert_eq!(l.entities.len(), 2);
        assert!(matches!(l.entities[1].body, Body::Creature(Cat)));
        assert_eq!(l.entities[1].at, cat);
        assert_eq!(l.entities[1].form.coat(), 1);
        assert!(l.wild_since.is_empty());
        l.entities.clear();
        l.rules.spawn_monsters = true;
        let mut l = restore(&l);
        l.hut_residents(&mut w, b, &[b, a]);
        l.hut_residents(&mut w, a, &[a, b]);
        assert!(l.entities.is_empty());
        assert_eq!(w.loaded_count(), 1);
        let mut l = Life {
            time: 1,
            ..Life::default()
        };
        l.spawn_near(&mut w, &[a, b]);
        l = restore(&l);
        l.time = 20;
        l.spawn_near(&mut w, &[b, a]);
        assert_eq!(l.local_count(cat, Cat, 10.), 1);
        assert_eq!(l.local_count(cat, Witch, 10.), 1);
        {
            let profile = Generator::WatershedsWilderness;
            let mut w = World::with_generator(seed, profile);
            for i in -1..=1 {
                w.set(x + i, y - 1, z, Block::SprucePlanks);
            }
            let mut l = Life::default();
            l.hut_residents(&mut w, a, &[a, b]);
            assert!(l.entities.is_empty());
        }
    }
}

#[test]
fn black_is_extra_at_full_moon_and_the_voice_does_not_depend_on_coat() {
    let normal = (0..500)
        .map(|n| coat(n, false, false))
        .map(|look| (look.coat(), look.voice()))
        .collect::<BTreeSet<_>>();
    assert_eq!(normal.len(), 20);
    assert!(!normal.contains(&(1, 0)) && !normal.contains(&(1, 1)));
    let full = (0..500)
        .map(|n| coat(n, false, true))
        .map(|look| (look.coat(), look.voice()))
        .collect::<BTreeSet<_>>();
    assert_eq!(full.len(), 22);
    for n in 0..500 {
        let [x, y, z] = candidate(&[[0., 67., 0.]], n);
        assert_eq!(y, 67);
        assert!([x, z].into_iter().all(|d| (8..=31).contains(&d.abs())));
    }
}

#[test]
fn only_adult_cats_drop_string_with_no_looting_bonus() {
    let mut totals = BTreeSet::new();
    for t in 0..48 {
        for body in [
            Body::Creature(Cat),
            Body::Young(Cat),
            Body::Creature(Creature::Ocelot),
        ] {
            let mut counts = [0; 2];
            for (k, bonus) in [0, 3].into_iter().enumerate() {
                let mut l = Life {
                    time: t,
                    ..Life::default()
                };
                l.spawn_creature([0., 100., 0.], Cat);
                let mut victim = l.entities.pop().unwrap();
                victim.body = body;
                l.creature_loot(&victim, bonus);
                if let Some(e) = l.entities.first() {
                    let Body::Drop(s) = e.body else { panic!() };
                    assert_eq!(s.id, 287);
                    assert_eq!(l.entities.len(), 1);
                    assert!(matches!(body, Body::Creature(Cat)));
                    counts[k] = s.count;
                }
            }
            assert_eq!(counts[0], counts[1]);
            totals.insert(counts[0]);
        }
    }
    assert_eq!(totals, BTreeSet::from([0, 1, 2]));
}

#[test]
fn custom_attempt_needs_five_distinct_occupied_homes_and_room_even_above_the_pasture_cap() {
    let mut w = World::with_generator(64, Generator::WatershedsWilderness);
    let site = [0, 116, 0];
    let draw = mix(w.seed() ^ 0xc471 ^ 1);
    let [x, _, z] = candidate(&[[0., 116., 0.]], draw);
    let players = [center_at([-x, 116, -z])];
    assert_eq!(candidate(&players, draw), site);
    let mut base = Life {
        time: 1200,
        ..Life::default()
    };
    w.set(0, 115, 0, Block::Grass);
    for i in 1..=5 {
        w.set(i, 115, 4, Block::Planks);
        w.set(i, 116, 4, Block::Bed);
        base.spawn_creature(center_at([i, 116, 5]), Creature::Villager);
    }
    for i in 1..=11 {
        base.spawn_creature(center_at([i, 116, 7]), Creature::Cow);
    }
    let mut l = base.clone();
    let count = w.loaded_count();
    l.stray_cat(&mut w, &players);
    assert_eq!(w.loaded_count(), count);
    assert_eq!(l.cats_here(site, 48.), 0);
    for i in -1..=1 {
        for j in -1..=1 {
            w.column(ChunkPos { x: i, z: j });
        }
    }
    let count = w.loaded_count();
    assert!(base.five_homes(&w, site));
    for case in [
        "regular",
        "crowded",
        "fifth_bed",
        "resident",
        "dead",
        "floor",
        "block",
        "animals",
        "early",
        "claim",
    ] {
        let mut l = base.clone();
        match case {
            "crowded" => {
                for i in 0..5 {
                    l.spawn_creature(center_at([i + 1, 116, -4]), Cat);
                    l.environment.owner.insert(l.next_id, 42);
                    if i == 0 {
                        l.entities.last_mut().unwrap().body = Body::Young(Cat);
                    }
                }
            }
            "fifth_bed" => {
                w.set(5, 116, 4, Block::Air);
            }
            "resident" => {
                l.entities[0].body = Body::Creature(Creature::Zombie);
            }
            "dead" => {
                l.entities[1].health = 0;
            }
            "floor" => {
                w.set(0, 115, 0, Block::Air);
            }
            "block" => {
                w.set(0, 116, 0, Block::Glass);
            }
            "animals" => l.rules.spawn_animals = false,
            "early" => l.time = 1180,
            "regular" | "claim" => (),
            _ => unreachable!(),
        }
        l.spawn_near(&mut w, &players);
        let expected = match case {
            "regular" | "claim" => 1,
            "crowded" => 5,
            _ => 0,
        };
        assert_eq!(l.cats_here(site, 48.), expected, "{case}");
        if expected == 1 {
            let i = l
                .entities
                .iter()
                .position(|e| matches!(e.body, Body::Creature(Cat)))
                .unwrap();
            let id = l.entities[i].id;
            assert_eq!(l.entities[i].at, center_at(site));
            assert!(l.wild_since.contains_key(&id));
            if case == "claim" {
                l.environment.owner.insert(id, 12);
            }
            l = restore(&l);
            let far = [Observer::at([129., 116., 0.])];
            l.entities[i].age = 2400;
            l.retire_wildlife(&w, &far);
            assert!(l.entities.iter().any(|e| e.id == id));
            l.entities.iter_mut().find(|e| e.id == id).unwrap().age = 2401;
            l.retire_wildlife(&w, &far);
            assert_eq!(l.entities.iter().any(|e| e.id == id), case == "claim");
        }
        w.set(0, 115, 0, Block::Grass);
        w.set(0, 116, 0, Block::Air);
        w.set(5, 116, 4, Block::Bed);
    }
    assert_eq!(w.loaded_count(), count);
}

#[test]
fn natural_ocelot_families_have_one_adult_and_trust_survives_distance() {
    use rustcraft_voxel::climate::Habitat;
    let mut w = World::with_generator(64, Generator::Watersheds);
    let site @ [x, y, z] = [1352, 68, 2632];
    assert_eq!(w.habitat(x, y, z), Habitat::Jungle);
    let q = ChunkPos::at(x, z);
    for i in -2..=2 {
        for j in -2..=2 {
            w.column(ChunkPos {
                x: q.x + i,
                z: q.z + j,
            });
        }
    }
    let players = [center_at([x + 32, y, z])];
    let mut count = 0;
    for draw in 0..20_000 {
        let Some(pack) = Pack::choose(&w, site, Category::Monster, draw) else {
            continue;
        };
        if pack.group.kind != Creature::Ocelot {
            continue;
        }
        let mut l = Life::default();
        let area = Area::new(&w, &players);
        if !pack.place(&mut l, &mut w, &area) {
            continue;
        }
        count += 1;
        assert!(matches!(
            l.entities[0].body,
            Body::Creature(Creature::Ocelot)
        ));
        assert!(
            l.entities[1..]
                .iter()
                .all(|e| matches!(e.body, Body::Young(Creature::Ocelot)))
        );
        if l.entities.len() >= 2 {
            let id = l.entities[1].id;
            l.families.trust.insert(id, [31; 2]);
            for e in &mut l.entities {
                e.age = 2401;
            }
            let mut l = restore(&l);
            l.retire_wildlife(&w, &[Observer::at([0., 68., 0.])]);
            assert_eq!(l.entities.len(), 1);
            assert_eq!(l.entities[0].id, id);
            return;
        }
    }
    panic!("no group among {count} successful attempts")
}

#[test]
fn a_periodic_visit_cannot_steal_a_marker_or_replace_a_nearby_pet() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    let site @ [x, y, z] = [-2968, 66, 1048];
    let q = ChunkPos::at(x, z);
    for i in -1..=1 {
        for j in -1..=1 {
            w.column(ChunkPos {
                x: q.x + i,
                z: q.z + j,
            });
        }
    }
    let draw = mix(w.seed() ^ 0xc471 ^ 1);
    let [a, _, b] = candidate(&[[0., 66., 0.]], draw);
    let players = [center_at([x - a, y, z - b])];
    let mut l = Life {
        time: 1200,
        ..Life::default()
    };
    l.stray_cat(&mut w, &players);
    assert_eq!(l.cats_here(site, 16.), 0);
    l.hut_residents(&mut w, center_at([x + 5, y, z]), &players);
    assert_eq!(l.cats_here(site, 16.), 1);
    let pet = l
        .entities
        .iter_mut()
        .find(|e| matches!(e.body, Body::Creature(Cat)))
        .unwrap();
    l.environment.owner.insert(pet.id, 17);
    pet.at = center_at([x, y, z + 16]);
    pet.at[2] += 0.79;
    l.stray_cat(&mut w, &players);
    assert_eq!(l.cats_here(site, 48.), 1);
    l.entities
        .iter_mut()
        .find(|e| matches!(e.body, Body::Creature(Cat)))
        .unwrap()
        .at[2] += 0.02;
    l.stray_cat(&mut w, &players);
    assert_eq!(l.cats_here(site, 48.), 2);
    assert_eq!(l.entities.last().unwrap().form.coat(), 1);
    assert!(l.wild_since.is_empty());
}

#[test]
fn a_hut_egg_uses_the_workroom_before_the_moon_without_claiming_a_resident() {
    for (seed, [x, y, z]) in [(3_905_553, [-2024, 67, -408]), (64, [-2968, 66, 1048])] {
        let mut w = World::with_generator(seed, Generator::Watersheds);
        w.column(ChunkPos::at(x, z));
        for day in [0, 1] {
            let mut voices = BTreeSet::new();
            for draw in 0..16 {
                let mut life = Life::default();
                life.set_world_time(day * DAY + 6000);
                let slot = [x, y, z];
                life.spawn_hatchling(&w, Mob::unowned(Cat, center_at(slot), false), draw);
                assert_eq!(life.entities[0].form.coat(), 1, "{slot:?} day {day}");
                voices.insert(life.entities[0].form.voice());
                assert!(life.sentries.occupied.is_empty());
                assert!(life.wild_since.is_empty());
            }
            assert_eq!(voices, BTreeSet::from([0, 1]));
        }
        assert_eq!(w.loaded_count(), 1);
    }
}
