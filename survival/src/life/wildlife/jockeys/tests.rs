use super::*;

const SITE: Point = [6.5, 109., 6.5];

fn pen() -> World {
    let mut w = World::new(25);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 108, z, Block::Stone);
        }
    }
    w
}

fn draw(slot: u64) -> u64 {
    (0..).find(|seed| mix(seed ^ 0x5ea7) % 400 == slot).unwrap()
}

fn pair(w: &mut World, age: Option<bool>) -> (Life, Jockey) {
    let mut l = Life::default();
    l.set_world_time(18_000);
    if let Some(young) = age {
        l.entity(
            [6.5, 109., 5.5],
            if young {
                Body::Young(Chicken)
            } else {
                Body::Creature(Chicken)
            },
            4,
        );
    }
    l.entity(SITE, Body::Young(Zombie), 20);
    l.try_chicken_jockey(w, draw(if age.is_some() { 0 } else { 20 }));
    let [link] = l.jockeys[..] else {
        panic!("expected one pair")
    };
    assert!(l.valid_horses());
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    (l, link)
}

fn at(l: &Life, id: u64) -> Point {
    unique(&l.entities, id).unwrap().at
}

fn load(l: &Life) -> Life {
    let restored: Life = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    assert!(restored.valid_horses());
    restored
}

#[test]
fn two_rolls_never_create_a_fallback_and_only_babies_ride() {
    let mut w = pen();
    for near in [false, true] {
        let mut created = 0;
        let mut recruited = 0;
        for slot in 0..400 {
            let mut l = Life::default();
            if near {
                l.entity([1.3, 109., 1.3], Body::Creature(Chicken), 4);
            }
            l.entity(SITE, Body::Young(Zombie), 20);
            l.try_chicken_jockey(&mut w, draw(slot));
            if let Some(j) = l.jockeys.first() {
                assert!(l.valid_horses());
                if j.mount < j.rider {
                    recruited += 1;
                } else {
                    created += 1;
                }
            }
        }
        assert_eq!((created, recruited), (19, if near { 20 } else { 0 }));
    }
    for body in [
        Body::Creature(Zombie),
        Body::Young(Piglin),
        Body::Young(Villager),
        Body::Creature(Villager),
        Body::Young(Chicken),
    ] {
        let mut l = Life::default();
        l.entity(SITE, body, 4);
        l.try_chicken_jockey(&mut w, draw(20));
        assert!(l.jockeys.is_empty());
        assert_eq!(l.entities.len(), 1);
    }
}

#[test]
fn one_juvenile_of_each_zombie_kind_and_an_infected_villager() {
    let mut w = pen();
    for kind in [Zombie, Husk, Drowned, Frostbite, Pigman] {
        let mut l = Life::default();
        let seed = (0..)
            .find(|s| mix(s ^ 0xa61) % 10_000 < 500 && mix(s ^ 0x5ea7) % 400 == 22)
            .unwrap();
        l.admit_natural(&w, SITE, kind, seed);
        l.try_chicken_jockey(&mut w, seed);
        let pair = l.jockeys[0];
        assert!(pair.linked(&load(&l).entities));
        assert_eq!(at(&l, pair.rider), above(SITE, 0.5125));
    }
    let mut l = Life::default();
    let seed = (0..)
        .find(|&s| recovery::infected(SITE, s).young && mix(s ^ 0x5ea7) % 400 == 22)
        .unwrap();
    l.spawn_hatchling(&w, recovery::infected(SITE, seed), seed);
    l.try_chicken_jockey(&mut w, seed);
    let pair = l.jockeys[0];
    assert!(pair.linked(&load(&l).entities));
    assert_eq!(at(&l, pair.rider), above(SITE, 0.575));
}

#[test]
fn rider_steers_chicken_in_both_iteration_orders_and_returns_to_pursuit_after_load() {
    let mut w = pen();
    let (mut l, j) = pair(&mut w, None);
    let target = [6.5, 109., 13.5];
    let mut reversed = load(&l);
    reversed.entities.reverse();
    for tick in 0..48 {
        if tick == 12 {
            l = load(&l);
        }
        l.tick(&mut w, &[target]);
        reversed.tick(&mut w, &[target]);
        assert!(l.valid_horses());
        assert_eq!(at(&l, j.rider), at(&reversed, j.rider));
        assert!(j.linked(&l.entities));
    }
    assert!(at(&l, j.mount)[2] > SITE[2] + 2.);
    assert!(dist(at(&l, j.rider), target) < 4.);
}

