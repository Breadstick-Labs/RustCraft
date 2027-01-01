use super::*;
use crate::Stack;
use crate::life::{Aim, Creature, Entity, Explorer, Ride, Weapon, arrows};
use rustcraft_voxel::Block;

const PLACE: Point = [6.5, 109., 6.5];

fn pen() -> (Life, World) {
    let mut w = World::new(25);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 108, z, Block::Stone);
        }
    }
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.environment.tick(&mut w, 68_891, &[]);
    l.environment.weather = Weather::Thunder;
    (l, w)
}

fn checkpoint(l: &Life) -> Life {
    let loaded: Life = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    assert!(loaded.valid_horses());
    loaded
}

fn get(l: &Life, id: u64) -> &Entity {
    l.entities.iter().find(|e| e.id == id).unwrap()
}

fn one() -> (Life, World, u64, u64) {
    let (mut l, w) = pen();
    l.storm_arrival(PLACE);
    let id = l.next_id;
    l.spawn_jockey(id, PLACE, 25);
    let rider = l.next_id;
    (l, w, id, rider)
}

#[test]
fn a_boat_cannot_take_a_jockey_from_its_horse_or_restore_a_double_claim() {
    use rustcraft_voxel::vehicles::VehicleKind;
    let (mut life, mut w, horse, rider) = one();
    for x in 5..=7 {
        for z in 5..=7 {
            w.set(x, 109, z, Block::Water);
        }
    }
    let boat = life
        .fleet
        .launch(&mut w, VehicleKind::Boat, [6, 109, 6], [0., 0., 1.])
        .unwrap();
    let at = get(&life, rider).at;
    life.ride_passengers(&mut w, &[PLACE]);
    assert!(!life.vehicle_passenger(rider));
    assert_eq!(get(&life, rider).at, at);
    let (ticket, _) = life.fleet.board_mob(&mut w, boat, life.time).unwrap();
    life.passengers.insert(rider, ticket);
    assert!(!life.valid_horses());
    life.sync_passengers();
    assert!(life.fleet.rider_position(ticket).is_none());
    assert!(life.valid_horses());
    assert_eq!(get(&life, rider).at, at);
    life = checkpoint(&life);
    life.release_jockey(horse);
    life.ride_passengers(&mut w, &[PLACE]);
    assert!(life.vehicle_passenger(rider));
}

