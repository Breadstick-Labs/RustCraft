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
    e.form = Form::breed(Creature::Goat, 0, u8::from(screaming));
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

fn ram_arena(kind: Creature) -> (Life, World, Explorer, Player, u64, u64) {
    let (mut l, mut w) = arena();
    let id = ready(&mut l, false, false);
    assert!(l.place_display(
        &mut w,
        [7, Y, 0],
        kind,
        form::DisplayPose::Waving,
        0.,
        std::iter::empty(),
    ));
    let display = l.next_id;
    assert!(l.dispense_resident(&w, [7, Y, 0], Stack::one(310)));
    let (mut a, p) = player(5, -3);
    a.mode = crate::progress::Mode::Creative;
    (l, w, a, p, id, display)
}

#[test]
fn ramming_a_stand_moves_its_gear_without_a_tap_or_a_pass_through_stone() {
    for wall in [false, true] {
        let (mut l, mut w, a, p, goat, stand) = ram_arena(Creature::ArmorStand);
        if wall {
            for y in Y..=Y + 3 {
                w.set(9, y, 0, Block::Stone);
            }
        }
        let form = mob(&l, stand).form;
        let mut impact = None;
        let mut lifted = false;
        for t in 1..=55 {
            l.tick_players(&mut w, [(&a, &p)]);
            let signal = pose(&l, goat);
            if t == 1 {
                assert_eq!(signal, MobSignal::Draw(0));
            }
            if signal == MobSignal::Strike(0) {
                assert!(impact.replace(t).is_none());
            }
            if t == 11 || impact.is_some_and(|first| t == first + 2) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            let e = mob(&l, stand);
            assert_eq!(e.health, Creature::ArmorStand.max_hp());
            assert_eq!(e.form, form);
            assert_eq!(l.tap_age(stand), None);
            assert_eq!(
                l.displays[&stand].stacks().collect::<Vec<_>>(),
                [Stack::one(310)]
            );
            assert!(!l.brains.contains_key(&stand));
            lifted |= e.at[1] > Y as f32;
            assert!(!wall || e.at[0] < 9.);
        }
        let landed = mob(&l, stand).at;
        assert!(impact.is_some() && lifted);
        assert_eq!(landed[1], Y as f32);
        assert_eq!(landed[2], 0.5);
        if !wall {
            assert!(landed[0] > 10.);
        }
        assert_eq!(l.entities.len(), 2);
    }
}

