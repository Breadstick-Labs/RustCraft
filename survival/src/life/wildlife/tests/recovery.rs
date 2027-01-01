use super::*;

#[test]
fn fatal_zombie_bite_on_hard_changes_the_victim_in_place() {
    let (mut life, mut w) = arena();
    life.rules.difficulty = Difficulty::Hard;
    add(&mut life, Creature::Zombie, 0, 0);
    let id = add(&mut life, Creature::Villager, 1, 0);
    life.entities[1].health = 1;
    life.entities[1].form = Form::Villager {
        outfit: Outfit::from_code(45, false),
        exhausted: false,
    };
    // Keep the resident within reach through the first attack cooldown.
    for (x, z) in [(-1, 0), (2, 0), (0, -1), (0, 1), (1, -1), (1, 1)] {
        for y in Y..Y + 3 {
            w.set(x, y, z, Block::Stone);
        }
    }
    ticks(&mut life, &mut w, point(8, 0), 7);
    let e = mob(&life, id);
    assert!(matches!(e.body, Body::Creature(Creature::Zombie)));
    assert_eq!(e.zombie_villager().unwrap().code(), 45);
    assert_eq!(e.health, 20);
}
use crate::{alchemy::BrewingStand, progress::Mode};
use villagers::{Origin, Outfit, Profession};

fn press(l: &mut Life, w: &mut World, a: &mut Explorer, s: Stack) -> Option<Stack> {
    a.pack.items.belt[0] = Some(s);
    let aim = Aim {
        feet: point(0, 2),
        direction: [0., -0.36, -0.933],
        ..aim(0.)
    };
    l.act(w, a, aim, false, Some(Command::Use));
    a.pack.items.belt[0]
}

fn bottle(l: &mut Life, at: Point, meta: u16) {
    l.alchemy.bottles.insert(77, meta);
    let impact = Impact {
        projectile: 77,
        item: 373,
        at,
        owner: Some(16),
    };
    assert!(
        l.alchemy
            .tick(&[impact], &mut l.entities, &l.environment.owner, &l.horses)
            .is_empty()
    );
}

fn snapshot(l: &Life, id: u64) -> crate::life::recovery::Patient {
    *l.village_view(point(0, 2), 0, &l.resident_views())
        .patient(id)
        .unwrap()
}

#[test]
fn a_tag_cannot_start_or_block_a_weakened_patients_apple_cure() {
    let (mut l, mut w) = arena();
    let mut a = Explorer {
        owner: 42,
        ..Default::default()
    };
    let id = add(&mut l, Creature::Zombie, 0, 0);
    l.entities[0].form = Form::Infected(Outfit::from_code(37, false));
    bottle(&mut l, point(0, 0), 16392);
    let tag = l
        .library
        .engrave(&w, Stack::one(421), TagName::new("Ari").unwrap())
        .unwrap();
    assert_eq!(press(&mut l, &mut w, &mut a, tag), None);
    assert_eq!(l.name_for(id), Some("Ari"));
    assert_eq!(snapshot(&l, id).remaining, 0);
    assert!(snapshot(&l, id).weak);
    assert_eq!(press(&mut l, &mut w, &mut a, Stack::one(322)), None);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let initial = snapshot(&l, id).remaining;
    assert!((3600..=6000).contains(&initial));
    l.record_progress(&mut a, point(0, 1));
    assert!(!a.journal.has(crate::progress::Goal::CureVillager));
    let mut resident = mob(&l, id).collision_body().unwrap();
    resident.id = id;
    for _ in 1..initial {
        l.time += 1;
        l.tend_patients(&w, &[(0, resident)], &[]);
    }
    assert_eq!(snapshot(&l, id).remaining, 1);
    let (mut neighbour, near) = player(67, 1);
    let (_, far) = player(a.owner, 150);
    let mut absent = l.clone();
    absent.tick_players(&mut w, [(&neighbour, &near)]);
    assert!(mob(&absent, id).villager().is_some());
    absent.record_progress(&mut neighbour, near.feet);
    absent.record_progress(&mut a, far.feet);
    assert!(!a.journal.has(crate::progress::Goal::CureVillager));
    assert!(!neighbour.journal.has(crate::progress::Goal::CureVillager));
    l.tick_players(&mut w, [(&neighbour, &near), (&a, &far)]);
    assert!(mob(&l, id).villager().is_some());
    let view = l.village_view(point(0, 1), a.owner, &l.resident_views());
    assert_eq!(view.name_for(id), Some("Ari"));
    l.record_progress(&mut a, point(0, 1));
    assert!(a.journal.has(crate::progress::Goal::CureVillager));
    assert_eq!(view.grateful, [id]);
}

