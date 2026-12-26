use super::*;

#[test]
fn water_bucket_targets_the_live_body_and_pours_back_the_exact_fish() {
    let (mut life, mut world) = tank(false);
    let mut actor = Explorer::default();
    for fish in forms() {
        life.fish_arrival(AT, fish, 2, false);
        world.set(0, 116, 0, Block::Water);
        actor.pack.items.belt[0] = Some(Stack::one(326));
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], fish.bucket(2), "{fish:?}");
        assert_eq!(at(&mut world, WATER), Block::Water);
        assert!(life.entities.is_empty() && life.valid_fish());
        world.set(0, 116, 0, Block::Air);
        actor = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)), "{fish:?}");
        assert!(at(&mut world, WATER).is_water());
        life = reload(&life);
        assert_eq!(life.entities.len(), 1);
        let e = &life.entities[0];
        let expected = Fish::release(fish.bucket(2).unwrap(), 0).unwrap();
        assert_eq!(
            (life.fish_at(e).unwrap(), e.health),
            (expected.0, u16::from(expected.1))
        );
        assert!(life.swimmers[&e.id].released);
        actor.pack.items.belt[0] = Some(Stack::one(326));
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], fish.bucket(2));
        assert!(life.entities.is_empty());
    }
}

#[test]
fn a_missed_capture_and_a_blocked_pour_are_atomic() {
    let (mut life, mut world) = tank(false);
    let mut actor = Explorer::default();
    life.fish_arrival(AT, reef(), 3, false);
    world.set(0, 117, 1, Block::Stone);
    assert_eq!(
        life.animal_target(
            &mut world,
            Aim {
                feet: FEET,
                direction: [0., -0.6, -0.8],
                hit: Some(([0, 117, 1], [0, 117, 2])),
                slot: 0,
                can_place: false
            },
            None
        ),
        None
    );
    actor.pack.items.belt[0] = Some(Stack::one(325));
    assert!(!life.capture_fish(&mut actor, 0, 0));
    assert_eq!(life.entities.len(), 1);
    let bucket = Fish::Salmon(Size::Large).bucket(1).unwrap();
    assert!(life.release_fish(&mut world, WATER, bucket).is_none());
    assert_eq!(at(&mut world, WATER), Block::Air);
    world.set(1, 116, 1, Block::Stone);
    assert!(life.release_fish(&mut world, [1, 116, 1], bucket).is_none());
    assert_eq!(at(&mut world, [1, 116, 1]), Block::Stone);
    for _ in 1..256 {
        life.entity([4.5, 116., 2.5], Body::Creature(Creature::Pig), 10);
    }
    assert!(
        life.release_fish(&mut world, [-2, 116, -2], bucket)
            .is_none()
    );
    assert_eq!(at(&mut world, [-2, 116, -2]), Block::Air);
    assert_eq!(life.entities.len(), 256);
}

#[test]
fn stored_fish_buckets_eggs_and_bottles_protect_dispenser_contents_across_reload() {
    let (mut life, mut world) = tank(false);
    world.set(0, 116, 0, Block::Dispenser);
    for s in [
        reef().bucket(1).unwrap(),
        Fish::Salmon(Size::Large).bucket(2).unwrap(),
        Stack::one(518),
        Stack {
            meta: 124,
            ..Stack::one(383)
        },
        Stack {
            meta: 8205,
            ..Stack::one(373)
        },
    ] {
        assert!(
            life.machines
                .load_dispenser(&mut world, WATER, s.id, s.meta, 1)
        );
    }
    for removed in [false, true] {
        if removed {
            life.machines.reconcile_storage(WATER, Block::Air);
        }
        let mut data = to_value(&life).unwrap();
        let protected = data["machines"].clone();
        assert!(
            serde_json::from_value::<rustcraft_voxel::machines::Machines>(protected.clone())
                .is_err()
        );
        let check = |l: &Life| l.machines.stored_stacks().collect::<Vec<_>>();
        assert_eq!(check(&reload(&life)), check(&life));
        let mut bad = protected;
        let cursor = &mut bad[1];
        let slot = if removed {
            &mut cursor["spills"][0][2]
        } else {
            &mut cursor["nodes"][0][1]["magazine"][0][1]
        };
        *slot = u64::MAX.into();
        data["machines"] = bad;
        assert!(from_value::<Life>(data).is_err());
    }
}