#[test]
fn only_the_mount_steps_on_the_clutch_and_a_saved_plan_respects_new_protection() {
    let observer = Explorer {
        mode: crate::progress::Mode::Creative,
        ..Default::default()
    };
    let site = [6, 109, 11];
    for (allow, covered) in [(true, false), (false, false), (true, true)] {
        let mut w = pen();
        let (mut l, j) = pair(&mut w, None);
        let mut player = Player::in_world(&w);
        player.feet = SITE;
        assert!(l.change(&mut w, site, Block::turtle_egg(2, 0)));
        for _ in 0..20 {
            l.tick_players(&mut w, [(&observer, &player)]);
        }
        let before = at(&l, j.mount);
        assert!(before[2] > SITE[2] + 1.);
        l.rules.mob_griefing = allow;
        if covered {
            w.set(6, 111, 11, Block::Stone);
        }
        l = load(&l);
        l.entities.reverse();
        l.tick_players(&mut w, [(&observer, &player)]);
        if !allow || covered {
            assert_eq!(at(&l, j.mount), before);
        }
        // Seed 25 gives the hen (ID 2) a successful step on tick 96, the
        // passenger (ID 1) has no successful step until tick 256.
        while l.time < 95 {
            l.tick_players(&mut w, [(&observer, &player)]);
        }
        assert_eq!(w.loaded_block(site), Some(Block::turtle_egg(2, 0)));
        l = load(&l);
        l.tick_players(&mut w, [(&observer, &player)]);
        assert!(j.linked(&l.entities));
        let count = if allow && !covered { 1 } else { 2 };
        assert_eq!(w.loaded_block(site), Some(Block::turtle_egg(count, 0)));
    }
}

#[test]
fn detach_on_each_death_uses_the_original_ids_and_preserves_rewards() {
    let mut w = pen();
    for hen in [true, false] {
        let (l, j) = pair(&mut w, None);
        let mut l = load(&l);
        let rider = unique(&l.entities, j.rider).unwrap().clone();
        let id = if hen { j.mount } else { j.rider };
        let dead = l
            .entities
            .remove(l.entities.iter().position(|e| e.id == id).unwrap());
        assert_eq!(l.jockey_vehicle(&rider), Some(Chicken));
        assert!(l.jockey_chicken(j.mount));
        l.recovery.reward(&mut l.encounter, &dead, l.time);
        assert_eq!(
            l.encounter.consume_creature_reward(id),
            Some(if hen { 10 } else { 12 })
        );
        l.finish_creature(&mut w, dead, 0);
        assert_eq!(l.jockey_vehicle(&rider), None);
        assert_eq!(l.jockey_chicken(j.mount), !hen);
        l = load(&l);
        for _ in 0..16 {
            l.tick(&mut w, &[[6.5, 109., 14.5]]);
        }
        let survivor = if hen { j.rider } else { j.mount };
        assert_eq!(at(&l, survivor)[1], 109.);
        if !hen {
            l.brains.get_mut(&j.mount).unwrap().egg_wait = 1;
            let mut l = load(&l);
            l.tick(&mut w, &[SITE]);
            assert!(
                !l.entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Drop(s) if s.id==344))
            );
            assert_eq!(l.brains[&j.mount].egg_wait, 1);
        }
    }
}

#[test]
fn no_claim_for_a_full_room_busy_or_unloaded_mount_or_blocked_seat() {
    let mut w = pen();
    for (site, busy) in [
        ([0.5, 109., 6.5], false),
        ([6.5, 113., 6.5], false),
        ([6.5, 109., 5.5], true),
    ] {
        let mut l = Life::default();
        l.entity(site, Body::Creature(Chicken), 4);
        if busy {
            l.passengers.insert(l.next_id, 1);
        }
        l.entity(SITE, Body::Young(Zombie), 20);
        l.try_chicken_jockey(&mut w, draw(0));
        assert!(l.jockeys.is_empty());
    }
    let (mut l, j) = pair(&mut w, Some(false));
    l.entity(SITE, Body::Young(Husk), 20);
    l.try_chicken_jockey(&mut w, draw(0));
    assert_eq!(l.jockeys, [j]);
    for mode in 0..5 {
        let mut l = Life::default();
        let mut w = pen();
        match mode {
            0 => l.rules.spawn_animals = false,
            1 => {
                for _ in 0..255 {
                    l.entity([1.5, 109., 1.5], Body::Creature(Cow), 10);
                }
            }
            2 => {
                w.set(6, 110, 6, Block::Stone);
            }
            3 => l.growth_players.push(SITE),
            _ => w = World::new(25),
        }
        l.entity(SITE, Body::Young(Zombie), 20);
        let before = l.next_id;
        l.try_chicken_jockey(&mut w, draw(20));
        assert_eq!(l.next_id, before);
        assert_eq!(at(&l, before), SITE);
        if mode == 4 {
            assert!(w.loaded_block(cell(SITE)).is_none());
        }
    }
}

