use super::*;
use crate::alchemy::Effect;
use Creature::Dolphin;
mod escort;
const HOME: Point = [5.5, 111., 5.5];

fn pool(young: bool) -> (Life, World) {
    let mut w = World::new(64);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 109, z, Block::Stone);
            for y in 110..119 {
                w.set(x, y, z, if y < 114 { Block::Water } else { Block::Air });
            }
        }
    }
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.entity(
        HOME,
        if young {
            Body::Young(Dolphin)
        } else {
            Body::Creature(Dolphin)
        },
        10,
    );
    (l, w)
}

fn step(l: &mut Life, w: &mut World) {
    l.time += 1;
    l.wildlife_step(w, &[Observer::at(HOME)]);
}

#[test]
fn both_forms_grant_grace_only_to_the_selected_swimmer() {
    for young in [false, true] {
        for (d, swims, expected) in [(9., false, false), (10., true, true), (10.01, true, false)] {
            let (mut l, mut w) = pool(young);
            let mut swimmer = Observer::at([HOME[0] + d, HOME[1], HOME[2]]);
            swimmer.position_only = false;
            swimmer.swimming = swims;
            swimmer.owner = 9;
            let mut other = swimmer;
            other.owner = 11;
            l.time = 1;
            l.wildlife_step(&mut w, &[other, swimmer]);
            let mut a = Explorer {
                owner: 9,
                ..Explorer::default()
            };
            let mut b = Explorer {
                owner: 11,
                ..Explorer::default()
            };
            l.tick_actor(&mut w, &mut b, other.feet, true);
            l.tick_actor(&mut w, &mut a, swimmer.feet, true);
            assert_eq!(b.gear.active(Effect::DolphinsGrace), None);
            assert_eq!(a.gear.active(Effect::DolphinsGrace), expected.then_some(0));
            if expected {
                assert_eq!(a.gear.effects[0].ticks, 100)
            }
        }
    }
}

