use super::*;

#[test]
fn apiary_food_is_exact() {
    for (id, meta, expected) in [
        (6, 6, true),
        (6, 5, false),
        (18, 7, true),
        (18, 6, false),
        (37, 0, true),
        (38, 0, true),
        (38, 1, false),
        (250, 0, true),
        (250, 4, false),
        (250, 12, true),
        (250, 13, false),
        (192, 0, true),
        (194, 0, true),
        (196, 0, true),
        (296, 0, false),
        (687, 0, false), // Pitcher pod
        (688, 0, false), // Torchflower seeds
        (4199, 0, true),
        (4305, 0, false),
        (4306, 0, true),
        (4369, 0, true),
        (4370, 0, true),
    ] {
        let stack = Stack {
            meta,
            ..Stack::one(id)
        };
        assert_eq!(food(stack), expected, "{id}:{meta}");
        if expected {
            assert!(!food(Stack {
                meta: meta | (1 << 32),
                ..stack
            }));
            assert!(!food(Stack { count: 0, ..stack }));
            assert!(!food(Stack { count: 65, ..stack }));
        }
    }
}

#[test]
fn apiary_hand_feeding_separates_growth_from_harmful_flowers() {
    let mut p = Player::new(21);
    p.feet = NEAR;
    p.yaw = 0.;
    p.pitch = 0.;
    let aim = Aim {
        feet: NEAR,
        direction: p.forward().to_array(),
        slot: 0,
        hit: None,
        can_place: false,
    };
    let mut w = World::new(39);
    for (id, meta) in [
        (4369, 0),
        (4370, 0),
        (4199, 0),
        (250, 9),
        (250, 12),
        (4306, 0),
    ] {
        let item = Stack { id, meta, count: 2 };
        let wither = (id, meta) == (250, 12);
        let nourishing = !wither && id != 4306;
        for body in [Body::Young(Creature::Bee), Body::Creature(Creature::Bee)] {
            let mut l = Life::default();
            l.rules.difficulty = Difficulty::Normal;
            l.entity([NEAR[0], NEAR[1] + 1.5, NEAR[2] - 2.], body, 10);
            let bee = l.entities[0].id;
            let mut a = Explorer::default();
            a.pack.items.belt[0] = Some(item);
            assert!(Observer::new(&a, &p).offers(food));
            assert_eq!(
                l.feeding_target_stack(&mut w, &p, None, item),
                Some(Creature::Bee)
            );
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0], Some(Stack { count: 1, ..item }));
            let young = matches!(body, Body::Young(_));
            assert_eq!(
                l.entities[0].age,
                if young && nourishing { 2400 } else { 0 }
            );
            assert_eq!(l.environment.love.contains_key(&bee), !young && nourishing);
            assert_eq!(l.flowers.fed_bees.get(&bee).copied(), wither.then_some(40));
            assert_eq!(
                l.alchemy.active(bee, Effect::Poison).map(|dose| dose.ticks),
                (id == 4306).then_some(25)
            );
        }
    }
}

#[test]
fn apiary_sting_distinguishes_players_from_creatures() {
    let mut w = World::new(31);
    let mut l = Life::default();
    let feet = [0.5, 114., 0.5];
    l.entity(feet, Body::Creature(Creature::Skeleton), 20);
    l.entity(above(feet, 1.), Body::Creature(Creature::Bee), 10);
    let owner = l.entities[0].id;
    l.alarmed_by_mob(feet, owner);
    assert!(l.valid_attackers());
    let id = l.entities[1].id;
    let mut a = Explorer {
        owner,
        ..Default::default()
    };
    let f = l.apiary.flight.get_mut(&id).unwrap();
    f.touch(
        &mut w,
        &mut l.entities[1],
        &mut a,
        feet,
        Difficulty::Hard,
        &l.alchemy,
    );
    assert_eq!(a.vitals.health, 20);
    assert_eq!(f.attacker(), Some(owner));
    l.recent_hits.credit(owner, l.time, 19, true, false);
    l.sting_attacker(&mut w, id, owner);
    assert_eq!(l.entities[0].health, 18);
    let credit = l.recent_hits.claim(owner, l.time).unwrap();
    assert_eq!(credit.owner(), Some(19));
    assert_eq!(credit.direct(), None);
    assert_eq!(
        l.entities[1].form.bee(),
        form::Bee {
            spent: true,
            ..Default::default()
        }
    );
}

