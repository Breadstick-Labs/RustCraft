use super::*;
use Command::{Attack, RepeatUse, Use};
use Creature::Allay;
mod reactions;
mod resonance;

const HOME: Point = [0.5, 100., 0.5];
const NEST: Point = [0.5, 101., -1.5];

fn pen() -> (Life, World, u64) {
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut w = World::new(39);
    for x in -4..14 {
        for z in -4..2 {
            w.set(x, 99, z, Block::Stone);
            for y in 100..106 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    l.spawn_creature(NEST, Allay);
    let id = l.entities[0].id;
    (l, w, id)
}

fn actor(owner: u64, item: Option<Stack>) -> Explorer {
    let mut a = Explorer {
        owner,
        ..Default::default()
    };
    a.pack.items.belt[0] = item;
    a
}

fn press(l: &mut Life, w: &mut World, a: &mut Explorer, cmd: Command) {
    let aim = Aim {
        feet: HOME,
        direction: [0., -0.1, -0.995],
        slot: 0,
        hit: None,
        can_place: false,
    };
    l.act(w, a, aim, false, Some(cmd));
}

fn save(l: &Life) -> Life {
    let saved: Life = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    assert!(saved.valid_allays());
    saved
}

#[test]
fn sample_is_one_and_only_the_display_item_is_public() {
    let (mut l, mut w, id) = pen();
    let wool = Stack {
        id: 35,
        meta: 6,
        count: 3,
    };
    let mut a = actor(11111111, Some(wool));
    press(&mut l, &mut w, &mut a, RepeatUse);
    assert!(l.allay_sample(id).is_none());
    press(&mut l, &mut w, &mut a, Use);
    let sample = Stack { count: 1, ..wool };
    assert_eq!(l.allay_sample(id), Some(sample));
    assert_eq!(a.pack.items.belt[0], Some(Stack { count: 2, ..wool }));
    press(&mut l, &mut w, &mut a, Use);
    assert_eq!(a.pack.items.belt[0].unwrap().count, 2);
    l.families.allays.get_mut(&id).unwrap().cargo = Some(wool);
    l = save(&l);
    let entities = l.visible(HOME);
    assert_eq!(
        entities[0].allay(),
        crate::life::AllayPose {
            holding: true,
            delivering: true,
            dancing: false,
            ready: true
        }
    );
    assert_eq!(l.entities[0].form, Form::Natural);
    let mut view = l.village_view(HOME, 99, &entities);
    assert!(view.valid());
    assert!(!serde_json::to_string(&view).unwrap().contains("11111111"));
    assert_eq!(view.allay_item(id), Some(sample));
    assert_eq!(l.village_view(HOME, 99, &[]).allay_item(id), None);
    view.allay_items.push((id, sample));
    assert!(!view.valid());
    view.allay_items = vec![(id, wool)];
    assert!(!view.valid());
    let mut b = actor(7, None);
    press(&mut l, &mut w, &mut b, Use);
    assert_eq!(b.pack.items.belt[0], Some(sample));
    assert!(!l.families.liked_by(id, a.owner));
    assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [wool]);
    assert_eq!(
        save(&l).visible(HOME)[0].allay(),
        crate::life::AllayPose {
            holding: false,
            delivering: false,
            dancing: false,
            ready: true
        }
    );
}

#[test]
fn released_cargo_credits_the_last_collector_only_while_the_thrower_still_exists() {
    use crate::progress::Goal as Award;

    for gone in [false, true] {
        let (mut l, mut w, id) = pen();
        give(&mut l, Stack::one(264));
        let cargo = Stack::checked(264, 0, 3).unwrap();
        l.families.allays.get_mut(&id).unwrap().cargo = Some(cargo);
        let mut guest = actor(8, None);
        press(&mut l, &mut w, &mut guest, Use);
        assert_eq!(guest.pack.items.belt[0], Some(Stack::one(264)));
        assert!(!guest.journal.has(Award::AllayDelivery));
        l = save(&l);
        let mut first = actor(9, None);
        first.pack.items.belt.fill(Some(Stack::one(257)));
        first.pack.items.bag.fill(Some(Stack::one(257)));
        first.pack.items.belt[0] = Stack::checked(264, 0, 63);
        l.entities.last_mut().unwrap().age = 9;
        l.collect_drops(&mut first, NEST);
        assert_eq!(first.pack.items.belt[0].unwrap().count, 63);
        l.entities.last_mut().unwrap().age = 10;
        l.collect_drops(&mut first, NEST);
        assert_eq!(first.pack.items.belt[0].unwrap().count, 64);
        assert!(first.journal.has(Award::Diamonds));
        assert!(!first.journal.has(Award::AllayDelivery));
        l = save(&l);
        if gone {
            l.families.allays.remove(&id);
            l.entities.retain(|e| e.id != id);
            l.spawn_creature(NEST, Allay);
        }
        let mut last = actor(10, None);
        l.collect_drops(&mut last, NEST);
        assert_eq!(last.pack.items.belt[0], Stack::checked(264, 0, 2));
        assert_eq!(last.journal.has(Award::AllayDelivery), !gone);
    }
}

#[test]
fn a_fallen_courier_counts_until_the_last_tick_of_its_death_animation() {
    use crate::progress::Goal as Award;
    for delay in [10, 19, 20] {
        let (mut l, mut w, id) = pen();
        let item = Stack::one(264);
        give(&mut l, item);
        l.families.allays.get_mut(&id).unwrap().cargo = Some(item);
        press(&mut l, &mut w, &mut actor(8, None), Use);
        l.entities[0].health = 1;
        press(&mut l, &mut w, &mut actor(9, None), Attack);
        assert_eq!(l.defeated[0].resident.id, id);
        l.time += delay;
        l.advance_defeated(&mut w);
        l.entities.last_mut().unwrap().age = delay as u32;
        let mut collector = actor(10, None);
        l.collect_drops(&mut collector, NEST);
        assert_eq!(collector.pack.items.belt[0], Some(item));
        assert_eq!(collector.journal.has(Award::AllayDelivery), delay < 20);
    }
}

#[test]
fn owner_cannot_hit_but_another_player_can_and_death_returns_both_slots_once() {
    let (mut l, mut w, id) = pen();
    let tool = Stack {
        id: 257,
        meta: 29,
        count: 1,
    };
    let mut a = actor(0, Some(tool));
    press(&mut l, &mut w, &mut a, Use);
    assert_eq!(a.pack.items.belt[0], None);
    l.restore_local_records(7);
    a.owner = 7;
    l = save(&l);
    press(&mut l, &mut w, &mut a, Attack);
    assert_eq!(l.entities[0].health, 20);
    assert!(!l.creature_recovery.contains_key(&id));
    let spare = Stack {
        id: 257,
        meta: 73,
        count: 1,
    };
    l.families.allays.get_mut(&id).unwrap().cargo = Some(spare);
    l.entities[0].health = 1;
    let mut b = actor(8, None);
    press(&mut l, &mut w, &mut b, Attack);
    assert!(l.families.allays.is_empty());
    assert_eq!(l.encounter.consume_creature_reward(id), None);
    assert_eq!(
        save(&l).physical_stacks().collect::<Vec<_>>(),
        [tool, spare]
    );
    assert_eq!(
        l.village_view(HOME, 7, &l.visible(HOME)).allay_item(id),
        None
    );
}

#[test]
fn a_lethal_blow_spends_the_sample_and_preserves_the_spare() {
    use crate::alchemy::{Dose, Effect};
    let (mut l, mut w, id) = pen();
    let charm = Stack::one(crate::life::rescue::TOTEM);
    give(&mut l, charm);
    l.entities[0].health = 1;
    l.families.allays.get_mut(&id).unwrap().cargo = Some(charm);
    l.alchemy.absorb(
        id,
        Dose {
            effect: Effect::Poison,
            ticks: 80,
            amplifier: 0,
            splash: false,
        },
        true,
    );
    let mut l = save(&l);
    press(&mut l, &mut w, &mut actor(7, None), Attack);
    assert_eq!(l.allay_sample(id), Some(charm));
    let mut rival = actor(8, None);
    press(&mut l, &mut w, &mut rival, Attack);
    let mut l = save(&l);
    assert_eq!(l.entities[0].id, id);
    assert_eq!(l.entities[0].health, 1);
    assert_eq!(rival.journal.kills, 0);
    assert_eq!(l.allay_sample(id), None);
    assert!(l.families.liked_by(id, 7));
    assert_eq!(l.families.allays[&id].cargo, Some(charm));
    assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [charm]);
    assert!(l.alchemy.active(id, Effect::Poison).is_none());
    for (effect, ticks, amplifier) in [
        (Effect::Regeneration, 900, 1),
        (Effect::FireResistance, 800, 0),
    ] {
        let dose = l.alchemy.active(id, effect).unwrap();
        assert_eq!((dose.ticks, dose.amplifier), (ticks, amplifier));
    }
    assert_eq!(l.alchemy.damage(&l.entities[0], 5), 0);
    let mut l = save(&l);
    assert_eq!(l.alchemy.unarmored_damage(&l.entities[0], 5), 2);
    let apple = Stack::one(260);
    give(&mut l, apple);
    let mut l = save(&l);
    assert_eq!(l.allay_sample(id), Some(apple));
    assert_eq!(l.families.allays[&id].cargo, Some(charm));
    let mut guest = actor(9, None);
    press(&mut l, &mut w, &mut guest, Use);
    assert_eq!(guest.pack.items.belt[0], Some(apple));
    assert!(!l.families.liked_by(id, 7));
    assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [charm]);
}