fn checkpoint(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

fn pod(l: &mut Life) -> &mut Pod {
    let id = l.entities[0].id;
    l.brains.get_mut(&id).unwrap().dolphin.as_mut().unwrap()
}

#[test]
fn two_players_swimming_close_select_the_nearer_and_a_stopped_player_loses_refresh() {
    let (mut l, mut w) = pool(false);
    let mut a = Explorer {
        owner: 7,
        ..Explorer::default()
    };
    let mut b = Explorer {
        owner: 12,
        ..Explorer::default()
    };
    let mut near = Player::new(64);
    near.relocate([6.5, 111., 6.5]);
    let mut far = Player::new(64);
    far.relocate([10.5, 111., 6.5]);
    for _ in 0..3 {
        a.move_player(&mut w, &mut near, [0., 1.], false, false, true)
            .apply(&mut a);
        b.move_player(&mut w, &mut far, [0., 1.], false, false, true)
            .apply(&mut b);
    }
    l.tick_players(&mut w, [(&b, &far), (&a, &near)]);
    l.tick_avatar(&mut w, &mut b, &mut far, true);
    l.tick_avatar(&mut w, &mut a, &mut near, true);
    assert_eq!(b.gear.active(Effect::DolphinsGrace), None);
    assert_eq!(a.gear.active(Effect::DolphinsGrace), Some(0));
    assert_eq!(a.gear.effects[0].ticks, 100);
    let mut a: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    assert!(!a.sprint_swim);
    assert_eq!(a.gear.active(Effect::DolphinsGrace), Some(0));
    for t in 1..=100 {
        l.tick_players(&mut w, [(&a, &near)]);
        l.tick_avatar(&mut w, &mut a, &mut near, false);
        assert_eq!(a.gear.active(Effect::DolphinsGrace).is_some(), t < 100);
    }
}

#[test]
fn accelerated_strokes_only_change_horizontal_travel_while_swimming() {
    let (_, mut w) = pool(false);
    for (y, fly) in [(111., false), (115., false), (111., true)] {
        let mut a = Explorer::default();
        if fly {
            a.mode = crate::progress::Mode::Creative;
            a.flying = true;
        }
        let mut b = a.clone();
        b.apply(crate::alchemy::Dose {
            effect: Effect::DolphinsGrace,
            amplifier: 0,
            ticks: 100,
            splash: false,
        });
        let stroke = |w: &mut World, a: &Explorer| {
            let mut p = Player::new(64);
            p.relocate([5.5, y, 13.5]);
            p.yaw = 0.;
            for _ in 0..if y == 111. && !fly { 60 } else { 3 } {
                a.move_player(w, &mut p, [0., 1.], false, false, true);
            }
            p.feet
        };
        let x = stroke(&mut w, &a);
        let z = stroke(&mut w, &b);
        assert_eq!(x[1], z[1]);
        if y == 111. && !fly {
            assert!((13.5 - x[2] - 3.64).abs() < 0.001, "{x:?}");
            assert!((13.5 - z[2] - 9.8).abs() < 0.001, "{z:?}");
        } else {
            assert_eq!(x, z);
        }
    }
}

#[test]
fn low_air_seeks_an_opening_and_locked_swimmers_drown_only_after_4820_ticks() {
    for young in [false, true] {
        let (mut l, mut w) = pool(young);
        step(&mut l, &mut w);
        pod(&mut l).submerged = AIR - 139;
        let mut first = 0;
        for t in 1..=50 {
            step(&mut l, &mut w);
            if pod(&mut l).submerged == 0 {
                first = t;
                break;
            }
        }
        assert!(first > 0 && first < 40, "{young} {first}");
        assert_eq!(l.entities[0].health, 10);
        for x in 0..16 {
            for z in 0..16 {
                w.set(x, 114, z, Block::Stone);
            }
        }
        l.entities[0].at = HOME;
        pod(&mut l).submerged = AIR - 1;
        let mut l = checkpoint(&l);
        for t in 1..=41 {
            step(&mut l, &mut w);
            assert_eq!(
                l.entities[0].health,
                if t < 21 {
                    10
                } else if t < 41 {
                    8
                } else {
                    6
                }
            );
        }
        l.entities[0].at = above(HOME, 0.2);
        w.set(5, 111, 5, Block::BubbleColumn);
        step(&mut l, &mut w);
        assert_eq!(pod(&mut l).submerged, 0);
    }
}

#[test]
fn dry_damage_is_spaced_and_rain_or_a_shallow_pool_resets_it() {
    let (mut l, mut w) = pool(false);
    l.entities[0].at = [5.5, 115., 5.5];
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 114, z, Block::Stone);
        }
    }
    step(&mut l, &mut w);
    pod(&mut l).dry = MOISTURE - 3;
    let mut l = checkpoint(&l);
    for t in 1..=13 {
        step(&mut l, &mut w);
        assert_eq!(
            l.entities[0].health,
            if t < 3 {
                10
            } else if t < 13 {
                9
            } else {
                8
            },
            "{t}"
        );
    }
    l.entities[0].at = [5.5, 115., 5.5];
    w.set(5, 115, 5, Block::Water);
    step(&mut l, &mut w);
    assert_eq!(pod(&mut l).dry, 0);
    let top = (0..100)
        .find(|n| !wet(&w, [5.5, 115. + *n as f32 / 100., 5.5], 0.01, 0.02))
        .unwrap();
    assert!(top < 99 && top > 0);
    assert!(!wet(&w, [5.5, 115.99, 5.5], 0.4, 0.5));
}

