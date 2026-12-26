use super::*;
use crate::alchemy::{Delivery, Formula, Grade, Kind};

#[test]
fn a_submerged_courier_swims_out_without_going_through_a_ceiling() {
    let (mut l, mut w, id) = pen();
    for y in 101..=102 {
        w.set(0, y, -2, Block::Water);
    }
    w.set(0, 103, -2, Block::Stone);
    for _ in 0..18 {
        visit(&mut l, &mut w, 7, HOME);
        assert_eq!(l.brains[&id].plan.goal, Goal::Swim);
        assert!(l.entities[0].at[1] + 0.6 <= 103.);
    }
    assert!(l.entities[0].at[1] > 102.);
    w.set(0, 103, -2, Block::Air);
    for _ in 0..5 {
        visit(&mut l, &mut w, 7, HOME);
    }
    assert!(l.entities[0].at[1] >= 103.);
}

#[test]
fn idle_watches_use_current_visible_neighbors_and_clear_across_departures() {
    let (mut l, mut w, id) = pen();
    let mut saw_keeper = false;
    let mut saw_pause = false;
    for _ in 0..750 {
        l.entities[0].at = NEST;
        visit(&mut l, &mut w, 7, HOME);
        let plan = l.brains[&id].plan;
        saw_pause |= plan.goal == Goal::Rest;
        if plan.focus == Some(brain::Focus::Player(7)) {
            saw_keeper = true;
            assert!(l.visible(HOME)[0].aim_yaw().is_some());
            if saw_pause {
                break;
            }
        }
    }
    assert!(saw_keeper && saw_pause);
    l = save(&l);
    visit(&mut l, &mut w, 8, [12., 100., 0.]);
    assert!(l.brains[&id].plan.focus.is_none());
    l.spawn_creature([3.5, 100., -1.5], Creature::Cow);
    let cow = l.next_id;
    for i in 0..450 {
        l.entities[0].at = NEST;
        l.entities[1].at = [3.5, 100., -1.5];
        visit(&mut l, &mut w, 8, [12., 100., 0.]);
        if l.brains[&id].plan.focus == Some(brain::Focus::Creature(cow)) {
            w.set(1, 101, -2, Block::Stone);
            visit(&mut l, &mut w, 8, [12., 100., 0.]);
            assert!(l.brains[&id].plan.focus.is_none());
            return;
        }
        assert!(i < 449, "idle gaze never reached the cow");
    }
}

#[test]
fn only_the_current_keepers_instant_harm_is_ignored_for_splash_and_cloud() {
    for form in [Delivery::Splash, Delivery::Lingering] {
        for (owner, kind) in [
            (Some(7), Kind::Healing),
            (Some(7), Kind::Harming),
            (Some(8), Kind::Harming),
            (None, Kind::Harming),
        ] {
            let (mut l, mut w, _) = pen();
            give(&mut l, Stack::one(1));
            l.entities[0].health = 12;
            let flask = Formula::find(kind, Grade::Base).unwrap().stack(form);
            l.cast_bottle(NEST, [0., 1., 0.], flask, owner, [0.; 3]);
            l.impacts.push(Impact {
                projectile: l.next_id,
                item: 373,
                at: NEST,
                owner,
            });
            l.release_bottles(&mut w);
            l.impacts.clear();
            for tick in 0..=25 {
                if tick == 10 {
                    l = save(&l);
                }
                if tick != 0 {
                    l.release_bottles(&mut w);
                }
                l.alchemy.tick_protected(
                    &[],
                    &mut l.entities,
                    &l.environment.owner,
                    &l.horses,
                    &mut rescue::hands!(l),
                    &l.horde,
                );
            }
            let hp = l.entities[0].health;
            if kind == Kind::Healing {
                assert!(hp > 12);
            } else if owner == Some(7) {
                assert_eq!(hp, 12);
            } else {
                assert!(hp < 12, "{form:?} {owner:?}");
            }
        }
    }
}

#[test]
fn fatal_potions_consume_only_the_sample_before_awarding_any_kill() {
    let (mut l, mut w, id) = pen();
    let charm = Stack::one(rescue::TOTEM);
    give(&mut l, charm);
    l.families.allays.get_mut(&id).unwrap().cargo = Some(charm);
    l.entities[0].health = 1;
    let flask = Formula::find(Kind::Harming, Grade::Strong)
        .unwrap()
        .stack(Delivery::Splash);
    for (i, owner) in [7, 8, 7, 8].into_iter().enumerate() {
        l.cast_bottle(NEST, [0., 1., 0.], flask, Some(owner), [0.; 3]);
        l.impacts.push(Impact {
            projectile: l.next_id,
            item: 373,
            at: NEST,
            owner: Some(owner),
        });
        l.release_bottles(&mut w);
        l.impacts.clear();
        let kills = l.alchemy.tick_protected(
            &[],
            &mut l.entities,
            &l.environment.owner,
            &l.horses,
            &mut rescue::hands!(l),
            &l.horde,
        );
        assert_eq!(kills.len(), usize::from(i == 3));
        assert_eq!(l.entities[0].health == 0, i == 3);
        assert_eq!(l.allay_sample(id), (i == 0).then_some(charm));
        assert_eq!(l.families.allays[&id].cargo, Some(charm));
        l = save(&l);
    }
}

