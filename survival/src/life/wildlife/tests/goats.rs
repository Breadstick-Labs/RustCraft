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

fn ready(l: &mut Life, young: bool, screaming: bool) -> u64 {
    let id = add(l, Creature::Goat, 0, 0);
    let e = l.entities.last_mut().unwrap();
    if young {
        e.body = Body::Young(Creature::Goat);
    }
    e.fleece = u8::from(screaming) << 5;
    let mut b = Brain::new(
        Mob {
            id,
            ..e.collision_body().unwrap()
        },
        l.time,
    );
    assert!((600..=6000).contains(&(b.next_attack - l.time)));
    b.next_attack = 0;
    l.brains.insert(id, b);
    id
}

fn pose(l: &Life, id: u64) -> MobSignal {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
        .mob_signal()
}

#[test]
fn ram_prepares_for_twenty_ticks_then_hits_only_one_player_and_saves_the_cooldown() {
    for (young, screaming) in [(false, false), (false, true), (true, false)] {
        let (mut l, mut w) = arena();
        let id = ready(&mut l, young, screaming);
        let (mut a, mut p) = player(44, 7);
        a.vitals.food = 10;
        let (mut b, mut q) = player(72, 7);
        q.feet = point(7, 3);
        let mut impact = None;
        for t in 1..=55 {
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            let signal = pose(&l, id);
            if matches!(t, 11 | 26) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                assert_eq!(pose(&l, id), signal);
            }
            if t <= 20 {
                assert_eq!(signal, MobSignal::Draw(t - 1));
                assert_eq!(mob(&l, id).at, point(0, 0));
            } else if signal == MobSignal::Strike(0) {
                impact = Some(t);
            } else if impact.is_none() {
                assert_eq!(signal, MobSignal::Draw(20), "at {t}");
            }
            l.tick_avatar(&mut w, &mut b, &mut q, false);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(b.vitals.health, 20);
            if let Some(since) = impact {
                assert_eq!(
                    a.vitals.health,
                    if young { 19 } else { 18 },
                    "hit at {since} t{t} young={young}"
                );
                if since == t {
                    assert_eq!(
                        p.launch_velocity(),
                        Some([if young { 9. } else { 20. }, 12., 0.])
                    );
                    let cooldown = l.brains[&id].next_attack - l.time;
                    assert!((if screaming { 100..=300 } else { 600..=6000 }).contains(&cooldown));
                    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                    assert_eq!(l.brains[&id].next_attack - l.time, cooldown);
                    assert!(
                        l.brains
                            .get_mut(&id)
                            .unwrap()
                            .ram_contact(&l.entities[0], &mut a, p.feet, l.time, l.rules.difficulty)
                            .is_none()
                    );
                }
                if t - since < 8 {
                    assert_eq!(signal, MobSignal::Strike(t - since));
                } else {
                    assert!(!matches!(signal, MobSignal::Strike(_) | MobSignal::Draw(_)));
                }
            }
        }
        assert!(
            impact.is_some_and(|tick| (31..=33).contains(&tick)),
            "{impact:?}"
        );
    }
}