use crate::alchemy::{Dose, Effect};
use crate::progress::Mode;

const HOME: Cell = [-1, 113, 16];
const NEAR: Point = [-3.5, 113., 14.5];

fn bees(l: &Life) -> impl Iterator<Item = &Entity> {
    l.entities.iter().filter(|e| e.bee())
}

fn step(l: &mut Life, w: &mut World) {
    l.time += 1;
    l.tick_homes(w, &[NEAR]);
    l.wildlife_step(w, &[Observer::at(NEAR)]);
    l.alchemy.finish_step(&l.entities, l.time);
}

fn waiting(n: usize) -> (Life, World, Vec<u64>) {
    let mut w = World::new(3905553);
    let mut l = Life::default();
    assert!(l.change(&mut w, HOME, Block::Beehive));
    let mut ids = Vec::new();
    for _ in 0..n {
        l.entity([-0.5, 113.375, 17.5], Body::Young(Creature::Bee), 8);
        let e = l.entities.last_mut().unwrap();
        e.age = 77;
        ids.push(e.id);
        let f = l.apiary.flight.get_mut(&e.id).unwrap();
        f.nectar = true;
        f.home = Some(HOME);
        e.form = Form::Bee(f.appearance());
        l.environment.cooldown.insert(e.id, l.time + 195);
        l.alchemy.sting(
            e.id,
            Dose {
                effect: Effect::Poison,
                ticks: 86,
                amplifier: 0,
                splash: false,
            },
        );
    }
    (l, w, ids)
}

#[test]
fn apiary_capacity_refusal_preserves_every_live_attribute_and_consumes_no_dose() {
    let (mut l, mut w, ids) = waiting(4);
    l.admit_bees(&mut w, ids.iter().map(|&id| (id, HOME)).collect());
    assert_eq!(l.bee_count(HOME), 3);
    assert_eq!(bees(&l).next().unwrap().id, ids[3]);
    let snapshots = serde_json::to_string(&l).unwrap();
    l.admit_bees(&mut w, vec![(ids[3], HOME)]);
    assert_eq!(snapshots, serde_json::to_string(&l).unwrap());
    assert_eq!(l.alchemy.active(ids[3], Effect::Poison).unwrap().ticks, 86);
    assert_eq!(l.environment.cooldown[&ids[3]], 195);
    assert!(l.alchemy.active(ids[0], Effect::Poison).is_none());
}