#[test]
fn missing_legacy_state_is_safe_and_orphan_cargo_is_invalid() {
    let (mut l, mut w, id) = pen();
    assert!(!serde_json::to_string(&l).unwrap().contains("allays"));
    l = save(&l);
    let mut a = actor(99, Some(Stack::one(1)));
    a.mode = Mode::Creative;
    press(&mut l, &mut w, &mut a, Use);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(1)));
    assert_eq!(l.allay_sample(id), Some(Stack::one(1)));
    let mut invalid = save(&l);
    invalid.families.allays.get_mut(&id).unwrap().cargo = Some(Stack::one(4));
    assert!(!invalid.valid_allays());
    invalid.entities.clear();
    assert!(!invalid.valid_allays());
    l.entities[0].body = Body::Creature(Creature::Parrot);
    assert!(!l.valid_allays());
}

fn visit(l: &mut Life, w: &mut World, owner: u64, feet: Point) {
    let mut observer = Observer::at(feet);
    observer.owner = owner;
    observer.position_only = false;
    l.time += 1;
    l.wildlife_step(w, &[observer]);
}
fn give(l: &mut Life, item: Stack) {
    let mut a = actor(7, Some(item));
    assert!(l.exchange_sample(&mut a, 0, 0));
}
fn pile(l: &mut Life, item: Stack, p: Point, age: u32) {
    l.drop_stack(p, item);
    l.entities.last_mut().unwrap().age = age;
}
#[test]
fn guest_cannot_redirect_a_loaded_courier_and_delivery_lasts_one_tick_per_item() {
    let (mut l, mut w, id) = pen();
    give(&mut l, Stack::one(1));
    pile(
        &mut l,
        Stack {
            id: 1,
            meta: 0,
            count: 3,
        },
        NEST,
        10,
    );
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.families.allays[&id].cargo.unwrap().count, 3);
    assert_eq!(l.entities.len(), 1);
    l = save(&l);
    for left in [2, 1, 0] {
        visit(&mut l, &mut w, 7, HOME);
        assert_eq!(l.families.allays[&id].cargo.map_or(0, |s| s.count), left);
        assert_eq!(l.families.allays[&id].pickup_delay, 60);
        assert_eq!(l.visible(HOME)[0].mob_signal(), MobSignal::Strike(0));
        assert_eq!(l.physical_stacks().map(|s| s.count).sum::<u8>(), 4);
    }
    for n in 1..=60 {
        visit(&mut l, &mut w, 7, HOME);
        if n == 1 || n == 59 {
            l = save(&l);
        }
        assert!(l.families.allays[&id].cargo.is_none());
        assert_eq!(l.families.allays[&id].pickup_delay, 60 - n);
    }
    assert_eq!(l.physical_stacks().map(|s| s.count).sum::<u8>(), 4);
}

