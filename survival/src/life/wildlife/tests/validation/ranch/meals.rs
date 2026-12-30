use super::*;

fn animal(life: &mut Life, kind: Creature, young: bool, x: i32) -> u64 {
    life.entity(
        point(x, -2),
        if young {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        },
        kind.max_hp(),
    );
    life.entities.last().unwrap().id
}

fn fungus(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(158)
    }
}

#[test]
fn feeds_and_lookalikes_use_the_same_hand_for_hints_and_host_actions() {
    for (kind, meal, decoy) in [
        (Armadillo, 375, 319),
        (Camel, 81, 296),
        (Fox, 199, 349),
        (Fox, 657, 585),
        (Goat, 296, 124),
        (Ocelot, 349, 350),
        (Ocelot, 516, 517),
        (Panda, 203, 296),
        (Rabbit, 37, 38),
        (Rabbit, 585, 659),
        (Rabbit, 584, 296),
        (Chicken, 688, 296),
        (Pig, 585, 296),
        (Sheep, 124, 295),
        (Strider, 158, 158),
        (Hoglin, 158, 158),
    ] {
        let (food, bad) = match kind {
            Strider => (fungus(1), fungus(0)),
            Hoglin => (fungus(0), fungus(1)),
            _ => (Stack::one(meal), Stack::one(decoy)),
        };
        for mode in [Creative, Survival] {
            for young in [true, false] {
                for (item, eligible) in [(bad, false), (food, true)] {
                    // An inedible block can legitimately place behind the target.
                    // Isolate the two rays so that a previous placement cannot hide it.
                    let (mut life, mut w) = arena();
                    let id = animal(&mut life, kind, young, 0);
                    if kind == Hoglin {
                        life.wild_since.insert(id, 0);
                    }
                    life.entities[0].age = if young { 11_655 } else { 0 };
                    let (mut a, mut p) = farmer(mode);
                    p.pitch = (kind.species().dimensions(young)[1] * 0.5 - 1.62).atan2(2.);
                    a.pack.items.belt[0] = Some(item);
                    assert!(item.valid(), "{kind:?} {item:?}");
                    assert_eq!(
                        life.feeding_target_stack(&mut w, &p, None, item),
                        eligible.then_some(kind),
                        "{kind:?} {item:?}"
                    );
                    press(&mut life, &mut w, &mut a, &p, Use);
                    life = reload(&life);
                    if kind == Hoglin {
                        assert_eq!(life.wild_since.contains_key(&id), !eligible);
                    }
                    assert_eq!(
                        life.environment.love.get(&id).copied(),
                        (eligible && !young).then_some(life.time + 600),
                        "{kind:?} {mode:?} {item:?}"
                    );
                    if young {
                        let added = if !eligible {
                            0
                        } else if kind == Camel {
                            200
                        } else {
                            1220
                        };
                        assert_eq!(life.entities[0].age, 11655 + added, "{kind:?} {item:?}");
                    }
                    if eligible {
                        assert_eq!(
                            a.pack.items.belt[0],
                            (mode == Creative).then_some(item),
                            "{kind:?} {mode:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_pair_with_two_feeders_credits_the_initiator_or_the_only_recorded_feeder() {
    use crate::progress::Goal as Award;
    for missing_first in [false, true] {
        let (mut life, mut w) = arena();
        let ids = [
            animal(&mut life, Cow, false, 0),
            animal(&mut life, Cow, false, 2),
        ];
        let mut farmers = [player(7, 0).0, player(3, 2).0];
        for (index, a) in farmers.iter_mut().enumerate() {
            a.pack.items.belt[0] = Some(Stack::one(296));
            assert!(life.pet_use(a, 0, index, 296));
            assert!(a.pack.items.belt[0].is_none());
        }
        if missing_first {
            // A legacy checkpoint can have love but no recorded feeder.
            assert_eq!(life.families.forget(ids[0]), Some(7));
        }
        ticks(&mut life, &mut w, point(10, 0), 25);
        life = reload(&life);
        ticks(&mut life, &mut w, point(10, 0), 25);
        assert!(matches!(life.entities[2].body, Body::Young(Cow)));
        for (index, a) in farmers.iter_mut().enumerate() {
            life.record_progress(a, point(10, 0));
            let credited = index == usize::from(missing_first);
            assert_eq!(a.journal.has(Award::Breed), credited);
            assert_eq!(a.journal.count(Award::BreedAll), u32::from(credited));
        }
    }
}

#[test]
fn herd_birth_requires_visible_parents_and_their_habitat_after_reload() {
    let (empty, mut w) = arena();
    for (kind, item) in [
        (Armadillo, 375),
        (Camel, 81),
        (Fox, 199),
        (Goat, 296),
        (Rabbit, 37),
        (Ocelot, 349),
        (Strider, 158),
        (Panda, 203),
    ] {
        let mut life = empty.clone();
        let (mut a, _) = farmer(Survival);
        for i in 0..2 {
            animal(&mut life, kind, false, i as i32 * 3);
            if matches!(kind, Fox | Rabbit) {
                life.entities[i].paint(1);
            }
            a.pack.items.belt[0] = Some(if kind == Strider {
                fungus(1)
            } else {
                Stack::one(item)
            });
            assert!(life.pet_use(&mut a, 0, i, item));
            assert!(a.pack.items.belt[0].is_none());
        }
        // A solid divider defeats pair selection even at short range.
        for z in -7..=3 {
            for y in Y..=Y + 2 {
                w.set(1, y, z, Block::Stone);
            }
        }
        ticks(&mut life, &mut w, point(10, 0), 1);
        assert!(life.brains.values().all(|b| b.plan.goal != Goal::Court));
        for z in -7..=3 {
            for y in Y..=Y + 2 {
                w.set(1, y, z, Block::Air);
            }
        }
        if kind == Panda {
            ticks(&mut life, &mut w, point(10, 0), 1);
            assert!(life.brains.values().all(|b| b.plan.goal != Goal::Court));
            w.set(2, Y, 0, Block::Bamboo);
        }
        ticks(&mut life, &mut w, point(10, 0), 25);
        life = reload(&life);
        ticks(&mut life, &mut w, point(10, 0), 24);
        assert_eq!(life.entities.len(), 2, "{kind:?}");
        use crate::progress::Goal as Award;
        life.record_progress(&mut a, point(10, 0));
        assert!(!a.journal.has(Award::Breed));
        life.tick(&mut w, &[point(10, 0)]);
        life = reload(&life);
        assert_eq!(life.entities.len(), 3, "{kind:?} {:?}", life.entities);
        life.record_progress(&mut a, point(10, 0));
        assert!(a.journal.has(Award::Breed));
        assert_eq!(a.journal.count(Award::BreedAll), 1, "{kind:?}");
        let child = &life.entities[2];
        assert!(matches!(child.body,Body::Young(k) if k==kind));
        assert_eq!(child.health, kind.max_hp());
        if matches!(kind, Fox | Rabbit) {
            assert_eq!(child.form.coat(), 1);
        }
        assert_eq!(life.environment.cooldown.len(), 2);
        assert!(life.environment.love.is_empty());
        let extra = if kind == Strider {
            fungus(1)
        } else {
            Stack::one(item)
        };
        a.pack.items.belt[0] = Some(extra);
        assert!(life.pet_use(&mut a, 0, 0, item));
        assert_eq!(a.pack.items.belt[0], Some(extra));
        w.set(2, Y, 0, Block::Air);
    }
}

#[test]
fn warped_lure_checks_metadata_and_sight_before_following() {
    let (empty, mut w) = arena();
    for (food, wall, expected) in [
        (fungus(0), false, false),
        (fungus(1), true, false),
        (fungus(1), false, true),
    ] {
        let mut life = empty.clone();
        let id = animal(&mut life, Strider, false, 0);
        let (mut a, p) = player(7, 6);
        a.pack.items.belt[0] = Some(food);
        for y in Y..=Y + 2 {
            w.set(3, y, -1, if wall { Block::Stone } else { Block::Air });
        }
        life.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(life.brains[&id].plan.goal == Goal::Follow, expected);
        if expected {
            for _ in 0..30 {
                life.tick_players(&mut w, [(&a, &p)]);
            }
            assert!(mob(&life, id).at[0] > 1.5);
        }
    }
}

#[test]
fn new_meats_heal_a_tamed_wolf_and_a_stew_returns_one_bowl() {
    let (empty, mut w) = arena();
    for (item, hp) in [
        (367, 9),
        (411, 7),
        (412, 11),
        (413, 21),
        (423, 5),
        (424, 13),
        (364, 17),
        (365, 5),
    ] {
        let mut life = empty.clone();
        let id = animal(&mut life, Wolf, false, 0);
        life.entities[0].health = 1;
        let (mut a, p) = farmer(Survival);
        life.environment.owner.insert(id, a.owner);
        a.pack.items.belt[0] = Some(Stack::one(item));
        press(&mut life, &mut w, &mut a, &p, Use);
        assert_eq!(mob(&life, id).health, hp, "{item}");
        assert_eq!(
            a.pack.items.belt[0],
            (item == 413).then_some(Stack::one(281))
        );
        assert!(life.environment.love.is_empty());
    }
}

#[test]
fn husk_foot_is_healing_only_and_cannot_be_spent_on_a_dead_or_full_animal() {
    let (mut life, _) = arena();
    animal(&mut life, CamelHusk, false, 0);
    let (mut a, _) = farmer(Survival);
    for (health, hp) in [(32, 32), (0, 0), (1, 3), (31, 32)] {
        life.entities[0].health = health;
        a.pack.items.belt[0] = Some(Stack::one(586));
        life.pet_use(&mut a, 0, 0, 586);
        assert_eq!(a.pack.items.belt[0].is_none(), hp > health);
        assert_eq!(life.entities[0].health, hp);
        assert!(life.environment.love.is_empty());
    }
}

#[test]
fn mature_meat_uses_the_same_roll_when_burning_and_rabbit_feet_require_a_player() {
    use crate::life::loot::player_drop;
    let mut life = Life::default();
    for (kind, raw, cooked) in [(Sheep, 423, 424), (Rabbit, 411, 412)] {
        let id = animal(&mut life, kind, false, 0);
        let mut target = mob(&life, id).clone();
        let mut feet = [0; 2];
        for t in 0..512 {
            for (index, level) in [0, 3].into_iter().enumerate() {
                let mut state = Life {
                    time: t,
                    ..Life::default()
                };
                let mut hot = state.clone();
                hot.burning.insert(id, t + 1);
                if let Some((at, stack)) = player_drop(&target, t, level, &state.burning) {
                    assert_eq!(kind, Rabbit);
                    assert_eq!(at, target.at);
                    assert_eq!(stack, Stack::one(586));
                    feet[index] += 1;
                }
                state.creature_loot(&target, level);
                hot.creature_loot(&target, level);
                let mut expected = drops(&state);
                let meat = expected.iter_mut().find(|s| s.id == raw).unwrap();
                assert!((1..=1 + u8::from(kind == Sheep) + level).contains(&meat.count));
                meat.id = cooked;
                assert_eq!(drops(&hot), expected);
                assert!(expected.iter().all(|s| s.id == cooked
                    || (s.id == 35 && kind == Sheep)
                    || (s.id == 415 && kind == Rabbit && s.count <= 1 + level)));
            }
        }
        if kind == Rabbit {
            assert!(feet[0] > 0 && feet[1] > feet[0] && feet[1] < 180);
        }
        target.body = Body::Young(kind);
        for t in 0..100 {
            assert!(player_drop(&target, t, 3, &life.burning).is_none());
        }
        life.creature_loot(&target, 3);
        assert!(drops(&life).is_empty());
    }
}

#[test]
fn mixed_voice_goats_can_pass_either_voice_after_resuming_courtship() {
    let mut voices = Vec::new();
    for coats in [[(1, 0), (3, 1)], [(1, 1), (3, 0)]] {
        let (mut life, mut w) = arena();
        let (mut actor, mut player) = farmer(Survival);
        for (i, coat) in coats.into_iter().enumerate() {
            let id = animal(&mut life, Goat, false, i as i32 * 3);
            life.entities[i].form = Form::breed(Goat, coat.0, coat.1);
            player.feet = point(i as i32 * 3, 0);
            player.pitch = (Goat.species().dimensions(false)[1] * 0.5 - 1.62).atan2(2.);
            actor.pack.items.belt[0] = Some(Stack::one(296));
            press(&mut life, &mut w, &mut actor, &player, Use);
            assert!(actor.pack.items.belt[0].is_none());
            assert!(life.environment.love.contains_key(&id));
        }
        ticks(&mut life, &mut w, point(10, 0), 25);
        assert_eq!(life.entities.len(), 2);
        life = reload(&life);
        ticks(&mut life, &mut w, point(10, 0), 25);
        life = reload(&life);
        assert_eq!(life.entities.len(), 3);
        let kid = &life.entities[2];
        assert!(matches!(kid.body, Body::Young(Goat)));
        assert_eq!(kid.health, Goat.max_hp());
        assert_eq!(kid.form.coat(), 0);
        voices.push(kid.form.voice());
    }
    voices.sort_unstable();
    assert_eq!(voices, [0, 1]);
}

#[test]
fn goats_observe_the_ten_block_temptation_boundary() {
    let (empty, mut w) = arena();
    for distance in [9.99, 10., 10.01] {
        let mut life = empty.clone();
        let id = animal(&mut life, Goat, false, 0);
        let (mut a, mut p) = farmer(Survival);
        p.feet = point(0, -2);
        p.feet[0] += distance;
        a.pack.items.belt[0] = Some(Stack::one(296));
        life.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(life.brains[&id].plan.goal == Goal::Follow, distance < 10.);
    }
}

#[test]
fn foragers_need_a_clear_path_and_crop_mutations_require_live_loaded_plants() {
    for (kind, soil, ripe, part) in [
        (
            Rabbit,
            Block::Farmland,
            Block::carrots(7),
            Block::carrots(6),
        ),
        (
            Fox,
            Block::Dirt,
            Block::sweet_berry_bush(3),
            Block::sweet_berry_bush(1),
        ),
    ] {
        for blocked in [true, false] {
            let (mut l, mut w) = arena();
            let id = animal(&mut l, kind, false, 0);
            let p = [3, Y, -2];
            w.set(3, Y - 1, -2, soil);
            w.set(3, Y, -2, ripe);
            if blocked {
                for z in -10..=10 {
                    for y in Y..=Y + 2 {
                        w.set(1, y, z, Block::Stone);
                    }
                }
            }
            ticks(&mut l, &mut w, point(-10, 0), 12);
            l = reload(&l);
            assert_eq!(at(&mut w, p), ripe);
            ticks(&mut l, &mut w, point(-10, 0), 100);
            assert_eq!(
                at(&mut w, p),
                if blocked { ripe } else { part },
                "{kind:?} {blocked} {:?}",
                mob(&l, id)
            );
            assert_eq!(mob(&l, id).health, kind.max_hp());
            let loot = drops(&l);
            if kind == Fox && !blocked {
                assert!(matches!(
                    loot.as_slice(),
                    [Stack {
                        id: 657,
                        count: 1..=2,
                        meta: 0
                    }]
                ));
            } else {
                assert!(loot.is_empty());
            }
            // A second claimant cannot take another bite from the same plant.
            w.set(3, Y, -2, part);
            l.forage_bite(&mut w, kind, p, id);
            assert_eq!(drops(&l), loot);
            assert_eq!(at(&mut w, p), part);
            let pos = rustcraft_voxel::ChunkPos::at(3, -2);
            w.unload(pos);
            l.forage_bite(&mut w, kind, p, id);
            assert!(w.loaded(pos).is_none());
            assert_eq!(drops(&l), loot);
        }
    }
}

#[test]
fn an_immature_crop_and_a_different_plant_survive_replacement_before_contact() {
    let (mut l, mut w) = arena();
    let id = animal(&mut l, Rabbit, false, 0);
    let site = [3, Y, -2];
    w.set(3, Y - 1, -2, Block::Farmland);
    w.set(3, Y, -2, Block::carrots(7));
    l.tick(&mut w, &[point(-10, 0)]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Forage);
    w.set(3, Y, -2, Block::carrots(5));
    ticks(&mut l, &mut w, point(-10, 0), 85);
    assert_eq!(at(&mut w, site), Block::carrots(5));
    w.set(3, Y, -2, Block::sweet_berry_bush(3));
    l.forage_bite(&mut w, Rabbit, site, 0);
    assert_eq!(at(&mut w, site), Block::sweet_berry_bush(3));
}

#[test]
fn panda_either_parent_can_find_bamboo_and_a_cub_keeps_two_genes() {
    use pandas::Gene::*;
    for right in [false, true] {
        let (mut life, mut w) = arena();
        let (mut a, _) = farmer(Survival);
        for (index, genes) in [[Brown, Playful], [Weak, Aggressive]]
            .into_iter()
            .enumerate()
        {
            animal(&mut life, Panda, false, index as i32 * 3);
            life.families
                .newborn_panda(&mut life.entities[index], genes);
            a.pack.items.belt[0] = Some(Stack::one(203));
            assert!(life.pet_use(&mut a, 0, index, 203));
        }
        life = reload(&life);
        let edge = if right { 10 } else { -7 };
        let far = if right { 11 } else { -8 };
        w.set(far, Y, -2, Block::Bamboo);
        w.set(edge, Y + 3, -2, Block::Bamboo);
        ticks(&mut life, &mut w, point(10, 0), 1);
        assert!(life.brains.values().all(|b| b.plan.goal != Goal::Court));
        w.set(edge, Y + 2, -2, Block::Bamboo);
        ticks(&mut life, &mut w, point(10, 0), 1);
        assert!(
            life.brains.values().any(|b| b.plan.goal == Goal::Court),
            "{edge}"
        );
        w.set(2, Y, 0, Block::Bamboo);
        ticks(&mut life, &mut w, point(10, 0), 24);
        let mut replay = reload(&life);
        ticks(&mut life, &mut w, point(10, 0), 25);
        ticks(&mut replay, &mut w, point(10, 0), 25);
        for l in [&life, &replay] {
            assert_eq!(l.entities.len(), 3);
            assert!(matches!(l.entities[2].body, Body::Young(Panda)));
            let genes = l.families.pandas[&l.entities[2].id];
            assert!(
                genes.iter().any(|g| matches!(g, Brown | Playful)),
                "{genes:?}"
            );
            assert!(
                genes.iter().any(|g| matches!(g, Weak | Aggressive)),
                "{genes:?}"
            );
        }
        assert_eq!(life.families.pandas, reload(&replay).families.pandas);
    }
}

#[test]
fn fox_last_juvenile_tick_does_not_validate_a_stale_find() {
    for (young, age) in [(true, 23_998), (true, 23_999), (false, 0)] {
        let (mut life, mut w) = arena();
        let id = animal(&mut life, Fox, young, 0);
        life.entities[0].age = age;
        life.families.carried.insert(id, Stack::one(388));
        life = reload(&life);
        ticks(&mut life, &mut w, point(10, 0), 2);
        life = reload(&life);
        let e = life.entities.iter().find(|e| e.id == id).unwrap().clone();
        assert!(matches!(e.body, Body::Creature(Fox)));
        assert_eq!(life.carried(&e), (!young).then_some(Stack::one(388)));
        life.creature_loot(&e, 0);
        life.creature_loot(&e, 0);
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(388)))
                .count(),
            usize::from(!young)
        );
    }
}

#[test]
fn forest_birth_does_not_import_records_from_unallocated_ids() {
    use pandas::Gene::*;
    for kind in [Fox, Panda] {
        for young in [false, true] {
            let (mut life, _) = arena();
            let id = life.next_id.wrapping_add(1);
            if kind == Fox {
                life.families.carried.insert(id, Stack::one(388));
            } else {
                life.families.pandas.insert(id, [Normal, Brown]);
            }
            life = reload(&life);
            assert_eq!(animal(&mut life, kind, young, 0), id);
            assert!(!life.families.carried.contains_key(&id));
            assert!(!life.families.pandas.contains_key(&id));
        }
    }
}

#[test]
fn food_in_either_hand_lures_but_never_feeds_the_animal() {
    let (arena, mut w) = arena();
    for (kind, meal) in [
        (Cow, 296),
        (Chicken, 295),
        (Pig, 585),
        (Goat, 296),
        (Rabbit, 585),
        (Llama, 4099),
        (Armadillo, 375),
        (Sniffer, crate::orchard::TORCHFLOWER_SEEDS),
        (Camel, 81),
        (CamelHusk, 586),
    ] {
        let mut l = arena.clone();
        let id = animal(&mut l, kind, false, 0);
        let (mut a, mut p) = farmer(Survival);
        p.feet = point(6, -2);
        let lure = Some(Stack::one(meal));
        a.gear.offhand = lure;
        a.pack.items.belt[0] = Some(Stack::one(280));
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.goal, Goal::Follow, "{kind:?}");
        assert_eq!(a.gear.offhand, lure);
        assert!(l.environment.love.is_empty());
        a.gear.offhand = None;
        for _ in 0..10 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_ne!(l.brains[&id].plan.goal, Goal::Follow, "{kind:?}");
    }
}

#[test]
fn camel_and_sniffer_adults_stop_one_block_before_their_young() {
    let (arena, mut w) = arena();
    for (kind, meal) in [
        (Camel, 81),
        (CamelHusk, 586),
        (Sniffer, crate::orchard::TORCHFLOWER_SEEDS),
    ] {
        for young in [false, true] {
            if young && kind == CamelHusk {
                continue;
            }
            let gap = if young { 2.5 } else { 3.5 };
            for d in [gap - 0.1, gap] {
                let mut l = arena.clone();
                let id = animal(&mut l, kind, young, 0);
                let (mut a, mut p) = farmer(Survival);
                p.feet = point(0, -2);
                p.feet[0] += d;
                a.pack.items.belt[0] = Some(Stack::one(meal));
                l.tick_players(&mut w, [(&a, &p)]);
                assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
                assert_eq!(mob(&l, id).at[0] > 0.5, d == gap, "{kind:?} {young} {d}");
            }
        }
    }
}

#[test]
fn a_pacified_hoglin_refuses_courtship_but_a_calf_can_still_grow() {
    for young in [false, true] {
        let (mut life, mut w) = arena();
        let id = animal(&mut life, Hoglin, young, 0);
        life.wild_since.insert(id, 0);
        w.set(3, Y, -2, Block::WarpedFungus);
        ticks(&mut life, &mut w, point(10, 0), 1);
        assert!(life.brains[&id].pacified_hoglin(life.time));
        life = reload(&life);
        let (mut a, _) = farmer(Survival);
        let food = fungus(0);
        a.pack.items.belt[0] = Some(food);
        let age = life.entities[0].age;
        life.pet_use(&mut a, 0, 0, food.id);
        assert_eq!(a.pack.items.belt[0].is_none(), young);
        assert_eq!(life.entities[0].age > age, young);
        assert!(life.environment.love.is_empty());
        if !young {
            life.time += 200;
            life.pet_use(&mut a, 0, 0, food.id);
            assert!(a.pack.items.belt[0].is_none());
            assert!(life.environment.love.contains_key(&id));
        }
    }
}