#[test]
fn injured_tamed_wolves_eat_fish_without_player_side_effects() {
    let (mut life, mut world) = tank(false);
    life.entity(AT, Body::Creature(Creature::Wolf), 1);
    let id = life.entities[0].id;
    let mut a = Explorer {
        owner: 7,
        ..Default::default()
    };
    life.environment.owner.insert(id, a.owner);
    for (id, hp) in [(349, 4), (350, 10), (515, 2), (516, 4), (517, 12), (518, 2)] {
        life.entities[0].health = 1;
        a.pack.items.belt[0] = Some(Stack::one(id));
        use_hand(&mut life, &mut world, &mut a);
        assert_eq!(life.entities[0].health, 1 + hp, "{id}");
        assert!(a.pack.items.belt[0].is_none());
        assert!(a.gear.effects.is_empty());
    }
}

#[test]
fn the_fisherman_accepts_whole_lots_and_keeps_the_previous_offer() {
    use villagers::Profession::{Farmer, Fisherman};
    for (id, count) in [(349, 15), (516, 13), (515, 6), (518, 4), (287, 20)] {
        let hand = Stack {
            count,
            ..Stack::one(id)
        };
        let offer = Fisherman.offer_for(Some(hand)).unwrap();
        assert_eq!(offer.buys, hand);
        assert_eq!(offer.exchange(hand, true), Some((hand, Stack::one(388))));
        let short = Stack {
            count: count - 1,
            ..hand
        };
        assert_eq!(offer.exchange(short, true), None);
        assert_eq!(
            offer.quote(true).exchange(short, false),
            Some((short, Stack::one(371)))
        );
        assert_eq!(
            Farmer.offer_for(Some(hand)).unwrap().exchange(hand, true),
            None
        );
    }
}

#[test]
fn pufferfish_hazards_milk_and_water_breathing_use_real_effect_clocks() {
    let (mut life, mut world) = tank(true);
    let mut actor = Explorer::default();
    actor.vitals.food = 14;
    actor.pack.items.belt[0] = Some(Stack::one(518));
    actor.consume_meal(0, 518, 1);
    for (effect, ticks, amplifier) in [
        (Effect::Poison, 1200, 1),
        (Effect::Nausea, 300, 0),
        (Effect::Hunger, 300, 2),
    ] {
        assert!(
            actor
                .gear
                .effects
                .iter()
                .any(|d| (d.effect, d.ticks, d.amplifier) == (effect, ticks, amplifier))
        );
    }
    actor.pack.items.belt[0] = Some(Stack::one(335));
    actor.consume_meal(0, 335, 2);
    assert!(actor.gear.effects.is_empty());
    let meta = alchemy::mix(16, 518).unwrap();
    actor.pack.items.belt[0] = Some(Stack {
        meta: meta.into(),
        ..Stack::one(373)
    });
    actor.consume_meal(0, 373, 3);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(374)));
    assert_eq!(actor.gear.active(Effect::WaterBreathing), Some(0));
    actor.vitals.air = 0;
    for t in 1..=25 {
        life.time = t;
        life.tick_actor(&mut world, &mut actor, AT, false);
    }
    assert_eq!((actor.vitals.air, actor.vitals.health), (300, 20));
    actor.gear.effects[0].ticks = 1;
    life.tick_actor(&mut world, &mut actor, AT, false);
    assert!(actor.gear.effects.is_empty());
    life.tick_actor(&mut world, &mut actor, AT, false);
    assert_eq!(actor.vitals.air, 299);
}