#[test]
fn leaps_require_open_water_with_room_for_the_arc() {
    for young in [false, true] {
        let (mut l, mut w) = pool(young);
        l.entities[0].at = [5.5, 113.45, 5.5];
        let me = Mob::snapshot(&l.entities[0], &l.environment, false, 0).unwrap();
        let goal = [11.5, 113.45, 5.5];
        let motion = breach(&w, me, goal).unwrap();
        w.set(7, 115, 5, Block::Stone);
        assert_eq!(breach(&w, me, goal), None);
        w.set(7, 115, 5, Block::Air);
        w.set(10, 113, 5, Block::Air);
        assert_eq!(breach(&w, me, goal), None);
        w.set(10, 113, 5, Block::Water);
        let mut st = Pod {
            jumping: true,
            motion,
            ..Pod::default()
        };
        let mut high = 0f32;
        for _ in 0..20 {
            let me = Mob::snapshot(&l.entities[0], &l.environment, false, 0).unwrap();
            st.move_body(
                &w,
                &mut l.entities[0],
                me,
                Plan::go(Goal::Roam, goal, 0.16),
                wet(&w, me.at, me.radius(), me.height()),
                1.,
            );
            high = high.max(l.entities[0].at[1]);
        }
        assert!(
            high > 115.5 && !st.jumping && l.entities[0].at[1] < 114.,
            "{young} {high} {:?}",
            l.entities[0].at
        );
    }
}

#[test]
fn shelter_blocks_rain_and_a_driver_receives_no_swimming_bonus() {
    let (mut l, mut w) = pool(false);
    let mut o = Observer::at([7.5, 114., 5.5]);
    o.piloting = true;
    l.time = 1;
    l.wildlife_step(&mut w, &[o]);
    assert_eq!(l.brains[&l.entities[0].id].plan.goal, Goal::Follow);
    assert!(l.swimmers_in_tow.is_empty());
    o.piloting = false;
    l.time = 2;
    l.wildlife_step(&mut w, &[o]);
    assert_ne!(l.brains[&l.entities[0].id].plan.goal, Goal::Follow);
    let mut a = Explorer {
        mount: Some(Ride::Craft(1)),
        sprint_swim: true,
        ..Explorer::default()
    };
    a.apply(crate::alchemy::Dose {
        effect: Effect::DolphinsGrace,
        amplifier: 0,
        ticks: 70,
        splash: false,
    });
    let mut p = Player::new(64);
    p.relocate(HOME);
    a.move_player(&mut w, &mut p, [0., 1.], false, false, true)
        .apply(&mut a);
    assert_eq!(p.feet, HOME);
    assert!(!Observer::new(&a, &p).swimming);

    l.entities[0].at = [5.5, 115., 5.5];
    l.environment.weather = crate::environment::Weather::Rain;
    w.set(5, 116, 5, Block::Stone);
    pod(&mut l).dry = 100;
    step(&mut l, &mut w);
    assert_eq!(pod(&mut l).dry, 101);
    w.set(5, 116, 5, Block::Air);
    step(&mut l, &mut w);
    assert_eq!(pod(&mut l).dry, 0);
}

fn hand(l: &mut Life, id: u16, creative: bool) -> Option<Stack> {
    let mut a = Explorer::default();
    if creative {
        a.mode = crate::progress::Mode::Creative;
    }
    a.pack.items.belt[0] = Some(Stack::one(id));
    let _ = l.pet_use(&mut a, 0, 0, id);
    a.pack.items.belt[0]
}

#[test]
fn six_fish_feed_adults_or_speed_growth_without_love_or_healing() {
    for young in [false, true] {
        for id in [349, 350, 515, 516, 517, 518, 519, 296] {
            let (mut l, _) = pool(young);
            l.entities[0].health = 6;
            let edible = matches!(id, 349 | 350 | 515..=518);
            assert_eq!(Dolphin.accepts_food(id), edible);
            assert_eq!(hand(&mut l, id, false).is_none(), edible);
            assert_eq!(l.entities[0].health, 6);
            assert!(l.environment.love.is_empty());
            assert_eq!(l.entities[0].age, if young && edible { 2400 } else { 0 });
            assert_eq!(l.affection.contains_key(&l.entities[0].id), edible);
            if edible && !young {
                assert!(pod(&mut checkpoint(&l)).fed);
            }
            assert_eq!(hand(&mut l, id, true), Some(Stack::one(id)));
        }
    }
    let (mut l, mut w) = pool(true);
    l.entities[0].age = 23999;
    step(&mut l, &mut w);
    assert!(matches!(l.entities[0].body, Body::Creature(Dolphin)));
}

