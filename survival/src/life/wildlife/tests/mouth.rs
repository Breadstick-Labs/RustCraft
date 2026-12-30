use super::*;
use crate::alchemy::Effect;

fn restart(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

#[test]
fn fox_mouth_survives_growth_and_empties_exactly_once_on_death_or_rescue() {
    for kit in [true, false] {
        for item in [
            Stack::one(705),
            Stack {
                meta: 146,
                ..Stack::one(276)
            },
            Stack {
                meta: 2,
                ..Stack::one(344)
            },
        ] {
            let (mut l, mut w) = arena();
            let at = point(0, 0);
            l.entity(
                at,
                if kit {
                    Body::Young(Creature::Fox)
                } else {
                    Body::Creature(Creature::Fox)
                },
                10,
            );
            let id = l.entities[0].id;
            l.entities[0].age = 23998;
            l.drop_stack(at, item);
            l.entities[1].age = 10;
            ticks(&mut l, &mut w, point(-17, 0), 1);
            l = restart(&l);
            assert_eq!(l.carried(mob(&l, id)), Some(item));
            assert_eq!(matches!(mob(&l, id).body, Body::Young(_)), kit);
            ticks(&mut l, &mut w, point(-17, 0), 1);
            l = restart(&l);
            assert!(matches!(mob(&l, id).body, Body::Creature(Creature::Fox)));
            assert_eq!(l.carried(mob(&l, id)), Some(item));
            let mut victim = mob(&l, id).clone();
            rescue::hands!(l).injure(&mut victim, 10, &mut l.alchemy);
            if item.id == 705 {
                assert_eq!(victim.health, 1);
                assert!(l.alchemy.fireproof(id));
                assert!(l.carried(&victim).is_none());
                assert_eq!(l.alchemy.damage(&victim, 9), 1);
                rescue::hands!(l).injure(&mut victim, 1, &mut l.alchemy);
            }
            assert_eq!(victim.health, 0);
            l.creature_loot(&victim, 3);
            l.creature_loot(&victim, 3);
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| e.health > 0 && matches!(e.body,Body::Drop(s) if s==item))
                    .count(),
                usize::from(item.id != 705)
            );
            assert!(!l.families.fox_chew.contains_key(&id));
        }
    }
}

#[test]
fn fox_meals_pause_outside_simulation_and_honor_held_effects_across_saves() {
    for item in [322, 701, 375, 620, 650, crate::fish::PUFFER] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creature::Fox, 0, 0);
        l.entities[0].health = 10;
        l.fox_equip(id, Stack::one(item));
        l.families.fox_chew.insert(id, 599);
        ticks(&mut l, &mut w, point(200, 0), 10);
        assert_eq!(l.families.fox_chew.get(&id), Some(&599));
        let at = point(-17, 0);
        ticks(&mut l, &mut w, at, 1);
        l = restart(&l);
        assert_eq!(l.families.fox_chew.get(&id), Some(&600));
        if item == 620 {
            l.alchemy.fox_meal(id, Stack::one(375), 0);
            assert!(l.alchemy.active(id, Effect::Poison).is_some());
        }
        let before = mob(&l, id).at;
        ticks(&mut l, &mut w, at, 1);
        l = restart(&l);
        assert_eq!(
            l.carried(mob(&l, id)),
            (item == 620).then_some(Stack::one(374))
        );
        match item {
            322 | 701 => {
                assert_eq!(l.alchemy.fireproof(id), item == 701);
                assert!(l.alchemy.active(id, Effect::Regeneration).is_some());
                assert_eq!(
                    l.alchemy.active(id, Effect::Resistance).is_some(),
                    item == 701
                );
                if item == 322 {
                    ticks(&mut l, &mut w, at, 110);
                    l = restart(&l);
                    assert!(l.alchemy.active(id, Effect::Regeneration).is_none());
                }
                let fox = mob(&l, id).clone();
                assert_eq!(l.alchemy.damage(&fox, 10), if item == 322 { 6 } else { 0 });
                let mut after = restart(&l);
                if item == 322 {
                    assert_eq!(after.alchemy.damage(&fox, 1), 1);
                }
            }
            650 => assert!(dist(before, mob(&l, id).at) > 0.5),
            620 => {
                assert!(l.alchemy.active(id, Effect::Poison).is_none());
                assert!(
                    !l.entities
                        .iter()
                        .any(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(374)))
                );
            }
            _ => assert!(l.alchemy.active(id, Effect::Poison).is_some()),
        }
    }
}

#[test]
fn fox_finds_use_a_clear_route_and_one_item_cannot_feed_two_foxes() {
    for blocked in [true, false] {
        let (mut l, mut w) = arena();
        if blocked {
            for z in -10..=10 {
                for y in Y..=Y + 3 {
                    w.set(1, y, z, Block::Stone);
                }
            }
        }
        let id = add(&mut l, Creature::Fox, 0, 0);
        l.drop_stack(point(4, 0), Stack::one(388));
        ticks(&mut l, &mut w, point(-20, 0), 145);
        assert_eq!(
            l.carried(mob(&l, id)),
            (!blocked).then_some(Stack::one(388))
        );
    }
    let (mut l, mut w) = arena();
    let ids = [
        add(&mut l, Creature::Fox, 0, 0),
        add(&mut l, Creature::Fox, 0, 0),
    ];
    l.drop_stack(point(0, 0), Stack::one(260));
    l.entities[2].age = 10;
    ticks(&mut l, &mut w, point(-20, 0), 1);
    assert_eq!(
        ids.into_iter()
            .filter(|&id| l.carried(mob(&l, id)).is_some())
            .count(),
        1
    );
}

