use super::*;

#[test]
fn horn_data_round_trips_with_distinct_names_and_rejects_invalid_stacks() {
    let mut names = std::collections::BTreeSet::new();
    for (i, horn) in GoatHorn::ALL.into_iter().enumerate() {
        let s = horn.stack();
        assert_eq!((s.id, s.meta, s.count), (704, i as u64, 1));
        assert_eq!(GoatHorn::from_stack(s), Some(horn));
        assert!(s.valid_for_transfer());
        assert_eq!(
            serde_json::from_value::<Stack>(serde_json::to_value(s).unwrap()).unwrap(),
            s
        );
        let name = crate::labels::name(Some(s));
        assert!(name.contains("Goat Horn") && names.insert(name));
        let sound = ActionSound::GoatHorn(horn);
        assert_eq!(
            serde_json::from_value::<ActionSound>(serde_json::to_value(sound).unwrap()).unwrap(),
            sound
        );
    }
    assert!(serde_json::from_str::<ActionSound>(r#"{"GoatHorn":"Unknown"}"#).is_err());
    for (meta, count) in [(0, 0), (1, 2), (8, 1), (1 << 40, 1), (u64::MAX, 1)] {
        let s = Stack {
            id: 704,
            meta,
            count,
        };
        assert!(!s.valid() && !s.valid_for_transfer());
        assert_eq!(GoatHorn::from_stack(s), None);
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(s).unwrap()).is_err());
    }
    assert_eq!(GoatHorn::from_stack(Stack::one(703)), None);
}

#[test]
fn horn_cooldown_belongs_to_the_player_survives_reload_and_does_not_consume() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = player(7, 0);
    let (mut b, q) = player(8, 2);
    let call = GoatHorn::Ponder;
    let next = GoatHorn::Dream;
    a.pack.items.belt[0] = Some(call.stack());
    a.pack.items.belt[1] = Some(next.stack());
    b.pack.items.belt[0] = Some(next.stack());
    let gaze = Aim {
        feet: p.feet,
        ..aim(0.)
    };
    let other = Aim {
        feet: q.feet,
        ..gaze
    };
    let swap = Aim { slot: 1, ..gaze };
    let old = serde_json::to_value(&a).unwrap();
    assert!(old.get("horn_cooldown").is_none());
    a = serde_json::from_value(old).unwrap();
    ticks(&mut l, &mut w, p.feet, 1);
    let start = l.time;
    for c in [Command::RepeatUse, Command::Eat] {
        l.act(&mut w, &mut a, gaze, false, Some(c));
        assert!(a.interaction.last_sound.is_none());
    }
    l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
    let first = ActionSound::GoatHorn(call);
    assert_eq!(a.interaction.last_sound, Some((start, first)));
    let heard = a.interaction.gesture(start);
    assert_eq!(
        heard.audible(start - 1, start + 1, 128.),
        Some((first, 0.5))
    );
    assert_eq!(heard.audible(start, start + 1, 128.), None);
    assert_eq!(heard.audible(start - 1, start + 1, 256.), None);
    l.act(&mut w, &mut a, swap, false, Some(Command::Use));
    assert_eq!(a.interaction.last_sound, Some((start, first)));
    b.mode = crate::progress::Mode::Creative;
    l.act(&mut w, &mut b, other, false, Some(Command::Use));
    let second = ActionSound::GoatHorn(next);
    assert_eq!(b.interaction.last_sound, Some((start, second)));
    let mut saved = serde_json::to_value(&a).unwrap();
    assert_eq!(saved["horn_cooldown"], 140);
    a = serde_json::from_value(saved.clone()).unwrap();
    saved["horn_cooldown"] = 141.into();
    assert!(serde_json::from_value::<Explorer>(saved).is_err());
    for elapsed in 1..=140 {
        l.time += 1;
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        l.act(&mut w, &mut a, swap, false, Some(Command::Use));
        assert_eq!(
            a.interaction.last_sound,
            (elapsed == 140).then_some((start + 140, second))
        );
    }
    assert_eq!(a.pack.items.belt[0], Some(call.stack()));
    assert_eq!(a.pack.items.belt[1], Some(next.stack()));
    assert_eq!(b.pack.items.belt[0], Some(next.stack()));
    l.act(&mut w, &mut b, other, false, Some(Command::Use));
    assert_eq!(b.interaction.last_sound, Some((start, second)));
}

#[test]
fn outpost_horns_are_optional_regular_and_preserve_each_prior_slot() {
    use rustcraft_voxel::{ChestSource, Generator::*, structures::Kind};
    let source = Some(ChestSource::Landmark(Kind::PillagerOutpost));
    let mut counts = [0; 4];
    for x in -256..256 {
        let p = [x, 78, 0];
        let preview = |g, src| {
            let mut l = Life::default();
            l.prepare_chest(64, g, p, src);
            l.environment.chests[&p]
        };
        let old = preview(Trials, source);
        assert_eq!(preview(WatershedsWilderness, source), old);
        let mut l = Life::default();
        l.prepare_chest(64, Watersheds, p, source);
        let mut chest = l.environment.chests[&p];
        let mut horns = 0;
        for slot in &mut chest {
            if let Some(horn) = slot.and_then(GoatHorn::from_stack) {
                counts[horn as usize] += 1;
                horns += 1;
                *slot = None;
            }
        }
        assert_eq!(chest, old);
        assert!(horns <= 1);
        l.environment.chests.insert(p, chest);
        l.prepare_chest(64, Watersheds, p, source);
        assert_eq!(l.environment.chests[&p], old);
        for src in [
            None,
            Some(ChestSource::Mine),
            Some(ChestSource::Landmark(Kind::Village)),
        ] {
            assert!(
                !preview(Watersheds, src)
                    .into_iter()
                    .flatten()
                    .any(|s| s.id == 704)
            );
        }
    }
    assert!(counts.iter().all(|n| (30..100).contains(n)), "{counts:?}");
    assert!(
        (206..306).contains(&counts.iter().sum::<usize>()),
        "{counts:?}"
    );
}

#[test]
fn malformed_or_inactive_horn_use_never_emits_a_cue() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(9, 0);
    let gaze = Aim {
        feet: p.feet,
        ..aim(0.)
    };
    for s in [
        Stack {
            meta: 8,
            ..Stack::one(704)
        },
        Stack {
            count: 2,
            ..Stack::one(704)
        },
    ] {
        a.pack.items.belt[0] = Some(s);
        l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
        assert!(a.interaction.last_sound.is_none());
    }
    a.pack.items.belt[0] = Some(Stack::one(704));
    a.vitals.health = 0;
    l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
    assert!(a.interaction.last_sound.is_none());
}
