use super::*;
use Creature::*;

#[test]
fn each_farm_species_visits_its_own_habitat_and_pauses_there() {
    for (kind, block, x, y) in [
        (Sheep, Block::Grass, 3, Y - 1),
        (Cow, Block::Water, 4, Y - 1),
        (Pig, Block::Dirt, 3, Y - 1),
        (Chicken, Block::TallGrass, 3, Y),
        (Mooshroom, Block::Mycelium, 3, Y - 1),
    ] {
        let (mut life, mut w) = arena();
        w.set(x, y, 0, block);
        let id = add(&mut life, kind, 0, 0);
        let viewer = point(-12, 0);
        life.tick(&mut w, &[viewer]);
        let plan = life.brains[&id].plan;
        assert_eq!(plan.goal, Goal::Forage, "{kind:?}");
        assert_eq!(cell(plan.destination), [3, Y, 0], "{kind:?}");
        let travel = (3. / plan.speed).ceil() as usize;
        ticks(&mut life, &mut w, viewer, travel);
        let arrival = mob(&life, id).at;
        assert!(dist(arrival, point(3, 0)) < 0.03, "{kind:?} at {arrival:?}");
        ticks(&mut life, &mut w, viewer, 8);
        assert_eq!(mob(&life, id).at, arrival);
        assert_eq!(w.get(x, y, 0), block);
        ticks(&mut life, &mut w, viewer, 85);
        assert_ne!(mob(&life, id).at, arrival, "{kind:?} stayed forever");
    }
}

#[test]
fn food_draws_each_farm_species_and_young_follow_an_adult_until_they_grow() {
    for (food, kinds) in [
        (296, &[Sheep, Cow, Mooshroom][..]),
        (295, &[Chicken][..]),
        (crate::alchemy::CARROT, &[Pig][..]),
    ] {
        let (mut life, mut w) = arena();
        let (mut farmer, p) = player(4, 7);
        farmer.pack.items.belt[0] = Some(Stack::one(food));
        let mut animals = vec![];
        for (i, kind) in kinds.iter().copied().enumerate() {
            let z = i as i32 - kinds.len() as i32 / 2;
            let adult = add(&mut life, kind, 0, z);
            life.entity(point(-6, z), Body::Young(kind), 8);
            animals.push((adult, life.entities.last().unwrap().id));
        }
        for _ in 0..40 {
            life.tick_players(&mut w, [(&farmer, &p)]);
        }
        for &(adult, child) in &animals {
            assert!(
                mob(&life, adult).at[0] > 3.,
                "{:?} {:?}",
                mob(&life, adult).body,
                mob(&life, adult).at
            );
            assert!(mob(&life, child).at[0] > -2.);
            assert_eq!(life.brains[&child].plan.goal, Goal::Follow);
        }
        for e in &mut life.entities {
            e.age = DAY as u32;
        }
        farmer.pack.items.belt[0] = None;
        for _ in 0..10 {
            life.tick_players(&mut w, [(&farmer, &p)]);
        }
        for (adult, child) in animals {
            assert!(matches!(mob(&life, child).body, Body::Creature(_)));
            assert_ne!(life.brains[&adult].plan.goal, Goal::Follow);
        }
    }
}

#[test]
fn threat_scatters_the_local_flock_and_the_alarm_wears_off() {
    let (mut life, mut w) = arena();
    let near = add(&mut life, Sheep, 2, 0);
    let flock = add(&mut life, Sheep, 3, 2);
    let distant = add(&mut life, Sheep, 15, 0);
    let (mut actor, p) = player(1, 0);
    life.act(
        &mut w,
        &mut actor,
        Aim {
            feet: p.feet,
            direction: [0.90, -0.435, 0.],
            ..aim(0.)
        },
        false,
        Some(Command::Attack),
    );
    ticks(&mut life, &mut w, p.feet, 15);
    for id in [near, flock] {
        assert_eq!(life.brains[&id].plan.goal, Goal::Flee);
        assert!(mob(&life, id).at[0] > 4.);
    }
    assert!(life.brains[&distant].alarm.is_none());
    ticks(&mut life, &mut w, p.feet, 60);
    assert!(life.brains[&flock].alarm.is_none());
}