#[test]
fn fox_harvest_reserves_a_berry_only_if_free_and_respects_the_world_rule() {
    for full in [true, false] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creature::Fox, 0, 0);
        if full {
            l.fox_equip(id, Stack::one(388));
        }
        let site = [0, Y, 1];
        w.set(0, Y, 1, Block::sweet_berry_bush(3));
        l.rules.mob_griefing = false;
        l.forage_bite(&mut w, Creature::Fox, site, id);
        assert_eq!(w.get(0, Y, 1), Block::sweet_berry_bush(3));
        l.rules.mob_griefing = true;
        let mut expected = crate::mining::HarvestRoll::new(w.seed(), l.time, site).berries(3, 0);
        expected.count -= u8::from(!full);
        l.forage_bite(&mut w, Creature::Fox, site, id);
        assert_eq!(w.get(0, Y, 1), Block::sweet_berry_bush(1));
        assert_eq!(
            l.carried(mob(&l, id)),
            Some(Stack::one(if full { 388 } else { 657 }))
        );
        assert!(matches!(l.entities.last().unwrap().body,Body::Drop(s) if s==expected));
    }
}

#[test]
fn fox_harvest_releases_one_loose_glow_berry_without_replacing_the_mouthful() {
    let (initial, mut w) = arena();
    let site = [0, Y, 1];
    for age in [None, Some(9)] {
        for held in [None, Some(Stack::one(388))] {
            let mut life = initial.clone();
            let a = add(&mut life, Creature::Fox, 0, 0);
            let b = add(&mut life, Creature::Fox, 1, 0);
            if let Some(item) = held {
                life.fox_equip(a, item);
            }
            let ripe = Block::cave_vine(age, true);
            w.set(0, Y, 1, ripe);
            life.rules.mob_griefing = false;
            life.forage_bite(&mut w, Creature::Fox, site, a);
            assert_eq!(at(&mut w, site), ripe);
            assert_eq!(life.entities.len(), 2);
            life.rules.mob_griefing = true;
            life.forage_bite(&mut w, Creature::Fox, site, a);
            assert_eq!(at(&mut w, site), Block::cave_vine(age, false));
            life = restart(&life);
            life.forage_bite(&mut w, Creature::Fox, site, b);
            assert_eq!(life.carried(mob(&life, a)), held);
            assert_eq!(life.carried(mob(&life, b)), None);
            assert_eq!(life.entities.len(), 3);
            assert!(matches!(life.entities[2].body, Body::Drop(s) if s == Stack::one(199)));
        }
    }
}

#[test]
fn fox_box_has_one_owner_after_pickup_exchange_and_void_loss() {
    let (mut l, mut w) = arena();
    let at = point(0, 0);
    l.spawn_creature(at, Creature::Fox);
    let id = l.next_id;
    let p = cell(at);
    l.register_shulker(&w, p, Block::ShulkerBox);
    l.environment.chests.get_mut(&p).unwrap()[1] = Some(Stack::one(264));
    l.detach_shulker(p, Block::Air, p);
    l.entities.last_mut().unwrap().age = 10;
    let player = point(-17, 0);
    ticks(&mut l, &mut w, player, 4);
    let dim = crate::travel::Dimension::of(&w);
    let safe = |l: &Life| Life::check_custody([(dim, l)].into_iter(), std::iter::empty()).is_ok();
    let item = l.carried(mob(&l, id)).unwrap();
    assert_ne!(item.meta, 0);
    l = restart(&l);
    assert_eq!(l.entities.len(), 1);
    assert!(safe(&l));
    assert_eq!(l.shulkers.packed[&item.meta][1], Some(Stack::one(264)));
    let mut view = l.village_view(player, 99, &l.visible(player));
    assert_eq!(view.fox_item(id), Some(Stack::one(item.id)));
    assert!(view.valid());
    view.fox_items[0].1 = item;
    assert!(!view.valid());
    let mut bad = restart(&l);
    bad.drop_stack(at, item);
    assert!(!safe(&bad));
    let mut bad = restart(&l);
    bad.families.fox_chew.insert(id, 601);
    assert!(!safe(&bad));
    let mut void = restart(&l);
    void.entities[0].at[1] = w.min_y() as f32 - 65.;
    void.entities[0].health = 0;
    ticks(&mut void, &mut w, player, 1);
    assert!(void.shulkers.packed.is_empty());
    assert!(safe(&void));
    l.drop_stack(at, Stack::one(260));
    l.entities.last_mut().unwrap().age = 10;
    ticks(&mut l, &mut w, player, 1);
    l = restart(&l);
    assert!(safe(&l));
    assert_eq!(l.carried(mob(&l, id)), Some(Stack::one(260)));
    assert_eq!(l.physical_stacks().filter(|s| *s == item).count(), 1);
    assert_eq!(l.shulkers.packed[&item.meta][1], Some(Stack::one(264)));
}
