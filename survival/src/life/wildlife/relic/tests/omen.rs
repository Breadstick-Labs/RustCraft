use super::*;
use crate::labels::{self, tooltip};
use rustcraft_voxel::Generator;

#[test]
fn an_omen_retires_the_saddle_and_old_pending_releases_can_resume() {
    use crate::travel::Dimension::Overworld;
    for ridden in [false, true] {
        let (mut l, mut w, mut a) = (Life::default(), World::new(64), player(33));
        for x in 0..16 {
            for z in 0..16 {
                w.set(x, 115, z, Block::Stone);
            }
        }
        assert!(l.change(&mut w, P, Block::TrialSpawner));
        a.pack.items.belt[0] = Some(Stack {
            meta: 90,
            ..Stack::one(383)
        });
        l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
        let watch = [observer(33)];
        for _ in 0..41 {
            step(&mut l, &mut w, &watch);
        }
        let pig = &l.entities[0];
        assert!(matches!(pig.body, Body::Creature(Creature::Pig)));
        let id = pig.id;
        let seat = ridden.then_some((33, l.time));
        l.saddles.insert(id, seat);
        l.relics.omens.insert(
            33,
            Omen {
                trial_until: 1000,
                ..Omen::default()
            },
        );
        step(&mut l, &mut w, &watch);
        assert!(l.entities.iter().all(|e| e.id != id));
        assert!(!l.saddles.contains_key(&id));
        // A 1.5.5 save could land after retirement, before the saddle pass.
        l.saddles.insert(id, seat);
        reload(&mut l, &mut w);
        let checked = |l: &Life| Life::check_actors([(Overworld, l)].into_iter());
        assert!(checked(&l).unwrap().is_empty());
        l.reconcile_saddles();
        assert!(l.saddles.is_empty() && drops(&l).is_empty());
        checked(&l).unwrap();
        for bad in [0, l.next_id + 1] {
            l.saddles.insert(bad, seat);
            assert!(checked(&l).is_err());
            l.saddles.remove(&bad);
        }
        l.saddles.insert(id, Some((33, l.time + 1)));
        assert!(checked(&l).is_err());
    }
}

fn bottle(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(677)
    }
}

#[test]
fn bottle_amplifier_is_bounded_visible_and_preserved() {
    let mut a = player(1);
    for (meta, rank) in ["", " II", " III", " IV", " V"].into_iter().enumerate() {
        let s = bottle(meta as u64);
        assert!(s.valid(), "{s:?}");
        assert_eq!(s.damage(), 0);
        assert_eq!(a.pack.items.insert(Stack { count: 63, ..s }), None);
        assert_eq!(a.pack.items.insert(s), None);
        assert_eq!(a.pack.items.belt[meta], Some(Stack { count: 64, ..s }));
        let saved = serde_json::to_vec(&s).unwrap();
        assert_eq!(serde_json::from_slice::<Stack>(&saved).unwrap(), s);
        let name = format!("Ominous Bottle{rank}");
        assert_eq!(labels::name(Some(s)), name);
        let lot = a.pack.items.belt[meta].unwrap();
        assert_eq!(labels::name(Some(lot)), format!("{name} ×64"));
        assert_eq!(tooltip::trade_label(lot), format!("{name} ×64"));
        let tip = tooltip::describe(s, Default::default());
        assert_eq!(tip.lines[1].0, tooltip::Style::Bonus);
        assert_eq!(
            tip.plain(),
            format!("Ominous Bottle\nBad Omen{rank} (100:00)")
        );
    }
    for meta in [5, 255, 257, u64::MAX] {
        let s = bottle(meta);
        assert!(!s.valid());
        assert_eq!(labels::name(Some(s)), "?");
        assert_eq!(
            tooltip::describe(s, Default::default()).plain(),
            "Ominous Bottle"
        );
        assert_eq!(a.pack.items.insert(s), Some(s));
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&s).unwrap()).is_err());
    }
}