#[test]
fn a_real_storm_receives_one_harmless_strike_and_can_release_four_pairs() {
    // For this seed the strike offset is (27,9), roll 0.009778.
    const T: u64 = 68_892;
    for (difficulty, rod) in [
        (Difficulty::Normal, false),
        (Difficulty::Easy, false),
        (Difficulty::Peaceful, false),
        (Difficulty::Hard, true),
    ] {
        let (mut l, mut w) = pen();
        let x = (2..128)
            .find(|&x| {
                Weather::Thunder.precipitation(&mut w, [x as f32 + 0.5, 109., 6.5])
                    == Some(Precipitation::Rain)
            })
            .unwrap();
        for i in x - 4..=x + 4 {
            for z in 2..=10 {
                w.set(i, 108, z, Block::Stone);
            }
        }
        let at = [x as f32 + 0.5, 109., 6.5];
        let far = [at[0] - 27., 109., at[2] - 9.];
        if rod {
            w.set(x, 109, 6, Block::LightningRod);
        }
        l.time = T - 1;
        l.rules.difficulty = difficulty;
        l.entity(at, Body::Creature(Creature::Pig), 10);
        let pig = l.next_id;
        l.tick(&mut w, &[far]);
        assert_eq!(l.environment.lightning.unwrap().tick, T);
        if difficulty != Difficulty::Normal || rod {
            assert_eq!(l.families.flash, None);
            assert!(l.horses.is_empty());
            if !rod {
                assert_eq!(w.get(x, 109, 6), Block::Fire);
            }
            continue;
        }
        assert_eq!(l.families.flash, Some(T));
        assert_eq!(w.get(x, 109, 6), Block::Air);
        assert_eq!(get(&l, pig).health, 10);
        let (&id, horse) = l.horses.first_key_value().unwrap();
        assert_eq!(horse.trap_age, Some(1));
        assert!(horse.tamer.is_none());
        l = checkpoint(&l);
        let mut actor = Explorer::default();
        l.tick_actor(&mut w, &mut actor, at, false);
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.vitals.fire_ticks, 0);
        l.tick(&mut w, &[at]);
        assert_eq!(l.environment.lightning.unwrap().tick, T + 1);
        assert_eq!(l.families.flash, Some(T + 1));
        assert!(l.horses[&id].jockey.is_some());
        assert_eq!(l.horses.len(), 4);
        let mut unique = BTreeSet::new();
        for (&mount, h) in &l.horses {
            let rider = h.jockey.unwrap();
            let e = get(&l, rider);
            assert!(h.tamer.is_some() && h.trap_age.is_none());
            assert!(unique.insert(rider) && unique.insert(mount));
            assert_eq!(e.health, 20);
            assert_eq!(e.weapon(), Weapon::Bow);
            assert_eq!(e.kit.armor(0), ArmorMaterial::Iron);
            assert!(linked(get(&l, mount), rider, &l.entities));
            assert_eq!(l.creature_recovery.contains_key(&mount), mount != id);
        }
        l = checkpoint(&l);
        l.entities.reverse();
        let visible = l.visible(at);
        let view = l.horse_view(at, &visible, &actor, []);
        assert!(view.valid(&visible, &actor, 0));
        for (&id, horse) in &l.horses {
            assert_eq!(view.animal(id).unwrap().jockey, horse.jockey);
        }
        l.tick_actor(&mut w, &mut actor, at, false);
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.vitals.fire_ticks, 0);
        l.tick(&mut w, &[at]);
        assert_eq!(l.horses.len(), 4);
        assert_eq!(l.families.flash, None);
    }
}

#[test]
fn trigger_distance_requires_an_active_player_while_expiry_counts_only_loaded_time() {
    let (mut l, mut w) = pen();
    l.storm_arrival(PLACE);
    let id = l.next_id;
    let mut p = Observer::at([16.5, 109., 6.5]);
    l.storm_traps(&mut w, &[p]);
    assert_eq!(l.horses[&id].trap_age, Some(1));
    p.active = false;
    p.feet[0] = 16.49;
    l.storm_traps(&mut w, &[p]);
    assert!(l.horses[&id].jockey.is_none());
    let age = l.horses[&id].trap_age;
    assert_eq!(age, Some(1));
    p.active = true;
    p.vulnerable = false;
    let mut empty = World::new(25);
    l.storm_traps(&mut empty, &[p]);
    assert_eq!(empty.loaded_count(), 0);
    assert_eq!(l.horses[&id].trap_age, age);
    l.storm_traps(&mut w, &[]);
    assert_eq!(l.horses[&id].trap_age, age);
    let mut other = checkpoint(&l);
    other.storm_traps(&mut w, &[p, p]);
    assert_eq!(other.horses.len(), 4);
    l.horses.get_mut(&id).unwrap().trap_age = Some(EXPIRES - 1);
    p.feet[0] += 2.;
    l.storm_traps(&mut w, &[p]);
    assert_eq!(l.horses[&id].trap_age, Some(EXPIRES));
    l = checkpoint(&l);
    l.storm_traps(&mut w, &[p]);
    assert!(l.horses.is_empty() && l.entities.is_empty());
}

