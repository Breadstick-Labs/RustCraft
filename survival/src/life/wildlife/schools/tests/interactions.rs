use super::*;
use crate::travel::Dimension;

// Select the caught fish for the next use. Creative keeps the water
// bucket and receives the unique caught fish in the first free slot.
fn select_catch(actor: &mut Explorer) -> Stack {
    let belt = &mut actor.pack.items.belt;
    if actor.mode == Mode::Creative {
        assert_eq!(belt[0], Some(Stack::one(326)));
        assert!(belt[1].is_some_and(|s| s.is_named_pond()));
        belt[0] = belt[1].take();
    }
    belt[0].unwrap()
}

#[test]
fn a_named_fish_waits_for_a_free_creative_slot_without_losing_its_identity() {
    let (mut life, mut world) = tank(true);
    let mut actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    life.fish_arrival(AT, reef(), 2, false);
    let id = life.next_id;
    life.names.insert(id, "Kelp".into());
    actor.pack.items.belt.fill(Some(Stack::one(326)));
    actor.pack.items.bag.fill(Some(Stack::one(326)));
    use_hand(&mut life, &mut world, &mut actor);
    assert_eq!(life.name_for(id), Some("Kelp"));
    assert_eq!(life.entities.iter().find(|e| e.id == id).unwrap().health, 2);
    assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
    life = reload(&life);
    actor.pack.items.bag[0] = None;
    use_hand(&mut life, &mut world, &mut actor);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(326)));
    let bucket = actor.pack.items.bag[0].unwrap();
    assert!(bucket.is_named_pond());
    assert_eq!(bucket.pond_display(), reef().bucket(2).unwrap());
    assert!(life.entities.is_empty());
    assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
}

fn tag_and_pack(life: &mut Life, world: &mut World, actor: &mut Explorer, name: &str) -> Stack {
    let old = life.next_id;
    actor.pack.items.belt[0] =
        life.library
            .engrave(world, Stack::one(421), TagName::new(name).unwrap());
    use_hand(life, world, actor);
    assert_eq!(life.name_for(old), Some(name));
    if let Some(tag) = actor.pack.items.belt[0].take() {
        life.discard_home(tag);
    }
    actor.pack.items.belt[0] = Some(Stack::one(326));
    use_hand(life, world, actor);
    select_catch(actor)
}

#[test]
fn named_fish_keep_their_exact_form_health_and_name_through_hand_capture_and_save() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut life, mut world) = tank(false);
        let mut actor = Explorer {
            mode,
            ..Default::default()
        };
        for (i, fish) in forms().enumerate() {
            let health = 1 + (i % 3) as u8;
            let name = format!("泳ぐ🫧 {i}");
            life.fish_arrival(AT, fish, health, false);
            let old = life.next_id;
            world.set(0, 116, 0, Block::Water);
            let bucket = tag_and_pack(&mut life, &mut world, &mut actor, &name);
            let plain = fish.bucket(health).unwrap();
            assert_eq!(bucket.pond_display(), plain);
            assert_eq!(
                crate::labels::variant_name(bucket),
                crate::labels::variant_name(plain)
            );
            assert!(bucket.has_payload() && !bucket.creative_copyable());
            assert!(Fish::release(bucket, 0).is_none());
            assert_eq!(life.name_for(old), None);
            assert!(life.entities.is_empty());
            life = reload(&life);
            actor = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
            assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
            world.set(0, 116, 0, Block::Air);
            use_hand(&mut life, &mut world, &mut actor);
            let fresh = &life.entities[0];
            assert_eq!(life.name_for(fresh.id), Some(name.as_str()));
            assert_ne!(fresh.id, old);
            let expected = Fish::release(fish.bucket(health).unwrap(), 0).unwrap().0;
            assert_eq!(
                (life.fish_at(fresh), fresh.health),
                (Some(expected), health.into())
            );
            assert!(life.swimmers[&fresh.id].released);
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
            assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
            actor.pack.items.belt[0] = Some(Stack::one(326));
            use_hand(&mut life, &mut world, &mut actor);
            select_catch(&mut actor);
            let recaptured = actor.pack.items.belt[0].take().unwrap();
            life.discard_home(recaptured);
        }
    }
}