#[test]
fn ram_target_eligibility_and_interruption_precede_impact() {
    for reason in [
        "peaceful",
        "creative",
        "wheat",
        "wall",
        "disconnect",
        "hit",
        "lead",
    ] {
        let (mut l, mut w) = arena();
        let id = ready(&mut l, false, true);
        let (mut a, mut p) = player(24, 7);
        for _ in 0..10 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(pose(&l, id), MobSignal::Draw(9));
        match reason {
            "peaceful" => l.rules.difficulty = Difficulty::Peaceful,
            "creative" => a.mode = crate::progress::Mode::Creative,
            "wheat" => a.pack.items.belt[0] = Some(Stack::one(296)),
            "wall" => {
                for y in Y..=Y + 3 {
                    w.set(3, y, 0, Block::Stone);
                }
            }
            "disconnect" => p.feet = point(30, 0),
            "hit" => l.alarm(id, a.owner, p.feet),
            "lead" => {
                p.feet = point(2, 0);
                a.pack.items.belt[0] = Some(Stack::one(420));
                assert!(l.handle_lead(
                    &mut w,
                    &mut a,
                    Aim {
                        feet: p.feet,
                        direction: [-1., -0.35, 0.],
                        ..aim(0.)
                    },
                    None,
                    false
                ));
            }
            _ => unreachable!(),
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(
            !matches!(pose(&l, id), MobSignal::Draw(_) | MobSignal::Strike(_)),
            "{reason}"
        );
        assert_eq!(l.brains[&id].next_attack, l.time + 100, "{reason}");
        assert!(l.brains[&id].goat.is_none());
    }
}

#[test]
fn charging_goats_keep_the_line_after_a_dodge_and_shed_only_real_horns() {
    let mut calls = std::collections::BTreeSet::new();
    for (block, breaks) in [
        (Block::Stone, true),
        (Block::PackedIce, true),
        (Block::SpruceLogX, true),
        (Block::EmeraldOre, true),
        (Block::StrippedOakLog, false),
        (Block::CrimsonStem, false),
        (Block::Dirt, false),
        (Block::Air, false),
    ] {
        for (young, screaming, coat) in [
            (false, false, 0),
            (false, true, 1),
            (false, true, 2),
            (false, false, 3),
            (true, true, 0),
        ] {
            let (mut l, mut w) = arena();
            let id = ready(&mut l, young, screaming);
            l.entities[0].fleece |= coat;
            w.set(8, Y, 0, block);
            ticks(&mut l, &mut w, point(7, 0), 22);
            assert_eq!(pose(&l, id), MobSignal::Draw(20), "{block:?}");
            ticks(&mut l, &mut w, point(7, 5), 14);
            let e = mob(&l, id);
            assert_eq!(e.fleece >> 5, u8::from(screaming));
            assert!(e.at[0] < 8. || block == Block::Air);
            let expected = breaks && !young && coat != 3;
            assert_eq!(
                (e.fleece & 3).count_ones(),
                coat.count_ones() + u32::from(expected),
                "{block:?}"
            );
            let items: Vec<_> = l
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == 704 => Some(s),
                    _ => None,
                })
                .collect();
            assert_eq!(items.len(), usize::from(expected), "{block:?}");
            for s in items {
                assert_eq!(s.meta >= 4, screaming);
                assert_eq!(s.count, 1);
                calls.insert(s.meta);
            }
            assert_eq!(w.get(8, Y, 0), block);
            assert!(!matches!(pose(&l, id), MobSignal::Strike(_)));
        }
    }
    assert_eq!(calls.len(), 2);
}

#[test]
fn peaceful_goats_can_still_hit_a_mob_and_launch_it_without_crossing_a_wall() {
    for young in [true, false] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Peaceful;
        let id = ready(&mut l, young, false);
        let cow = add(&mut l, Creature::Cow, 7, 0);
        for z in -1..=1 {
            for y in Y..=Y + 5 {
                w.set(11, y, z, Block::Stone);
            }
        }
        let mut tick = 0;
        for t in 1..=42 {
            if tick == 0 {
                l.entities.iter_mut().find(|e| e.id == cow).unwrap().at = point(7, 0);
            }
            l.tick(&mut w, &[point(5, 0)]);
            if pose(&l, id) == MobSignal::Strike(0) {
                assert_eq!(tick, 0);
                tick = t;
                assert_eq!(mob(&l, cow).health, if young { 19 } else { 18 });
            }
            assert!(mob(&l, cow).at[0] < 11.);
        }
        assert!((31..=33).contains(&tick), "{tick:?}");
        assert!(mob(&l, cow).at[0] > 9., "{:?}", mob(&l, cow).at);
    }
}

