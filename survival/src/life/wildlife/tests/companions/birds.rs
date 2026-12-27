use super::*;

mod parrot;

#[test]
fn all_imitation_calls_are_typed_and_projection_preserves_real_equipment() {
    let mut life = Life::default();
    let id = add(&mut life, Parrot, 0, 0);
    let e = &mut life.entities[0];
    e.paint(4);
    e.kit = MobKit::default().with_left_handed(true);
    let kit = e.kit;
    assert_eq!(view(&life, id).parrot_imitation(), None);
    for call in ParrotCall::ALL {
        for side in [None, Some(true), Some(false)] {
            let mut e = view(&life, id).with_parrot_pose(true, side, Some(call));
            e.kit = MobKit::try_from(u32::from(e.kit)).unwrap();
            assert_eq!(e.parrot_imitation(), Some(call));
            assert_eq!(e.parrot_shoulder(), side);
            assert_eq!(e.parrot_dancing(), side.is_none());
            let gliding = e.clone().with_parrot_flight();
            assert_eq!(gliding.parrot_dancing(), side.is_none());
            assert_eq!(gliding.parrot_flying(), side.is_none());
            assert_eq!(gliding.parrot_shoulder(), side);
            assert_eq!(gliding.parrot_imitation(), Some(call));
            assert!(gliding.valid_pose());
            assert!(e.kit.left_handed());
            assert_eq!(e.form.coat(), 4);
            e.health = 0;
            assert_eq!(e.parrot_imitation(), None);
            assert_eq!(e.parrot_shoulder(), None);
            assert!(!e.parrot_dancing());
        }
    }
    assert_eq!(mob(&life, id).kit, kit);
    let invalid = view(&life, id).with_parrot_pose(false, None, Some(ParrotCall::Mob(Wolf)));
    assert_eq!(invalid.parrot_imitation(), None);
    let cow = add(&mut life, Cow, 0, 0);
    let other = view(&life, cow).with_parrot_pose(true, Some(true), Some(ParrotCall::EnderDragon));
    assert_eq!(other.kit, mob(&life, cow).kit);
    assert_eq!(other.parrot_shoulder(), None);
}

fn listen(life: &mut Life, w: &mut World) {
    life.wildlife_step(w, &[Observer::at(point(0, -5))]);
    life.time += 1;
}

#[test]
fn mimicry_is_audible_through_walls_and_uses_snapshot_bounds_and_infection() {
    let (base, mut w) = arena();
    w.set(2, Y, 0, Block::Stone);
    for (source, x, infected, expected) in [
        (Zombie, 20.5, false, Some(ParrotCall::Mob(Zombie))),
        (Zombie, 20.6, false, None),
        (Zombie, 4., true, Some(ParrotCall::ZombieVillager)),
        (Frostbite, 4., false, Some(ParrotCall::Mob(Frostbite))),
        (Enderman, 4., false, None),
        (SkeletonHorse, 4., false, None),
    ] {
        let mut life = base.clone();
        let id = add(&mut life, Parrot, 0, 0);
        add(&mut life, source, 4, 0);
        life.entities[1].at[0] = 0.5 + x;
        if infected {
            life.entities[1].form = Form::Infected(villagers::Outfit::from_code(1, false));
        }
        outcome(&mut life, mix(id), 800, true);
        let start = life.time;
        listen(&mut life, &mut w);
        assert_eq!(
            view(&life, id).parrot_imitation(),
            expected,
            "{source:?} {x}"
        );
        let mut life = reload(&life);
        life.time = start + 7;
        assert_eq!(view(&life, id).parrot_imitation(), expected);
        life.time += 1;
        assert_eq!(view(&life, id).parrot_imitation(), None);
    }
}

