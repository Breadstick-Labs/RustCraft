mod gates;

use super::*;

const FORWARD: Point = [0., 0., -1.];
fn arena() -> (Life, World) {
    let mut w = World::new(1438);
    for x in 3..=13 {
        for z in 1..=14 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=120 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    (l, w)
}
fn player(owner: u64, z: f32) -> (Explorer, Player) {
    let mut p = Player::new(1438);
    p.relocate([8.5, 116., z]);
    p.yaw = 0.;
    p.pitch = 0.;
    let mut actor = Explorer {
        owner,
        ..Default::default()
    };
    actor.pack.items.belt[0] = Some(Stack::one(CHARGE));
    (actor, p)
}
fn aim(feet: Point) -> Aim {
    Aim {
        feet,
        direction: FORWARD,
        hit: None,
        can_place: false,
        slot: 0,
    }
}
fn reload<T: Serialize + serde::de::DeserializeOwned>(v: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(v).unwrap()).unwrap()
}
fn bolt(l: &Life) -> (&Entity, Point) {
    let mut bolts = l.entities.iter().filter_map(|e| match e.body {
        Body::Shot {
            kind: ShotKind::WindCharge,
            velocity,
        } if e.health > 0 => Some((e, velocity)),
        _ => None,
    });
    let result = bolts.next().expect("expected a charge");
    assert!(bolts.next().is_none());
    result
}
#[test]
fn a_powered_dispenser_fires_one_charge_without_paying_a_nearby_player() {
    let (mut l, mut w) = arena();
    let station = [8, 117, 9];
    let lever = [8, 118, 9];
    for (p, b) in [(station, Block::Dispenser), (lever, Block::Lever)] {
        w.set(p[0], p[1], p[2], b);
        l.machines.edit(&mut w, p, FORWARD, [0, -1, 0]);
    }
    let (mut a, mut p) = player(42, 11.5);
    let target = Aim {
        hit: Some((station, [8, 117, 10])),
        ..aim(p.feet)
    };
    l.act(&mut w, &mut a, target, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    assert!(a.wind_cooldown.ready());
    assert!(l.machines.load_dispenser(&mut w, station, CHARGE, 0, 64));
    l.machines.interact(&mut w, lever, 0);
    for _ in 0..6 {
        l.tick_players(&mut w, [(&a, &p)]);
        if !l.arrow_flights.is_empty() {
            break;
        }
    }
    let (e, v) = bolt(&l);
    let id = e.id;
    assert_eq!(
        l.machines.dispenser_stacks(station).collect::<Vec<_>>(),
        [(CHARGE, 0, 1)]
    );
    assert!(matches!(l.arrow_flights[&id].wind, Some(Origin::Dispenser)));
    assert!(v[0].abs() < 0.115 && v[1].abs() < 0.115 && (-1.115..-0.885).contains(&v[2]));
    assert!(!l.throwers.contains_key(&id));
    let mut l = reload(&l);
    l.entity([8.5, 116., 6.5], Body::Creature(Creature::Breeze), 1);
    for _ in 0..4 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
    }
    assert!(l.entities.iter().all(|e| !matches!(
        e.body,
        Body::Creature(Creature::Breeze) | Body::Drop(Stack { id: 591, .. })
    )));
    assert!(l.arrow_flights.is_empty());
    assert_eq!(a.journal.kills, 0);
}