#[test]
fn only_adult_cod_is_dropped_and_heat_changes_item_not_count() {
    let mut max = 0;
    for age in [false, true] {
        let (l, _) = pool(age);
        for t in 0..128 {
            for loot in [0, 3] {
                let mut count = None;
                for fire in [false, true] {
                    let mut l = Life {
                        time: t,
                        entities: l.entities.clone(),
                        ..Life::default()
                    };
                    let e = l.entities.pop().unwrap();
                    if fire {
                        l.burning.insert(e.id, t + 1);
                    }
                    l.creature_loot(&e, loot);
                    let n = if let Some(e) = l.entities.first() {
                        let Body::Drop(s) = e.body else { panic!() };
                        assert_eq!(s.id, if fire { 350 } else { 349 });
                        s.count
                    } else {
                        0
                    };
                    assert!(n <= if age { 0 } else { 1 + loot });
                    if let Some(old) = count {
                        assert_eq!(old, n);
                    }
                    count = Some(n);
                    max = max.max(n);
                }
            }
        }
    }
    assert_eq!(max, 4);
}

#[test]
fn a_warm_ocean_pod_always_has_an_adult_and_may_include_a_calf() {
    let mut w = World::with_generator(64, rustcraft_voxel::Generator::Watersheds);
    let p = [894, 57, -3649];
    assert_eq!(
        w.habitat(p[0], p[1], p[2]),
        rustcraft_voxel::climate::Habitat::WarmOcean
    );
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    assert!(!life.try_group(&mut w, p, Dolphin, 0));
    let mut calves = 0;
    let mut pairs = 0;
    let mut singles = 0;
    let mut calf_draw = None;
    for draw in 0..192 {
        let mut l = Life::default();
        if l.try_group(&mut w, p, Dolphin, draw * 97) {
            assert!(matches!(l.entities[0].body, Body::Creature(Dolphin)));
            assert!(l.entities.len() <= 2);
            if l.entities.len() == 2 {
                pairs += 1;
                if matches!(l.entities[1].body, Body::Young(Dolphin)) {
                    calves += 1;
                    assert!(l.wild_since.contains_key(&l.entities[1].id));
                    if calf_draw.is_none() {
                        calf_draw = Some(draw * 97);
                        let pos = l.entities[1].at;
                        let mut occupied = Life::default();
                        occupied.entity(
                            [pos[0], pos[1] + 0.5, pos[2]],
                            Body::Creature(Dolphin),
                            10,
                        );
                        assert!(occupied.spawn_room(&mut w, Mob::unowned(Dolphin, pos, true)));
                        assert!(!occupied.spawn_room(&mut w, Mob::unowned(Dolphin, pos, false)));
                        assert!(occupied.try_group(&mut w, p, Dolphin, draw * 97));
                        assert!(occupied.entities.iter().all(|e| e.at != pos));
                        let saved: Life =
                            serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                        for eye in [saved.entities[0].at, saved.entities[1].at] {
                            let visible = saved.visible(eye);
                            let calf = visible.iter().find(|e| e.id == l.entities[1].id).unwrap();
                            assert_eq!(calf.at, l.entities[1].at);
                            assert!(matches!(calf.body, Body::Young(Dolphin)));
                            let body = calf.collision_body().unwrap();
                            assert!((body.radius() * 2. - 0.585).abs() < 1e-5);
                            assert!((body.height() - 0.39).abs() < 1e-5);
                        }
                    }
                }
            } else {
                singles += 1;
            }
        }
    }
    assert!(singles > 0);
    assert!(calves > 0 && calves < pairs, "{calves}/{pairs}");
    w.set(p[0], p[1], p[2], Block::Stone);
    let mut blocked = Life::default();
    assert!(!blocked.try_group(&mut w, p, Dolphin, calf_draw.unwrap()));
    assert!(blocked.entities.is_empty());
    assert!(!Life::default().try_group(&mut w, [938, 55, 6324], Dolphin, 1));
    for y in 48..=65 {
        w.set(894, y, -3649, Block::Water);
    }
    for y in [49, 50, 63, 64] {
        assert_eq!(
            Life::water_column(&mut w, [894, y, -3649], Dolphin),
            (50..=63).contains(&y)
        );
    }
    w.set(894, 64, -3649, Block::Air);
    assert!(!Life::water_column(&mut w, [894, 63, -3649], Dolphin));
}