#[test]
fn paid_vault_levels_survive_reload_and_match_the_ejected_item() {
    for ominous in [false, true] {
        let levels = if ominous { 2..=4 } else { 0..=1 };
        let active = Block::vault(0, ominous, 1);
        let previews: BTreeSet<_> = (0..1024)
            .filter_map(|i| Life::vault_preview(P, active, 20 * i))
            .filter(|s| s.id == 677)
            .map(|s| s.meta)
            .collect();
        assert_eq!(previews, levels.clone().collect());
        let mut seen = BTreeSet::new();
        for owner in 1..=256 {
            let Some(index) = loot::payout(draw(P, 64 ^ owner, 1), ominous, loot::Table::Designs)
                .iter()
                .position(|s| s.id == 677)
            else {
                continue;
            };
            let (mut l, mut w) = (
                Life::default(),
                World::with_generator(64, Generator::Fields),
            );
            assert!(l.change(&mut w, P, Block::vault(0, ominous, 0)));
            step(&mut l, &mut w, &[observer(owner)]);
            let mut a = player(owner);
            a.pack.items.belt[0] = Some(Stack::one(if ominous { 676 } else { 675 }));
            assert_eq!(
                l.act(&mut w, &mut a, aim(), false, Some(Command::Use))
                    .changed,
                Some(P)
            );
            for _ in 0..14 + 20 * index {
                step(&mut l, &mut w, &[]);
            }
            let block = at(&mut w, P);
            let next = l.vault_display(P, block).unwrap();
            assert_eq!(next.id, 677);
            assert!(levels.contains(&next.meta), "{ominous} {next:?}");
            if !seen.insert(next.meta) {
                continue;
            }
            reload(&mut l, &mut w);
            assert_eq!(l.vault_display(P, block), Some(next));
            l.time += 19;
            step(&mut l, &mut w, &[]);
            assert_eq!(drops(&l)[index], next);
            if seen.len() == levels.clone().count() {
                break;
            }
        }
        assert_eq!(seen, levels.collect());
    }
}

fn drink(l: &mut Life, w: &mut World, a: &mut Explorer, stack: Stack) {
    a.pack.items.belt[0] = Some(stack);
    l.act(w, a, aim(), false, Some(Command::Use));
    l.time += 31;
    l.act(w, a, aim(), false, None);
    assert_eq!(a.pack.items.belt[0], Some(stack));
    l.time += 1;
    l.act(w, a, aim(), false, Some(Command::EndMeal));
}

#[test]
fn ominous_bottle_labels_match_each_effect_until_milk() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(64), player(42));
    for (meta, rank) in ["", " II", " III", " IV", " V"].into_iter().enumerate() {
        let s = bottle(meta as u64);
        assert_eq!(labels::name(Some(s)), format!("Ominous Bottle{rank}"));
        drink(&mut l, &mut w, &mut a, s);
        assert_eq!(
            l.viewer_effects(&a).timers().collect::<Vec<_>>(),
            [format!("Bad Omen{rank} 100:00")]
        );
        drink(&mut l, &mut w, &mut a, Stack::one(335));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        assert!(l.viewer_effects(&a).timers().next().is_none());
    }
}