#[test]
fn wild_wolves_stalk_sheep_while_tamed_wolves_obey_their_own_player_and_defend_them() {
    let (mut life, mut w) = arena();
    let wild = add(&mut life, Wolf, 0, 0);
    let sheep = add(&mut life, Sheep, 4, 0);
    // Acquisition is periodic. Time the pursuit from the first real lock.
    assert!((0..60).any(|_| {
        ticks(&mut life, &mut w, point(-10, 0), 1);
        life.brains[&wild].plan.focus == Some(brain::Focus::Creature(sheep))
    }));
    let start = mob(&life, wild).at[0];
    ticks(&mut life, &mut w, point(-10, 0), 12);
    assert!(mob(&life, wild).at[0] > start + 1.5);
    assert!(mob(&life, sheep).at[0] > 5.5);
    let (mut owner, mut p) = player(31, -8);
    let (other, q) = player(29, 3);
    life.environment.owner.insert(wild, owner.owner);
    life.environment.sitting.insert(wild);
    let waiting = mob(&life, wild).at;
    for _ in 0..20 {
        life.tick_players(&mut w, [(&other, &q), (&owner, &p)]);
    }
    assert_eq!(mob(&life, wild).at, waiting);
    life.environment.sitting.remove(&wild);
    p.feet[0] = mob(&life, wild).at[0] - 10.5;
    for _ in 0..40 {
        life.tick_players(&mut w, [(&other, &q), (&owner, &p)]);
    }
    assert!(mob(&life, wild).at[0] < -2.);
    let zombie = add(&mut life, Zombie, -6, 0);
    let [x, y, z] = p.feet;
    life.entities.last_mut().unwrap().at = [x + 1., y, z];
    life.tick_players(&mut w, [(&other, &q), (&owner, &p)]);
    assert_ne!(life.brains[&wild].plan.goal, Goal::Pursue);
    assert_eq!(mob(&life, zombie).health, 20);
    for _ in 0..30 {
        life.tick_players(&mut w, [(&other, &q), (&owner, &p)]);
        life.tick_actor(&mut w, &mut owner, p.feet, false);
    }
    assert!(owner.vitals.health < 20);
    assert!(mob(&life, zombie).health < 20);
}

#[test]
fn villagers_flee_while_a_zombie_prioritizes_a_visible_player() {
    let (mut life, mut w) = arena();
    let resident = add(&mut life, Villager, 0, 0);
    w.set(3, Y + 3, 0, Block::Planks);
    let viewer = point(-10, 0);
    ticks(&mut life, &mut w, viewer, 45);
    assert_eq!(cell(mob(&life, resident).at), [3, Y, 0]);
    let zombie = add(&mut life, Zombie, 0, 0);
    ticks(&mut life, &mut w, viewer, 15);
    assert_eq!(life.brains[&resident].plan.goal, Goal::Flee);
    assert!(mob(&life, resident).at[0] > 4.);
    assert!(mob(&life, zombie).at[0] < 0.);
}

#[test]
fn squid_swim_at_multiple_depths_stay_in_water_and_strand_when_the_pool_drains() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Squid, 0, 0);
    let fill = |w: &mut World, block| {
        for x in -4..=4 {
            for z in -4..=4 {
                for y in Y..=Y + 3 {
                    w.set(x, y, z, block);
                }
            }
        }
    };
    fill(&mut w, Block::Water);
    let mut highest = 0.;
    let mut lateral = 0.;
    let viewer = point(8, 0);
    for _ in 0..180 {
        life.tick(&mut w, &[viewer]);
        let at = mob(&life, id).at;
        assert!(terrain::water(super::at(&mut w, cell(at))));
        highest = f32::max(highest, at[1]);
        lateral = f32::max(lateral, (at[0] - 0.5).hypot(at[2] - 0.5));
    }
    assert!(highest > Y as f32 + 1. && lateral > 1.);
    fill(&mut w, Block::Air);
    ticks(&mut life, &mut w, viewer, 40);
    assert_eq!(mob(&life, id).health, 20);
}