#[test]
fn deliberate_use_and_only_deliberate_use_dispatches_a_guide() {
    let (mut l, mut w) = pool(false);
    let mut a = Explorer::default();
    let mut p = Player::new(64);
    p.relocate([5.5, 111., 7.5]);
    p.yaw = 0.;
    p.pitch = -0.58;
    a.pack.items.belt[p.slot] = Some(Stack::one(349));
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: p.slot,
        hit: None,
        can_place: false,
    };
    l.act_from(&mut w, &mut a, aim, false, None, Some(&p));
    assert!(a.pack.items.belt[p.slot].is_some());
    l.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
    assert!(a.pack.items.belt[p.slot].is_none());
    assert!(pod(&mut l).fed);
}

#[test]
fn feeding_tracks_the_saved_site_only_through_loaded_water() {
    use rustcraft_voxel::{
        ChunkPos,
        Generator::{Watersheds, WatershedsWilderness},
    };
    for g in [Watersheds, WatershedsWilderness] {
        let mut w = World::with_generator(3905553, g);
        let (x, z) = (-3832, -3816);
        for dx in [-18, 0] {
            w.column(ChunkPos::at(x + dx, z));
        }
        let start = [x as f32 - 13.5, 57., z as f32 + 0.5];
        let mut l = Life::default();
        l.entity(start, Body::Creature(Dolphin), 10);
        assert!(hand(&mut l, 349, false).is_none());
        let observer = Observer::at(start);
        let loaded = w.loaded_count();
        let mut arrival = None;
        for t in 1..=80 {
            l.time = t;
            l.wildlife_step(&mut w, &[observer]);
            if t == 1 {
                assert_eq!(l.entities[0].form.dolphin().guiding, g == Watersheds);
                assert_eq!(pod(&mut l).goal, (g == Watersheds).then_some([x, z]));
                l = checkpoint(&l);
            }
            if g == WatershedsWilderness {
                assert!(!l.entities[0].form.dolphin().guiding);
            } else if !l.entities[0].form.dolphin().guiding && arrival.is_none() {
                let [px, _, pz] = l.entities[0].at;
                assert!((px - (x as f32 + 0.5)).hypot(pz - (z as f32 + 0.5)) < 4.5);
                arrival = Some(t);
            }
        }
        assert_eq!(pod(&mut l).goal, None);
        if g == Watersheds {
            assert!(
                arrival.is_some_and(|t| (30..=55).contains(&t)),
                "{arrival:?}"
            );
        }
        assert_eq!(w.loaded_count(), loaded);
    }
}

fn attacker() -> (Explorer, Player) {
    let mut p = Player::new(64);
    p.relocate([5.5, 111., 6.5]);
    (
        Explorer {
            owner: 7,
            ..Explorer::default()
        },
        p,
    )
}

#[test]
fn an_adult_defends_against_only_the_attacker_on_a_twenty_tick_cooldown() {
    for (difficulty, hit) in [
        (Difficulty::Peaceful, 0),
        (Difficulty::Easy, 2),
        (Difficulty::Normal, 3),
        (Difficulty::Hard, 4),
    ] {
        for young in [false, true] {
            let (mut l, mut w) = pool(young);
            l.rules.difficulty = difficulty;
            let (mut a, p) = attacker();
            a.vitals.food = 12;
            let mut bystander = Explorer {
                owner: 9,
                ..Explorer::default()
            };
            let id = l.entities[0].id;
            l.alarm(id, a.owner, p.feet);
            let hit = if young { 0 } else { hit };
            for t in 1..=21 {
                l.tick_players(&mut w, [(&bystander, &p), (&a, &p)]);
                l.tick_avatar(&mut w, &mut bystander, &mut p.clone(), true);
                l.tick_avatar(&mut w, &mut a, &mut p.clone(), true);
                assert_eq!(bystander.vitals.health, 20);
                assert_eq!(
                    a.vitals.health,
                    20 - hit * if t > 20 { 2 } else { 1 },
                    "{difficulty:?} young={young} t={t}"
                );
                if t == 1 {
                    l = checkpoint(&l);
                    let strike = l.brains[&id]
                        .signal(l.time)
                        .is_some_and(|(s, _)| s == MobSignal::Strike(0));
                    assert_eq!(strike, hit > 0);
                }
            }
        }
    }
}