#[test]
fn dragon_fight_is_a_distinct_voice_only_while_alive_and_nearby() {
    let (base, mut w) = arena();
    for (alive, x, expected) in [(true, 5, true), (true, 40, false), (false, 5, false)] {
        let mut life = base.clone();
        let bird = add(&mut life, Parrot, 0, 0);
        let mut dragon = crate::dragon::Dragon::new(7);
        dragon.position = point(x, 0);
        if !alive {
            dragon.health = 0;
        }
        life.encounter.dragon = Some(dragon);
        outcome(&mut life, mix(bird), 800, true);
        listen(&mut life, &mut w);
        assert_eq!(
            view(&life, bird).parrot_imitation(),
            expected.then_some(ParrotCall::EnderDragon)
        );
    }
}

#[test]
fn dance_follows_a_real_start_event_until_stopped_or_out_of_range() {
    let (base, mut w) = arena();
    let p = [0, Y, 0];
    for (range, age, expected) in [(3.45, 0, true), (3.46, 0, false), (2., 3, false)] {
        let mut life = base.clone();
        let id = add(&mut life, Parrot, 0, 0);
        life.time += 10;
        let at = [0.5, Y as f32 + 0.5, 0.5 + range];
        life.entities[0].at = at;
        w.set(0, Y, 0, Block::Jukebox);
        life.furnishings.records.insert(
            p,
            crate::furnishings::Record {
                disc: 2256,
                started: life.time - age,
            },
        );
        listen(&mut life, &mut w);
        assert_eq!(view(&life, id).parrot_dancing(), expected);
        let mut life = reload(&life);
        life.entities[0].at = at;
        life.time += 30;
        listen(&mut life, &mut w);
        assert_eq!(view(&life, id).parrot_dancing(), expected);
        life.entities[0].at = point(5, 0);
        listen(&mut life, &mut w);
        assert!(!view(&life, id).parrot_dancing());
        life.entities[0].at = point(2, 0);
        listen(&mut life, &mut w);
        assert!(!view(&life, id).parrot_dancing());
        life.furnishings.records.get_mut(&p).unwrap().started = life.time;
        listen(&mut life, &mut w);
        assert!(view(&life, id).parrot_dancing());
        w.set(0, Y, 0, Block::Air);
        listen(&mut life, &mut w);
        assert!(!view(&life, id).parrot_dancing());
    }
}

fn ready(count: usize) -> (Life, World, Explorer, Player, Vec<u64>) {
    let (mut l, mut w) = arena();
    let (owner, p) = player(7, 0);
    let mut ids = vec![];
    for i in 0..count {
        let id = add(&mut l, Parrot, 0, 0);
        ids.push(id);
        l.environment.owner.insert(id, owner.owner);
        l.entities[i].health = 6;
        l.entities[i].paint(i as u8);
    }
    for _ in 0..100 {
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(l.shoulder_ids().count(), 0);
        for e in &mut l.entities {
            e.at = p.feet;
        }
    }
    (l, w, owner, p, ids)
}

#[test]
fn two_slots_prefer_left_and_survive_reload_and_visible_limit_for_both_clients() {
    let (mut l, mut w, owner, mut p, ids) = ready(3);
    let (peer, other) = player(8, 3);
    l.entities.reverse();
    p.yaw = 1.2;
    p.pitch = 0.4;
    l.tick_players(&mut w, [(&peer, &other), (&owner, &p)]);
    assert_eq!(l.shoulder_ids().collect::<Vec<_>>(), ids[..2]);
    assert_eq!(l.entities.len(), 1);
    assert_eq!(l.entities[0].id, ids[2]);
    assert!(l.valid_shoulders());
    let mut l = reload(&l);
    assert!(l.valid_shoulders());
    for _ in 0..Life::VIEW_LIMIT + 7 {
        add(&mut l, Cow, 0, 0);
    }
    for feet in [p.eye().to_array(), other.eye().to_array()] {
        let frame = l.visible(feet);
        assert_eq!(frame.len(), Life::VIEW_LIMIT);
        for (i, &id) in ids.iter().take(2).enumerate() {
            let mut matching = frame.iter().filter(|e| e.id == id);
            let e = matching.next().unwrap();
            assert!(matching.next().is_none());
            assert_eq!(e.parrot_shoulder(), Some(i == 0));
            assert!(e.bonded());
            assert_eq!(e.form.coat(), i as u8);
            assert!(dist(e.parrot_carrier_position().unwrap(), p.feet) < 0.0001);
            assert!((e.aim_yaw().unwrap() - p.yaw).abs() < 0.04);
            assert!((e.aim_pitch().unwrap() - p.pitch).abs() < 0.04);
            assert!((e.at[1] - Y as f32 - 1.32).abs() < 0.001);
        }
    }
    assert!(l.visible(point(150, 0)).is_empty());
}