#[test]
fn untreated_splash_expiry_occlusion_and_competing_rescues_use_one_plain_apple() {
    let (mut l, mut w) = arena();
    let mut a = Explorer {
        owner: 42,
        ..Default::default()
    };
    let mut other = Explorer {
        owner: 17,
        ..Default::default()
    };
    let id = add(&mut l, Creature::Zombie, 0, 0);
    l.entities[0].form = Form::Infected(Outfit::from_code(37, false));
    let apple = Stack {
        count: 2,
        ..Stack::one(322)
    };
    assert_eq!(press(&mut l, &mut w, &mut a, apple), Some(apple));
    bottle(&mut l, point(0, 8), 16392);
    assert!(!snapshot(&l, id).weak);
    bottle(&mut l, point(0, 0), 16392);
    for t in 1..=1351 {
        l.alchemy.finish_step(&l.entities, t);
    }
    assert!(!snapshot(&l, id).weak);
    assert_eq!(press(&mut l, &mut w, &mut a, apple), Some(apple));
    bottle(&mut l, point(0, 0), 16456);
    assert_eq!(l.recovery.attack(&l.alchemy, id, 3), 1);
    for hand in [
        Stack { meta: 1, ..apple },
        Stack { count: 0, ..apple },
        Stack { count: 65, ..apple },
    ] {
        let _ = press(&mut l, &mut w, &mut a, hand);
        assert_eq!(snapshot(&l, id).remaining, 0);
    }
    w.set(0, Y + 1, 1, Block::Stone);
    assert_eq!(press(&mut l, &mut w, &mut a, apple), Some(apple));
    w.set(0, Y + 1, 1, Block::Air);
    assert_eq!(press(&mut l, &mut w, &mut a, apple), Some(Stack::one(322)));
    let first = snapshot(&l, id);
    assert!(first.remaining > 0 && !first.weak);
    assert_eq!(l.recovery.attack(&l.alchemy, id, 3), 6);
    bottle(&mut l, point(0, 0), 16392);
    assert_eq!(press(&mut l, &mut w, &mut other, apple), Some(apple));
    assert_eq!(snapshot(&l, id).remaining, first.remaining);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    ticks(&mut l, &mut w, point(100, 100), 10);
    assert_eq!(snapshot(&l, id).remaining, first.remaining);
    l.tick(&mut w, &[point(5, 0); 2]);
    assert_eq!(snapshot(&l, id).remaining, first.remaining - 1);
    let remaining = first.remaining;
    for _ in 1..remaining {
        let position = mob(&l, id).at;
        l.tick(&mut w, &[position, position]);
    }
    let e = mob(&l, id);
    assert!(e.villager().is_some());
    assert_eq!(l.recovery.attack(&l.alchemy, id, 3), 3);
    assert!(
        l.village_view(e.at, 42, &l.resident_views())
            .grateful
            .contains(&id)
    );
    assert!(
        l.village_view(e.at, 17, &l.resident_views())
            .grateful
            .is_empty()
    );
    assert!(
        l.village_view(e.at, 42, &l.resident_views())
            .dizzy
            .contains(&id)
    );
    let pos = e.at;
    l.time += 200;
    assert!(
        l.village_view(pos, 42, &l.resident_views())
            .dizzy
            .is_empty()
    );
}

#[test]
fn brewed_weakness_projectile_works_in_creative_and_does_not_kill_the_patient() {
    let mut stand = BrewingStand::default();
    stand.fuel.powder = Some(Stack::one(377));
    stand.bottles[0] = Some(Stack::one(373));
    for ingredient in [376, 289] {
        stand.ingredient = Some(Stack::one(ingredient));
        for _ in 0..401 {
            stand.tick();
        }
    }
    let splash = stand.bottles[0].unwrap();
    assert_eq!(splash.meta, 16392);
    let (mut l, mut w) = arena();
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    let id = add(&mut l, Creature::Zombie, 0, 0);
    l.entities[0].form = Form::Infected(Outfit::from_code(8, false));
    assert_eq!(press(&mut l, &mut w, &mut a, splash), Some(splash));
    for _ in 0..12 {
        l.tick(&mut w, &[point(0, 2)]);
        if snapshot(&l, id).weak {
            break;
        }
    }
    assert!(snapshot(&l, id).weak);
    let hand = Stack::one(322);
    assert_eq!(press(&mut l, &mut w, &mut a, hand), Some(hand));
    assert!(snapshot(&l, id).remaining > 0);
    assert_eq!(mob(&l, id).health, 20);
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[point(0, 2)]);
    assert!(l.entities.is_empty());
    assert!(
        l.village_view(point(0, 2), 0, &l.resident_views())
            .patients
            .is_empty()
    );
    assert!(l.defeated.is_empty());
}