#[test]
fn only_a_surviving_adult_alerts_nearby_adults_and_logout_ends_the_chase() {
    for (young, hp, joins) in [(false, 10, true), (false, 1, false), (true, 10, false)] {
        let (mut l, mut w) = pool(young);
        l.rules.difficulty = Difficulty::Normal;
        l.entities[0].health = hp;
        for (x, body) in [
            (8., Body::Creature(Dolphin)),
            (9., Body::Young(Dolphin)),
            (23., Body::Creature(Dolphin)),
        ] {
            l.entity([x, 111., 5.5], body, 10);
        }
        let [near, calf, far] = [1, 2, 3].map(|i| l.entities[i].id);
        let (mut a, p) = attacker();
        assert!(l.attack(
            &mut w,
            Aim {
                feet: p.feet,
                direction: [0., 0., -1.],
                slot: 0,
                hit: None,
                can_place: false
            },
            0,
            &mut a,
            0
        ));
        let alarmed = |l: &Life, id: u64| {
            l.brains
                .get(&id)
                .and_then(|b| b.dolphin.as_ref())
                .and_then(|s| s.target)
        };
        assert_eq!(alarmed(&l, near), joins.then_some(Focus::Player(7)));
        assert_eq!(alarmed(&l, calf), None);
        assert_eq!(alarmed(&l, far), None);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(alarmed(&l, near), joins.then_some(Focus::Player(7)));
        l = checkpoint(&l);
        let peer = Explorer {
            owner: 8,
            ..Explorer::default()
        };
        l.tick_players(&mut w, [(&peer, &p)]);
        assert_eq!(alarmed(&l, near), None);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(alarmed(&l, near), None);
    }
}

#[test]
fn a_hit_but_not_a_missed_arrow_alerts_the_pod_against_a_foe() {
    for hit in [true, false] {
        let (mut l, mut w) = pool(false);
        l.rules.difficulty = Difficulty::Normal;
        l.entity([7.5, 111., 5.5], Body::Creature(Dolphin), 10);
        l.entity([2.5, 111., 5.5], Body::Creature(Creature::Skeleton), 20);
        let attacker = l.entities[2].id;
        l.entity(
            [4.5, 111.2, if hit { 5.5 } else { 6.5 }],
            Body::Missile {
                velocity: [1.4, 0., 0.],
                arrow: true,
            },
            1,
        );
        let arrow = l.entities.last().unwrap().id;
        l.arrow_flights.insert(
            arrow,
            arrows::flight::Flight {
                source: Some((attacker, Creature::Skeleton)),
                ..Default::default()
            },
        );
        step(&mut l, &mut w);
        assert_eq!(l.entities[0].health < 10, hit);
        for e in &l.entities[..2] {
            assert_eq!(
                l.brains[&e.id].plan.focus,
                hit.then_some(Focus::Creature(attacker))
            );
        }
        l = checkpoint(&l);
        l.entities.retain(|e| e.id != attacker);
        step(&mut l, &mut w);
        assert!(pod(&mut l).target.is_none());
    }
}

#[test]
fn a_melee_foe_can_be_bitten_but_a_barrier_blocks_contact() {
    for wall in [true, false] {
        let (mut l, mut w) = pool(false);
        l.rules.difficulty = Difficulty::Normal;
        l.entities[0].at[0] = 5.05;
        l.entity([6.5, 111., 5.5], Body::Creature(Creature::Zombie), 20);
        if wall {
            w.set(6, 111, 5, Block::Stone);
        }
        let attacker = Mob::snapshot(&l.entities[1], &l.environment, false, 0).unwrap();
        l.creature_strike(&w, l.entities[0].id, attacker);
        assert_eq!(pod(&mut l).target, Some(Focus::Creature(attacker.id)));
        step(&mut l, &mut w);
        assert_eq!(l.entities[1].health, if wall { 20 } else { 18 });
    }
}