#[test]
fn every_amplifier_converts_to_fifteen_minutes_per_level_and_expires() {
    for meta in 0..=4 {
        let (mut l, mut w, mut a) = (Life::default(), World::new(64), player(42));
        assert_eq!(a.vitals.food, 20);
        drink(&mut l, &mut w, &mut a, bottle(meta));
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(a.journal.used[&677], 1);
        assert_eq!(a.vitals.food, 20);
        reload(&mut l, &mut w);
        let omen = &l.relics.omens[&a.owner];
        let view = l.viewer_effects(&a);
        let rank = ["", " II", " III", " IV", " V"][meta as usize];
        assert_eq!(view.bad_omen, Some((meta as u8 + 1, 120_000)));
        assert_eq!(
            view.timers().collect::<Vec<_>>(),
            [format!("Bad Omen{rank} 100:00")]
        );
        assert_eq!(omen.bad_level(l.time + 119_999), Some(meta + 1));
        assert_eq!(omen.bad_level(l.time + 120_000), None);
        let cage = Block::TrialBreezeSpawner;
        l.change(&mut w, P, cage.trial_pose(false, 1));
        l.time += 119_998;
        assert_eq!(
            step(&mut l, &mut w, &[observer(a.owner)]),
            cage.trial_pose(true, 2)
        );
        reload(&mut l, &mut w);
        let trial = &l.relics.omens[&a.owner];
        assert_eq!(trial.bad_level(l.time), None);
        assert_eq!(trial.trial_until, l.time + 18_000 * (meta + 1));
        let view = l.viewer_effects(&a);
        assert_eq!(
            view.timers().collect::<Vec<_>>(),
            [format!("Trial Omen {}:00", 15 * (meta + 1))]
        );
        l.time = trial.trial_until - 2;
        step(&mut l, &mut w, &[]);
        assert!(l.relics.omens.contains_key(&a.owner));
        assert_eq!(
            l.viewer_effects(&a).timers().collect::<Vec<_>>(),
            ["Trial Omen 0:01"]
        );
        step(&mut l, &mut w, &[]);
        assert!(l.relics.omens.is_empty());
        assert_eq!(l.viewer_effects(&a).timers().count(), 0);
    }
}

#[test]
fn swapping_levels_cancels_and_creative_keeps_the_drink() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(64), player(42));
    a.pack.items.belt[0] = Some(bottle(4));
    l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
    a.pack.items.belt[0] = Some(bottle(2));
    l.time += 32;
    l.act(&mut w, &mut a, aim(), false, None);
    assert_eq!(a.pack.items.belt[0], Some(bottle(2)));
    assert!(l.relics.omens.is_empty());
    a.mode = crate::progress::Mode::Creative;
    drink(&mut l, &mut w, &mut a, bottle(3));
    assert_eq!(a.pack.items.belt[0], Some(bottle(3)));
    assert!(!a.journal.used.contains_key(&677));
    assert_eq!(l.relics.omens[&a.owner].bad_level(l.time), Some(4));
    assert_eq!(l.viewer_effects(&a).bad_omen, Some((4, 120_000)));
}

#[test]
fn weaker_effects_age_under_stronger_ones_and_trial_has_priority() {
    let (mut l, mut w, mut a, mut b) = (Life::default(), World::new(64), player(1), player(2));
    drink(&mut l, &mut w, &mut a, bottle(4));
    let expires = l.time + 120_000;
    drink(&mut l, &mut w, &mut a, bottle(1));
    drink(&mut l, &mut w, &mut b, bottle(2));
    reload(&mut l, &mut w);
    let first = &l.relics.omens[&1];
    assert_eq!(first.bad_level(l.time), Some(5));
    assert_eq!(first.bad_level(expires), Some(2));
    assert_eq!(first.bad_level(expires + 32), None);
    let cage = Block::TrialBreezeSpawner;
    l.change(&mut w, P, cage.trial_pose(false, 1));
    let observers = [observer(1), observer(2)];
    assert_eq!(step(&mut l, &mut w, &observers), cage.trial_pose(true, 2));
    let until = l.time + 54_000;
    assert_eq!(l.relics.omens[&1].bad_level(l.time), Some(5));
    assert_eq!(l.relics.omens[&2].trial_until, until);
    drink(&mut l, &mut w, &mut b, bottle(3));
    l.change(&mut w, P, cage.trial_pose(false, 1));
    assert_eq!(step(&mut l, &mut w, &observers), cage.trial_pose(true, 2));
    assert_eq!(l.relics.omens[&1].bad_level(l.time), Some(5));
    assert_eq!(l.relics.omens[&2].trial_until, until);
    assert_eq!(l.relics.omens[&2].bad_level(l.time), Some(4));
    let view = l.elixir_view(FEET, &[], &b, [&a]);
    assert_eq!(
        view.timers().collect::<Vec<_>>(),
        ["Bad Omen IV 100:00", "Trial Omen 44:59"]
    );
    assert_eq!(view.trial_omen, 54_000 - 33);
    assert!(view.valid(&[], 1, l.time));
    assert_eq!(l.elixir_view(FEET, &[], &a, [&b]).trial_omen, 0);
    drink(&mut l, &mut w, &mut b, Stack::one(335));
    assert_eq!(l.viewer_effects(&b).timers().count(), 0);
    assert!(!l.relics.omens.contains_key(&2));
    assert_eq!(l.relics.omens[&1].bad_level(l.time), Some(5));
}