#[test]
fn matching_preserves_exact_stack_data_and_respects_throw_delay_and_capacity() {
    let (mut l, mut w, id) = pen();
    let wool = Stack {
        id: 35,
        meta: 7,
        count: 1,
    };
    give(&mut l, wool);
    pile(
        &mut l,
        Stack {
            id: 35,
            meta: 8,
            count: 2,
        },
        NEST,
        20,
    );
    pile(&mut l, Stack { count: 63, ..wool }, NEST, 38);
    l.pickups.toss(l.next_id, [0.; 3], 91);
    visit(&mut l, &mut w, 8, HOME);
    assert!(l.families.allays[&id].cargo.is_none());
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.families.allays[&id].cargo.unwrap().count, 63);
    let here = l.entities[0].at;
    pile(&mut l, Stack { count: 4, ..wool }, here, 20);
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(
        l.families.allays[&id].cargo,
        Some(Stack { count: 64, ..wool })
    );
    assert!(l.entities.iter().any(|e| matches!(
        e.body,
        Body::Drop(Stack {
            id: 35,
            meta: 7,
            count: 3
        })
    )));
    assert!(l.entities.iter().any(|e| matches!(
        e.body,
        Body::Drop(Stack {
            id: 35,
            meta: 8,
            count: 2
        })
    )));
    assert!(delivery::matches_sample(
        Stack::one(257),
        Stack {
            id: 257,
            meta: 17,
            count: 1
        }
    ));
    assert!(!delivery::matches_sample(
        Stack::one(373),
        Stack {
            id: 373,
            meta: 1,
            count: 1
        }
    ));
}