#[test]
fn attachment_validation_rejects_duplicate_slots_ids_and_coexisting_world_bodies() {
    let (mut l, mut w, owner, p, ids) = ready(2);
    let body = l.entities[0].clone();
    l.tick_players(&mut w, [(&owner, &p)]);
    let mut bad = l.clone();
    bad.entities.push(body);
    assert!(!bad.valid_shoulders());
    let saved = serde_json::to_value(&l).unwrap();
    for (key, value) in [
        ("left", serde_json::json!(true)),
        ("bird", saved["families"]["shoulders"][0]["bird"].clone()),
    ] {
        let mut bad = saved.clone();
        bad["families"]["shoulders"][1][key] = value;
        let bad: Life = serde_json::from_value(bad).unwrap();
        assert!(!bad.valid_shoulders(), "{key}");
    }
    let mut pose = saved;
    pose["families"]["shoulders"][0]["bird"]["kit"] = (1 << 20).into();
    assert!(serde_json::from_value::<Life>(pose).is_err());
    let mut bad = l.clone();
    bad.passengers.insert(ids[0], 71);
    assert!(!bad.valid_shoulders());
    let mut legacy = serde_json::to_value(Life::default()).unwrap();
    if let Some(map) = legacy["families"].as_object_mut() {
        map.remove("shoulders");
    }
    let old: Life = serde_json::from_value(legacy).unwrap();
    assert!(old.valid_shoulders());
}

#[test]
fn guests_orders_active_leads_and_vehicle_riders_cannot_claim_a_bird() {
    let (base, mut w, owner, p, ids) = ready(1);
    let (guest, visitor) = player(17, 0);
    let mut l = base.clone();
    l.tick_players(&mut w, [(&guest, &visitor)]);
    assert_eq!(l.shoulder_ids().count(), 0);
    for condition in [
        "order",
        "passenger",
        "lead",
        "flight",
        "riding",
        "hurt",
        "water",
    ] {
        let mut l = base.clone();
        let mut owner = owner.clone();
        let id = ids[0];
        match condition {
            "order" => {
                l.environment.sitting.insert(id);
            }
            "passenger" => {
                l.passengers.insert(id, 71);
            }
            "lead" => {
                l.leads
                    .push(crate::life::leads::Link::escort(id, 77, p.feet));
            }
            "flight" => owner.flying = true,
            "riding" => owner.mount = Some(Ride::Horse(71)),
            "hurt" => owner.vitals.hit(2),
            _ => {
                w.set(0, Y, 0, Block::Water);
            }
        }
        let obs = Observer::new(&owner, &p);
        l.shoulder_step(&w, &[obs]);
        assert_eq!(l.shoulder_ids().count(), 0, "{condition}");
        assert_eq!(mob(&l, id).health, 6);
    }
}