#[test]
fn a_previously_dead_courier_cannot_spend_a_sample_or_escape_void_loss() {
    let (mut l, mut w, id) = pen();
    let charm = Stack::one(rescue::TOTEM);
    give(&mut l, charm);
    l.entities[0].health = 0;
    l.environment.anvil_impacts.push((cell(NEST), 20));
    l.strike_anvils();
    assert_eq!(l.entities[0].health, 0);
    assert_eq!(l.allay_sample(id), Some(charm));
    l.entities[0].at[1] = w.min_y() as f32 - 65.;
    visit(&mut l, &mut w, 7, HOME);
    assert!(!l.entities.iter().any(|e| e.id == id));
    assert_eq!(l.physical_stacks().count(), 0);
}

#[test]
fn anvil_impact_restores_valid_hearts_but_rejects_forged_amounts_and_timers() {
    let (mut l, mut w, id) = pen();
    give(&mut l, Stack::one(rescue::TOTEM));
    l.entities[0].health = 1;
    l.environment.anvil_impacts.push((cell(NEST), 20));
    l.strike_anvils();
    assert_eq!(l.entities[0].health, 1);
    assert_eq!(l.allay_sample(id), None);
    let data = serde_json::to_value(&l).unwrap();
    let key = id.to_string();
    for (field, value) in [("points", 0), ("points", 9), ("ticks", 0), ("ticks", 101)] {
        let mut bad = data.clone();
        bad["alchemy"][1]["conditions"][&key]["hearts"][field] = value.into();
        assert!(serde_json::from_value::<Life>(bad).is_err());
    }
    let mut l = save(&l);
    l.environment.anvil_impacts.clear();
    visit(&mut l, &mut w, 7, HOME);
    assert!(l.families.liked_by(id, 7));
}

#[test]
fn a_witch_with_the_same_numeric_id_as_the_keeper_still_hurts_a_courier() {
    let (mut l, mut w, id) = pen();
    l.next_id = 6;
    l.spawn_creature([-2.5, 100., -1.5], Creature::Witch);
    assert_eq!(l.next_id, 7);
    give(&mut l, Stack::one(1));
    let flask = Formula::find(Kind::Harming, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    l.resolve_actions(
        &mut w,
        vec![Action::Potion([-2.5, 101.3, -1.5], [5., 0., 0.], flask, 7)],
    );
    l = save(&l);
    let a = actor(7, None);
    let mut p = Player::new(7);
    p.feet = HOME;
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(
        l.impacts
            .iter()
            .any(|hit| hit.item == 373 && hit.owner.is_none())
    );
    assert!(l.entities.iter().find(|e| e.id == id).unwrap().health < 20);
}

#[test]
fn legacy_hand_data_defaults_and_malformed_resonance_is_rejected() {
    let legacy = serde_json::json!({"hand":null,"cargo":null});
    let c: Courier = serde_json::from_value(legacy).unwrap();
    assert!(c.valid());
    assert_eq!(c.rhythm.flags(), 8);
    for (key, value) in [
        ("cooldown", serde_json::json!(6001)),
        ("note", serde_json::json!([[0, 100, 0], 601])),
        ("pending", serde_json::json!([[0, 100, 0], 7, 17])),
        ("record", serde_json::json!([0, i32::MAX, 0])),
    ] {
        let mut v = serde_json::to_value(&c).unwrap();
        v["rhythm"][key] = value;
        assert!(!serde_json::from_value::<Courier>(v).unwrap().valid());
    }
}

#[test]
fn a_lead_takes_priority_over_delivery_and_unclipping_keeps_the_reference_item() {
    let (mut l, mut w, id) = pen();
    give(&mut l, Stack::one(1));
    let mut visitor = actor(8, Some(Stack::one(420)));
    press(&mut l, &mut w, &mut visitor, Use);
    assert!(visitor.pack.items.belt[0].is_none());
    l = save(&l);
    assert_eq!(l.lead_views(&l.visible(HOME), &visitor, HOME, []).len(), 1);
    visit(&mut l, &mut w, 8, [6., 100., 0.5]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Tether);
    assert!(l.entities[0].at[0] > NEST[0]);
    l.entities[0].at = NEST;
    press(&mut l, &mut w, &mut visitor, Use);
    assert!(
        l.lead_views(&l.visible(HOME), &visitor, HOME, [])
            .is_empty()
    );
    assert_eq!(l.allay_sample(id), Some(Stack::one(1)));
    press(&mut l, &mut w, &mut visitor, Use);
    assert_eq!(visitor.pack.items.belt[0], Some(Stack::one(1)));
    assert!(l.allay_sample(id).is_none());
}

#[test]
fn two_couriers_cannot_both_claim_the_last_pile() {
    let (mut l, mut w, _) = pen();
    let apple = Stack::one(260);
    give(&mut l, apple);
    l.spawn_creature(NEST, Allay);
    assert!(l.exchange_sample(&mut actor(8, Some(apple)), 0, 1));
    pile(&mut l, Stack { count: 17, ..apple }, NEST, 15);
    visit(&mut l, &mut w, 9, HOME);
    l = save(&l);
    let total = |l: &Life| {
        l.physical_stacks()
            .filter(|s| s.id == 260)
            .map(|s| u32::from(s.count))
            .sum::<u32>()
    };
    assert_eq!(total(&l), 19);
    assert_eq!(
        l.families
            .allays
            .values()
            .filter(|c| c.cargo.is_some())
            .count(),
        1
    );
    assert_eq!(l.entities.len(), 2);
    for owner in [7, 8] {
        visit(&mut l, &mut w, owner, HOME);
    }
    assert_eq!(total(&l), 19);
}