#[test]
fn both_observers_get_a_unique_live_pair_or_no_link_in_a_partial_frame() {
    let (mut l, _w, id, rider) = one();
    let viewer = Explorer {
        owner: 110,
        ..Default::default()
    };
    let peer = Explorer {
        owner: 220,
        ..Default::default()
    };
    let e = l.visible(PLACE);
    let view = l.horse_view(PLACE, &e, &viewer, [&peer]);
    assert_eq!(view, l.horse_view(PLACE, &e, &peer, [&viewer]));
    assert!(view.valid(&e, &viewer, 1));
    assert_eq!(view.animals[0].jockey, Some(rider));
    let partial = l.horse_view(PLACE, &e[..1], &viewer, [&peer]);
    assert!(partial.valid(&e[..1], &viewer, 1));
    assert_eq!(partial.animals[0].jockey, None);
    assert!(!view.valid(&e[..1], &viewer, 1));
    let mut bad = view.clone();
    bad.animals[0].rider = Some(1);
    assert!(!bad.valid(&e, &viewer, 1));
    bad = view.clone();
    bad.animals[0].jockey = Some(id);
    assert!(!bad.valid(&e, &viewer, 1));
    let duplicate = crate::life::Jockey { mount: id, rider };
    bad = view.clone();
    bad.jockeys.push(duplicate);
    assert!(!bad.valid(&e, &viewer, 1));
    let mut duplicate_save = checkpoint(&l);
    duplicate_save.jockeys.push(duplicate);
    assert!(!duplicate_save.valid_horses());
    for i in 0..6 {
        let mut bad = checkpoint(&l);
        match i {
            0 => bad.entities[1].health = 0,
            1 => bad.entities[1].at[2] += 0.125,
            2 => bad.entities[1].body = Body::Creature(Creature::Stray),
            3 => bad.entities[1].kit = bad.entities[1].kit.with_weapon(Weapon::IronSword),
            4 => {
                let mut alias = bad.entities[0].clone();
                alias.body = Body::Creature(Creature::Cow);
                bad.entities.push(alias);
            }
            _ => bad.entities.push(bad.entities[1].clone()),
        }
        assert!(!bad.valid_horses());
        assert!(!view.valid(&bad.resident_views(), &viewer, 1));
    }
    for _ in 0..Life::VIEW_LIMIT {
        l.entity(PLACE, Body::Creature(Creature::Cow), 10);
    }
    let many = l.visible(PLACE);
    let full = l.horse_view(PLACE, &many, &viewer, [&peer]);
    assert_eq!(full.animals[0].jockey, Some(rider));
    assert!(full.valid(&many, &viewer, 1));
}

#[test]
fn a_checkpoint_during_draw_preserves_mounted_fire_pursuit_and_recovery() {
    let (mut l, mut w, mount, rider) = one();
    let target = [6.5, 109., 14.5];
    for t in 1..=21 {
        if t == 11 {
            l = checkpoint(&l);
            l.entities.reverse();
        }
        l.tick(&mut w, &[target]);
        assert!(l.valid_horses());
        assert_eq!(l.horses[&mount].jockey, Some(rider));
        let released = l
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Missile { arrow: true, .. }));
        assert_eq!(released.is_some(), t == 21, "tick {t}");
        if let Some(arrow) = released {
            assert_eq!(l.arrow_flights[&arrow.id].source, Some((rider, Skeleton)));
            assert!((arrow.at[1] - PLACE[1] - JOCKEY_SEAT - 1.64).abs() < 0.001);
        }
    }
    assert!(get(&l, mount).at[2] > PLACE[2] + 0.5);
    l = checkpoint(&l);
    for t in 22..60 {
        l.tick(&mut w, &[target]);
        assert_eq!(
            combat::creature_hit(&mut l.creature_recovery, rider, l.time, 10),
            0,
            "tick {t}"
        );
    }
    l.tick(&mut w, &[target]);
    assert_eq!(
        combat::creature_hit(&mut l.creature_recovery, rider, l.time, 10),
        10
    );
    assert!(l.valid_horses());
}

