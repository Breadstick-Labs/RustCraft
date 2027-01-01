use super::*;
use Creature::Bat;

const HOME: Point = [6.5, 110., 6.5];
const FAR: Point = [14.5, 110., 6.5];
const ROOF: Cell = [6, 111, 6];

#[test]
fn a_lantern_moth_follows_light_without_hanging_and_resumes_mid_flight() {
    let (_, mut w) = room(Block::Stone);
    let mut l = Life::default();
    l.spawn_creature(HOME, Creature::LanternMoth);
    let me = Mob::unowned(Creature::LanternMoth, HOME, false);
    assert!(lamp(&w, me, 0).is_none());
    w.set(8, 111, 6, Block::Glowstone);
    assert_eq!(lamp(&w, me, 0), Some([9.35, 112.1, 6.5]));
    let players = [Observer::at(FAR)];
    for _ in 0..10 {
        step(&mut l, &mut w, &players);
    }
    let light = [8.5, 111.5, 6.5];
    assert!(dist(l.entities[0].at, light) < dist(HOME, light));
    let mut copy: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    for _ in 0..100 {
        step(&mut l, &mut w, &players);
        step(&mut copy, &mut w, &players);
        assert_eq!(l.entities[0].at, copy.entities[0].at);
        assert_eq!(l.entities[0].form, Form::Natural);
    }
}

fn room(roof: Block) -> (Life, World) {
    let mut l = Life::default();
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    let mut w = World::new(64);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 109, z, Block::Stone);
            for y in 110..118 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    w.set(6, 111, 6, roof);
    l.spawn_creature(HOME, Bat);
    (l, w)
}

fn step(l: &mut Life, w: &mut World, players: &[Observer]) {
    l.time += 1;
    l.wildlife_step(w, players);
}