#[test]
fn only_consumed_valid_charges_start_their_own_bounded_timer() {
    use crate::progress::Mode;
    for creative in [false, true] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(42, 9.5);
        if creative {
            a.mode = Mode::Creative;
        }
        a.pack.items.belt[0] = Some(Stack {
            meta: 1,
            ..Stack::one(CHARGE)
        });
        l.act_from(
            &mut w,
            &mut a,
            aim(p.feet),
            false,
            Some(Command::Use),
            Some(&p),
        );
        assert!(a.wind_cooldown.ready() && l.arrow_flights.is_empty());
        a.pack.items.belt[0] = Some(Stack::one(CHARGE));
        l.act_from(
            &mut w,
            &mut a,
            aim(p.feet),
            false,
            Some(Command::Use),
            Some(&p),
        );
        assert_eq!(a.pack.items.belt[0], creative.then_some(Stack::one(CHARGE)));
        let (e, v) = bolt(&l);
        assert_eq!(e.at, p.eye().to_array());
        assert!((-1.526..-1.474).contains(&v[2]));
        assert_eq!(l.arrow_flights[&e.id].wind_owner(), Some(a.owner));
        let mut saved = serde_json::to_value(&a).unwrap();
        assert_eq!(saved["wind_cooldown"], 10);
        saved["wind_cooldown"] = 11.into();
        assert!(serde_json::from_value::<Explorer>(saved).is_err());
        let mut a = reload(&a);
        assert!(a.horn_cooldown.start());
        for t in 1..=10 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(a.wind_cooldown.ready(), t == 10);
            assert!(!a.horn_cooldown.ready());
        }
    }
}

#[test]
fn a_punch_redirects_a_charge_in_place_only_after_its_launch_grace() {
    for hand in [true, false] {
        for age in [0, 1, 4, 5, 6] {
            let (mut l, mut w) = arena();
            let (mut a, p) = player(42, 10.5);
            let point = [8.5, 117.5, 8.5];
            let id = l.throw_item(point, [0., 0., 1.], CHARGE, Some(29));
            l.entities[0].age = age;
            if !hand {
                let f = l.arrow_flights.get_mut(&id).unwrap();
                f.wind = None;
                f.source = Some((77, Creature::Breeze));
            }
            let mut l = reload(&l);
            let incoming = bolt(&l).1;
            l.act_from(
                &mut w,
                &mut a,
                aim(p.feet),
                false,
                Some(Command::Attack),
                Some(&p),
            );
            let l = reload(&l);
            let (e, v) = bolt(&l);
            let returns = !hand || age >= 5;
            assert_eq!(l.arrow_flights[&e.id].deflected, returns.then_some(42));
            assert_eq!(v, if returns { FORWARD } else { incoming });
            assert_eq!(e.at, point);
        }
    }
}

#[test]
fn a_hand_thrown_charge_uses_player_pvp_rules_even_on_peaceful() {
    for pvp in [true, false] {
        let (mut l, mut w) = arena();
        l.rules.pvp = pvp;
        l.rules.difficulty = Difficulty::Peaceful;
        let (mut a, mut p) = player(10, 9.5);
        let (mut b, mut q) = player(11, 6.5);
        l.act_from(
            &mut w,
            &mut a,
            aim(p.feet),
            false,
            Some(Command::Use),
            Some(&p),
        );
        let mut l = reload(&l);
        for _ in 0..3 {
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            l.tick_avatar(&mut w, &mut b, &mut q, false);
        }
        assert_eq!(a.vitals.health, 20);
        assert_eq!(b.vitals.health, if pvp { 19 } else { 20 });
        assert_eq!(l.arrow_flights.is_empty(), pvp);
    }
}

#[test]
fn an_old_breeze_shot_never_inherits_portable_flight_rules() {
    for (source, portable, peaceful, live) in [
        (true, false, false, true),
        (true, false, true, false),
        (false, true, true, true),
        (true, true, false, false),
        (false, false, false, false),
    ] {
        let (mut l, mut w) = arena();
        let id = l.throw_item([8.5, 117., 9.5], FORWARD, CHARGE, None);
        let f = l.arrow_flights.get_mut(&id).unwrap();
        f.source = source.then_some((41, Creature::Breeze));
        f.wind = portable.then_some(Origin::Dispenser);
        if !portable {
            assert!(serde_json::to_value(*f).unwrap().get("wind").is_none());
        }
        let mut l = reload(&l);
        l.rules.difficulty = if peaceful {
            Difficulty::Peaceful
        } else {
            Difficulty::Normal
        };
        l.tick(&mut w, &[[5.5, 116., 8.5]]);
        assert_eq!(l.arrow_flights.contains_key(&id), live);
        assert_eq!(l.entities.iter().any(|e| e.id == id), live);
    }
}

fn pulse(at: Point, portable: bool, seed: u64) -> Burst {
    Burst { at, portable, seed }
}