#[test]
fn a_seated_archer_cannot_hit_its_horse_but_can_hit_another_body() {
    for own in [true, false] {
        let (mut l, mut w, mount, rider) = one();
        l.time = 100;
        let at = PLACE;
        let other = [at[0] + 3., at[1], at[2]];
        l.entity(other, Body::Creature(Creature::Cow), 10);
        let cow = l.next_id;
        l.entity(
            [at[0] - 1.5, at[1] + 0.5, at[2]],
            Body::Missile {
                velocity: [6., 0., 0.],
                arrow: true,
            },
            1,
        );
        l.arrow_flights.insert(
            l.next_id,
            arrows::flight::Flight {
                source: Some((if own { rider } else { 999 }, Skeleton)),
                ..Default::default()
            },
        );
        l.step_missiles(&mut w, &[Observer::at([6.5, 109., 14.5])]);
        assert_eq!(get(&l, mount).health == 15, own);
        assert_eq!(get(&l, cow).health < 10, own);
    }
}

#[test]
fn death_or_peaceful_releases_one_usable_mount_and_never_steals_the_archers_seat() {
    for peaceful in [false, true] {
        let (mut l, mut w, mount, rider) = one();
        let aim = Aim {
            feet: [6.5, 109., 8.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(329));
        l.horse_use(&mut w, &mut a, aim, 0, None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(329)));
        let saddle = a.pack.items.belt[0].take();
        l.horse_use(&mut w, &mut a, aim, 0, None);
        assert!(a.mount.is_none());
        if peaceful {
            l.rules.difficulty = Difficulty::Peaceful;
            l.tick(&mut w, &[aim.feet]);
        } else {
            let dead = l.entities.remove(1);
            assert_eq!(dead.id, rider);
            l.finish_creature(&mut w, dead, 0);
        }
        assert!(l.horses[&mount].jockey.is_none());
        assert!(!l.entities.iter().any(|e| e.id == rider));
        l = checkpoint(&l);
        a.pack.items.belt[0] = saddle;
        l.horse_use(&mut w, &mut a, aim, 0, None);
        assert!(a.pack.items.belt[0].is_none());
        l.horse_use(&mut w, &mut a, aim, 0, None);
        assert!(matches!(a.mount, Some(Ride::Horse(id)) if id==mount));
        assert!(l.valid_horses());
    }
}

#[test]
fn losing_a_mount_keeps_the_riders_arrival_deadline_without_duplication() {
    let (mut l, mut w, mount, rider) = one();
    l.tick(&mut w, &[[6.5, 109., 14.5]]);
    let guard = l.creature_recovery[&rider];
    let dead = l.entities.remove(0);
    assert_eq!(dead.id, mount);
    l.finish_creature(&mut w, dead, 0);
    assert!(!l.creature_recovery.contains_key(&mount));
    assert!(!l.horses.contains_key(&mount));
    l = checkpoint(&l);
    for _ in 0..16 {
        l.tick(&mut w, &[[6.5, 109., 14.5]]);
    }
    assert_eq!(l.entities.iter().filter(|e| e.id == rider).count(), 1);
    assert_eq!(get(&l, rider).at[1], PLACE[1]);
    assert_eq!(l.creature_recovery[&rider], guard);
    assert_eq!(
        combat::creature_hit(&mut l.creature_recovery, rider, 59, 3),
        0
    );
    assert_eq!(
        combat::creature_hit(&mut l.creature_recovery, rider, 60, 3),
        3
    );
}

#[test]
fn records_before_storm_encounters_need_no_passenger_or_timer() {
    let (mut l, _) = pen();
    l.entity(PLACE, Body::Creature(SkeletonHorse), SkeletonHorse.max_hp());
    let mount = l.next_id;
    l.horses.insert(mount, Horse::stock(SkeletonHorse, mount));
    let json = serde_json::to_string(&l).unwrap();
    for key in ["jockey", "trap_age", "flash"] {
        assert!(!json.contains(&format!("\"{key}\"")));
    }
    let mut loaded = checkpoint(&l);
    assert!(loaded.sync_jockeys().is_empty());
    assert!(loaded.horses[&mount].tamer.is_none());
}