#[test]
fn courier_transfers_a_single_packed_home_claim_instead_of_deleting_its_contents() {
    let (mut l, mut w, id) = pen();
    let p = cell(NEST);
    let block = Block::ShulkerBox;
    give(&mut l, Stack::one(block.launch_id()));
    l.register_shulker(&w, p, block);
    l.environment.chests.get_mut(&p).unwrap()[1] = Some(Stack::one(264));
    l.detach_shulker(p, Block::Air, p);
    l.entities.last_mut().unwrap().age = 10;
    visit(&mut l, &mut w, 99, HOME);
    let item = l.families.allays[&id].cargo.unwrap();
    assert_ne!(item.meta, 0);
    assert_eq!(l.entities.len(), 1);
    let dim = crate::travel::Dimension::of(&w);
    assert!(Life::check_custody([(dim, &l)].into_iter(), std::iter::empty()).is_ok());
    l = save(&l);
    visit(&mut l, &mut w, 7, HOME);
    assert!(l.families.allays[&id].cargo.is_none());
    assert_eq!(l.shulkers.packed[&item.meta][1], Some(Stack::one(264)));
    assert!(Life::check_custody([(dim, &l)].into_iter(), std::iter::empty()).is_ok());
    assert_eq!(l.physical_stacks().filter(|s| *s == item).count(), 1);
}