#[test]
fn apiary_effects_pause_but_young_grow_through_work_and_blocked_exit() {
    for (silk, creative) in [(false, false), (true, false), (false, true)] {
        let (mut l, mut w, ids) = waiting(1);
        l.admit_bees(&mut w, vec![(ids[0], HOME)]);
        assert_eq!(l.bee_count(HOME), 1);
        assert!(l.alchemy.active(ids[0], Effect::Poison).is_none());
        let mut a = Explorer::default();
        if silk || creative {
            if creative {
                a.mode = Mode::Creative;
            }
            assert!(l.remove_home(&mut w, HOME, Block::Beehive, &mut a, silk));
            let item = l
                .entities
                .iter()
                .find_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s)
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(item.hive_bees(), Some(1));
            assert_eq!(l.entities.len(), 1);
            l.entities.clear();
            a.pack.items.belt[0] = Some(item);
            let support = [-1, 113, 17];
            w.set(-1, 113, 17, Block::Stone);
            let mut aim = Aim {
                feet: NEAR,
                slot: 0,
                hit: Some((support, HOME)),
                can_place: false,
                direction: [0., 0., 1.],
            };
            let checkpoint = serde_json::to_string(&l.apiary).unwrap();
            assert_eq!(
                l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(checkpoint, serde_json::to_string(&l.apiary).unwrap());
            aim.can_place = true;
            assert_eq!(
                l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                    .changed,
                Some(HOME)
            );
            assert!(a.pack.items.belt[0].is_none());
            w.set(-1, 113, 17, Block::Air);
        }
        let face = at(&mut w, HOME).hive_face().unwrap();
        let [x, y, z] = std::array::from_fn(|i| HOME[i] + face[i]);
        let text = serde_json::to_string(&l).unwrap();
        let mut l: Life = serde_json::from_str(&text).unwrap();
        assert_eq!(l.bee_count(HOME), 1);
        for tick in 1..2400 {
            l.time = tick;
            l.tick_homes(&mut w, &[NEAR]);
            assert_eq!(l.bee_count(HOME), 1);
        }
        w.set(x, y, z, Block::Stone);
        for tick in 2400..2405 {
            l.time = tick;
            l.tick_homes(&mut w, &[NEAR]);
            assert_eq!(l.bee_count(HOME), 1);
            assert_eq!(at(&mut w, HOME).honey(), Some(0));
        }
        w.set(x, y, z, Block::Air);
        l.time = 2405;
        l.tick_homes(&mut w, &[NEAR]);
        let e = bees(&l).next().unwrap().clone();
        assert_ne!(e.id, ids[0]);
        assert_eq!((e.age, e.health), (77 + 2404, 8));
        assert!(!l.environment.cooldown.contains_key(&e.id));
        assert_eq!(l.alchemy.active(e.id, Effect::Poison).unwrap().ticks, 85);
        assert!(matches!(at(&mut w, HOME).honey(), Some(1 | 2)));
        l.alchemy.finish_step(&l.entities, l.time);
        assert_eq!(l.alchemy.active(e.id, Effect::Poison).unwrap().ticks, 84);
        let i = l.entities.iter().position(|v| v.id == e.id).unwrap();
        let mut dead = l.entities.swap_remove(i);
        dead.health = 0;
        l.finish_creature(&mut w, dead, 0);
        assert!(l.alchemy.active(e.id, Effect::Poison).is_none());
        assert!(!l.apiary.flight.contains_key(&e.id));
        assert!(bees(&l).next().is_none());
    }
}

#[test]
fn apiary_skeleton_arrows_survive_reload_respect_original_targets_and_forget_dead_sources() {
    for case in [
        "hit", "old", "block", "creeper", "player", "killed", "lethal", "cold",
    ] {
        let mut w = World::new(72);
        let mut l = Life::default();
        let at = [0.5, 114., 0.5];
        let start = [0.5, 114.25, -0.125];
        let end = [0.5, 114.25, 0.5];
        let velocity = [0., 0., 1.6];
        l.entity([0.5, 113., -3.], Body::Creature(Creature::Skeleton), 20);
        let shooter = l.entities[0].id;
        l.entity(
            at,
            Body::Creature(Creature::Bee),
            if case == "lethal" { 4 } else { 10 },
        );
        let bee = l.entities[1].id;
        l.entity(NEAR, Body::Young(Creature::Bee), 10);
        if case == "creeper" {
            l.entity(above(end, -0.8), Body::Creature(Creature::Creeper), 20);
        }
        if case == "block" {
            w.set(0, 114, -1, Block::Stone);
        }
        if case == "old" {
            l.entity(
                start,
                Body::Missile {
                    velocity,
                    arrow: true,
                },
                1,
            );
        } else {
            l.resolve_actions(
                &mut w,
                vec![Action::Missile(start, velocity, true, shooter)],
            );
        }
        let mut players = [Observer::at(NEAR)];
        if case == "player" {
            players[0] = Observer::at(above(end, -1.));
        }
        assert!(l.valid_attackers());
        let shot = l.entities.last().unwrap().id;
        let mut l: Life = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        if case == "killed" {
            l.apiary.shooters.insert(shot, bee);
            assert!(!l.valid_attackers());
            l.apiary.shooters.insert(shot, shooter);
            let mut source = l.entities.swap_remove(0);
            source.health = 0;
            l.finish_creature(&mut w, source, 0);
            assert!(l.apiary.shooters.is_empty());
        }
        // The first step crosses z=0. A restored arrow can bring back
        // its own column, but only a streamed destination can receive it.
        let destination = rustcraft_voxel::ChunkPos::at(0, 0);
        let origin = rustcraft_voxel::ChunkPos::at(0, -1);
        if case != "cold" {
            w.column(destination);
        }
        if matches!(case, "hit" | "cold") {
            assert!(w.loaded(origin).is_none());
            assert_eq!(
                l.arrow_flights[&shot].source,
                Some((shooter, Creature::Skeleton))
            );
        }
        l.step_missiles(&mut w, &players);
        assert!(w.loaded(origin).is_some());
        if case == "cold" {
            assert!(w.loaded(destination).is_none());
            assert!(!l.arrow_flights.contains_key(&shot));
            assert!(!l.apiary.shooters.contains_key(&shot));
            assert_eq!(l.entities.last().unwrap().health, 0);
        }
        l.clean_attackers();
        assert!(l.valid_attackers());
        let target = l.entities.iter().find(|e| e.id == bee).unwrap();
        match case {
            "hit" => {
                assert_eq!(target.health, 6);
                assert!(
                    l.apiary
                        .flight
                        .values()
                        .all(|f| f.attacker() == Some(shooter))
                );
                let mut source = l.entities.swap_remove(0);
                source.health = 0;
                l.finish_creature(&mut w, source, 0);
                assert!(l.apiary.flight.values().all(|f| f.attacker().is_none()));
                assert!(bees(&l).all(|e| !e.form.bee().angry));
            }
            "lethal" => {
                assert_eq!(target.health, 0);
                assert!(!l.entities.iter().any(|e| matches!(e.body, Body::Drop(_))));
            }
            _ => assert_eq!(target.health, 10, "{case}"),
        }
        if case == "creeper" {
            assert_eq!(l.entities[3].health, 16);
        }
        if case == "player" {
            assert_eq!(l.entities.last().unwrap().health, 1);
        }
        assert!(l.apiary.flight.values().all(|f| f.attacker().is_none()));
    }
}