#[test]
fn omen_travel_rebases_active_and_hidden_tiers_without_loaning_them_to_peers() {
    let (mut l, mut w, mut a, mut b) = (Life::default(), World::new(64), player(1), player(2));
    let mut away = Life {
        time: 700_000,
        ..Default::default()
    };
    drink(&mut l, &mut w, &mut a, bottle(4));
    drink(&mut l, &mut w, &mut a, bottle(1));
    drink(&mut l, &mut w, &mut b, bottle(3));
    l.time += 119_934;
    l.depart_world(&mut w, &mut a, FEET);
    away.bring_homes(l.take_homes(&a));
    reload(&mut l, &mut w);
    reload(&mut away, &mut w);
    assert!(!l.relics.omens.contains_key(&1));
    assert_eq!(l.relics.omens[&2].bad_level(l.time), Some(4));
    assert!(!away.relics.omens.contains_key(&2));
    let omen = &away.relics.omens[&1];
    assert_eq!(l.viewer_effects(&a).timers().count(), 0);
    assert_eq!(away.viewer_effects(&a).bad_omen, Some((5, 2)));
    assert_eq!(omen.bad_level(away.time + 1), Some(5));
    assert_eq!(omen.bad_level(away.time + 2), Some(2));
    assert_eq!(omen.bad_level(away.time + 34), None);
    let cage = Block::TrialBreezeSpawner;
    away.change(&mut w, P, cage.trial_pose(false, 1));
    away.time += 1;
    assert_eq!(
        step(&mut away, &mut w, &[observer(1)]),
        cage.trial_pose(true, 2)
    );
    drink(&mut away, &mut w, &mut a, bottle(2));
    l.bring_homes(away.take_homes(&a));
    reload(&mut l, &mut w);
    assert!(away.relics.omens.is_empty());
    let returned = &l.relics.omens[&1];
    assert_eq!(returned.trial_until, l.time + 36_000 - 32);
    assert_eq!(returned.bad_level(l.time), Some(3));
    assert_eq!(returned.bad_level(l.time + 120_000), None);
}

#[test]
fn omen_travel_milk_and_death_cannot_revive_a_parked_effect() {
    for milk in [true, false] {
        let (mut l, mut w, mut a) = (Life::default(), World::new(64), player(42));
        let mut away = Life::default();
        drink(&mut l, &mut w, &mut a, bottle(3));
        away.bring_homes(l.take_homes(&a));
        if milk {
            drink(&mut away, &mut w, &mut a, Stack::one(335));
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        } else {
            a.vitals.health = 0;
            away.drop_on_death(&mut a, FEET);
        }
        assert!(away.relics.omens.is_empty());
        assert_eq!(away.viewer_effects(&a).timers().count(), 0);
        // Old checkpoints can already have a stale record in the parked layer.
        l.relics.omens.insert(
            a.owner,
            Omen {
                trial_until: l.time + 99,
                ..Omen::default()
            },
        );
        reload(&mut l, &mut w);
        l.bring_homes(away.take_homes(&a));
        assert!(l.relics.omens.is_empty());
    }
}

