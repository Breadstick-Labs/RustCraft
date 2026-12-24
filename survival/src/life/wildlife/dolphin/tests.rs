use super::*;
use crate::alchemy::Effect;
use Creature::Dolphin;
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
    o.rowing = true;
    l.time = 1;
    l.wildlife_step(&mut w, &[o]);
    assert_eq!(l.brains[&l.entities[0].id].plan.goal, Goal::Follow);
    assert!(l.swimmers_in_tow.is_empty());
    o.rowing = false;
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
                }
            }
        }
    }
    assert!(calves > 0 && calves < pairs, "{calves}/{pairs}");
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
                assert_eq!(l.entities[0].fleece & GUIDE != 0, g == Watersheds);
                assert_eq!(pod(&mut l).goal, (g == Watersheds).then_some([x, z]));
                l = checkpoint(&l);
            }
            if g == WatershedsWilderness {
                assert_eq!(l.entities[0].fleece & GUIDE, 0);
            } else if l.entities[0].fleece & GUIDE == 0 && arrival.is_none() {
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