#[test]
fn squid_air_counts_active_contact_and_not_the_world_clock() {
    let (base, mut w) = arena();
    let viewer = point(8, 0);
    for phase in [0, 19] {
        let mut l = base.clone();
        l.time = phase;
        l.entity(point(0, 0), Body::Creature(Squid), 10);
        let id = l.entities[0].id;
        ticks(&mut l, &mut w, viewer, 319);
        assert_eq!(mob(&l, id).health, 10);
        let mut bad = serde_json::to_value(&l).unwrap();
        bad["brains"][id.to_string()]["squid_dry"] = 320.into();
        assert!(serde_json::from_value::<Life>(bad).is_err());
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for _ in 0..25 {
            l.tick(&mut w, &[]);
        }
        assert_eq!(mob(&l, id).health, 10);
        l.tick(&mut w, &[viewer, viewer]);
        assert_eq!(mob(&l, id).health, 8);
        let mut stranded = l.clone();
        ticks(&mut stranded, &mut w, viewer, 79);
        assert_eq!(mob(&stranded, id).health, 2);
        stranded.tick(&mut w, &[viewer]);
        assert!(stranded.entities.iter().all(|e| e.id != id));
        let encounter = serde_json::to_value(&stranded.encounter).unwrap();
        assert!(encounter["rewards"].as_array().unwrap().is_empty());
        ticks(&mut l, &mut w, viewer, 19);
        assert_eq!(mob(&l, id).health, 8);
        w.set(0, Y, 0, Block::WaterFlow7);
        l.tick(&mut w, &[viewer]);
        assert_eq!(mob(&l, id).health, 8);
        assert!(
            serde_json::to_value(&l).unwrap()["brains"][id.to_string()]
                .get("squid_dry")
                .is_none()
        );
        w.set(0, Y, 0, Block::Air);
        ticks(&mut l, &mut w, viewer, 379);
        assert_eq!(mob(&l, id).health, 2);
        l.tick(&mut w, &[viewer]);
        assert!(l.entities.iter().all(|e| e.id != id));
        assert!(
            l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s.id == 601))
        );
    }
}

#[test]
fn golems_patrol_leave_snow_and_throw_only_at_visible_hostiles() {
    let (mut life, mut w) = arena();
    let golem = add(&mut life, SnowGolem, 0, 0);
    let pig = add(&mut life, Pig, 3, 2);
    let zombie = add(&mut life, Zombie, 10, 0);
    let viewer = point(20, 0);
    ticks(&mut life, &mut w, viewer, 55);
    assert_eq!(mob(&life, zombie).health, 20);
    assert_eq!(mob(&life, pig).health, 20);
    assert!(mob(&life, golem).at[0] > 1.);
    assert!((0..=4).any(|x| w.get(x, Y, 0) == Block::SnowLayer));
}

#[test]
fn tamed_wolf_can_regroup_on_level_ground_but_not_when_sitting_or_abandoned() {
    let (mut life, mut w) = arena();
    let wolf = add(&mut life, Wolf, -22, 0);
    let (owner, p) = player(99, 20);
    let (stranger, q) = player(81, 10);
    life.environment.owner.insert(wolf, owner.owner);
    life.tick_players(&mut w, [(&stranger, &q)]);
    let initial = mob(&life, wolf).at;
    assert_eq!(initial, point(-22, 0));
    life.environment.sitting.insert(wolf);
    life.tick_players(&mut w, [(&owner, &p), (&stranger, &q)]);
    assert_eq!(initial, mob(&life, wolf).at);
    life.environment.sitting.remove(&wolf);
    life.tick_players(&mut w, [(&owner, &p), (&stranger, &q)]);
    let arrived = mob(&life, wolf).at;
    assert!(dist(arrived, p.feet) < 9.);
    assert_eq!(arrived[1], Y as f32);
}