#[test]
fn apiary_finds_flowers_works_and_makes_repeated_renewable_comb() {
    let mut w = World::new(48);
    let mut l = Life::default();
    assert!(l.change(&mut w, HOME, Block::Beehive));
    w.get(-1, 113, 15); // Stream the doorway across the chunk boundary.
    w.set(-1, 112, 19, Block::Grass);
    w.set(-1, 113, 19, Block::Flower);
    l.entity([-0.5, 113.54, 19.5], Body::Creature(Creature::Bee), 10);
    let bee = l.entities[0].id;
    for _ in 0..400 {
        step(&mut l, &mut w);
    }
    assert_eq!(l.apiary.flight[&bee].hover, 400);
    assert!(!l.entities[0].form.bee().nectar);
    assert_eq!(
        l.entities[0].form.bee(),
        form::Bee {
            foraging: true,
            ..Default::default()
        }
    );
    step(&mut l, &mut w);
    assert_eq!(
        l.entities[0].form.bee(),
        form::Bee {
            nectar: true,
            ..Default::default()
        }
    );
    for _ in 0..48 {
        step(&mut l, &mut w);
        if l.bee_count(HOME) != 0 {
            break;
        }
    }
    assert_eq!(l.bee_count(HOME), 1);
    assert!(bees(&l).next().is_none());
    for harvest in 0..2 {
        for _ in 0..16000 {
            l.set_world_time(4500);
            step(&mut l, &mut w);
            if at(&mut w, HOME).honey() == Some(5) {
                break;
            }
        }
        assert_eq!(at(&mut w, HOME).honey(), Some(5), "harvest {harvest}");
        let prior: Vec<_> = l.entities.iter().map(|e| e.id).collect();
        assert!(l.shear_home(&mut w, HOME, None));
        assert_eq!(at(&mut w, HOME).honey(), Some(0));
        assert!(!l.shear_home(&mut w, HOME, None));
        let newly_dropped: Vec<_> = l
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if !prior.contains(&e.id) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(
            newly_dropped,
            [Stack {
                count: 3,
                ..Stack::one(603)
            }],
            "harvest {harvest}"
        );
        assert!(bees(&l).all(|e| e.form.bee() == form::Bee::default()));
    }
}

