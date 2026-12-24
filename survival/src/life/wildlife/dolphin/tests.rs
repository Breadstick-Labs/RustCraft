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