#[test]
fn charge_pulses_use_different_reach_and_do_not_load_the_far_side() {
    let (mut l, mut w) = arena();
    for d in 0..=6 {
        w.set(8 + d, 116, 8, Block::Bell);
    }
    for portable in [true, false] {
        let mut count = [0u32; 7];
        for seed in 0..24 {
            l.notes.clear();
            l.wind_devices(
                &mut w,
                pulse([8.5, 116.25, 8.5], portable, crate::environment::mix(seed)),
            );
            for note in &l.notes {
                count[(note.at[0] - 8) as usize] += 1;
            }
        }
        if portable {
            assert_eq!(count, [24, 24, 24, 0, 0, 0, 0]);
        } else {
            assert_eq!(count[..5], [24; 5]);
            assert!((1..24).contains(&count[5]));
            assert_eq!(count[6], 0);
        }
    }
    let n = w.loaded_count();
    l.notes.clear();
    l.wind_devices(&mut w, pulse([15.5, 116.25, 8.5], false, 1));
    assert!(l.notes.iter().any(|n| n.at == [14, 116, 8]));
    assert_eq!(w.loaded_count(), n);
}

#[test]
fn charge_operates_matching_door_halves_once_including_copper() {
    let base = [8, 116, 9];
    for b in [
        Block::WoodDoor,
        Block::from_item(228, 3).unwrap(),
        Block::IronDoor,
    ] {
        let (mut l, mut w) = arena();
        let (_, top) = b.door_partner(base).unwrap();
        w.set(8, 116, 9, b);
        w.set(8, 117, 9, top);
        for open in [true, false] {
            l.wind_devices(&mut w, pulse([8.5, 117., 8.5], true, 0));
            let low = w.get(8, 116, 9);
            assert_eq!(low.is_open_door(), open && b != Block::IronDoor);
            assert_eq!(low.door_partner(base).unwrap().1, w.get(8, 117, 9));
        }
        // A partial upper door cannot deliver the pulse to an unrelated
        // fixture below it, even when that fixture is in a shadow.
        w.set(8, 116, 9, Block::LitTwoRedCandle);
        w.set(8, 116, 8, Block::Barrier);
        l.wind_devices(&mut w, pulse([8.5, 117.1, 7.5], true, 4));
        assert_eq!(w.get(8, 116, 9), Block::LitTwoRedCandle);
    }
}

#[test]
fn charge_presses_every_button_for_its_normal_duration_across_a_checkpoint() {
    for (button, duration) in [
        (Block::StoneButton, 20),
        (Block::PolishedBlackstoneButton, 20),
        (Block::OakButton, 30),
    ] {
        let (mut l, mut w) = arena();
        let p = [8, 116, 8];
        w.set(8, 116, 8, button);
        l.machines.edit(&mut w, p, FORWARD, [0, -1, 0]);
        l.wind_devices(&mut w, pulse([8.5, 116.5, 8.5], true, 0));
        l.machines.tick(&mut w, 1);
        assert_eq!(l.machines.signal(p), 15);
        let mut l = reload(&l);
        l.time = duration - 1;
        l.wind_devices(&mut w, pulse([8.5, 116.5, 8.5], false, 1));
        l.machines.tick(&mut w, duration - 1);
        assert_eq!(l.machines.signal(p), 15);
        l.machines.tick(&mut w, duration);
        assert_eq!(l.machines.signal(p), 0);
    }
}

#[test]
fn charge_catches_candle_cake_but_neither_fire_nor_pressure_plates() {
    let (mut l, mut w) = arena();
    for (x, b) in [
        (7, Block::Fire),
        (8, Block::StonePlate),
        (9, Block::LitGreenCandleCake),
    ] {
        w.set(x, 116, 8, b);
    }
    l.wind_devices(&mut w, pulse([8.5, 116.25, 8.5], true, 0));
    assert_eq!(w.get(7, 116, 8), Block::Fire);
    assert_eq!(w.get(8, 116, 8), Block::StonePlate);
    assert_eq!(l.machines.signal([8, 116, 8]), 0);
    let b = w.get(9, 116, 8);
    assert_eq!(
        b.cake_candle().unwrap().0,
        Block::LitGreenCandleCake.cake_candle().unwrap().0
    );
    assert!(!b.cake_candle().unwrap().1);
}