#[test]
fn apiary_pursuit_alone_allows_rest_but_a_landed_sting_wakes_the_sleeper() {
    use crate::life::Aim;
    let mut w = World::new(79);
    let mut l = Life::default();
    l.rules.difficulty = Difficulty::Normal;
    l.set_world_time(15000);
    let mut a = Explorer {
        owner: 9,
        ..Default::default()
    };
    let feet = [0.5, 116., 0.5];
    let bed = [0, 116, -2];
    w.set(0, 115, 0, Block::Stone);
    w.set(0, 115, -2, Block::Stone);
    w.set(0, 116, -2, Block::Bed);
    l.entity(above(feet, 1.), Body::Creature(Creature::Bee), 10);
    assert!(l.safe_to_rest(bed, &a));
    l.bee_alarm(feet, a.owner);
    assert!(l.entities[0].form.bee().angry);
    let id = l.entities[0].id;
    let aim = Aim {
        feet,
        direction: [0., -0.5, -0.866_025_4],
        slot: 0,
        hit: Some((bed, [0, 117, -2])),
        can_place: true,
    };
    l.start_rest(&mut w, &mut a, bed, aim);
    assert!(a.interaction.resting());
    l.finish_sleep_tick(&mut w, std::iter::once(&mut a));
    assert!(a.interaction.resting());
    l.apiary.flight.get_mut(&id).unwrap().touch(
        &mut w,
        &mut l.entities[0],
        &mut a,
        feet,
        Difficulty::Normal,
        &l.alchemy,
    );
    assert_eq!(a.vitals.health, 18);
    l.finish_sleep_tick(&mut w, std::iter::once(&mut a));
    assert!(!a.interaction.resting());
    assert_eq!(a.bed, Some(bed));
}

#[test]
fn apiary_sting_needs_a_landed_hit_and_respects_each_difficulty() {
    for (difficulty, hp, poison) in [
        (Difficulty::Peaceful, 20, 0),
        (Difficulty::Easy, 18, 0),
        (Difficulty::Normal, 18, 200),
        (Difficulty::Hard, 17, 360),
    ] {
        let mut w = World::new(33);
        let mut l = Life::default();
        let mut a = Explorer {
            owner: 9,
            ..Default::default()
        };
        l.rules.difficulty = difficulty;
        l.entity(above(NEAR, 1.), Body::Creature(Creature::Bee), 10);
        let e = &l.entities[0];
        let id = e.id;
        l.bee_alarm(NEAR, a.owner);
        let f = l.apiary.flight.get_mut(&id).unwrap();
        let e = &mut l.entities[0];
        a.weapon = Some(combat::WeaponUse {
            hand: crate::life::Hand::Main,
            item: 267,
            slot: 0,
            since: 0,
        });
        f.touch(&mut w, e, &mut a, NEAR, difficulty, &l.alchemy);
        a.weapon = None;
        a.mode = Mode::Creative;
        f.touch(&mut w, e, &mut a, NEAR, difficulty, &l.alchemy);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(f.spent, 0);
        a.mode = Mode::Survival;
        f.touch(&mut w, e, &mut a, NEAR, difficulty, &l.alchemy);
        assert_eq!(a.vitals.health, hp);
        assert_eq!(
            a.gear
                .effects
                .iter()
                .find(|d| d.effect == Effect::Poison)
                .map_or(0, |d| d.ticks),
            poison
        );
        let spent = difficulty != Difficulty::Peaceful;
        assert_eq!(f.spent, if spent { 1200 } else { 0 });
        if spent {
            l.bee_alarm(NEAR, a.owner);
            assert!(l.apiary.flight[&id].pursuit.is_none());
            let mut fresh = Explorer {
                owner: 9,
                ..Default::default()
            };
            let f = l.apiary.flight.get_mut(&id).unwrap();
            let e = &mut l.entities[0];
            f.touch(&mut w, e, &mut fresh, NEAR, difficulty, &l.alchemy);
            assert_eq!(fresh.vitals.health, 20);
            for _ in 0..1199 {
                f.update(&mut w, e, &mut l.alchemy, difficulty);
            }
            assert_eq!(e.health, 10);
            f.update(&mut w, e, &mut l.alchemy, difficulty);
            assert_eq!(e.health, 0);
        }
    }
}