#[test]
fn named_fish_cross_dimensions_among_distinct_holders_and_reject_corrupt_or_spent_tickets() {
    let (mut source, mut world) = tank(true);
    let (mut visitor, mut resident) = (
        Explorer::default(),
        Explorer {
            owner: 11,
            ..Default::default()
        },
    );
    source.fish_arrival(AT, Fish::Salmon(Size::Large), 1, false);
    let salmon = tag_and_pack(&mut source, &mut world, &mut visitor, "Otter");
    source.entity(AT, Body::Young(Creature::Frog), 5);
    let tadpole = tag_and_pack(&mut source, &mut world, &mut resident, "Pond");
    assert_ne!(salmon.pond_ticket(), tadpole.pond_ticket());
    let over = Dimension::Overworld;
    let end = Dimension::End;
    let mut target = Life::default();
    let mut remote = World::with_generator(78, rustcraft_voxel::Generator::RegionalEnd);
    for x in -2..=2 {
        for z in -2..=2 {
            remote.set(x, 115, z, Block::Stone);
            for y in 116..=118 {
                remote.set(x, y, z, Block::Air);
            }
        }
    }
    assert!(Life::valid_books(
        [(over, &source), (end, &target)],
        [&visitor, &resident]
    ));
    let id = salmon.pond_ticket().unwrap().to_string();
    let mut corrupt = to_value(&source).unwrap();
    corrupt["library"]["pond"][&id]["name"] = "x".repeat(51).into();
    assert!(from_value::<Life>(corrupt).is_err());
    let mut corrupt = to_value(&source).unwrap();
    corrupt["library"]["pond"][&id]["bucket"]["meta"]["aquatic_item"] = 0.into();
    let corrupt = from_value::<Life>(corrupt).unwrap();
    assert!(!Life::valid_books(
        [(over, &corrupt), (end, &target)],
        [&visitor, &resident]
    ));
    visitor.ender[0] = visitor.pack.items.belt[0].take();
    visitor.journey.teleported(end);
    assert!(!Life::valid_books(
        [(over, &source), (end, &target)],
        [&visitor, &resident]
    ));
    target.bring_homes(source.take_homes(&visitor));
    source = reload(&source);
    target = reload(&target);
    visitor = serde_json::from_slice(&serde_json::to_vec(&visitor).unwrap()).unwrap();
    assert!(source.exact_home(tadpole) && !source.exact_home(salmon));
    assert!(target.exact_home(salmon) && !target.exact_home(tadpole));
    assert!(
        Life::check_custody(
            [(over, &source), (end, &target)].into_iter(),
            [&visitor, &resident].into_iter()
        )
        .is_ok()
    );
    visitor.pack.items.belt[0] = visitor.ender[0].take();
    resident.pack.items.bag[0] = Some(salmon);
    assert!(!Life::valid_books(
        [(over, &source), (end, &target)],
        [&visitor, &resident]
    ));
    resident.pack.items.bag[0] = None;

    // A validly shaped item with altered health or identity has no custody.
    for forged in [
        Stack {
            meta: salmon.meta ^ (1 << 13),
            ..salmon
        },
        salmon.with_pond_ticket(tadpole.pond_ticket().unwrap()),
        Fish::Cod
            .bucket(1)
            .unwrap()
            .with_pond_ticket(salmon.pond_ticket().unwrap()),
    ] {
        assert!(forged.valid() && !target.exact_home(forged));
        visitor.pack.items.belt[0] = Some(forged);
        use_hand(&mut target, &mut remote, &mut visitor);
        assert_eq!(visitor.pack.items.belt[0], Some(forged));
        assert!(!Life::valid_books(
            [(over, &source), (end, &target)],
            [&visitor, &resident]
        ));
    }
    assert!(target.entities.is_empty());
    assert_eq!(remote.loaded_block(WATER), Some(Block::Air));
    assert!(
        target
            .release_fish(&mut remote, [5000, WATER[1], 5000], salmon)
            .is_none()
    );
    assert!(remote.loaded_block([5000, WATER[1], 5000]).is_none());
    visitor.pack.items.belt[0] = Some(salmon);
    remote.set(1, 116, 0, Block::Stone);
    use_hand(&mut target, &mut remote, &mut visitor);
    assert!(target.entities.is_empty() && target.exact_home(salmon));
    assert_eq!(visitor.pack.items.belt[0], Some(salmon));
    assert_eq!(remote.loaded_block(WATER), Some(Block::Air));
    remote.set(1, 116, 0, Block::Air);
    use_hand(&mut target, &mut remote, &mut visitor);
    let fresh = &target.entities[0];
    assert_eq!(target.fish_at(fresh), Some(Fish::Salmon(Size::Large)));
    assert_eq!(fresh.health, 1);
    assert_eq!(target.name_for(fresh.id), Some("Otter"));
    target.entities[0].at = [-2.5, 116., 0.5];
    remote.set(0, 116, 0, Block::Air);
    visitor.pack.items.belt[0] = Some(salmon);
    use_hand(&mut target, &mut remote, &mut visitor);
    assert_eq!(target.entities.len(), 1);
    assert_eq!(remote.loaded_block(WATER), Some(Block::Air));
    assert_eq!(visitor.pack.items.belt[0], Some(salmon));
    assert!(!Life::valid_books(
        [(over, &source), (end, &target)],
        [&visitor, &resident]
    ));
}