const WOOL: Stack = Stack {
    id: 35,
    count: 12,
    meta: 6,
};

#[test]
fn two_dolphins_play_with_one_tinted_stack_without_stealing_a_private_toss() {
    for young in [true, false] {
        let (mut l, mut w) = pool(young);
        l.entity(HOME, Body::Creature(Dolphin), 10);
        l.drop_stack([5.8, 111.15, 5.5], WOOL);
        let id = l.entities[2].id;
        l.entities[2].age = 38;
        l.pickups.toss(id, [1., 0., 0.], 21);
        step(&mut l, &mut w);
        assert!(l.entities[..2].iter().all(|e| !e.form.dolphin().playing));
        assert!(!l.pickups.available(&l.entities[2]));
        l = checkpoint(&l);
        step(&mut l, &mut w);
        assert_eq!(
            l.entities[..2]
                .iter()
                .filter(|e| e.form.dolphin().playing)
                .count(),
            1
        );
        let start = l.entities[2].at;
        let mut player = Explorer::default();
        for tick in 0..40 {
            if tick == 5 || tick == 26 {
                l = checkpoint(&l);
            }
            let e = &l.entities[2];
            assert_eq!((e.id, e.age), (id, 40 + tick));
            assert!(matches!(e.body, Body::Drop(WOOL)));
            assert!(!l.pickups.available(e));
            l.collect_drops(&mut player, e.at);
            assert_eq!(l.entities.len(), 3);
            if tick < 8 {
                assert!(l.entities[..2].iter().any(|e| e.form.dolphin().playing));
                step(&mut l, &mut w);
            } else {
                assert!(l.entities[..2].iter().all(|e| !e.form.dolphin().playing));
                l.time += 1;
                l.wildlife_step(&mut w, &[]);
            }
        }
        assert!(l.entities[2].at[1] > start[1]);
        assert!(l.pickups.available(&l.entities[2]));
        l.collect_drops(&mut player, l.entities[2].at);
        assert_eq!(l.entities.len(), 2);
        assert_eq!(player.pack.items.belt[0], Some(WOOL));
        l.collect_drops(&mut player, start);
        assert_eq!(player.pack.items.belt[0], Some(WOOL));
    }
}

#[test]
fn crossing_a_wet_column_seam_does_not_reset_age_merge_or_lose_an_item() {
    let (mut l, mut w) = pool(false);
    l.entities[0].at[0] = 15.1;
    l.drop_stack([16.05, 111.2, 5.5], WOOL);
    l.entities[1].age = 100;
    let id = l.entities[1].id;
    let me = Mob::snapshot(&l.entities[0], &l.environment, false, 0).unwrap();
    let before = w.loaded_count();
    assert_eq!(l.playmate(&w, me), None);
    assert_eq!(w.loaded_count(), before);
    for y in 110..114 {
        w.set(16, y, 5, Block::Water);
    }
    assert_eq!(l.playmate(&w, me), Some(1));
    w.set(16, 111, 5, Block::Stone);
    assert_eq!(l.playmate(&w, me), None);
    w.set(16, 111, 5, Block::Water);
    for age in [100, 140, 180] {
        l.entities[1].age = age;
        assert_eq!(l.playmate(&w, me), Some(1));
        assert!(l.pickups.play(&l.entities[1], [0., 0.3, 0.]));
        assert!(!l.pickups.play(&l.entities[1], [0., 0.3, 0.]));
        assert_eq!(l.playmate(&w, me), None);
        l = checkpoint(&l);
        assert_eq!((l.entities[1].id, l.entities[1].age), (id, age));
        assert!(matches!(l.entities[1].body, Body::Drop(WOOL)));
    }
    l.drop_stack(l.entities[1].at, WOOL);
    l.entities[2].age = 55;
    l.pickups.group(&mut l.entities, &[1, 2]);
    assert!(
        l.entities[1..]
            .iter()
            .all(|e| e.health == 1 && matches!(e.body, Body::Drop(WOOL)))
    );
    l.entities[1].age = 5999;
    step(&mut l, &mut w);
    assert!(!l.entities.iter().any(|e| e.id == id));
}