#[test]
fn apiary_exact_flower_prompt_and_aerial_birth() {
    let mut p = Player::new(21);
    p.feet = NEAR;
    p.yaw = 0.;
    p.pitch = 0.;
    let point = [NEAR[0], NEAR[1] + 1.4, NEAR[2] - 2.];
    let mut l = Life::default();
    let mut w = World::new(39);
    let mut a = Explorer::default();
    l.entity(point, Body::Creature(Creature::Bee), 10);
    let item = Stack {
        meta: 6,
        ..Stack::one(6)
    };
    assert_eq!(
        l.feeding_target_stack(&mut w, &p, None, item),
        Some(Creature::Bee)
    );
    assert_eq!(l.feeding_target(&mut w, &p, None, 6), None);
    assert_eq!(
        l.feeding_target_stack(&mut w, &p, None, Stack { meta: 5, ..item }),
        None
    );
    a.pack.items.belt[0] = Some(item);
    assert!(Observer::new(&a, &p).offers(food));
    assert!(l.pet_use(&mut a, 0, 0, 6));
    assert_eq!(a.pack.items.belt[0], None);
    l.entity(above(point, 1.), Body::Creature(Creature::Bee), 10);
    a.pack.items.belt[0] = Some(Stack::one(37));
    assert!(l.pet_use(&mut a, 0, 1, 37));
    for _ in 0..49 {
        step(&mut l, &mut w);
    }
    assert_eq!(bees(&l).count(), 2);
    step(&mut l, &mut w);
    assert_eq!(bees(&l).count(), 3);
    assert!(matches!(l.entities[2].body, Body::Young(Creature::Bee)));
    assert_eq!(l.entities[2].health, 10);
    assert_eq!(l.environment.cooldown[&l.entities[0].id], l.time + 6000);
    a.pack.items.belt[0] = Some(Stack::one(38));
    assert!(l.pet_use(&mut a, 0, 0, 38));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(38)));
    assert!(l.pet_use(&mut a, 0, 2, 38));
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(l.entities[2].age, 2400);
    let mut ordinary = Life::default();
    ordinary.entity(above(point, -1.0), Body::Creature(Creature::Cow), 10);
    assert_eq!(
        ordinary.feeding_target(&mut w, &p, None, 296),
        Some(Creature::Cow)
    );
    assert_eq!(ordinary.feeding_target_stack(&mut w, &p, None, item), None);
}

#[test]
fn apiary_freezes_night_rain_and_cold_then_releases_once() {
    let (mut l, mut w, ids) = waiting(1);
    l.admit_bees(&mut w, vec![(ids[0], HOME)]);
    l.tick_homes(&mut w, &[]);
    l.tick_homes(&mut w, &[[1000., 114., -500.]]);
    assert_eq!(l.apiary.homes[&HOME].residents[0].remaining, 2402);
    l.apiary.homes.get_mut(&HOME).unwrap().residents[0].remaining = 1;
    l.set_world_time(18000);
    l.tick_homes(&mut w, &[NEAR]);
    assert_eq!(l.apiary.homes[&HOME].residents[0].remaining, 0);
    l.set_world_time(5000);
    l.environment.weather = crate::environment::Weather::Rain;
    l.tick_homes(&mut w, &[NEAR]);
    assert_eq!(l.bee_count(HOME), 1);
    l.environment.weather = crate::environment::Weather::Clear;
    l.tick_homes(&mut w, &[NEAR]);
    assert!(w.loaded_block([-1, 113, 15]).is_none());
    assert_eq!(l.bee_count(HOME), 1);
    w.get(-1, 113, 15);
    l.tick_homes(&mut w, &[NEAR]);
    assert_eq!(l.bee_count(HOME), 0);
    assert_eq!(bees(&l).count(), 1);
}