#[test]
fn courier_matches_bundle_color_and_returns_each_nested_item_once_after_death() {
    let (mut l, mut w, id) = pen();
    let dim = crate::travel::Dimension::of(&w);
    let wrap = |l: &mut Life, color, item| {
        let mut cursor = Some(Stack::one(color));
        let mut slot = Some(item);
        assert!(l.bundles.click(dim, &mut cursor, &mut slot, false));
        assert_eq!(slot, None);
        cursor.unwrap()
    };
    // The same color and fullness can represent different physical bundles.
    let sample = wrap(
        &mut l,
        781,
        Stack {
            count: 5,
            ..Stack::one(266)
        },
    );
    let inner = wrap(&mut l, 780, Stack::one(264));
    let cargo = wrap(&mut l, 781, inner);
    assert_eq!(sample.bundle_weight(), cargo.bundle_weight());
    assert_ne!(sample.payload(), cargo.payload());
    give(&mut l, sample);
    pile(&mut l, Stack::one(782), NEST, 10);
    pile(&mut l, cargo, NEST, 10);
    visit(&mut l, &mut w, 99, HOME);
    l = save(&l);
    assert_eq!(l.allay_sample(id), Some(sample));
    assert_eq!(l.families.allays[&id].cargo, Some(cargo));
    let mut view = l.village_view(HOME, 99, &l.visible(HOME));
    assert_eq!(view.allay_item(id), Some(Stack::one(sample.id)));
    assert!(view.valid());
    view.allay_items[0].1 = sample;
    assert!(!view.valid());
    Life::check_custody([(dim, &l)].into_iter(), std::iter::empty()).unwrap();

    l.entities[0].health = 1;
    let mut other = actor(8, None);
    press(&mut l, &mut w, &mut other, Attack);
    assert!(l.families.allays.is_empty());
    for item in [sample, cargo, inner, Stack::one(782)] {
        assert_eq!(l.physical_stacks().filter(|s| *s == item).count(), 1);
    }
    for e in &mut l.entities {
        e.age = 10;
    }
    l.collect_drops(&mut other, NEST);
    let copy = serde_json::to_vec(&(l, other)).unwrap();
    let (mut l, mut other): (Life, Explorer) = serde_json::from_slice(&copy).unwrap();
    Life::check_custody([(dim, &l)].into_iter(), [&other].into_iter()).unwrap();
    let belt = &mut other.pack.items.belt;
    assert!(belt.contains(&Some(sample)));
    let loaded = belt.iter_mut().flatten().find(|s| **s == cargo).unwrap();
    let mut nested = l.bundles.pop(dim, loaded).unwrap();
    assert_eq!(nested, inner);
    assert_eq!(l.bundles.pop(dim, &mut nested), Some(Stack::one(264)));
    assert_eq!(l.bundles.pop(dim, &mut nested), None);
    Life::check_custody([(dim, &l)].into_iter(), [&other].into_iter()).unwrap();
}

#[test]
fn flight_changes_altitude_and_will_not_cross_walls_or_collect_through_cover() {
    let (mut l, mut w, id) = pen();
    give(&mut l, Stack::one(1));
    w.set(9, 102, -2, Block::Stone);
    let destination = [9.5, 103., -1.5];
    pile(&mut l, Stack::one(1), destination, 12);
    let mut found = false;
    for _ in 0..70 {
        visit(&mut l, &mut w, 99, HOME);
        if l.families.allays[&id].cargo.is_some() {
            found = true;
            break;
        }
    }
    assert!(found && l.entities[0].at[1] > 102., "{:?}", l.entities);
    let me = Mob::unowned(Allay, NEST, false);
    let blocked = [1.5, 101.32, -1.5];
    w.set(1, 101, -2, Block::Stone);
    w.set(0, 102, -2, Block::Stone);
    let mut me = me;
    me.at[0] = 0.8;
    me.at[1] = 101.32;
    assert_eq!(
        fly(&mut w, me, Plan::go(Goal::Follow, blocked, 0.2), 0.2),
        me.at
    );
    let (mut l, mut w, id) = pen();
    give(&mut l, Stack::one(1));
    w.set(1, 101, -2, Block::Stone);
    pile(&mut l, Stack::one(1), blocked, 10);
    visit(&mut l, &mut w, 99, HOME);
    assert!(l.families.allays[&id].cargo.is_none());
}

