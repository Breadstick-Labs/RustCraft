use super::*;
use crate::alchemy::{Delivery, Effect, Formula, Grade, Kind};
use Creature::*;

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}
fn pose(l: &Life, id: u64) -> MobSignal {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
        .mob_signal()
}

#[test]
fn trader_drinks_at_dusk_then_removes_both_effects_at_dawn() {
    let (mut l, mut w) = arena();
    l.set_world_time(12521);
    let feet = point(8, 0);
    let id = add(&mut l, WanderingTrader, 0, 0);
    ticks(&mut l, &mut w, feet, 1);
    assert!(!matches!(pose(&l, id), MobSignal::Drink(_)));
    for age in 0..32 {
        ticks(&mut l, &mut w, feet, 1);
        assert_eq!(pose(&l, id), MobSignal::Drink(age));
        assert!(l.alchemy.active(id, Effect::Invisibility).is_none());
        if age == 17 {
            reload(&mut l);
        }
    }
    ticks(&mut l, &mut w, feet, 1);
    assert_eq!(
        l.alchemy.active(id, Effect::Invisibility).unwrap().ticks,
        3600
    );
    for dose in Formula::find(Kind::Swiftness, Grade::Base)
        .unwrap()
        .doses(Delivery::Drink)
    {
        l.alchemy.absorb(id, dose, true);
    }
    l.set_world_time(23476);
    ticks(&mut l, &mut w, feet, 1);
    assert!(!matches!(pose(&l, id), MobSignal::Drink(_)));
    for age in 0..32 {
        ticks(&mut l, &mut w, feet, 1);
        assert_eq!(pose(&l, id), MobSignal::Drink(age));
        assert!(l.alchemy.active(id, Effect::Invisibility).is_some());
        if age == 31 {
            reload(&mut l);
        }
    }
    ticks(&mut l, &mut w, feet, 1);
    assert!(!matches!(pose(&l, id), MobSignal::Drink(_)));
    assert!(l.alchemy.active(id, Effect::Invisibility).is_none());
    assert!(l.alchemy.active(id, Effect::Speed).is_none());
}

#[test]
fn a_started_drink_finishes_after_dawn_but_fixed_skies_never_start_one() {
    let (mut l, mut w) = arena();
    let feet = point(8, 0);
    let id = add(&mut l, WanderingTrader, 0, 0);
    l.set_world_time(23476);
    ticks(&mut l, &mut w, feet, 1);
    ticks(&mut l, &mut w, point(80, 0), 40);
    reload(&mut l);
    ticks(&mut l, &mut w, feet, 31);
    assert_eq!(pose(&l, id), MobSignal::Drink(31));
    assert_eq!(l.brains[&id].trader_hand().unwrap().id, 373);
    ticks(&mut l, &mut w, feet, 1);
    assert_eq!(
        l.alchemy.active(id, Effect::Invisibility).unwrap().ticks,
        3600
    );
    assert!(l.brains[&id].trader_hand().is_none());
    ticks(&mut l, &mut w, feet, 1);
    assert_eq!(pose(&l, id), MobSignal::Drink(0));
    assert_eq!(l.brains[&id].trader_hand(), Some(Stack::one(335)));
    for generator in [
        rustcraft_voxel::Generator::Nether,
        rustcraft_voxel::Generator::End,
    ] {
        let (mut l, mut w) = arena_in(generator);
        let id = add(&mut l, WanderingTrader, 0, 0);
        ticks(&mut l, &mut w, feet, 40);
        assert!(l.alchemy.active(id, Effect::Invisibility).is_none());
        assert!(l.brains[&id].trader_hand().is_none());
    }
}
#[test]
fn only_new_searches_are_shortened_and_the_trader_still_runs() {
    for (hidden, range, pursued) in [(true, 2, true), (true, 3, false), (false, 6, true)] {
        let (mut l, mut w) = arena();
        l.set_world_time(2000);
        let id = add(&mut l, WanderingTrader, 0, 0);
        let enemy = add(&mut l, Vindicator, range, 0);
        let conceal = |l: &mut Life| {
            for dose in Formula::find(Kind::Invisibility, Grade::Base)
                .unwrap()
                .doses(Delivery::Drink)
            {
                l.alchemy.absorb(id, dose, true);
            }
        };
        if hidden {
            conceal(&mut l);
        }
        let feet = point(-40, 0);
        ticks(&mut l, &mut w, feet, 1);
        assert_eq!(
            matches!(pose(&l, enemy), MobSignal::Follow | MobSignal::Strike(_)),
            pursued,
            "{hidden} {range}"
        );
        if !hidden {
            assert_eq!(pose(&l, id), MobSignal::Flee);
            conceal(&mut l);
            reload(&mut l);
            ticks(&mut l, &mut w, feet, 1);
            assert_eq!(pose(&l, enemy), MobSignal::Follow);
        }
        assert!(mob(&l, id).at[0] < point(0, 0)[0]);
    }
}