fn checkpoint(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

#[test]
fn hanging_needs_a_conductor_and_wakes_when_it_is_broken() {
    let (mut l, mut w) = room(Block::Air);
    for (roof, hangs) in [
        (Block::Stone, true),
        (Block::Dirt, true),
        (Block::Deepslate, true),
        (Block::Glass, false),
        (Block::TintedGlass, false),
        (Block::Ice, false),
        (Block::Air, false),
    ] {
        w.set(6, 111, 6, roof);
        l.entities.clear();
        l.spawn_creature(HOME, Bat);
        step(&mut l, &mut w, &[Observer::at(FAR)]);
        let e = &l.visible(FAR)[0];
        assert_eq!(e.form == Form::Hanging, hangs, "{roof:?}");
        if hangs {
            assert!((e.at[1] + 0.9 - 111.).abs() < 0.0001);
            assert_eq!(e.mob_signal(), MobSignal::Rest);
            assert!(e.aim_yaw().is_some());
            let yaw = e.aim_yaw();
            l = checkpoint(&l);
            assert_eq!(l.visible(FAR)[0].aim_yaw(), yaw);
            let at = e.at;
            let mut turned = false;
            for _ in 0..2000 {
                step(&mut l, &mut w, &[Observer::at(FAR)]);
                assert_eq!(l.entities[0].at, at);
                if l.visible(FAR)[0].aim_yaw() != yaw {
                    turned = true;
                    break;
                }
            }
            assert!(turned);
            w.set(6, 111, 6, Block::Air);
            step(&mut l, &mut w, &[Observer::at(FAR)]);
            assert_eq!(l.visible(FAR)[0].form, Form::Natural);
        }
    }
}

#[test]
fn waking_checks_visibility_and_all_players_including_creative() {
    let (mut l, mut w) = room(Block::Stone);
    step(&mut l, &mut w, &[Observer::at(FAR)]);
    for (distance, visibility, active, wall, wakes) in [
        (4., 1., true, false, true),
        (4.01, 1., true, false, false),
        (1.99, 0.1, true, false, true),
        (2.01, 0.1, true, false, false),
        (2., 1., false, false, false),
        (3.5, 1., true, true, false),
    ] {
        let mut trial = checkpoint(&l);
        w.set(8, 110, 6, if wall { Block::Stone } else { Block::Air });
        w.set(8, 111, 6, if wall { Block::Stone } else { Block::Air });
        let mut visitor = Observer::at([HOME[0] + distance, 110.1, HOME[2]]);
        visitor.target_visibility = visibility;
        visitor.active = active;
        visitor.vulnerable = false;
        step(&mut trial, &mut w, &[Observer::at(FAR), visitor]);
        assert_eq!(
            trial.entities[0].form == Form::Natural,
            wakes,
            "{distance} {visibility} {wall}"
        );
    }
    l.alarm(l.entities[0].id, 7, FAR);
    step(&mut l, &mut w, &[Observer::at(FAR)]);
    assert_eq!(l.entities[0].form, Form::Natural);
}

#[test]
fn bats_never_trip_plates_or_pay_experience() {
    let (mut l, mut w) = room(Block::Air);
    let p = cell(HOME);
    w.set(6, 110, 6, Block::WoodPlate);
    l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    l.step_machines(&mut w, &[]);
    assert_eq!(l.machines.signal(p), 0);
    assert!(!l.entities[0].body.can_ride_vehicle());
    let e = l.entities[0].clone();
    l.creature_loot(&e, 3);
    assert_eq!(l.entities.len(), 1);
    assert_eq!(crate::encounter::Encounter::creature_xp(Bat, 1), 0);
    l.spawn_creature(HOME, Creature::Chicken);
    l.time += 1;
    l.step_machines(&mut w, &[]);
    assert_eq!(l.machines.signal(p), 15);
}

#[test]
fn flight_obeys_walls_reloads_webs_and_loaded_boundaries() {
    let (mut l, mut w) = room(Block::Air);
    for x in 0..16 {
        for z in 0..16 {
            for y in 110..117 {
                if x == 8 || y == 116 {
                    w.set(x, y, z, Block::Glass);
                }
            }
        }
    }
    let n = w.loaded_count();
    let far = [Observer::at(FAR)];
    for _ in 0..8 {
        step(&mut l, &mut w, &far);
    }
    let mut mirror = checkpoint(&l);
    let mut ceiling = HOME[1];
    let mut distance = 0f32;
    for _ in 0..800 {
        let before = l.entities[0].at;
        step(&mut l, &mut w, &far);
        step(&mut mirror, &mut w, &far);
        let e = &l.entities[0];
        assert_eq!(e.at, mirror.entities[0].at);
        assert_eq!(e.health, 6);
        assert!(e.at[0] >= 0.25 && e.at[0] <= 7.75);
        assert!((110.0..=115.1001).contains(&e.at[1]));
        let dx = dist(e.at, before).sqrt();
        assert!(dx < 0.55);
        distance += dx;
        ceiling = ceiling.max(e.at[1]);
    }
    assert!(distance > 30. && ceiling > 111., "{distance} {ceiling}");
    assert_eq!(n, w.loaded_count());
    let (mut free, mut w) = room(Block::Air);
    step(&mut free, &mut w, &far);
    let mut caught = checkpoint(&free);
    step(&mut free, &mut w, &far);
    w.set(6, 110, 6, Block::Cobweb);
    step(&mut caught, &mut w, &far);
    let stride = |l: &Life| (l.entities[0].at[0] - HOME[0]).hypot(l.entities[0].at[2] - HOME[2]);
    assert!(stride(&free) > 0. && stride(&caught) < stride(&free) * 0.3);
}

#[test]
fn a_flier_finds_a_new_perch_but_not_a_glass_lid() {
    let (mut l, mut w) = room(Block::Air);
    let far = [Observer::at(FAR)];
    step(&mut l, &mut w, &far);
    let mut glass = checkpoint(&l);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 111, z, Block::Glass);
        }
    }
    for _ in 0..400 {
        step(&mut glass, &mut w, &far);
        assert_eq!(glass.entities[0].form, Form::Natural);
    }
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 111, z, Block::Stone);
        }
    }
    for _ in 0..1500 {
        step(&mut l, &mut w, &far);
        if l.entities[0].form == Form::Hanging {
            break;
        }
    }
    assert_eq!(l.entities[0].form, Form::Hanging);
    assert_eq!(w.block_state(ROOF), Block::Stone);
}

#[test]
fn a_real_hit_wakes_a_sleeper_without_arming_the_flock() {
    let (mut l, mut w) = room(Block::Stone);
    w.set(11, 111, 6, Block::Dirt);
    l.spawn_creature([11.5, 110., 6.5], Bat);
    let players = [Observer::at([6.5, 110., 14.5])];
    step(&mut l, &mut w, &players);
    assert!(l.entities.iter().all(|e| e.form == Form::Hanging));
    let aim = Aim {
        feet: [4.5, 110., 6.5],
        direction: [1., 0., 0.],
        slot: 0,
        can_place: false,
        hit: None,
    };
    let mut actor = Explorer::default();
    assert!(l.attack(&mut w, aim, 0, &mut actor, 0));
    assert_eq!(l.entities[0].form, Form::Natural);
    assert!((1..6).contains(&l.entities[0].health));
    let victim = l.entities[0].id;
    l = checkpoint(&l);
    assert_eq!(l.entities[0].form, Form::Natural);
    let mut seen = false;
    for _ in 0..20 {
        step(&mut l, &mut w, &players);
        let view = l.visible(players[0].feet);
        assert_eq!(view.len(), 2);
        assert!(view.iter().all(|e| e.mob_signal() == MobSignal::Rest));
        assert!(
            view.iter()
                .any(|e| e.id != victim && e.form == Form::Hanging && e.health == 6)
        );
        seen |= view.iter().any(|e| e.id == victim && e.at[0] > HOME[0]);
    }
    assert!(seen);
}