#[test]
fn shoulder_release_preserves_name_status_ownership_and_identity_across_portal_or_logout() {
    use crate::alchemy::{Dose, Effect};
    let (mut l, mut w, owner, p, ids) = ready(1);
    let id = ids[0];
    l.names.insert(id, "Copper".into());
    l.alchemy.absorb(
        id,
        Dose {
            effect: Effect::Speed,
            ticks: 15,
            amplifier: 0,
            splash: true,
        },
        true,
    );
    l.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(l.shoulder_ids().next(), Some(id));
    assert_eq!(l.alchemy.speed(id), 1.);
    for _ in 0..40 {
        l.tick_players(&mut w, [(&owner, &p)]);
    }
    l.prune_names();
    let mut departed = reload(&l);
    let mut actor = owner.clone();
    let source = point(3, 0);
    departed.depart_world(&mut w, &mut actor, source);
    departed.depart(&mut actor, source);
    assert_eq!(departed.entities.len(), 1);
    assert_eq!(mob(&departed, id).at, above(source, 0.45));
    assert_eq!(departed.alchemy.speed(id), 1.2);
    assert_eq!(departed.environment.owner[&id], owner.owner);
    assert_eq!(departed.name_for(id), Some("Copper"));
    assert_eq!(departed.shoulder_ids().count(), 0);
    assert_eq!(view(&departed, id).parrot_shoulder(), None);
    l.tick_players(&mut w, []);
    assert_eq!(l.entities.len(), 1);
    assert_eq!(l.shoulder_ids().count(), 0);
    assert_eq!(l.environment.owner[&id], owner.owner);
}

#[test]
fn a_fall_lets_both_shoulders_fly_clear_of_the_face_and_respects_a_wall() {
    let (mut base, mut w, owner, p, ids) = ready(2);
    let mut watcher = Observer::new(&owner, &p);
    watcher.gaze = [0., 0., -1.];
    watcher.feet[1] += 1.;
    base.tick_players(&mut w, [(&owner, &p)]);
    base.shoulder_step(&w, &[watcher]);
    base.time += 21;
    watcher.feet[1] -= 0.65;
    for block in [Block::Air, Block::Stone, Block::Lava] {
        let mut l = base.clone();
        w.set(-1, Y + 1, 0, block);
        l.shoulder_step(&w, &[watcher]);
        assert_eq!(l.shoulder_ids().count(), 0);
        let x = watcher.feet[0];
        let left = mob(&l, ids[0]).at[0];
        let right = mob(&l, ids[1]).at[0];
        assert!((0.48..0.55).contains(&(right - x)), "{right} {x}");
        if block == Block::Air {
            assert!((0.48..0.55).contains(&(x - left)));
        } else {
            assert_eq!(left, x);
        }
    }
}

#[test]
fn damage_fall_sleep_and_wetness_remove_settled_birds_and_skip_immediate_return() {
    let (mut base, mut w, owner, p, ids) = ready(1);
    base.tick_players(&mut w, [(&owner, &p)]);
    let initial = Observer::new(&owner, &p);
    let mut wet = base.clone();
    w.set(0, Y, 0, Block::Water);
    wet.time += 20;
    wet.shoulder_step(&w, &[initial]);
    assert_eq!(wet.shoulder_ids().next(), Some(ids[0]));
    wet.time += 1;
    wet.shoulder_step(&w, &[initial]);
    assert_eq!(wet.shoulder_ids().count(), 0);
    w.set(0, Y, 0, Block::Air);
    for condition in [
        "flight", "riding", "death", "sleep", "damage", "fall", "powder",
    ] {
        let mut l = reload(&base);
        let mut observer = initial;
        if !matches!(condition, "death" | "flight" | "riding") {
            l.time += 21;
        }
        match condition {
            "flight" | "riding" => observer.ride_or_flight = true,
            "death" => observer.active = false,
            "sleep" => observer.sleep = Some(([0, Y, 0], [1, Y, 0])),
            "damage" => observer.health -= 1,
            "fall" => observer.feet[1] -= 0.51,
            _ => {
                w.set(0, Y, 0, Block::PowderSnow);
            }
        }
        l.shoulder_step(&w, &[observer]);
        assert_eq!(l.shoulder_ids().count(), 0, "{condition}");
        l.shoulder_step(&w, &[initial]);
        assert_eq!(l.entities.len(), 1);
        assert_eq!(mob(&l, ids[0]).health, 6);
    }
}