#[test]
fn apiary_water_and_damage_interrupt_collection_only_after_real_exposure() {
    let mut w = World::new(3);
    let mut l = Life::default();
    let p = [-0.5, 113., 16.5];
    l.entity(p, Body::Creature(Creature::Bee), 10);
    let e = &mut l.entities[0];
    let f = l.apiary.flight.get_mut(&e.id).unwrap();
    f.flower = Some([0, 113, 15]);
    f.hover = 399;
    w.set(-1, 113, 16, Block::Water);
    for _ in 0..29 {
        f.update(&mut w, e, &mut l.alchemy, Difficulty::Peaceful);
    }
    assert_eq!(e.health, 10);
    f.update(&mut w, e, &mut l.alchemy, Difficulty::Peaceful);
    assert_eq!(e.health, 9);
    assert!(f.flower.is_none());
    assert_eq!(f.hover, 0);
    for _ in 0..10 {
        f.update(&mut w, e, &mut l.alchemy, Difficulty::Peaceful);
    }
    assert_eq!(e.health, 8);
    w.set(-1, 113, 16, Block::Air);
    f.update(&mut w, e, &mut l.alchemy, Difficulty::Peaceful);
    assert_eq!(f.wet, 0);
}

#[test]
fn apiary_pollination_needs_nectar_home_and_reach_and_caps_at_ten() {
    let (mut l, mut w, ids) = waiting(1);
    let mut me = l.entities[0].collision_body().unwrap();
    me.id = ids[0];
    me.at = [1.5, 113., 16.5];
    let mut s = Senses {
        trusted: None,
        lead: None,
        me,
        others: &[],
        groups: &[],
        moved_pets: &[],
        players: &[],
        now: 0,
        night: false,
        sunny: true,
        sitting: false,
        ridden: false,
        jockey_chicken: false,
        seats: &crate::life::wildlife::NO_SEATS,
        work: None,
        mate: None,
    };
    while !s.draw(&w).is_multiple_of(20) {
        s.now += 1;
    }
    let f = l.apiary.flight.get_mut(&me.id).unwrap();
    w.set(1, 110, 16, Block::wheat(0));
    f.fertilize(&mut w, &mut l.environment, &s);
    assert_eq!(f.pollinated, 0);
    w.set(1, 111, 16, Block::carrots(0));
    f.home = None;
    f.fertilize(&mut w, &mut l.environment, &s);
    f.home = Some(HOME);
    f.nectar = false;
    f.fertilize(&mut w, &mut l.environment, &s);
    assert_eq!(f.pollinated, 0);
    f.nectar = true;
    for i in 0..7 {
        f.fertilize(&mut w, &mut l.environment, &s);
        assert_eq!(w.get(1, 111, 16), Block::carrots(i + 1));
    }
    w.set(1, 112, 16, Block::wheat(0));
    for _ in 0..9 {
        f.fertilize(&mut w, &mut l.environment, &s);
    }
    assert_eq!(w.get(1, 112, 16), Block::wheat(3));
    assert_eq!(w.get(1, 110, 16), Block::wheat(0));
    assert_eq!(f.pollinated, 10);
}

#[test]
fn apiary_sleeping_bees_forget_removed_monsters_before_save() {
    use crate::travel::Dimension;

    let mut w = World::new(31);
    let mut l = Life::default();
    l.rules.difficulty = Difficulty::Normal;
    l.entity(NEAR, Body::Creature(Creature::Skeleton), 20);
    let shooter = l.entities[0].id;
    l.entity(above(NEAR, 1.), Body::Creature(Creature::Bee), 10);
    l.alarmed_by_mob(NEAR, shooter);
    // The other bee is pursuing a player whose number matches the creature.
    let far = [42.5, 112., 14.5];
    l.entity(far, Body::Creature(Creature::Bee), 10);
    l.bee_alarm(far, shooter);
    let valid = |life: &Life| Life::valid_apiaries([(Dimension::Overworld, life)], []);
    assert!(valid(&l));
    assert!(bees(&l).all(|e| e.form.bee().angry));

    // Neither bee takes a turn. The target remains valid until it despawns.
    l.tick(&mut w, &[]);
    assert!(valid(&l));
    assert!(bees(&l).all(|e| e.form.bee().angry));
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[]);
    assert!(!l.entities.iter().any(|e| e.id == shooter));
    assert!(valid(&l), "sleeping bee still targets a removed monster");
    let restored: Life = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    assert!(valid(&restored));
    let angry: Vec<_> = bees(&restored).map(|e| e.form.bee().angry).collect();
    assert_eq!(angry, [false, true]);
}