#[test]
fn the_gust_starts_outside_the_hit_face_including_partial_blocks() {
    let (_, mut w) = arena();
    w.set(8, 116, 8, Block::Slab);
    for (start, v, want) in [
        ([8.5, 117.5, 8.5], [0., -1.5, 0.], [8.5, 116.75, 8.5]),
        ([8.5, 116.25, 7.5], [0., 0., 1.], [8.5, 116.25, 7.75]),
        ([9.5, 116.25, 8.5], [-1., 0., 0.], [9.25, 116.25, 8.5]),
    ] {
        let hit = arrows::contact(&mut w, start, v).unwrap();
        assert_eq!(hit.wind_origin(&w, v), want);
    }
}

#[test]
fn gust_cannot_override_a_powered_leaf_or_open_a_door_from_its_upper_half() {
    for block in [
        Block::WoodDoor,
        Block::Trapdoor,
        Block::FenceGate,
        Block::from_item(228, 3).unwrap(),
        Block::from_item(229, 3).unwrap(),
    ] {
        for powered in [true, false] {
            let (mut life, mut world) = arena();
            let base = [9, 116, 8];
            world.set(9, 116, 8, block);
            life.machines.edit(&mut world, base, FORWARD, [0, -1, 0]);
            if powered {
                world.set(10, 116, 8, Block::RedstoneBlock);
                life.machines
                    .edit(&mut world, [10, 116, 8], FORWARD, [0, -1, 0]);
            }
            for _ in 0..5 {
                life.tick(&mut world, &[]);
            }
            let open = |b: Block| b.is_open_gate() || b.is_open_trapdoor() || b.is_open_door();
            assert_eq!(life.machines.signal(base) > 0, powered);
            let before = world.get(9, 116, 8);
            assert_eq!(open(before), powered);
            life = reload(&life);
            if block.door_partner(base).is_some() {
                world.set(7, 117, 8, Block::Bell);
                life.wind_devices(&mut world, pulse([8.5, 119.25, 8.5], true, 0));
                assert!(life.notes.iter().any(|n| n.at == [7, 117, 8]));
                assert_eq!(world.get(9, 116, 8), before);
            }
            for portable in [true, false] {
                life.wind_devices(&mut world, pulse([8.5, 116.25, 8.5], portable, 0));
                assert_eq!(
                    open(world.get(9, 116, 8)),
                    powered || portable,
                    "{block:?}, powered={powered}, portable={portable}"
                );
                assert_eq!(life.machines.signal(base) > 0, powered);
            }
        }
    }
}

#[test]
fn the_first_falling_step_after_a_portable_vertical_gust_earns_the_jump() {
    use crate::progress::{Goal, Mode};
    for (mode, portable, flying) in [
        (Mode::Survival, true, false),
        (Mode::Survival, false, false),
        (Mode::Creative, true, false),
        (Mode::Creative, true, true),
        (Mode::Creative, false, false),
    ] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(7, 7.5);
        a.mode = mode;
        let start = p.feet[1];
        l.gust(
            &mut w,
            pulse([8.5, 116.25, 7.5], portable, 0),
            &[wildlife::Observer::new(&a, &p)],
        );
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        // Starting flight after the impulse cancels the challenge even
        // if the body still reaches the same height.
        a.flying = flying;
        let mut descending = false;
        for _ in 0..60 {
            assert!(!a.journal.has(Goal::WindJump));
            let previous = p.feet[1];
            p.step(&mut w, Default::default(), false, 0.05);
            l.tick_avatar(&mut w, &mut a, &mut p, true);
            if p.feet[1] < previous - 0.001 {
                descending = true;
                break;
            }
        }
        assert!(descending && p.feet[1] - start >= 7.);
        assert_eq!(a.falling, mode == Mode::Survival);
        assert_eq!(a.journal.has(Goal::WindJump), portable && !flying);
    }
}