#[test]
fn a_perched_bird_is_not_a_shield_and_only_a_free_world_body_takes_a_hit() {
    let (mut l, mut w, owner, mut p, ids) = ready(1);
    let id = ids[0];
    let (mut guest, _) = player(30, 0);
    // Approach along the look ray, then separate from the pet.
    p.feet = point(0, -2);
    l.entities[0].at = p.feet;
    l.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(l.shoulder_ids().next(), Some(id));
    let target = add(&mut l, Cow, 0, -3);
    let shot = Aim {
        feet: point(0, 0),
        direction: [0., -0.2, -0.979796],
        ..aim(0.)
    };
    l.act(&mut w, &mut guest, shot, false, Some(Command::Attack));
    assert!(mob(&l, target).health < 20);
    assert_eq!(
        l.visible(shot.feet)
            .iter()
            .find(|e| e.id == id)
            .unwrap()
            .health,
        6
    );
    l.release_shoulders(owner.owner, p.feet);
    assert_eq!(mob(&l, id).health, 6);
    let (mut visitor, _) = player(15, 0);
    press(&mut l, &mut w, &mut visitor, Command::Attack);
    assert!(mob(&l, id).health < 6);
}

#[test]
fn brushing_the_water_edge_dismounts_and_perched_calls_use_the_moving_owners_location() {
    let (mut l, mut w, owner, mut p, ids) = ready(1);
    let id = ids[0];
    l.tick_players(&mut w, [(&owner, &p)]);
    p.feet = point(12, 0);
    p.feet[0] = 12.75;
    add(&mut l, Frostbite, 22, 0);
    l.time += 21;
    outcome(&mut l, mix(id), 400, true);
    let obs = Observer::new(&owner, &p);
    l.wildlife_step(&mut w, &[obs]);
    let frame = l.visible(p.feet);
    let bird = frame.iter().find(|e| e.id == id).unwrap();
    assert_eq!(bird.parrot_imitation(), Some(ParrotCall::Mob(Frostbite)));
    assert_eq!(bird.parrot_shoulder(), Some(true));
    assert!(dist(bird.at, p.feet) < 2.);
    w.set(13, Y, 0, Block::Water);
    l.shoulder_step(&w, &[obs]);
    assert_eq!(l.shoulder_ids().count(), 0);
    assert!(dist(mob(&l, id).at, p.feet) < 1.);
}

#[test]
fn a_full_field_can_take_both_birds_back_without_retiring_or_cloning_them() {
    let (mut l, mut w, mut owner, p, ids) = ready(2);
    l.tick_players(&mut w, [(&owner, &p)]);
    for _ in 0..Life::VIEW_LIMIT + 40 {
        add(&mut l, Cow, 2, 0);
    }
    let count = l.entities.len();
    for transfer in [true, false] {
        let mut world = reload(&l);
        assert_eq!(world.shoulder_ids().count(), 2);
        if transfer {
            world.depart_world(&mut w, &mut owner, p.feet);
            world.depart(&mut owner, p.feet);
        } else {
            world.tick_players(&mut w, []);
        }
        assert_eq!(world.shoulder_ids().count(), 0);
        assert_eq!(world.entities.len(), count + 2);
        let mut world = reload(&world);
        for &id in &ids {
            world.wild_since.insert(id, 0);
        }
        world.time += 50_000;
        world.retire_wildlife(&w, &[Observer::at(point(300, 0))]);
        world.tick_players(&mut w, [(&owner, &p)]);
        for (i, &id) in ids.iter().enumerate() {
            assert_eq!(world.entities.iter().filter(|e| e.id == id).count(), 1);
            assert_eq!(mob(&world, id).form.coat(), i as u8);
            assert_eq!(world.environment.owner[&id], owner.owner);
            assert!(!world.wild_since.contains_key(&id));
        }
    }
}

