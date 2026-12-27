use super::*;
use Creature::*;

mod drive;

fn actor(l: &Life, id: u64) -> &Entity {
    l.entities.iter().find(|e| e.id == id).unwrap()
}

pub(super) fn assert_formation(l: &Life, round: u8) {
    let beasts = l
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Ravager)))
        .count();
    let expected = match round {
        5 => vec![Pillager; beasts],
        7 | 8 => std::iter::once(Evoker)
            .chain(std::iter::repeat_n(Vindicator, beasts - 1))
            .collect(),
        _ => vec![],
    };
    assert_eq!(l.jockeys.len(), expected.len(), "wave {round}");
    assert!(l.valid_horses());
    let viewer = Explorer::default();
    let view = l.horse_view(WATCH, &l.resident_views(), &viewer, []);
    assert_eq!(view.jockeys, l.jockeys);
    assert!(view.valid(&l.resident_views(), &viewer, 0));
    for (&link, kind) in l.jockeys.iter().zip(expected) {
        let m = actor(l, link.mount);
        let r = actor(l, link.rider);
        assert!(matches!(m.body, Body::Creature(Ravager)));
        assert!(matches!(r.body, Body::Creature(k) if k == kind));
        assert!(!r.raid_captain());
        assert_eq!(l.jockey_vehicle(r), Some(Ravager));
        assert_eq!((m.health, r.health), (100, 24));
        assert!(l.raids.contains(m.id) && l.raids.contains(r.id));
        assert_eq!(r.at, [m.at[0], m.at[1] + 1.6625, m.at[2] - 0.0625]);
    }
}

fn ready(round: u8) -> (Life, World) {
    let (mut l, w) = start(Difficulty::Hard, 2);
    let event = &mut l.raids.0[0];
    event.wave = round - 1;
    event.cooldown = 1;
    event.site = Some([8, 116, 8]);
    (l, w)
}

#[test]
fn either_half_can_die_without_releasing_the_other_from_the_raid() {
    for wave in [5, 7] {
        let (mut l, mut w) = ready(wave);
        advance(&mut l, &mut w, 1);
        assert_formation(&l, wave);
        for &pair in &l.jockeys {
            for dead in [pair.mount, pair.rider] {
                let mut trial = reload(&l);
                let survivor = if dead == pair.rider {
                    pair.mount
                } else {
                    pair.rider
                };
                let hp = actor(&trial, survivor).health;
                let index = trial.entities.iter().position(|e| e.id == dead).unwrap();
                let victim = trial.entities.remove(index);
                trial.finish_creature(&mut w, victim, 0);
                assert!(!trial.in_jockey_pair(survivor));
                assert_eq!(trial.jockeys.len() + 1, l.jockeys.len());
                let mut trial = reload(&trial);
                advance(&mut trial, &mut w, 1);
                assert!(trial.valid_horses());
                assert_eq!(actor(&trial, survivor).health, hp);
                assert!(!trial.raids.contains(dead));
                assert!(trial.raids.contains(survivor));
                assert_eq!(
                    trial.raids.0[0].members.len() + 1,
                    l.raids.0[0].members.len()
                );
            }
        }
    }
}

#[test]
fn active_riders_survive_distance_then_retire_after_the_event() {
    let (mut l, mut w) = ready(7);
    advance(&mut l, &mut w, 1);
    assert_formation(&l, 7);
    let pairs = l.jockeys.clone();
    let remote = Observer::at([200., 116., 0.]);
    l.retire_wildlife(&w, &[remote]);
    assert_formation(&l, 7);
    l.raids.0.clear();
    for _ in 0..2 {
        l.retire_wildlife(&w, &[remote]);
        l.sync_jockeys();
        l = reload(&l);
        assert!(l.jockeys.is_empty() && l.valid_horses());
    }
    assert!(
        !l.entities
            .iter()
            .any(|e| pairs.iter().any(|j| j.contains(e.id)))
    );

    let (mut l, mut w) = ready(5);
    advance(&mut l, &mut w, 1);
    assert_formation(&l, 5);
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[WATCH]);
    let restored = reload(&l);
    assert!(restored.raids.empty());
    assert!(restored.jockeys.is_empty() && restored.valid_horses());
    assert!(!restored.entities.iter().any(wave::eligible));
}

#[test]
fn rider_capacity_is_reserved_before_the_first_spawn() {
    let (l, mut w) = ready(5);
    let mut preview = l.clone();
    advance(&mut preview, &mut w, 1);
    assert_formation(&preview, 5);
    let wave = preview.entities.len() - l.entities.len();
    for limit in [256, 257] {
        let mut actual = l.clone();
        while actual.entities.len() < limit - wave {
            actual.drop_stack(WATCH, Stack::one(1));
        }
        let before = actual.entities.len();
        advance(&mut actual, &mut w, 1);
        if limit == 256 {
            assert_eq!(actual.entities.len(), 256);
            assert_formation(&actual, 5);
        } else {
            assert!(actual.raids.empty());
            assert_eq!(actual.entities.len(), before);
            assert!(actual.jockeys.is_empty());
        }
    }
}

#[test]
fn actors_above_the_beast_block_the_seat_and_force_another_site() {
    let (mut l, mut w) = ready(5);
    let columns = w.loaded_count();
    l.spawn_creature([8.5, 118.5, 8.5], Cow);
    advance(&mut l, &mut w, 1);
    assert_formation(&l, 5);
    let m = actor(&l, l.jockeys[0].mount);
    assert_ne!(m.at, [8.5, 116., 8.5]);
    assert_eq!(columns, w.loaded_count());
}

#[test]
fn partial_frames_and_invalid_ravager_links_are_rejected() {
    let (mut l, mut w) = ready(7);
    advance(&mut l, &mut w, 1);
    let l = reload(&l);
    assert_formation(&l, 7);
    let viewer = Explorer::default();
    for &j in &l.jockeys {
        let pair = [actor(&l, j.mount).as_view(), actor(&l, j.rider).as_view()];
        let view = l.horse_view(WATCH, &pair, &viewer, []);
        assert_eq!(view.jockeys, [j]);
        for remaining in pair.as_chunks::<1>().0 {
            assert!(
                l.horse_view(WATCH, remaining, &viewer, [])
                    .jockeys
                    .is_empty()
            );
            assert!(!view.valid(remaining, &viewer, 0));
        }
        for mode in 0..7 {
            let mut bad = l.clone();
            let rider = bad.entities.iter_mut().find(|e| e.id == j.rider).unwrap();
            match mode {
                0 => rider.body = Body::Creature(Witch),
                1 => rider.body = Body::Young(Vindicator),
                2 => rider.at[1] += 0.01,
                3 => rider.health = 25,
                4 => {
                    bad.entities
                        .iter_mut()
                        .find(|e| e.id == j.mount)
                        .unwrap()
                        .health = 101
                }
                5 => bad.jockeys.push(j),
                _ => bad.jockeys[0].mount = j.rider,
            }
            assert!(!bad.valid_horses());
            let mut frame = view.clone();
            frame.jockeys = bad.jockeys.clone();
            assert!(!frame.valid(&bad.resident_views(), &viewer, 0));
        }
    }
}