#[test]
fn saving_at_the_apex_keeps_the_only_qualifying_downward_sample() {
    use crate::progress::Goal;
    for save in [false, true] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(7, 7.5);
        let start = p.feet[1];
        // This off-center burst leaves the first downward sample just
        // above seven blocks and the next one just below the threshold.
        l.gust(
            &mut w,
            pulse([8.5, 116.25, 7.919], true, 0),
            &[wildlife::Observer::new(&a, &p)],
        );
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        for tick in 1..=17 {
            let previous = p.feet[1];
            for _ in 0..3 {
                p.step(&mut w, Default::default(), false, 1. / 60.);
            }
            l.tick_avatar(&mut w, &mut a, &mut p, true);
            if tick == 15 && save {
                a = reload(&a);
                p = reload(&p);
            }
            if tick >= 16 {
                assert!(p.feet[1] < previous);
                assert_eq!(p.feet[1] - start >= 7., tick == 16);
            }
            assert_eq!(a.journal.has(Goal::WindJump), tick >= 16, "{save} {tick}");
        }
    }
}

#[test]
fn only_the_latest_gust_can_earn_a_jump_but_both_keep_the_charge_damage_cap() {
    use crate::progress::Goal;
    let (mut life, mut w) = arena();
    for portable in [false, true] {
        let (mut a, mut p) = player(7, 7.5);
        a.launched(Some(116.));
        a.last_height = Some(119.);
        p.feet[1] = 118.;
        // A short first attempt has already crossed its peak. A fresh
        // portable launch must be able to start a new attempt in midair.
        if portable {
            life.tick_survival(&mut w, &mut a, p.feet, Descent::default(), true);
        }
        life.gust(
            &mut w,
            pulse([8.5, 118.25, 7.5], portable, 0),
            &[wildlife::Observer::new(&a, &p)],
        );
        life.take_wind(&w, &mut a, &mut p);
        assert!(p.launch_velocity().is_some());
        a = reload(&a);
        for (y, down) in [(126., false), (125., true)] {
            life.tick_survival(&mut w, &mut a, [8.5, y, 7.5], Descent::default(), down);
        }
        assert_eq!(a.journal.has(Goal::WindJump), portable);
        life.tick_survival(&mut w, &mut a, [8.5, 116., 7.5], Descent::default(), true);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.wind_height, None);
    }
}

#[test]
fn gust_scales_with_distance_takes_cover_and_distinguishes_packaged_charges() {
    for (portable, d, lateral, vertical) in [
        (true, 0., 0., 1.092917),
        (true, 1., 0.410356, 0.562187),
        (true, 2.38, 0.003042, 0.001751),
        (true, 2.4, 0., 0.),
        (false, 0., 0., 0.958333),
        (false, 1., 0.488287, 0.668953),
        (false, 3., 0.453243, 0.206981),
        (false, 5.9, 0.015375, 0.003570),
        (false, 6., 0., 0.),
    ] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(7, 7.5 + d);
        let at = [8.5, 116.25, 7.5];
        l.gust(
            &mut w,
            pulse(at, portable, 0),
            &[wildlife::Observer::new(&a, &p)],
        );
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        let velocity = p.launch_velocity().unwrap_or_default();
        for (v, want) in velocity.into_iter().zip([0., vertical, lateral]) {
            assert!(
                (v / 20. - want).abs() < 0.00001,
                "{velocity:?} portable={portable}, d={d}"
            );
        }
        assert_eq!(a.wind_height.is_some(), portable && vertical > 0.);
        assert_eq!(a.vitals.health, 20);
    }
    for blocked in [true, false] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(8, 10.5);
        l.entity([8.5, 116., 10.5], Body::Creature(Creature::Cow), 10);
        if blocked {
            for y in 116..=118 {
                w.set(8, y, 9, Block::Stone);
            }
        }
        let obs = [wildlife::Observer::new(&a, &p)];
        l.gust(&mut w, pulse([8.5, 116.25, 7.5], false, 1), &obs);
        assert_eq!(l.entities[0].at[2] > 10.5, !blocked);
        l.take_wind(&w, &mut a, &mut p);
        assert_eq!(p.launch_velocity().is_none(), blocked);
    }
}