#[test]
fn the_five_block_launch_can_end_in_a_landing_on_a_moving_shoulder() {
    let (base, mut w, owner, mut p, ids) = ready(1);
    let id = ids[0];
    let mut l = base;
    l.entities[0].at[0] = p.feet[0] - 4.99;
    l.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Rest);
    l.entities[0].at[0] = p.feet[0] - 5.;
    let origin = l.entities[0].at;
    let mut first = None;
    let mut boarded = None;
    for t in 1..=90 {
        if t == 28 {
            p.feet[0] += 0.3;
            l = reload(&l);
        }
        l.tick_players(&mut w, [(&owner, &p)]);
        if l.shoulder_ids().next() == Some(id) {
            boarded = Some(t);
            break;
        }
        assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
        if t == 1 {
            assert!(view(&l, id).aim_yaw().is_some());
        }
        if dist(origin, mob(&l, id).at) >= 1. {
            first.get_or_insert(t);
        }
    }
    assert!(matches!(first, Some(16..=21)), "{first:?}");
    assert!(matches!(boarded, Some(51..=70)), "{boarded:?}");
    let mounted = l.visible(p.feet).into_iter().find(|e| e.id == id).unwrap();
    assert_eq!(mounted.parrot_shoulder(), Some(true));
}

#[test]
fn trail_another_species_with_box_clearance_but_never_bite_or_follow_another_parrot() {
    let (base, mut w) = arena();
    for (kind, distance, follows) in [
        (Cow, 3., false),
        (Cow, 3.01, true),
        (Cow, 7.68, true),
        (Cow, 7.71, false),
        (Parrot, 5., false),
    ] {
        let mut l = base.clone();
        let id = add(&mut l, Parrot, 0, 0);
        let other = add(&mut l, kind, 0, 0);
        l.entities[1].at[0] += distance;
        listen(&mut l, &mut w);
        assert_eq!(
            l.brains[&id].plan.goal == Goal::Follow,
            follows,
            "{kind:?} {distance}"
        );
        if follows {
            assert_eq!(
                l.brains[&id].plan.focus,
                Some(brain::Focus::Creature(other))
            );
            for _ in 0..24 {
                l.entities[1].at = mob(&l, id).at;
                listen(&mut l, &mut w);
                assert_eq!(mob(&l, other).health, 20);
            }
        }
    }
}

#[test]
fn parrot_feathers_have_a_guaranteed_minimum_and_bounded_looting() {
    let mut l = Life::default();
    add(&mut l, Parrot, 0, 0);
    let bird = l.entities.pop().unwrap();
    for level in [0, 1, 2, 3, u8::MAX] {
        let mut counts = std::collections::BTreeSet::new();
        for t in 0..256 {
            l.time = t;
            l.creature_loot(&bird, level);
            assert_eq!(l.entities.len(), 1);
            let Body::Drop(stack) = l.entities.pop().unwrap().body else {
                panic!()
            };
            assert_eq!(stack.id, 288);
            counts.insert(stack.count);
        }
        assert_eq!(counts, (1..=2 + level.min(3)).collect());
    }
}

#[test]
fn a_startled_bird_cannot_retreat_onto_the_owner_and_an_order_waits_for_safety() {
    let (mut l, mut w, owner, p, ids) = ready(1);
    let id = ids[0];
    l.alarm(id, 9, point(-2, 0));
    l.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(l.shoulder_ids().count(), 0);
    assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
    assert!(mob(&l, id).at[0] > p.feet[0]);
    l.environment.sitting.insert(id);
    let mut l = reload(&l);
    l.tick_players(&mut w, [(&owner, &p)]);
    assert!(!view(&l, id).seated());
    l.time = l.brains[&id].alarm.unwrap().until;
    l.tick_players(&mut w, [(&owner, &p)]);
    assert!(view(&l, id).seated());
    l.burning.insert(id, l.time + 50);
    l.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
    assert!(!view(&l, id).seated());
}