#[test]
fn only_visible_wet_reachable_drops_are_pursued() {
    let (mut l, mut w) = pool(true);
    l.drop_stack([7.5, 111., 5.5], WOOL);
    l.drop_stack([5.5, 116., 5.5], WOOL);
    l.drop_stack([14.5, 111., 5.5], WOOL);
    for item in &mut l.entities[1..] {
        item.age = 14;
    }
    let me = Mob::snapshot(&l.entities[0], &l.environment, false, 0).unwrap();
    w.set(6, 111, 5, Block::Stone);
    assert_eq!(l.playmate(&w, me), None);
    w.set(6, 111, 5, Block::Water);
    assert_eq!(l.playmate(&w, me), Some(1));
    step(&mut l, &mut w);
    assert_eq!(l.brains[&me.id].plan.goal, Goal::Forage);
    assert!(!l.entities[0].form.dolphin().playing);
    for _ in 0..20 {
        step(&mut l, &mut w);
        if l.entities[0].form.dolphin().playing {
            return;
        }
    }
    panic!("calf never reached its toy")
}

#[test]
fn breach_tracks_the_whole_dry_arc_until_the_first_splash_after_load() {
    for young in [false, true] {
        let (mut l, mut w) = pool(young);
        l.entities[0].at = [5.5, 113.45, 5.5];
        let me = Mob::snapshot(&l.entities[0], &l.environment, false, 0).unwrap();
        let mut b = Brain::new(me, 0);
        b.plan = Plan::go(Goal::Roam, [11.5, 113.45, 5.5], 0.16).until(200);
        l.brains.insert(me.id, b);
        let mut dry = 0;
        #[cfg(feature = "studio")]
        let mut replay = l.entities[0].as_view();
        let mut landed = false;
        for t in 1..=40 {
            step(&mut l, &mut w);
            let swim = l.entities[0].form.dolphin();
            #[cfg(feature = "studio")]
            if dry > 0 || !swim.wet {
                let h = replay.stage_breach(dry + 1);
                assert!((l.entities[0].at[1] - 113.45 - h).abs() < 0.001);
                assert_eq!(
                    replay.form.dolphin(),
                    form::Dolphin {
                        wet: swim.wet,
                        breaching: swim.breaching,
                        ..Default::default()
                    }
                );
            }
            if swim.wet {
                if dry != 0 {
                    assert!(!swim.breaching);
                    landed = true;
                    println!("young={young}, dry={dry} splash={t}");
                    break;
                }
            } else {
                dry += 1;
                assert!(swim.breaching);
                if dry == 5 {
                    l = checkpoint(&l);
                }
            }
        }
        assert!(landed && dry > 5, "young={young} dry={dry}");
    }
}

#[test]
fn avoiding_guardians_requires_nearby_visible_danger() {
    for kind in [Creature::Guardian, Creature::ElderGuardian] {
        for (distance, wall, flees) in [(7.9, false, true), (8.1, false, false), (4., true, false)]
        {
            let (mut l, mut w) = pool(true);
            let id = l.entities[0].id;
            l.entity([5.5 + distance, 111., 5.5], Body::Creature(kind), 30);
            if wall {
                for y in 110..114 {
                    w.set(7, y, 5, Block::Stone);
                }
            }
            step(&mut l, &mut w);
            assert_eq!(
                l.brains[&id].plan.goal == Goal::Flee,
                flees,
                "{kind:?} d={distance}"
            );
        }
    }
}

#[test]
fn meal_pulse_only_follows_successful_feeding() {
    for young in [true, false] {
        for id in [296, 349] {
            let (mut l, mut w) = pool(young);
            let _ = hand(&mut l, id, false);
            for t in 1..=9 {
                step(&mut l, &mut w);
                assert_eq!(l.entities[0].form.dolphin().fed, id == 349 && t <= 8);
            }
        }
    }
}