#[test]
fn avatar_launch_is_consumed_once_for_the_recorded_world_and_player_only() {
    let (mut life, mut w) = arena();
    let (mut a, mut p) = player(7, 8.5);
    let (mut b, mut q) = player(8, 8.5);
    let obs = wildlife::Observer::new(&a, &p);
    life.gust(&mut w, pulse([8.5, 116.25, 8.5], true, 0), &[obs]);
    for case in ["saved", "elapsed", "away", "unloaded", "dimension", "world"] {
        let mut l = life.clone();
        let mut other;
        let mut r = p;
        let world = match case {
            "saved" => {
                l = reload(&l);
                &w
            }
            "elapsed" => {
                l.tick(&mut w, &[]);
                &w
            }
            "away" => {
                r.feet[2] += 0.5;
                &w
            }
            "unloaded" => {
                other = World::new(w.seed());
                &other
            }
            _ => {
                other = if case == "dimension" {
                    World::with_generator(w.seed(), rustcraft_voxel::Generator::Nether)
                } else {
                    World::new(w.seed() + 1)
                };
                other.set(8, 115, 8, Block::Stone);
                &other
            }
        };
        l.take_wind(world, &mut a, &mut r);
        assert!(r.launch_velocity().is_none(), "{case}");
        r = p;
        l.take_wind(&w, &mut a, &mut r);
        assert_eq!(r.launch_velocity(), None);
    }
    life.take_wind(&w, &mut b, &mut q);
    assert_eq!(q.launch_velocity(), None);
    life.take_wind(&w, &mut a, &mut p);
    assert!(p.launch_velocity().is_some());
    let v = p.launch_velocity();
    life.take_wind(&w, &mut a, &mut p);
    assert_eq!(p.launch_velocity(), v);
    a.reset_fall();
    assert_eq!(a.wind_height, None);
}

#[test]
fn a_gust_keeps_armor_resistance_and_cannot_slide_a_body_into_unloaded_terrain() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = player(7, 8.5);
    let burst = pulse([8.5, 116.25, 8.5], true, 0);
    for i in 0..2 {
        let mut piece = Stack::one(310 + i as u16);
        let mut enchants = piece.spells();
        enchants.add(3, 4);
        piece.enchant(enchants);
        a.gear.armor[i] = Some(piece);
        l.gust(&mut w, burst, &[wildlife::Observer::new(&a, &p)]);
        l.take_wind(&w, &mut a, &mut p);
        if i == 0 {
            assert!((p.launch_velocity().unwrap()[1] - 8.74333).abs() < 0.001);
            p.relocate(p.feet);
            a.reset_fall();
        }
    }
    assert!(p.launch_velocity().is_none() && a.wind_height.is_none());
    let at = [15.5, 116., 8.5];
    l.entity(at, Body::Creature(Creature::Pig), 10);
    let n = w.loaded_count();
    l.gust(&mut w, pulse([14., 116.5, 8.5], false, 0), &[]);
    assert!(l.entities[0].at[0] < 15.6);
    assert_eq!(w.loaded_count(), n);
}

#[test]
fn saved_portable_lift_caps_the_next_descent_and_breeze_does_not() {
    let (mut l, mut w) = arena();
    for portable in [true, false] {
        for (below, damage) in [(0., 0), (3., 0), (4., 1), (6., 3), (12., 6)] {
            let (mut a, mut p) = player(9, 8.5);
            let feet = p.feet;
            p.feet[1] += below;
            let mut at = p.feet;
            at[1] += 0.25;
            l.gust(
                &mut w,
                pulse(at, portable, 0),
                &[wildlife::Observer::new(&a, &p)],
            );
            l.take_wind(&w, &mut a, &mut p);
            a.last_height = Some(125.);
            a = reload(&a);
            assert_eq!(a.wind_height, portable.then_some(p.feet[1]));
            l.tick_survival(&mut w, &mut a, feet, Descent::default(), true);
            assert_eq!(a.vitals.health, 20 - if portable { damage } else { 6 });
            assert_eq!(a.wind_height, None);
        }
    }
    let (a, _) = player(10, 8.5);
    let mut data = serde_json::to_value(&a).unwrap();
    data.as_object_mut().unwrap().remove("wind_height");
    let restored: Explorer = serde_json::from_value(data).unwrap();
    assert_eq!(restored.wind_height, None);
}