#[test]
fn dispenser_hatches_undead_egg_and_follows_with_weakness() {
    let (mut l, mut w) = arena();
    l.rules.spawn_monsters = true;
    l.time = 10;
    // The dispenser shoots toward a solid backstop at head height so a
    // moving patient stays inside the splash radius.
    for (x, z) in [(0, -1), (-1, 0), (1, 0)] {
        for y in Y..=Y + 2 {
            w.set(x, y, z, Block::Stone);
        }
    }
    let p = [0, Y, 1];
    let switch = [0, Y + 1, 1];
    for (pos, b) in [(p, Block::Dispenser), (switch, Block::Lever)] {
        w.set(pos[0], pos[1], pos[2], b);
        l.machines.edit(&mut w, pos, [0., 0., -1.], [0, -1, 0]);
    }
    assert!(l.machines.load_dispenser(&mut w, p, 383, 27, 1));
    l.machines.interact(&mut w, switch, 0);
    ticks(&mut l, &mut w, point(0, 4), 5);
    assert_eq!(l.entities.len(), 1);
    assert!(l.entities[0].zombie_villager().is_some());
    let id = l.entities[0].id;
    l.machines.interact(&mut w, switch, 0);
    ticks(&mut l, &mut w, point(0, 4), 5);
    assert!(l.machines.load_dispenser(&mut w, p, 373, 16392, 1));
    l.machines.interact(&mut w, switch, 0);
    ticks(&mut l, &mut w, point(0, 4), 12);
    assert!(snapshot(&l, id).weak, "{:?} {:?}", l.entities, l.alchemy);
}

#[test]
fn cage_reconfiguration_between_equal_block_ids_survives_reload_and_clears_on_removal() {
    let (mut l, mut w) = arena();
    let mut a = Explorer::default();
    let p = [0, Y, 0];
    assert!(l.change(&mut w, p, Block::ZombieSpawner));
    let aim = Aim {
        feet: point(0, 2),
        hit: Some((p, [0, Y, 1])),
        ..aim(0.)
    };
    for meta in [27, 27, 54, 27] {
        let old = l.configured_egg(p, w.block_state(p)).unwrap();
        l.cages.insert(p, cages::Cage::timed(old, 13));
        let hand = Stack {
            meta,
            ..Stack::one(383)
        };
        a.pack.items.belt[0] = Some(hand);
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        let unchanged = meta == u64::from(old.meta);
        assert_eq!(a.pack.items.belt[0].is_some(), unchanged);
        assert_eq!(l.cages[&p].ticks(), if unchanged { 13 } else { 20 });
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(
            u64::from(l.configured_egg(p, w.block_state(p)).unwrap().meta),
            meta
        );
        assert_eq!(
            l.cage_views(&w, aim.feet)[0].occupant == SpawnSpec::ZombieVillager,
            meta == 27
        );
        assert!(l.cage_views(&w, point(19, 0)).is_empty());
    }
    assert!(l.change(&mut w, p, Block::Air));
    assert!(l.change(&mut w, p, Block::ZombieSpawner));
    assert_eq!(l.configured_egg(p, w.block_state(p)).unwrap().meta, 54);
    l.cages.insert(
        p,
        cages::Cage::Timed {
            occupant: SpawnSpec::ZombieVillager,
            ticks: 13,
        },
    );
    let blast = l.machines.detonate(&mut w, p, 4, l.time);
    l.apply_blast(&mut w, blast);
    assert!(l.cages.is_empty());
}