#[test]
fn omen_travel_offline_ticks_do_not_spend_a_saved_players_duration() {
    let (mut l, mut w, mut a, mut b) = (Life::default(), World::new(64), player(1), player(2));
    let avatar = Player::at_spawn(&mut w);
    drink(&mut l, &mut w, &mut a, bottle(3));
    drink(&mut l, &mut w, &mut b, bottle(4));
    l.time += 119_967;
    l.tick_players(&mut w, [(&b, &avatar)]);
    reload(&mut l, &mut w);
    assert_eq!(l.relics.omens[&1].bad_level(l.time), Some(4));
    assert_eq!(l.relics.omens[&2].bad_until[4], l.time + 32);
    assert_eq!(l.viewer_effects(&a).bad_omen, Some((4, 1)));
    l.tick_players(&mut w, [(&a, &avatar)]);
    assert!(l.viewer_effects(&a).bad_omen.is_none());
    assert!(!l.relics.omens.contains_key(&1));
    assert_eq!(l.relics.omens[&2].bad_until[4], l.time + 32);
}

#[test]
fn legacy_omens_and_already_paid_bottles_keep_their_values() {
    for trial in [false, true] {
        let old: Omen =
            serde_json::from_value(serde_json::json!({"until": 42, "trial": trial})).unwrap();
        assert_eq!(old.bad_level(41), (!trial).then_some(1));
        assert_eq!(old.bad_level(42), None);
        assert_eq!(old.trial_until, if trial { 42 } else { 0 });
    }
    // The same owner 94 opening as in the apple test, paid before bottle
    // levels existed, must still display and dispense level I.
    for (owner, index, ominous, fields) in [
        (1, 1, false, false),
        (14, 1, true, false),
        (94, 0, true, true),
    ] {
        let seed = draw(P, 64 ^ owner, 1);
        let mut pending = serde_json::json!({"seed": seed, "index": index, "next": 1});
        if fields {
            pending["fields_rewards"] = true.into();
        }
        let (mut l, mut w) = (Life::default(), World::new(64));
        let block = Block::vault(0, ominous, 3);
        assert!(l.change(&mut w, P, block));
        l.relics
            .vaults
            .insert(P, serde_json::from_value(pending).unwrap());
        reload(&mut l, &mut w);
        assert_eq!(l.vault_display(P, block), Some(Stack::one(677)));
        step(&mut l, &mut w, &[]);
        assert_eq!(drops(&l), [Stack::one(677)]);
    }
}

#[test]
fn omen_timers_expose_only_the_active_level_and_reject_invalid_frames() {
    let (mut life, mut world, mut a, peer) =
        (Life::default(), World::new(64), player(1), player(2));
    drink(&mut life, &mut world, &mut a, bottle(3));
    let end = life.time + 120_000;
    drink(&mut life, &mut world, &mut a, bottle(0));
    for (tick, label) in [
        (end - 21, "Bad Omen IV 0:02"),
        (end - 20, "Bad Omen IV 0:01"),
        (end - 1, "Bad Omen IV 0:01"),
        (end, "Bad Omen 0:02"),
        (end + 31, "Bad Omen 0:01"),
    ] {
        life.time = tick;
        let view = life.elixir_view(FEET, &[], &a, [&peer]);
        assert_eq!(view.timers().collect::<Vec<_>>(), [label]);
        assert_eq!(life.elixir_view(FEET, &[], &peer, [&a]).timers().count(), 0);
        assert!(view.valid(&[], 1, tick));
    }
    // No spawner tick has collected the expired host record yet.
    life.time = end + 32;
    let mut view = life.viewer_effects(&a);
    assert_eq!(view.timers().count(), 0);
    let mut legacy = serde_json::to_value(&view).unwrap();
    for field in ["bad_omen", "trial_omen"] {
        legacy.as_object_mut().unwrap().remove(field);
    }
    let old: ElixirView = serde_json::from_value(legacy).unwrap();
    assert_eq!(old.timers().count(), 0);
    for (bad, trial) in [
        (Some((0, 1)), 0),
        (Some((6, 1)), 0),
        (Some((5, 0)), 0),
        (Some((1, 120_001)), 0),
        (None, 90_001),
    ] {
        view.bad_omen = bad;
        view.trial_omen = trial;
        assert!(!view.valid(&[], 0, life.time));
    }
}