#[test]
fn held_drinks_are_real_full_items_with_only_the_credited_equipment_roll() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, WanderingTrader, 0, 0);
    let feet = point(8, 0);
    let potion = Formula::find(Kind::Invisibility, Grade::Base)
        .unwrap()
        .stack(Delivery::Drink);
    for item in [potion, Stack::one(335)] {
        ticks(&mut l, &mut w, feet, 1);
        reload(&mut l);
        assert!(item.valid_for_transfer());
        assert_eq!(l.brains[&id].trader_hand(), Some(item));
        let reward = |l: &Life, tick, looting| {
            loot::rewards(
                mob(l, id),
                tick,
                looting,
                &l.burning,
                l.brains.get(&id),
                &l.recovery,
                &l.jockeys,
            )[2]
            .map(|(_, item)| item)
        };
        let mut won = None;
        for tick in 0..2048 {
            let draw = mix(id.rotate_left(37) ^ tick) % 1000;
            for level in [0, 3] {
                assert_eq!(
                    reward(&l, tick, level),
                    (draw < 85 + 10 * u64::from(level)).then_some(item)
                );
            }
            if draw < 85 {
                won = Some(tick);
            }
        }
        ticks(&mut l, &mut w, feet, 32);
        assert_eq!(reward(&l, won.unwrap(), 3), None);
        l.set_world_time(2000);
    }
}

#[test]
fn trader_save_accepts_old_brains_but_rejects_impossible_drinks() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, WanderingTrader, 0, 0);
    let valid = |l: &Life| {
        Life::check_custody(
            [(crate::travel::Dimension::Overworld, l)].into_iter(),
            std::iter::empty(),
        )
        .is_ok()
    };
    ticks(&mut l, &mut w, point(8, 0), 1);
    assert!(valid(&l));
    let value = l.brains[&id].drink;
    l.brains.get_mut(&id).unwrap().drink = None;
    // A stale client decoration is never a stored hand.
    let mut stale = serde_json::to_value(&l).unwrap();
    stale["entities"][0].as_object_mut().unwrap().remove("form");
    stale["entities"][0]["fleece"] = serde_json::json!(1);
    assert!(serde_json::from_value::<Life>(stale).is_err());
    reload(&mut l);
    assert!(valid(&l));
    assert!(!l.visible(point(0, 0))[0].trader_milk());
    for bad in [(32, value.unwrap().1), (1, 65534)] {
        l.brains.get_mut(&id).unwrap().drink = Some(bad);
        reload(&mut l);
        assert!(!valid(&l));
    }
    l.brains.get_mut(&id).unwrap().drink = value;
    let brain = l.brains.remove(&id).unwrap();
    l.brains.insert(id + 1, brain);
    assert!(!valid(&l));
}

#[test]
fn a_short_external_veil_prevents_extra_potions_until_it_wears_off() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, WanderingTrader, 0, 0);
    let feet = point(8, 0);
    for mut dose in Formula::find(Kind::Invisibility, Grade::Base)
        .unwrap()
        .doses(Delivery::Drink)
    {
        dose.ticks = 3;
        l.alchemy.absorb(id, dose, true);
    }
    for _ in 0..3 {
        ticks(&mut l, &mut w, feet, 1);
        assert!(l.brains[&id].trader_hand().is_none());
    }
    assert!(l.alchemy.active(id, Effect::Invisibility).is_none());
    reload(&mut l);
    ticks(&mut l, &mut w, feet, 1);
    assert_eq!(pose(&l, id), MobSignal::Drink(0));
    ticks(&mut l, &mut w, feet, 64);
    assert!(l.brains[&id].trader_hand().is_none());
    assert_eq!(
        l.alchemy.active(id, Effect::Invisibility).unwrap().ticks,
        3568
    );
}