#[test]
fn a_non_owner_hit_interrupts_work_and_health_returns_one_point_every_ten_ticks() {
    let (mut l, mut w, id) = pen();
    give(&mut l, Stack::one(1));
    visit(&mut l, &mut w, 7, HOME);
    l.entities[0].health = 17;
    pile(&mut l, Stack::one(1), NEST, 10);
    visit(&mut l, &mut w, 7, HOME);
    assert_eq!(l.visible(HOME)[0].mob_signal(), MobSignal::Flee);
    assert!(l.families.allays[&id].cargo.is_none());
    for tick in 3..=30 {
        if tick == 17 {
            l = save(&l);
        }
        visit(&mut l, &mut w, 7, HOME);
        assert_eq!(l.entities[0].health, 17 + tick / 10);
    }
}

#[test]
fn keeper_missile_immunity_survives_reload_and_does_not_cover_a_guest_or_dispenser() {
    for source in [Some(7), Some(8), None] {
        let (mut l, mut w, id) = pen();
        give(&mut l, Stack::one(1));
        l.launch_projectile([-1.5, 101.33, -1.5], [3., 0., 0.], 262, source);
        l = save(&l);
        let a = actor(11, None);
        let mut p = Player::new(7);
        p.feet = HOME;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.entities.iter().find(|e| e.id == id).unwrap().health == 20,
            source == Some(7)
        );
    }
}

#[test]
fn follow_uses_the_actual_living_keeper_and_has_no_stale_focus_after_departure() {
    let (mut l, mut w, id) = pen();
    give(&mut l, Stack::one(1));
    let mut a = actor(7, None);
    let mut b = actor(8, None);
    b.mode = Mode::Creative;
    let mut p = Player::new(7);
    p.feet = NEST;
    p.feet[0] += 30.;
    let mut q = Player::new(8);
    q.feet = HOME;
    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
    assert!(l.entities[0].at[0] > NEST[0]);
    l = save(&l);
    l.tick_players(&mut w, [(&b, &q)]);
    assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
    a.vitals.health = 0;
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
    a.vitals.health = 20;
    a.mode = Mode::Creative;
    // Use integer coordinates to avoid rounding the boundary just inside.
    l.entities[0].at = NEST;
    p.feet = NEST;
    p.feet[0] += 64.;
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
    p.feet[0] -= 1.;
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
    assert!(l.visible(HOME)[0].aim_yaw().is_some());
}

#[test]
fn allay_healing_counts_only_simulated_turns_across_a_restart() {
    for away in [0, 1, 8, 10, 91] {
        let (mut l, mut w, id) = pen();
        give(&mut l, Stack::one(705));
        l.entities[0].health = 17;
        for _ in 0..8 {
            visit(&mut l, &mut w, 7, HOME);
        }
        for _ in 0..away {
            visit(&mut l, &mut w, 7, [384.5, 100., 0.5]);
        }
        let mut l = save(&l);
        assert_eq!(l.entities[0].health, 17);
        for turn in 9..=40 {
            visit(&mut l, &mut w, 7, HOME);
            assert_eq!(
                l.entities[0].health,
                (17 + turn / 10).min(20),
                "away {away}, active turn {turn}"
            );
            assert_eq!(l.allay_sample(id), Some(Stack::one(705)));
        }
    }
}

#[test]
fn mob_griefing_limits_new_pickups_but_never_strands_a_delivery() {
    let (mut l, mut w, id) = pen();
    let item = Stack::one(1);
    give(&mut l, item);
    pile(&mut l, item, NEST, 10);
    l.rules.mob_griefing = false;
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.families.allays[&id].cargo, None);
    assert_eq!(l.entities.len(), 2);
    l.rules.mob_griefing = true;
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.families.allays[&id].cargo, Some(item));
    assert_eq!(l.entities.len(), 1);
    l.rules.mob_griefing = false;
    l = save(&l);
    visit(&mut l, &mut w, 7, HOME);
    assert_eq!(l.families.allays[&id].cargo, None);
    assert_eq!(l.families.allays[&id].pickup_delay, 60);
    assert_eq!(l.physical_stacks().filter(|s| *s == item).count(), 2);
}