#[test]
fn removing_either_entity_expires_the_pair_without_a_death_callback() {
    for remove_mount in [true, false] {
        let (mut l, _, mount, rider) = one();
        let removed = if remove_mount { mount } else { rider };
        l.entities.retain(|e| e.id != removed);
        assert!(l.sync_jockeys().is_empty());
        assert!(!l.creature_recovery.contains_key(&removed));
        assert_eq!(l.creature_recovery.contains_key(&rider), remove_mount);
        assert!(!l.horses.contains_key(&removed));
        let loaded = checkpoint(&l);
        assert_eq!(loaded.entities.len(), 1);
    }
}

#[test]
fn dismount_does_not_strip_protection_from_a_new_horse() {
    for lose_rider in [false, true] {
        let (mut l, _, mount, rider) = one();
        l.protect_arrival(mount);
        let arrivals = l.creature_recovery.clone();
        l.time += 30;
        if lose_rider {
            l.entities.retain(|e| e.id != rider);
            assert!(l.sync_jockeys().is_empty());
        } else {
            l.unseat_creature(rider);
        }
        let loaded = checkpoint(&l);
        assert_eq!(loaded.horses[&mount].jockey, None);
        assert_eq!(loaded.creature_recovery[&mount], arrivals[&mount]);
        assert_eq!(loaded.creature_recovery.contains_key(&rider), !lose_rider);
    }
}