#[test]
fn dispenser_pulse_releases_one_live_fish_or_returns_the_untouched_bucket() {
    for blocked in [false, true] {
        let (mut life, mut world) = tank(false);
        let device = [0, 117, 0];
        let switch = [0, 118, 0];
        for (pos, b) in [(device, Block::Dispenser), (switch, Block::Lever)] {
            world.set(pos[0], pos[1], pos[2], b);
            life.machines
                .edit(&mut world, pos, [0., -1., 0.], [0, -1, 0]);
        }
        if blocked {
            world.set(0, 116, 0, Block::Stone);
        }
        let bucket = reef().bucket(2).unwrap();
        assert!(
            life.machines
                .load_dispenser(&mut world, device, bucket.id, bucket.meta, 1)
        );
        assert!(life.machines.interact(&mut world, switch, 0));
        life = reload(&life);
        for _ in 0..10 {
            life.tick(&mut world, &[FEET]);
        }
        let life = reload(&life);
        let cargo = life.machines.stored_stacks().collect::<Vec<_>>();
        if blocked {
            assert!(life.swimmers.is_empty() && cargo.is_empty());
            assert_eq!(at(&mut world, WATER), Block::Stone);
            assert_eq!(
                life.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s==bucket))
                    .count(),
                1
            );
        } else {
            assert_eq!(cargo, [(325, 0, 1)]);
            assert_eq!(at(&mut world, WATER), Block::Water);
            let live = life
                .entities
                .iter()
                .find(|e| life.fish_at(e) == Some(reef()))
                .unwrap();
            assert_eq!(live.health, 2);
            assert!(life.swimmers[&live.id].released);
        }
    }
}

#[test]
fn the_live_rod_awards_one_drop_and_experience_for_fish_and_junk() {
    use crate::furnishings::FishingLine;
    let (mut life, mut world) = tank(true);
    let mut actor = Explorer::default();
    let mut catch = BTreeSet::new();
    let mut junk = false;
    for time in 100..500 {
        life.time = time;
        life.entities.clear();
        actor.pack.items.belt[0] = Some(Stack::one(346));
        life.furnishings.lines.insert(
            actor.owner,
            FishingLine {
                hand: FEET,
                float: AT,
                cast: time - 90,
                nibble: time,
            },
        );
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(life.entities.len(), 1);
        let Body::Drop(item) = life.entities[0].body else {
            panic!("catch expected")
        };
        if matches!(item.id, 349 | 515 | 516 | 518) {
            catch.insert(item.id);
        } else {
            // The tank is one source block deep, so treasure is excluded.
            assert!(matches!(
                item.id,
                111 | 203 | 280 | 281 | 287 | 301 | 334 | 346 | 352 | 367 | 373 | 601 | 642
            ));
            assert_eq!(item.spells().level(34), 0);
            junk = true;
        }
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
        assert_eq!(
            life.encounter.view(FEET).rewards.len(),
            (time - 99) as usize
        );
        if catch.len() == 4 && junk {
            break;
        }
    }
    assert!(junk);
    assert_eq!(catch, BTreeSet::from([349, 515, 516, 518]));
}

#[test]
fn a_creative_catch_keeps_the_water_and_stores_each_fish_separately() {
    let (mut life, mut world) = tank(false);
    let mut actor = Explorer {
        mode: crate::progress::Mode::Creative,
        ..Default::default()
    };
    actor.pack.items.belt[0] = Some(Stack::one(326));
    for n in 1..=2 {
        life.fish_arrival(AT, reef(), 2, false);
        world.set(0, 116, 0, Block::Water);
        use_hand(&mut life, &mut world, &mut actor);
        assert!(life.entities.is_empty() && life.valid_fish());
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(326)));
        let items = &actor.pack.items;
        assert_eq!(
            items
                .belt
                .iter()
                .chain(&items.bag)
                .filter(|s| **s == reef().bucket(2))
                .count(),
            n
        );
    }
}

#[test]
fn a_creative_catch_in_a_full_pack_leaves_no_loose_bucket() {
    let (mut life, mut world) = tank(false);
    let mut actor = Explorer {
        mode: crate::progress::Mode::Creative,
        ..Default::default()
    };
    actor.pack.items.belt.fill(Some(Stack::one(4)));
    actor.pack.items.bag.fill(Some(Stack::one(4)));
    actor.pack.items.belt[0] = Some(Stack::one(326));
    life.fish_arrival(AT, reef(), 2, false);
    world.set(0, 116, 0, Block::Water);
    use_hand(&mut life, &mut world, &mut actor);
    assert!(life.entities.is_empty() && life.valid_fish());
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(326)));
    assert!(
        actor
            .pack
            .items
            .bag
            .iter()
            .all(|s| *s == Some(Stack::one(4)))
    );
}