#[test]
fn near_and_far_listeners_hear_each_horn_once_inside_its_own_radius() {
    let (mut l, mut w) = arena();
    for call in GoatHorn::ALL {
        let (mut a, p) = player(7, 0);
        a.pack.items.belt[0] = Some(call.stack());
        l.tick_players(&mut w, [(&a, &p)]);
        let start = l.time;
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        let gesture = a.interaction.gesture(start);
        for x in [1, 16, 32, 128, 255, 256, 257] {
            let (_, listener) = player(9, x);
            let range = dist(p.feet, listener.feet).sqrt();
            let heard = gesture.audible(start - 1, start + 1, range);
            assert_eq!(
                heard,
                (x < 256).then_some((ActionSound::GoatHorn(call), 1. - range / 256.))
            );
            assert_eq!(gesture.audible(start, start + 1, range), None);
            assert_eq!(
                gesture.audible(start - 1, start + rustcraft_voxel::SOUND_WINDOW, range),
                None
            );
        }
    }
}

#[test]
fn natural_goats_have_independent_age_voice_and_horn_draws() {
    let (mut l, w) = arena();
    let mut tally = [0; 5];
    for draw in 0..4096 {
        l.admit_natural(&w, point(0, 0), Creature::Goat, draw);
        let e = l.entities.pop().unwrap();
        let young = matches!(e.body, Body::Young(Creature::Goat));
        if young {
            assert_eq!(e.fleece & 15, 0);
        }
        let horns = if young { 3 } else { (e.fleece & 15) as usize };
        tally[horns] += 1;
        if e.fleece & 32 != 0 {
            tally[4] += 1;
        }
    }
    assert!((3250..3700).contains(&tally[0]), "{tally:?}");
    for n in &tally[1..=3] {
        assert!((125..275).contains(n), "{tally:?}");
    }
    assert!((40..125).contains(&tally[4]), "{tally:?}");
}

#[test]
fn no_runway_or_eligible_target_means_no_windup() {
    for controls in ["short", "goat", "ghast", "reach"] {
        let (mut l, mut w) = arena();
        let id = ready(&mut l, false, false);
        match controls {
            "short" => {
                add(&mut l, Creature::Cow, 2, 0);
                for (x, z) in [(-1, 0), (5, 0), (2, -3), (2, 3)] {
                    w.set(x, Y, z, Block::Stone);
                }
            }
            "goat" => {
                add(&mut l, Creature::Goat, 7, 0);
            }
            "ghast" => {
                add(&mut l, Creature::Ghast, 7, 0);
            }
            _ => {
                add(&mut l, Creature::Cow, 17, 0);
            }
        }
        l.tick(&mut w, &[point(20, 0)]);
        assert!(l.brains[&id].goat.is_none(), "{controls}");
        assert_eq!(
            l.brains[&id].next_attack - l.time,
            if controls == "short" { 600 } else { 10 },
            "{controls}"
        );
        let data = serde_json::to_value(&l.brains[&id]).unwrap();
        assert!(data.get("goat").is_none());
        assert!(
            serde_json::from_value::<Brain>(data)
                .unwrap()
                .goat
                .is_none()
        );
    }
}

#[test]
fn guard_direction_on_hard_changes_damage_and_launch_strength() {
    for guarding in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Hard;
        let id = ready(&mut l, false, false);
        let (mut a, mut p) = player(44, 7);
        a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
        p.yaw = if guarding { -1. } else { 1. } * std::f32::consts::FRAC_PI_2;
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                direction: [if guarding { -1. } else { 1. }, 0., 0.],
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        for _ in 1..=34 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            if pose(&l, id) == MobSignal::Strike(0) {
                break;
            }
        }
        assert_eq!(a.vitals.health, if guarding { 20 } else { 17 });
        assert_eq!(
            p.launch_velocity().unwrap()[0],
            if guarding { 10. } else { 20. }
        );
        assert_eq!(
            a.pack.items.belt[0] == Some(Stack::one(combat::SHIELD)),
            !guarding
        );
    }
}