#[test]
fn hatched_sniffer_digs_one_ancient_seed_only_after_growing_up() {
    use crate::orchard::{PITCHER_POD, TORCHFLOWER_SEEDS};

    let (mut life, mut w) = arena();
    for x in -12..=12 {
        for z in -10..=10 {
            w.set(x, Y - 1, z, Block::MossBlock);
        }
    }
    let viewer = point(-9, 0);
    life.growth_players = vec![viewer];
    assert!(life.change(&mut w, [0, Y, 0], Block::SnifferEgg));
    for t in 1..=3 * 4299 {
        life.time += 1;
        life.advance_incubation(&mut w);
        if !life.entities.is_empty() {
            assert!(t >= 12_000);
            break;
        }
    }
    let id = life.entities[0].id;
    assert!(matches!(mob(&life, id).body, Body::Young(Sniffer)));
    ticks(&mut life, &mut w, viewer, 300);
    assert_eq!(life.entities.len(), 1);
    life.entities[0].age = Sniffer.growth_ticks() - 1;
    ticks(&mut life, &mut w, viewer, 500);
    assert!(matches!(mob(&life, id).body, Body::Creature(Sniffer)));
    let seeds: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(stack) if matches!(stack.id, PITCHER_POD | TORCHFLOWER_SEEDS) => Some(stack),
            _ => None,
        })
        .collect();
    assert_eq!(seeds.len(), 1);
    assert!([Stack::one(PITCHER_POD), Stack::one(TORCHFLOWER_SEEDS)].contains(&seeds[0]));
}

#[test]
fn rabbit_birth_can_choose_the_local_coat_instead_of_either_parent() {
    let (mut prepared, mut w) = arena();
    let first = add(&mut prepared, Rabbit, 0, 0);
    let second = add(&mut prepared, Rabbit, 1, 0);
    let habitat = w.habitat(0, Y, 0);
    // Pick two coats that do not occur in the current region.
    let coats = if spawn::regional_coat(Rabbit, habitat, 0) == 1 {
        [0, 2]
    } else {
        [1, 3]
    };
    for (index, coat) in coats.into_iter().enumerate() {
        prepared.entities[index].paint(coat);
        prepared
            .environment
            .love
            .insert(prepared.entities[index].id, 600);
    }
    ticks(&mut prepared, &mut w, point(12, 0), 49);
    assert_eq!(prepared.entities.len(), 2);
    let saved = serde_json::to_vec(&prepared).unwrap();
    let mut counts = [0; 3];
    // Replay the final courtship tick for all combinations of the two
    // parent choices and twenty chances of a habitat-dependent coat.
    let seed = w.seed() ^ first.rotate_left(31) ^ second.rotate_left(17);
    for slot in 0..40 {
        let tick = (50..600)
            .find(|&tick| mix(seed ^ tick) % 40 == slot)
            .unwrap();
        let mut life: Life = serde_json::from_slice(&saved).unwrap();
        life.time = tick - 1;
        life.tick(&mut w, &[point(12, 0)]);
        let life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let child = life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Young(Rabbit)))
            .unwrap();
        assert!(
            life.visible(point(12, 0))
                .iter()
                .any(|e| e.id == child.id && e.form.coat() == child.form.coat())
        );
        let class = coats
            .iter()
            .position(|c| *c == child.form.coat())
            .unwrap_or(2);
        if class == 2 {
            assert_eq!(
                child.form.coat(),
                spawn::regional_coat(Rabbit, habitat, mix(seed ^ tick) / 40)
            );
        }
        counts[class] += 1;
    }
    assert_eq!(counts, [19, 19, 2]);
}

#[test]
fn a_baby_rabbit_follows_food_without_following_an_unrelated_adult() {
    let (empty, mut w) = arena();
    for distance in [3, 9, 17] {
        for carrot in [false, true] {
            let mut life = empty.clone();
            let (mut farmer, p) = player(8, -7);
            farmer.pack.items.belt[0] = carrot.then_some(Stack::one(crate::alchemy::CARROT));
            life.entity(point(0, 0), Body::Young(Rabbit), Rabbit.max_hp());
            let baby = life.next_id;
            add(&mut life, Rabbit, distance, 0);
            life.tick_players(&mut w, [(&farmer, &p)]);
            let plan = life.brains[&baby].plan;
            if carrot {
                assert_eq!(plan.goal, Goal::Follow);
                assert_eq!(plan.destination, p.feet);
            } else {
                assert!(
                    !matches!(plan.goal, Goal::Follow | Goal::Gather),
                    "{distance} {plan:?}"
                );
            }
        }
    }
}