#[test]
fn goats_ignore_mannequins_and_require_sight_and_griefing_for_stands() {
    for reason in ["mannequin", "wall", "disabled", "prepare", "charge"] {
        let kind = if reason == "mannequin" {
            Creature::Mannequin
        } else {
            Creature::ArmorStand
        };
        let (mut l, mut w, a, p, goat, display) = ram_arena(kind);
        if reason == "wall" {
            for y in Y..=Y + 1 {
                w.set(3, y, 0, Block::Stone);
            }
        }
        l.rules.mob_griefing = reason != "disabled";
        for t in 1..=50 {
            if matches!((reason, t), ("prepare", 10) | ("charge", 24)) {
                assert!(matches!(pose(&l, goat), MobSignal::Draw(_)));
                l.rules.mob_griefing = false;
            }
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 1 {
                assert_eq!(
                    pose(&l, goat) == MobSignal::Draw(0),
                    matches!(reason, "prepare" | "charge"),
                    "{reason}",
                );
            }
            if reason == "prepare" && t == 10 {
                assert!(!matches!(pose(&l, goat), MobSignal::Draw(_)));
            }
            assert_eq!(mob(&l, display).at, point(7, 0), "{reason} at {t}");
            assert_eq!(mob(&l, display).health, kind.max_hp());
        }
    }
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
            (true, false, 1),
            (true, true, 2),
            (true, false, 3),
        ] {
            let (mut l, mut w) = arena();
            let id = ready(&mut l, young, screaming);
            l.entities[0].paint(coat);
            w.set(8, Y, 0, block);
            ticks(&mut l, &mut w, point(7, 0), 22);
            assert_eq!(pose(&l, id), MobSignal::Draw(20), "{block:?}");
            if young {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                let saved = mob(&l, id);
                assert!(matches!(saved.body, Body::Young(Creature::Goat)));
                assert_eq!(
                    saved.form,
                    Form::breed(Creature::Goat, coat, u8::from(screaming))
                );
            }
            ticks(&mut l, &mut w, point(7, 5), 14);
            let e = mob(&l, id);
            assert_eq!(e.form.voice(), u8::from(screaming));
            assert!(e.at[0] < 8. || block == Block::Air);
            if young {
                assert_eq!(e.form.coat(), coat);
            }
            let expected = breaks && !young && coat != 3;
            assert_eq!(
                (e.form.coat()).count_ones(),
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
            assert_eq!(e.form.coat(), 0);
        }
        let horns = if young { 3 } else { (e.form.coat()) as usize };
        tally[horns] += 1;
        if e.form.voice() != 0 {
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

fn jumper(l: &mut Life, w: &mut World, young: bool, rise: i32) -> u64 {
    for x in -6i32..=6 {
        for z in -6i32..=6 {
            let radius = x.abs().max(z.abs());
            for h in -7..=12 {
                let support = radius == 0 && h == -1 || radius >= 3 && h == rise - 1;
                w.set(x, Y + h, z, if support { Block::Stone } else { Block::Air });
            }
        }
    }
    let id = ready(l, young, true);
    let brain = l.brains.get_mut(&id).unwrap();
    assert!((600..=1200).contains(&(brain.next_blink - l.time)));
    brain.next_attack = l.time + 5000;
    brain.next_blink = 0;
    if !young {
        l.entities[0].paint(1);
    }
    id
}

fn jumper_view(l: &Life, id: u64) -> ActorView {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

#[test]
fn a_goat_crouches_then_crosses_a_gap_without_replacing_its_coat_or_voice() {
    for (young, rise, horns) in [
        (false, 0, 1),
        (true, 0, 0),
        (false, 5, 1),
        (true, -5, 1),
        (false, 3, 1),
        (true, -4, 2),
        (true, 0, 3),
    ] {
        let (mut l, mut w) = arena();
        let id = jumper(&mut l, &mut w, young, rise);
        l.entities[0].form = Form::breed(Creature::Goat, horns, 1);
        let original = mob(&l, id).form;
        let mut peak = 0f32;
        let mut landed = None;
        for t in 1..=75 {
            l.tick(&mut w, &[point(11, 0)]);
            if matches!(t, 11 | 43) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            let e = jumper_view(&l, id);
            let altitude = e.at[1] - Y as f32;
            peak = peak.max(altitude);
            assert_eq!(e.form, original);
            assert_eq!(mob(&l, id).form, original);
            assert!(!matches!(
                e.mob_signal(),
                MobSignal::Draw(_) | MobSignal::Strike(_)
            ));
            assert!(terrain::loaded_space(
                &w,
                e.at,
                e.collision_body().unwrap().radius(),
                e.collision_body().unwrap().height()
            ));
            assert_eq!(e.goat_crouching(), t <= 40, "rise {rise} at {t}");
            if t <= 40 {
                assert_eq!(e.at, point(0, 0));
                assert!(!e.goat_airborne());
            } else if !e.goat_airborne() {
                assert_eq!(altitude, rise as f32);
                let d = (e.at[0] - 0.5).abs().max((e.at[2] - 0.5).abs());
                assert!((3.0..=5.0).contains(&d));
                landed = Some(t);
                break;
            }
        }
        assert!(landed.is_some_and(|t| (54..=72).contains(&t)), "{landed:?}");
        assert!((rise.max(0) as f32..=10.).contains(&peak));
        assert_eq!(mob(&l, id).health, 20);
        assert!((600..=1200).contains(&(l.brains[&id].next_blink - l.time)));
    }
}

#[test]
fn a_six_block_drop_roof_missing_landing_and_wheat_each_cancel_a_leap() {
    for why in ["roof", "too_low", "flat", "wheat", "removed", "hit"] {
        let (mut l, mut w) = arena();
        let id = jumper(&mut l, &mut w, false, if why == "too_low" { -6 } else { 0 });
        let (mut a, p) = player(44, 7);
        if why == "roof" {
            w.set(0, Y + 2, 0, Block::Stone);
        }
        if why == "flat" {
            for x in -2..=2 {
                for z in -2..=2 {
                    w.set(x, Y - 1, z, Block::Stone);
                }
            }
        }
        if matches!(why, "wheat" | "removed" | "hit") {
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(jumper_view(&l, id).goat_crouching());
            match why {
                "wheat" => a.pack.items.belt[0] = Some(Stack::one(296)),
                "hit" => l.alarm(id, a.owner, p.feet),
                _ => {
                    for x in -6i32..=6 {
                        for z in -6i32..=6 {
                            if x != 0 || z != 0 {
                                w.set(x, Y - 1, z, Block::Air);
                            }
                        }
                    }
                }
            }
        }
        let mut airborne = false;
        for _ in 0..42 {
            l.tick_players(&mut w, [(&a, &p)]);
            airborne |= jumper_view(&l, id).goat_airborne();
        }
        assert!(!airborne && !jumper_view(&l, id).goat_crouching(), "{why}");
    }
}

#[test]
fn a_goat_rechecks_the_airspace_against_new_edits_while_in_flight() {
    let (mut l, mut w) = arena();
    let id = jumper(&mut l, &mut w, false, 0);
    ticks(&mut l, &mut w, point(11, 0), 42);
    let before = jumper_view(&l, id);
    assert!(before.goat_airborne());
    let [x, y, z] = cell(above(before.at, 1.31));
    for ix in x - 2..=x + 2 {
        for iz in z - 2..=z + 2 {
            w.set(ix, y + 1, iz, Block::Stone);
        }
    }
    ticks(&mut l, &mut w, point(11, 0), 3);
    let e = jumper_view(&l, id);
    assert!(!e.goat_airborne());
    assert!(e.at[1] + 1.3 <= (y + 1) as f32);
    assert_eq!(w.get(x, y + 1, z), Block::Stone);
}

#[test]
fn goat_fall_allowance_applies_to_spikes_and_regular_ground() {
    let (_, mut w) = arena();
    let mut goat = Mob::unowned(Creature::Goat, point(0, 0), false);
    let mut nav = navigation::Navigation::default();
    for (h, ground, expect) in [
        (13., Block::Stone, None),
        (14., Block::Stone, Some(1)),
        (6., Block::PointedDripstone, Some(1)),
    ] {
        w.set(0, Y - 1, 0, ground);
        let floor =
            terrain::surface(&mut w, point(0, 0), goat.radius(), Y as f32 - 1., Y as f32).unwrap();
        goat.at = point(0, 0);
        goat.at[1] = floor + h;
        let mut land = point(0, 0);
        land[1] = floor;
        assert_eq!(nav.impalement(&mut w, goat, land), expect);
    }
}