#[test]
fn named_fish_dispense_once_or_eject_intact_after_restart() {
    for blocked in [false, true] {
        let (mut life, mut world) = tank(true);
        let mut actor = Explorer {
            mode: Mode::Creative,
            ..Default::default()
        };
        life.fish_arrival(AT, reef(), 2, false);
        let packed = tag_and_pack(&mut life, &mut world, &mut actor, "Kelp");
        let device = WATER;
        let switch = [0, 117, 0];
        let outlet = [0, 116, -1];
        // Keep the lever above the waterline. A washed-off lever would
        // add a second drop unrelated to the dispenser's contents.
        for x in -3..=3 {
            for z in -3..=3 {
                world.set(x, 117, z, Block::Air);
            }
        }
        for (p, block) in [(device, Block::Dispenser), (switch, Block::Lever)] {
            world.set(p[0], p[1], p[2], block);
            life.machines.edit(&mut world, p, [0., 0., -1.], [0, -1, 0]);
        }
        if blocked {
            world.set(0, 116, -1, Block::Stone);
        }
        let aim = Aim {
            feet: FEET,
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((device, [0, 116, 1])),
            can_place: true,
        };
        life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(
            life.machines.dispenser_stacks(device).collect::<Vec<_>>(),
            [(packed.id, packed.meta, 1)]
        );
        let dim = Dimension::Overworld;
        assert!(Life::valid_books([(dim, &life)], [&actor]));
        life.machines.interact(&mut world, switch, 0);
        for tick in 0..8 {
            life.tick(&mut world, &[FEET]);
            if tick == 1 {
                life = reload(&life);
            }
        }
        assert!(Life::valid_books([(dim, &life)], [&actor]));
        assert_eq!(life.entities.len(), 1);
        let e = &life.entities[0];
        if blocked {
            assert!(matches!(e.body, Body::Drop(item) if item == packed));
            assert!(life.exact_home(packed));
            assert_eq!(world.loaded_block(outlet), Some(Block::Stone));
        } else {
            assert_eq!(life.fish_at(e), Some(reef()));
            assert_eq!(e.health, 2);
            assert_eq!(life.name_for(e.id), Some("Kelp"));
            assert!(!life.exact_home(packed));
        }
        assert_eq!(
            life.machines.take_dispenser_if(device, |_, _| true),
            (!blocked).then_some((325, 0))
        );
    }
}

#[test]
fn axolotl_feeding_validates_and_spends_named_fish_once() {
    for mode in [Mode::Creative, Mode::Survival] {
        let (mut life, mut world) = tank(true);
        let mut actor = Explorer {
            mode,
            ..Default::default()
        };
        life.fish_arrival(AT, reef(), 2, false);
        let packed = tag_and_pack(&mut life, &mut world, &mut actor, "Reef");
        life.entity(AT, Body::Creature(Creature::Axolotl), 14);
        let pet = life.next_id;
        let dim = Dimension::Overworld;
        let forged = packed.with_pond_ticket(packed.pond_ticket().unwrap() + 4);
        actor.pack.items.belt[0] = Some(forged);
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], Some(forged));
        assert!(!life.environment.love.contains_key(&pet));
        assert!(life.exact_home(packed));

        let plain = reef().bucket(3).unwrap();
        actor.pack.items.bag[0] = Some(packed);
        actor.pack.items.belt[0] = Some(plain);
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(
            actor.pack.items.belt[0],
            Some(if mode == Mode::Creative {
                plain
            } else {
                Stack::one(326)
            })
        );
        assert!(life.environment.love.contains_key(&pet));
        assert!(Life::valid_books([(dim, &life)], [&actor]));

        actor.pack.items.belt[0] = actor.pack.items.bag[0].take();
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], Some(packed));
        assert!(life.exact_home(packed));
        life.environment.love.remove(&pet);
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(326)));
        assert!(life.environment.love.contains_key(&pet));
        assert!(!life.exact_home(packed));
        assert!(Life::valid_books([(dim, &life)], [&actor]));

        life.environment.love.remove(&pet);
        actor.pack.items.belt[0] = Some(packed);
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], Some(packed));
        assert!(!life.environment.love.contains_key(&pet));
    }
}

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
        assert!(actor.journal.has(crate::progress::Goal::FishBucket));
        assert!(!actor.journal.has(crate::progress::Goal::CatchFish));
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
    assert!(!life.capture_fish(&world, &mut actor, 0, 0));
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
        actor.journal = Default::default();
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(life.entities.len(), 1);
        let Body::Drop(item) = life.entities[0].body else {
            panic!("catch expected")
        };
        assert_eq!(
            actor.journal.has(crate::progress::Goal::CatchFish),
            matches!(item.id, 349 | 515 | 516 | 518)
        );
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