#[test]
fn buoyancy_and_long_descent_allow_recovery_above_a_pool_and_a_low_floor() {
    let (mut l, mut w) = arena();
    let (owner, p) = player(55, 4);
    let id = add(&mut l, Parrot, 0, 0);
    l.environment.owner.insert(id, owner.owner);
    l.environment.sitting.insert(id);
    w.set(0, Y, 0, Block::Water);
    for _ in 0..20 {
        l.tick_players(&mut w, [(&owner, &p)]);
    }
    assert!((1.0..1.13).contains(&(mob(&l, id).at[1] - Y as f32)));
    w.set(0, Y, 0, Block::Air);
    l.entities[0].at = above(point(0, 0), 15.);
    for _ in 0..160 {
        let before = l.entities[0].at[1];
        l.tick_players(&mut w, [(&owner, &p)]);
        assert!((0.0..=0.101).contains(&(before - l.entities[0].at[1])));
    }
    assert_eq!(mob(&l, id).at, point(0, 0));
}

#[test]
fn horizontal_flight_over_stone_is_not_a_ground_step() {
    let (mut life, mut w) = arena();
    let (mut owner, p) = player(3, 7);
    owner.flying = true;
    let ear = [-1, Y, 2];
    w.set(ear[0], ear[1], ear[2], Block::SculkSensor);
    let id = add(&mut life, Parrot, -3, 0);
    life.environment.owner.insert(id, owner.owner);
    life.entities[0].at[1] += 0.24;
    life.entities[0].at[0] = -2.01;
    for _ in 0..6 {
        life.tick_players(&mut w, [(&owner, &p)]);
        if mob(&life, id).at[0] >= -2. {
            break;
        }
    }
    let bird = view(&life, id);
    assert!(bird.parrot_flying());
    assert!(
        bird.at[0] >= -2. && bird.at[1] < Y as f32 + 1.,
        "{:?}",
        bird.at
    );
    for _ in 0..6 {
        life.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(life.machines.sculk_frequency(ear), 0);
    }
    life.machines
        .vibrate(&mut w, [-2, Y, 0], life.time, 1, false);
    for _ in 0..6 {
        life.tick_players(&mut w, [(&owner, &p)]);
    }
    assert_eq!(life.machines.sculk_frequency(ear), 1);
}

#[test]
fn unloaded_wing_cannot_fake_a_landing_even_across_a_checkpoint() {
    use rustcraft_voxel::ChunkPos;
    for water in [false, true] {
        let mut w = World::new(127);
        for x in 8..=20 {
            for z in 3..=14 {
                w.set(x, 180, z, Block::Stone);
                if water {
                    for y in 181..184 {
                        w.set(x, y, z, Block::Water);
                    }
                }
            }
        }
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        let player = [10., 181., 7.];
        l.entity([15.9, 182., 7.], Body::Creature(Parrot), 6);
        let id = l.entities[0].id;
        l.tick(&mut w, &[player]);
        let at = view(&l, id).at;
        assert!(view(&l, id).parrot_flying());
        assert!(at[0] > 15.75 && at[0] < 16.);
        let edge = ChunkPos::at(16, 7);
        w.unload(edge);
        for n in 2..=5 {
            if n == 4 {
                l = reload(&l);
            }
            l.tick(&mut w, &[player]);
            let e = view(&l, id);
            assert_eq!(e.at, at, "{water} {n}");
            assert!(e.parrot_flying(), "{water} {n}");
            assert!(w.loaded(edge).is_none());
        }
        w.get(16, 180, 7);
        l.tick(&mut w, &[player]);
        assert_ne!(view(&l, id).at, at);
    }
}
