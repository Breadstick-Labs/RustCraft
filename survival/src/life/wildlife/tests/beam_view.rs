use super::*;
use Creature::*;

fn cast(l: &Life, id: u64) -> Option<(Point, Point)> {
    let view = l
        .visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap();
    let wire: ActorView = serde_json::from_slice(&serde_json::to_vec(&view).unwrap()).unwrap();
    assert_eq!(wire.beam_line(), view.beam_line());
    assert_eq!(mob(l, id).form, Form::Natural);
    assert_eq!(mob(l, id).as_view().beam_line(), None);
    wire.beam_line()
}

#[test]
fn beam_reaches_only_the_locked_target_from_acquisition_to_impact() {
    for (kind, start, hit) in [
        (Guardian, 10, 90),
        (ElderGuardian, 10, 70),
        (Warden, 201, 236),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let (a, mut p) = player(71, 6);
        if kind == Warden {
            l.alarm(id, a.owner, p.feet);
        }
        for t in 1..=hit + 8 {
            p.feet[2] = if t >= hit { 2.5 } else { 0.5 };
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            let line = cast(&l, id);
            if t < start || t >= hit + 8 {
                assert!(line.is_none(), "{kind:?} t={t} {line:?}");
            } else {
                let (from, to) = line.unwrap_or_else(|| panic!("{kind:?} t={t}"));
                assert_eq!(from[0], point(0, 0)[0]);
                assert_eq!(from[2], point(0, 0)[2]);
                if kind == Warden {
                    assert_eq!(from[1], Y as f32 + 1.6);
                }
                let eye = [p.feet[0], p.feet[1] + 1.62, p.feet[2]];
                // Eighth-block range, signed seven-bit pitch and byte yaw.
                assert!(
                    dist(to, eye) < 0.14_f32.powi(2),
                    "{kind:?} t={t} {to:?} {eye:?}"
                );
            }
        }
    }
}

#[test]
fn no_beam_after_opaque_cover_or_on_a_wardens_physical_blow() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Guardian, 0, 0);
    let (a, p) = player(71, 6);
    for _ in 1..90 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(cast(&l, id).is_some());
    for y in Y..=Y + 4 {
        w.set(3, y, 0, Block::Glass);
    }
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(cast(&l, id).is_none());

    let (mut l, mut w) = arena();
    let id = add(&mut l, Warden, 0, 0);
    let (a, p) = player(72, 1);
    l.alarm(id, a.owner, p.feet);
    for _ in 0..2 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    let view = l
        .visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap();
    assert_eq!(view.mob_signal(), MobSignal::Strike(0));
    assert!(cast(&l, id).is_none());
}

#[test]
fn a_curse_is_private_to_the_viewer_and_clears_only_on_finished_milk_or_death() {
    for (kind, period, duration) in [(Warden, 120, 260), (ElderGuardian, 1200, 6000)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let (mut a, p) = player(71, 6);
        let (mut b, q) = player(72, 7);
        let (observer, _) = player(73, 8);
        l.time = period - id % period - 1;
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let remaining = |l: &Life, target: &Explorer| {
            let entities = l.visible(p.feet);
            let view = l.elixir_view(p.feet, &entities, target, [&observer]);
            assert!(view.valid(&entities, 1, l.time));
            let mut corrupted = view.clone();
            corrupted.darkness = 261;
            assert!(!corrupted.valid(&entities, 1, l.time));
            corrupted = view.clone();
            corrupted.blindness = 401;
            assert!(!corrupted.valid(&entities, 1, l.time));
            corrupted = view.clone();
            corrupted.mining_fatigue = 6001;
            assert!(!corrupted.valid(&entities, 1, l.time));
            view.mining_fatigue + view.darkness
        };
        assert_eq!(remaining(&l, &observer), 0);
        assert_eq!(remaining(&l, &a), duration);
        assert_eq!(remaining(&l, &b), duration);
        let aim = Aim {
            feet: p.feet,
            ..aim(0.)
        };
        a.pack.items.belt[0] = Some(Stack::one(335));
        l.act(&mut w, &mut a, aim, false, Some(Command::Eat));
        l.time += 31;
        l.act(&mut w, &mut a, aim, false, None);
        assert_eq!(remaining(&l, &a), duration - 31);
        l.time += 1;
        l.act(&mut w, &mut a, aim, false, None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        assert_eq!(remaining(&l, &a), 0);
        assert_eq!(remaining(&l, &b), duration - 32);
        b.vitals.health = 0;
        l.drop_on_death(&mut b, q.feet);
        assert_eq!(remaining(&l, &b), 0);
    }
}

#[test]
fn real_arrow_draw_is_never_shortened_by_a_mirror_or_blind_spell() {
    for (difficulty, first) in [(Difficulty::Normal, 41), (Difficulty::Hard, 61)] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = difficulty;
        let id = add(&mut l, Illusioner, 0, 0);
        let (a, p) = player(7, 6);
        for t in 1..=first + 8 {
            l.tick_players(&mut w, [(&a, &p)]);
            if matches!(t, 18 | 19 | 20 | 39 | 41) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            let e = l
                .visible(point(0, 0))
                .into_iter()
                .find(|e| e.id == id)
                .unwrap();
            let spell = match t {
                1..=20 => Some(Spell::Mirror),
                21..=40 if first == 61 => Some(Spell::Blind),
                _ => None,
            };
            assert_eq!(e.spell(), spell, "{difficulty:?} t={t}");
            assert_eq!(
                l.entities.iter().find(|v| v.id == id).unwrap().form,
                Form::Natural
            );
            if (first - 20..first).contains(&t) {
                assert_eq!(e.mob_signal(), MobSignal::Draw((t + 20 - first) as u8));
            } else if (first..first + 8).contains(&t) {
                assert_eq!(e.mob_signal(), MobSignal::Strike((t - first) as u8));
            }
        }
    }
}