#[test]
fn a_chick_can_grow_and_the_rider_can_damage_a_real_player() {
    let mut w = pen();
    let (mut l, j) = pair(&mut w, Some(true));
    let target = [6.5, 109., 8.5];
    let mut player = Player::in_world(&w);
    player.feet = target;
    let mut actor = Explorer {
        owner: 39,
        ..Default::default()
    };
    assert_eq!(at(&l, j.rider), above(at(&l, j.mount), 0.1875));
    l.entities[0].age = Chicken.growth_ticks() - 1;
    // This seed's first player scan succeeds at tick 36. The zombie then
    // waits for its next melee start check before the hen can close the gap.
    for _ in 0..80 {
        l.tick_players(&mut w, [(&actor, &player)]);
        assert_eq!(at(&l, j.rider), above(at(&l, j.mount), 0.5125));
        let rider = unique(&l.entities, j.rider).unwrap();
        let brain = &l.brains[&j.rider];
        let ready = brain.contact_range(rider, target, l.time);
        if ready {
            let [x, y, z] = rider.at;
            let reaches = |dy, dz| brain.contact_range(rider, [x, y + dy, z + dz], l.time);
            // Same body-edge gap as on foot, measured from the seated rider.
            assert!(reaches(-0.5125, 1.37328));
            assert!(!reaches(-0.5125, 1.37329));
            assert!(!reaches(1., 0.));
        }
        l.tick_actor(&mut w, &mut actor, target, false);
        if actor.vitals.health < 20 {
            assert!(ready);
            break;
        }
    }
    assert!(actor.vitals.health < 20);
    assert_eq!(load(&l).jockeys, [j]);
}