#[test]
fn egg_on_a_matching_adult_produces_a_child_of_that_origin_only() {
    let (mut l, mut w) = arena();
    let mut a = Explorer::default();
    let egg = |meta| Stack {
        meta,
        ..Stack::one(383)
    };
    let id = add(&mut l, Creature::Zombie, 0, 0);
    let look = Outfit {
        origin: Origin::Swamp,
        profession: Profession::Farmer,
    };
    l.rules.spawn_monsters = true;
    assert_eq!(press(&mut l, &mut w, &mut a, egg(27)), Some(egg(27)));
    l.entities[0].form = Form::Infected(look);
    assert_eq!(press(&mut l, &mut w, &mut a, egg(54)), Some(egg(54)));
    l.rules.difficulty = Difficulty::Peaceful;
    assert_eq!(press(&mut l, &mut w, &mut a, egg(27)), Some(egg(27)));
    assert_eq!(l.entities.len(), 1);
    l.rules.difficulty = Difficulty::Hard;
    assert_eq!(press(&mut l, &mut w, &mut a, egg(27)), None);
    assert_eq!(l.entities.len(), 2);
    assert_eq!(mob(&l, id).zombie_villager(), Some(look));
    let child = &l.entities[1];
    assert!(matches!(child.body, Body::Young(Creature::Zombie)));
    assert_eq!(child.zombie_villager(), Some(Outfit::newcomer(look.origin)));
    assert_eq!(child.health, 20);
    assert_eq!(l.alchemy.physical_hit(child, 10, &mut l.recovery).0, 9);
}

#[test]
fn reinfection_cannot_reset_sold_stock_or_stack_discounts() {
    use rustcraft_voxel::Generator;
    reinfection(Generator::Uplands, 371);
    reinfection(Generator::EmeraldHighlands, 388);
}

fn reinfection(generator: rustcraft_voxel::Generator, currency: u16) {
    let (mut l, mut w) = arena_in(generator);
    l.rules.difficulty = Difficulty::Hard;
    l.set_world_time(2500);
    w.set(1, Y, 0, Block::from_launch_id(42).unwrap());
    w.set(1, Y + 1, 0, Block::from_launch_id(61).unwrap());
    let id = add(&mut l, Creature::Villager, 0, 0);
    l.tick(&mut w, &[point(0, 2)]);
    let stationed = mob(&l, id).villager().unwrap();
    assert_eq!(stationed.profession, Profession::Armorer);
    let price = |count| Stack {
        count,
        ..Stack::one(currency)
    };
    let mut a = Explorer {
        owner: 70,
        ..Default::default()
    };
    for _ in 0..12 {
        assert_eq!(
            press(&mut l, &mut w, &mut a, price(5)),
            Some(Stack::one(306))
        );
    }
    assert!(mob(&l, id).sold_out());
    w.set(1, Y + 1, 0, Block::Air);
    for _ in 0..2 {
        l.entities[0].health = 1;
        l.entities[0].at = point(0, 0);
        l.creature_strike(&w, id, Mob::unowned(Creature::Zombie, point(1, 0), false));
        assert_eq!(mob(&l, id).zombie_villager(), Some(stationed));
        bottle(&mut l, point(0, 0), 16392);
        assert_eq!(press(&mut l, &mut w, &mut a, Stack::one(322)), None);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let mut body = mob(&l, id).collision_body().unwrap();
        body.id = id;
        for _ in 0..snapshot(&l, id).remaining {
            l.time += 1;
            l.tend_patients(&w, &[(0, body)], &[]);
        }
        assert_eq!(mob(&l, id).villager(), Some(stationed));
        assert!(mob(&l, id).sold_out());
        assert_eq!(press(&mut l, &mut w, &mut a, price(5)), Some(price(5)));
    }
    w.set(1, Y + 1, 0, Block::from_launch_id(61).unwrap());
    l.set_world_time(5700);
    l.tick(&mut w, &[point(0, 2)]);
    assert!(!mob(&l, id).sold_out());
    let mut other = Explorer {
        owner: 16,
        ..Default::default()
    };
    assert_eq!(press(&mut l, &mut w, &mut other, price(4)), Some(price(4)));
    assert_eq!(press(&mut l, &mut w, &mut a, price(3)), Some(price(3)));
    assert_eq!(
        press(&mut l, &mut w, &mut a, price(4)),
        Some(Stack::one(306))
    );
    assert_eq!(
        press(&mut l, &mut w, &mut other, price(5)),
        Some(Stack::one(306))
    );
}

mod validation {
    use super::super::validation::reload;
    use super::*;
    use crate::validation::record;
    use serde_json::json;