#[test]
fn apiary_void_loss_retires_the_attack_without_loot() {
    let mut w = World::new(31);
    let mut l = Life::default();
    l.rules.difficulty = Difficulty::Normal;
    l.entity(NEAR, Body::Creature(Creature::Skeleton), 20);
    l.entity(above(NEAR, 1.), Body::Creature(Creature::Bee), 10);
    l.alarmed_by_mob(NEAR, l.entities[0].id);
    assert!(l.valid_attackers());
    assert!(bees(&l).any(|e| e.form.bee().angry));
    l.entities[0].at[1] = w.min_y() as f32 - 65.;
    l.entities[0].health = 0;
    l.wildlife_step(&mut w, &[]);
    assert!(l.valid_attackers(), "void death left a stale attack");
    assert_eq!(l.entities.len(), 1);
    assert!(l.entities[0].bee());
    assert!(!l.entities[0].form.bee().angry);
}

#[test]
fn small_flower_age_lock_follows_bee_across_home_and_id_change() {
    let (mut l, mut w, ids) = waiting(1);
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack {
        meta: 4,
        ..Stack::one(250)
    });
    assert!(l.golden_dandelion(&mut a, 0, 0));
    l.flowers.fed_bees.insert(ids[0], 40);
    assert!(l.flowers.tick_mob(ids[0], l.time, false, true));
    l.flowers.mobs.expose(ids[0], l.time, 20);
    l.admit_bees(&mut w, vec![(ids[0], HOME)]);
    assert!(!l.flowers.locked(ids[0]));
    assert!(l.flowers.mobs.empty());
    assert!(l.flowers.fed_bees.is_empty());
    for _ in 0..2400 {
        l.time += 1;
        l.tick_homes(&mut w, &[NEAR]);
    }
    assert_eq!(l.apiary.homes[&HOME].residents[0].age, 0);
    let mut l: Life = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    let r = l
        .apiary
        .homes
        .get_mut(&HOME)
        .unwrap()
        .residents
        .pop()
        .unwrap();
    l.release_bee(NEAR, r, Some(HOME));
    assert_ne!(l.entities[0].id, ids[0]);
    assert!(l.flowers.locked(l.entities[0].id));
    assert_eq!(l.flowers.mobs.suspend(l.entities[0].id, l.time), Some(20));
    assert_eq!(l.flowers.fed_bees[&l.entities[0].id], 39);
    assert!(!l.flowers.tick_mob(l.entities[0].id, l.time, false, true));
}

#[test]
fn apiary_loaded_siblings_finish_rest_and_work_once_each() {
    for (nectar, duration) in [(false, 602), (true, 2402)] {
        let (mut l, mut w, ids) = waiting(3);
        w.get(-1, 113, 15);
        l.entities[1].age = 23999;
        l.entities[2].body = Body::Creature(Creature::Bee);
        l.environment.cooldown.insert(ids[2], 6000);
        for e in &mut l.entities {
            let f = l.apiary.flight.get_mut(&e.id).unwrap();
            f.nectar = nectar;
            e.form = Form::Bee(f.appearance());
        }
        l.admit_bees(&mut w, ids.into_iter().map(|id| (id, HOME)).collect());
        assert_eq!(l.bee_count(HOME), 3);
        for t in 1..duration {
            l.time = t;
            l.tick_homes(&mut w, &[NEAR, NEAR]);
            if t == 300 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            assert_eq!(l.bee_count(HOME), 3, "{t} nectar={nectar}");
        }
        assert_eq!(at(&mut w, HOME).honey(), Some(0));
        l.time = duration;
        l.tick_homes(&mut w, &[NEAR, NEAR]);
        assert_eq!(l.bee_count(HOME), 0);
        assert_eq!(bees(&l).count(), 3);
        assert_eq!(
            bees(&l)
                .filter(|e| matches!(e.body, Body::Young(Creature::Bee)))
                .count(),
            1
        );
        assert_eq!(l.environment.cooldown[&l.entities[2].id], 6000);
        assert_eq!(at(&mut w, HOME).honey(), Some(u8::from(nectar)));
    }
}