#[test]
fn knockback_can_be_saved_before_the_next_tick() {
    for passenger in [false, true] {
        let (mut life, mut world, mount, rider) = one();
        life.time = 65;
        let aim = Aim {
            feet: [6.5, 109., 8.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        let victim = if passenger { rider } else { mount };
        let index = life.entities.iter().position(|e| e.id == victim).unwrap();
        let health = get(&life, victim).health;
        assert!(life.attack(&mut world, aim, 0, &mut Explorer::default(), index));
        assert!(get(&life, victim).health > 0);
        assert!(life.alchemy.potion_wounded(get(&life, victim), health));
        let mut life = checkpoint(&life);
        let at = get(&life, mount).at;
        assert_eq!(at == PLACE, passenger);
        assert_eq!(get(&life, rider).at, above(at, JOCKEY_SEAT));
        life.tick(&mut world, &[aim.feet]);
        checkpoint(&life);
    }
}

#[test]
fn a_wind_burst_moves_the_pair_and_preserves_the_seat_in_both_orders() {
    for reversed in [true, false] {
        let (mut life, mut world, mount, rider) = one();
        if reversed {
            life.entities.reverse();
        }
        life.burst(&mut world, [6.5, 109., 7.5], &[]);
        let life = checkpoint(&life);
        let at = get(&life, mount).at;
        assert!(at[2] < PLACE[2]);
        assert_eq!(get(&life, rider).at, above(at, JOCKEY_SEAT));
    }
}

#[test]
fn horsemen_keep_generated_enchantments_without_claiming_player_drops() {
    let (mut l, _) = pen();
    l.rules.difficulty = Difficulty::Easy;
    l.entity(PLACE, Body::Creature(Skeleton), 20);
    let ordinary = l.next_id;
    l.equip_raider(25, Skeleton);
    l.storm_arrival(PLACE);
    let horse = l.next_id;
    l.spawn_jockey(horse, PLACE, 25);
    let rider = l.next_id;
    let l = checkpoint(&l);
    let visible = l.visible(PLACE);
    let view = l.village_view(PLACE, 0, &visible);
    assert!(view.equipment_matches(&visible));
    assert_eq!(view.equipment_for(ordinary), (0, 0));
    assert_eq!(get(&l, ordinary).kit.armor(0), ArmorMaterial::None);
    assert_eq!(view.equipment_for(rider), (0, 3));
    assert!(l.valid_scavengers());
    assert!(!l.recovery.has_acquired(rider));
    for (slot, item) in [261, 306].into_iter().enumerate() {
        let mut drop = Stack::one(item);
        l.recovery.restore_enchantments(rider, slot, &mut drop);
        assert!(drop.valid() && drop.spells().0 != 0);
    }
}

#[test]
fn only_new_arrivals_ignore_lightning_until_the_sixtieth_tick() {
    let (mut l, mut w) = pen();
    l.storm_arrival(PLACE);
    let first = l.next_id;
    l.trigger_storm(&mut w, first, PLACE);
    l.entity(PLACE, Body::Creature(Skeleton), 20);
    let ordinary = l.next_id;
    for age in [0, 59, 60] {
        let mut loaded = checkpoint(&l);
        loaded.time += age;
        loaded.creature_recovery.insert(ordinary, (loaded.time, 5));
        let bolt = Lightning {
            at: cell(PLACE),
            tick: loaded.time,
        };
        loaded.strike_creatures(&mut w, bolt);
        for e in &l.entities {
            let hit = e.id == first || e.id == ordinary || age >= 60;
            assert_eq!(
                get(&loaded, e.id).health,
                e.health - if hit { 5 } else { 0 },
                "{age} {e:?}"
            );
        }
    }
}

#[test]
fn arrival_guard_also_blocks_explosion_damage_across_reload() {
    let (l, mut w, horse, rider) = one();
    for age in [59, 60] {
        let mut loaded = checkpoint(&l);
        loaded.time += age;
        loaded.crystal_blast(&mut w, PLACE);
        assert!(get(&loaded, horse).health < 15);
        assert_eq!(get(&loaded, rider).health == 20, age < 60);
    }
}

#[test]
fn mature_traps_keep_other_armor_and_pickup_stays_a_separate_roll() {
    let (mut base, mut w) = pen();
    base.time = 3_600_000;
    base.rules.difficulty = Difficulty::Hard;
    base.storm_arrival(PLACE);
    let horse = base.next_id;
    let mut other = false;
    let mut collected = false;
    let mut left = false;
    for seed in 0..128 {
        let mut life = base.clone();
        life.spawn_jockey(horse, PLACE, seed);
        let rider = life.next_id;
        let e = get(&life, rider);
        assert_ne!(e.kit.armor(0), ArmorMaterial::None);
        if e.kit.armor(1) != ArmorMaterial::None && e.kit.armor(0) != ArmorMaterial::Iron {
            assert_eq!(e.kit.armor(0), e.kit.armor(1));
            other = true;
        }
        let seen = life.visible(PLACE);
        assert_eq!(
            life.village_view(PLACE, 0, &seen).equipment_for(rider).1 & 3,
            3
        );
        assert!(life.valid_scavengers());
        if e.kit.armor(3) != ArmorMaterial::None {
            continue;
        }
        let mut m = Mob::unowned(Skeleton, e.at, false);
        m.id = rider;
        life.drop_stack(m.at, Stack::one(313));
        life.entities.last_mut().unwrap().age = 40;
        let mut taken = BTreeSet::new();
        life.scavenge(&mut w, &[(1, m)], &mut taken);
        let worn = get(&life, rider).kit.armor(3) == ArmorMaterial::Diamond;
        assert_eq!(worn, taken.contains(&life.next_id));
        assert_eq!(worn, life.recovery.has_acquired(rider));
        collected |= worn;
        left |= !worn;
    }
    assert!(other && collected && left);
}

#[test]
fn falling_anvil_spares_only_the_protected_passenger() {
    let (l, _, horse, rider) = one();
    for age in [59, 60] {
        let mut loaded = checkpoint(&l);
        loaded.time += age;
        loaded.environment.anvil_impacts.push((cell(PLACE), 4));
        loaded.strike_anvils();
        assert_eq!(get(&loaded, horse).health, 11);
        assert_eq!(get(&loaded, rider).health, if age < 60 { 20 } else { 16 });
    }
}

#[test]
fn storm_protection_blocks_only_damage_from_sprays_and_clouds() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    use crate::life::Impact;

    for delivery in [Delivery::Splash, Delivery::Lingering] {
        for (age, kind) in [
            (59, Kind::Healing),
            (60, Kind::Healing),
            (59, Kind::Harming),
        ] {
            let (mut l, mut w, horse, rider) = one();
            l.protect_arrival(horse);
            // An ordinary injury cooldown on the same species never blocks magic.
            let at = above(PLACE, JOCKEY_SEAT);
            l.entity(at, Body::Creature(Skeleton), 20);
            let ordinary = l.next_id;
            if kind == Kind::Harming {
                for e in &mut l.entities {
                    e.health -= 8;
                }
            }
            let wait = if delivery == Delivery::Lingering {
                20
            } else {
                0
            };
            l.time = age - wait;
            let flask = Formula::find(kind, Grade::Strong).unwrap().stack(delivery);
            l.cast_bottle(at, [0., 1., 0.], flask, Some(7), [0.; 3]);
            l.impacts.push(Impact {
                projectile: l.next_id,
                item: 373,
                at,
                owner: Some(7),
            });
            l.release_bottles(&mut w);
            l.impacts.clear();
            for tick in 1..=wait {
                if tick == 10 {
                    l = checkpoint(&l);
                }
                l.time += 1;
                l.release_bottles(&mut w);
            }
            l.creature_recovery.insert(ordinary, (l.time, 3));
            assert!(l.apply_bottles().is_empty());
            let scale = if delivery == Delivery::Lingering {
                2
            } else {
                1
            };
            for (id, full) in [(horse, 15), (rider, 20), (ordinary, 20)] {
                let hit = kind == Kind::Healing && (age >= 60 || id == ordinary);
                let expected = if hit {
                    full - 12 / scale
                } else if kind == Kind::Harming {
                    full - 8 + 8 / scale
                } else {
                    full
                };
                assert_eq!(
                    get(&l, id).health,
                    expected,
                    "{delivery:?} {age} {kind:?} {id}"
                );
                assert_eq!(l.alchemy.player_hits.get(&id).copied(), hit.then_some(7));
            }
        }
    }
}

#[test]
fn legacy_healing_payload_respects_the_same_arrival_clock() {
    use crate::life::Impact;

    let (l, _, horse, rider) = one();
    for age in [59, 60] {
        let mut l = checkpoint(&l);
        l.time = age;
        l.alchemy.bottles.insert(77, 16389);
        l.impacts.push(Impact {
            projectile: 77,
            item: 373,
            at: get(&l, rider).at,
            owner: Some(7),
        });
        assert!(l.apply_bottles().is_empty());
        assert!(get(&l, horse).health < 15);
        assert_eq!(get(&l, rider).health < 20, age == 60);
        assert!(l.alchemy.bottles.is_empty());
    }
}

#[test]
fn swallowed_magma_respects_arrivals_without_ignoring_other_bodies() {
    for age in [50, 60] {
        let (mut l, mut w, horse, rider) = one();
        l.protect_arrival(horse);
        l.entity(PLACE, Body::Creature(Skeleton), 20);
        let ordinary = l.next_id;
        l.entity(PLACE, Body::Creature(Creature::SulfurCube), 8);
        assert!(l.give_block(l.entities.len() - 1, Stack::one(4230)));
        l.time = age - 1;
        let mut l = checkpoint(&l);
        l.tick(&mut w, &[[6.5, 109., 14.5]]);
        assert_eq!(get(&l, ordinary).health, 19);
        assert_eq!(get(&l, horse).health, if age < 60 { 15 } else { 14 });
        assert_eq!(get(&l, rider).health, if age < 60 { 20 } else { 19 });
    }
}