#[test]
fn health_and_knockback_are_independent_before_the_next_tick() {
    let mut w = pen();
    for passenger in [true, false] {
        let (mut l, j) = pair(&mut w, None);
        let victim = if passenger { j.rider } else { j.mount };
        let bystander = if passenger { j.mount } else { j.rider };
        let index = l.entities.iter().position(|e| e.id == victim).unwrap();
        let hp = |l: &Life, id| unique(&l.entities, id).unwrap().health;
        let before = (hp(&l, victim), hp(&l, bystander));
        l.time = 65;
        let aim = Aim {
            feet: [6.5, 109., 8.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        assert!(l.attack(&mut w, aim, 0, &mut Explorer::default(), index));
        let l = load(&l);
        if passenger {
            assert_eq!(l.brains[&victim].alarm.unwrap().origin, aim.feet);
        }
        assert_eq!(hp(&l, bystander), before.1);
        assert!(hp(&l, victim) > 0);
        assert!(
            l.alchemy
                .potion_wounded(unique(&l.entities, victim).unwrap(), before.0)
        );
        assert!(
            !l.alchemy
                .potion_wounded(unique(&l.entities, bystander).unwrap(), before.1)
        );
        assert_eq!(at(&l, j.mount) == SITE, passenger);
        assert_eq!(l.jockeys, [j]);
    }
}

#[test]
fn legacy_saves_and_partial_views_have_no_links_and_bad_pairs_are_rejected() {
    let mut w = pen();
    let mut old = Life::default();
    old.entity(SITE, Body::Creature(Chicken), 4);
    let json = serde_json::to_string(&old).unwrap();
    assert!(!json.contains("jockey"));
    assert!(load(&old).jockeys.is_empty());
    let (mut l, j) = pair(&mut w, Some(false));
    let viewer = Explorer::default();
    let frame = l.horse_view(SITE, &l.resident_views(), &viewer, []);
    assert!(frame.valid(&l.resident_views(), &viewer, 0));
    for remaining in l.resident_views().as_chunks::<1>().0 {
        let view = l.horse_view(SITE, remaining, &viewer, []);
        assert!(view.jockeys.is_empty());
        assert!(view.valid(remaining, &viewer, 0));
        assert!(!frame.valid(remaining, &viewer, 0));
    }
    for mode in 0..10 {
        let mut bad = l.clone();
        match mode {
            0 => bad.entities[0].health = 0,
            1 => bad.entities[1].health = 0,
            2 => bad.entities[1].at[2] += 0.125,
            3 => bad.entities[1].body = Body::Creature(Zombie),
            4 => bad.entities[0].body = Body::Creature(Cow),
            5 => bad.entities.push(bad.entities[0].clone()),
            6 => bad.entities[0].health = 5,
            7 => bad.jockeys.push(j),
            8 => bad.jockeys[0].mount = j.rider,
            _ => bad.jockeys[0].rider = 0,
        }
        let mut broken = frame.clone();
        broken.jockeys = bad.jockeys.clone();
        assert!(!bad.valid_horses());
        assert!(!broken.valid(&bad.resident_views(), &viewer, 0));
    }
    let mut bad = l.clone();
    bad.recovery.jockey_chickens.clear();
    assert!(!bad.valid_horses());
    for who in [j.rider, j.mount] {
        let mut bad = l.clone();
        bad.passengers.insert(who, 1);
        assert!(!bad.valid_horses());
    }
    for _ in 0..Life::VIEW_LIMIT {
        l.entity(SITE, Body::Creature(Cow), 10);
    }
    let crowded = l.visible(SITE);
    assert_eq!(l.horse_view(SITE, &crowded, &viewer, []).jockeys, [j]);
}

#[test]
fn disappearance_of_either_end_never_claims_another_actor_on_reload() {
    let mut w = pen();
    for hen in [false, true] {
        let (mut l, j) = pair(&mut w, None);
        let removed = if hen { j.mount } else { j.rider };
        l.entities.retain(|e| e.id != removed);
        l.entity(
            SITE,
            if hen {
                Body::Creature(Chicken)
            } else {
                Body::Young(Zombie)
            },
            4,
        );
        assert!(l.sync_jockeys().is_empty());
        let loaded = load(&l);
        assert_eq!(loaded.entities.len(), 2);
        assert_eq!(loaded.jockey_chicken(j.mount), !hen);
        assert!(!loaded.jockey_chicken(loaded.next_id));
    }
}

#[test]
fn simultaneous_casualties_and_void_removal_clear_links_before_save() {
    let mut w = pen();
    for void in [false, true] {
        let (mut l, j) = pair(&mut w, Some(false));
        for e in &mut l.entities {
            e.health = 0;
            if void {
                e.at[1] = w.min_y() as f32 - 65.;
            }
        }
        assert!(l.sync_jockeys().is_empty());
        assert_eq!(
            l.jockey_vehicle(unique(&l.entities, j.rider).unwrap()),
            Some(Chicken)
        );
        l.wildlife_step(&mut w, &[Observer::at(SITE)]);
        let restored = load(&l);
        assert!(restored.jockeys.is_empty());
        assert!(!restored.jockey_chicken(j.mount));
    }
}

#[test]
fn peaceful_detaches_then_only_loaded_unnamed_marked_hens_retire() {
    let mut w = pen();
    let (mut l, j) = pair(&mut w, None);
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[SITE]);
    let mut l = load(&l);
    assert!(l.jockeys.is_empty());
    assert!(l.jockey_chicken(j.mount));
    l.entity(SITE, Body::Creature(Chicken), 4);
    let far = [Observer::at([201., 109., 6.5])];
    l.retire_wildlife(&World::new(25), &far);
    assert_eq!(l.entities.len(), 2);
    l.names.insert(j.mount, "Bird".into());
    l.retire_wildlife(&w, &far);
    assert_eq!(l.entities.len(), 2);
    l.names.clear();
    l.retire_wildlife(&w, &far);
    l.sync_jockeys();
    assert!(!l.jockey_chicken(j.mount));
    assert_eq!(load(&l).entities.len(), 1);
}

#[test]
fn distance_retires_the_chicken_before_its_passenger_in_either_order() {
    let mut w = pen();
    for young in [false, true] {
        let (base, j) = pair(&mut w, Some(young));
        for kind in [Zombie, Husk, Frostbite, Drowned, Pigman] {
            for named in [None, Some(j.rider), Some(j.mount)] {
                for distance in [128., 129.] {
                    for reversed in [false, true] {
                        let mut l = base.clone();
                        l.entities[1].body = Body::Young(kind);
                        l.wild_since.insert(j.rider, 0);
                        if let Some(id) = named {
                            l.names.insert(id, "Grace".into());
                            l.wild_since.remove(&id);
                        }
                        if reversed {
                            l.entities.reverse();
                        }
                        let [x, y, z] = at(&l, j.mount);
                        let players = [[x + distance, y, z]];
                        l.tick(&mut w, &players);
                        l = load(&l);
                        let riding = distance == 128. || named == Some(j.mount);
                        assert_eq!(
                            l.jockeys.contains(&j),
                            riding,
                            "{kind:?} young={young} named={named:?} at {distance} reversed={reversed}"
                        );
                        assert_eq!(l.jockey_chicken(j.mount), riding);
                        l.tick(&mut w, &players);
                        let restored = load(&l);
                        assert_eq!(restored.jockeys.contains(&j), riding);
                        assert_eq!(
                            unique(&restored.entities, j.rider).is_some(),
                            riding || named == Some(j.rider)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_seated_rider_ignores_its_own_random_retirement_until_dismount() {
    let mut w = pen();
    let (mut l, j) = pair(&mut w, Some(false));
    l.time = (601u64..)
        .find(|t| mix(j.rider ^ t.rotate_left(23)).is_multiple_of(800))
        .unwrap();
    l.wild_since.insert(j.mount, l.time);
    l.wild_since.insert(j.rider, 0);
    let player = [Observer::at([80., 109., 5.5])];
    l.retire_wildlife(&w, &player);
    assert!(j.linked(&l.entities));
    assert_eq!(l.wild_since.get(&j.rider), Some(&l.time));
    l.jockeys.clear();
    l.wild_since.insert(j.rider, 0);
    l.retire_wildlife(&w, &player);
    assert!(unique(&l.entities, j.rider).is_none());
    assert!(unique(&l.entities, j.mount).is_some());
}

#[test]
fn a_mounted_zombie_counts_toward_the_monster_cap_only_after_dismount() {
    use spawn::{Area, Category::Monster};
    let mut w = pen();
    let (mut l, _) = pair(&mut w, None);
    let area = Area::new(&w, &[SITE]);
    for _ in 1..area.limit(Monster) {
        l.entity(SITE, Body::Creature(Skeleton), 20);
    }
    assert!(area.room(&l, &w, cell(SITE), Monster));
    l.jockeys.clear();
    assert!(!area.room(&l, &w, cell(SITE), Monster));
}

mod camels;
mod horsemen;
mod mariners;
mod piglets;
mod rewards;
mod spiders;
mod striders;

#[test]
fn a_chick_on_a_pursuit_can_step_over_eggs_only_with_rider_clearance() {
    for ceiling in [false, true] {
        for eggs in [1, 4] {
            let mut w = pen();
            let (mut life, link) = pair(&mut w, Some(true));
            life.rules.mob_griefing = false;
            let clutch = Block::turtle_egg(eggs, 1);
            assert!(life.change(&mut w, [6, 109, 8], clutch));
            if ceiling {
                w.set(6, 110, 8, Block::UpperSlab);
            }
            let mut climbed = false;
            for tick in 0..85 {
                if tick == 24 {
                    life = load(&life);
                    life.entities.reverse();
                }
                life.tick(&mut w, &[[6.5, 109., 13.5]]);
                assert!(link.linked(&life.entities));
                for id in [link.mount, link.rider] {
                    let m = unique(&life.entities, id)
                        .unwrap()
                        .collision_body()
                        .unwrap();
                    assert!(
                        terrain::fits(&mut w, m, m.at),
                        "id={id} tick={tick} at={:?}",
                        m.at
                    );
                }
                climbed |= at(&life, link.mount)[1] == 109.4375;
            }
            assert_eq!(w.get(6, 109, 8), clutch);
            assert_eq!(climbed, !ceiling, "eggs={eggs}");
            assert_eq!(at(&life, link.mount)[2] > 9., !ceiling);
        }
    }
}