    #[test]
    fn recovery_discriminates_age_and_job_for_every_origin_and_body_before_and_after_cure() {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Hard;
        let mut a = Explorer {
            owner: 45,
            ..Default::default()
        };
        let source = Mob::unowned(Creature::Zombie, point(1, 0), false);
        let mut cases = 0;
        for &origin in Origin::ALL {
            for (young, profession) in std::iter::once((true, Profession::Unemployed))
                .chain(Profession::ALL.iter().map(|&job| (false, job)))
            {
                let outfit = Outfit { origin, profession };
                let id = add(&mut l, Creature::Villager, 0, 0);
                let e = l.entities.last_mut().unwrap();
                e.health = 1;
                e.form = Form::Villager {
                    outfit,
                    exhausted: false,
                };
                if young {
                    e.body = Body::Young(Creature::Villager);
                }
                l.environment.love.insert(id, l.time + 200);
                l.environment.cooldown.insert(id, l.time + 6000);
                l.creature_strike(&w, id, source);
                l.creature_strike(&w, id, source);
                let e = mob(&l, id);
                assert_eq!(e.zombie_villager(), Some(outfit));
                let patient_egg = l.pick_egg(0).unwrap().meta;
                assert_eq!(patient_egg, 27);
                assert!(!l.environment.love.contains_key(&id));
                assert!(l.environment.cooldown.contains_key(&id));
                let body = e.collision_body().unwrap();
                assert_eq!(
                    (body.height(), body.radius()),
                    if young { (0.98, 0.245) } else { (1.95, 0.3) }
                );
                assert_eq!(e.health, 20);
                assert!(
                    l.creature_target(above(point(0, 2), 0.8), [0., 0., -1.], 3.)
                        .is_some()
                );
                assert_eq!(
                    l.creature_target(above(point(0, 2), 1.9), [0., 0., -1.], 3.)
                        .is_some(),
                    !young
                );
                let infected = e.zombie_villager().unwrap();
                let infected_young = matches!(e.body, Body::Young(_));
                let health = e.health;
                bottle(&mut l, point(0, 0), 16392);
                assert!(snapshot(&l, id).weak);
                assert_eq!(press(&mut l, &mut w, &mut a, Stack::one(322)), None);
                let initial = snapshot(&l, id).remaining;
                assert!((3600..=6000).contains(&initial));
                // Restore an active cure, including the player to credit on recovery.
                l = reload(&l);
                let patient = mob(&l, id);
                assert_eq!(patient.zombie_villager(), Some(infected));
                assert_eq!(matches!(patient.body, Body::Young(_)), infected_young);
                assert_eq!(snapshot(&l, id).remaining, initial);
                let mut resident = body;
                resident.id = id;
                for _ in 0..initial {
                    l.time += 1;
                    l.tend_patients(&w, &[(0, resident)], &[]);
                }
                let e = mob(&l, id);
                assert_eq!(e.villager(), Some(outfit));
                assert_eq!(matches!(e.body, Body::Young(_)), young);
                assert_eq!(l.pick_egg(0).unwrap().meta, 120);
                assert_eq!(e.age, 0);
                assert!(l.defeated.is_empty());
                assert_eq!(l.entities.len(), 1);
                let rescued = l.village_view(point(0, 1), a.owner, &l.resident_views());
                assert_eq!(rescued.grateful, [id]);
                assert_eq!(rescued.dizzy, [id]);
                let recovered = e.villager().unwrap();
                let form = if young { "Child" } else { profession.name() };
                record(
                    "villager_cure",
                    format!("{origin:?}/{form}"),
                    json!({
                        "infected": [infected.origin.name(), infected.profession.name()],
                        "recovered": [recovered.origin.name(), recovered.profession.name()],
                        "young": [infected_young, matches!(e.body, Body::Young(_))],
                        "eggs": [patient_egg, l.pick_egg(0).unwrap().meta],
                        "health": health,
                        "credited": rescued.grateful.contains(&id),
                    }),
                );
                l.entities.clear();
                cases += 1;
            }
        }
        assert_eq!(cases, 112);
    }
}

#[test]
fn a_young_infected_villager_has_its_own_sight_line() {
    let mut l = Life::default();
    l.entity(point(0, 0), Body::Young(Creature::Zombie), 20);
    let sight = |e: &Entity| {
        Mob::snapshot(e, &l.environment, true, l.time)
            .unwrap()
            .eye_height()
    };
    let e = &mut l.entities[0];
    assert_eq!(sight(e), 0.775);
    // Only newcomers can have a valid juvenile infection form.
    e.form = Form::Infected(Outfit::from_code(37, true));
    assert!(e.zombie_villager().is_some());
    assert_eq!(sight(e), 0.67);
    e.body = Body::Creature(Creature::Zombie);
    assert_eq!(sight(e), 1.74);
}
