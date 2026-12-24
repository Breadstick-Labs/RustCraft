use super::*;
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
fn cover(w: &mut World, b: Block) {
    for z in -7..=7 {
        for y in Y..=Y + 5 {
            w.set(2, y, z, b);
        }
    }
}
fn shield(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player) {
    a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
    l.act(
        w,
        a,
        Aim {
            feet: p.feet,
            direction: [-1., 0., 0.],
            ..aim(0.)
        },
        false,
        Some(Command::Use),
    );
}
#[test]
fn steady_beams_lock_before_firing_and_never_change_defender_mid_cast() {
    for (kind, end, damage, guard) in [(Guardian, 90, 6, 1), (ElderGuardian, 70, 8, 3)] {
        for raised in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = Difficulty::Normal;
            let id = add(&mut l, kind, 0, 0);
            let (mut a, p) = player(71, 6);
            let (mut b, q) = player(72, 7);
            if raised {
                shield(&mut l, &mut w, &mut a, &p);
            }
            for t in 1..=end {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
                if t == 10 {
                    assert_eq!(pose(&l, id), MobSignal::Draw(0));
                }
                if t == end - 1 {
                    reload(&mut l);
                }
                if t < end {
                    assert!(!matches!(pose(&l, id), MobSignal::Strike(_)));
                }
            }
            assert_eq!(pose(&l, id), MobSignal::Strike(0));
            l.tick_actor(&mut w, &mut b, q.feet, false);
            assert_eq!(b.vitals.health, 20);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(a.vitals.health, 20 - if raised { guard } else { damage });
            reload(&mut l);
            let (mut fresh, _) = player(71, 6);
            l.tick_actor(&mut w, &mut fresh, p.feet, false);
            assert_eq!(fresh.vitals.health, 20);
        }
    }
}
#[test]
fn a_glass_wall_near_target_substitution_or_a_lost_tick_cancels_the_lock() {
    for reason in 0..4 {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Guardian, 0, 0);
        let (mut a, mut p) = player(71, 6);
        for _ in 1..90 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        match reason {
            0 => cover(&mut w, Block::Glass),
            1 => a.owner += 1,
            2 => l.time += 1,
            _ => p.feet = point(3, 0),
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(!matches!(
            pose(&l, id),
            MobSignal::Strike(_) | MobSignal::Draw(_)
        ));
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 20);
    }
}
#[test]
fn a_warden_sonic_release_bypasses_cover_guard_and_armor_only_in_range() {
    for x in [14.99, 15.] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = add(&mut l, Warden, 0, 0);
        let (mut a, mut p) = player(7, 15);
        p.feet[0] = 0.5 + x;
        shield(&mut l, &mut w, &mut a, &p);
        a.gear.armor[1] = Some(Stack::one(311));
        cover(&mut w, Block::Stone);
        l.alarm(id, a.owner, p.feet);
        let mut shots = Vec::new();
        for t in 1..=351 {
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 211 {
                reload(&mut l);
            }
            if pose(&l, id) == MobSignal::Strike(0) {
                shots.push(t);
                l.tick_actor(&mut w, &mut a, p.feet, false);
                assert_eq!(a.vitals.health, 10);
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(combat::SHIELD)));
                a.vitals = Default::default();
            }
        }
        if x < 15. {
            assert_eq!(shots, [236, 338]);
        } else {
            assert!(shots.is_empty());
        }
    }
}
#[test]
fn auras_observe_owner_and_range_and_expire_after_disconnect() {
    for (kind, period, len) in [(Warden, 120, 260), (ElderGuardian, 1200, 6000)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let (a, p) = player(3, 6);
        let (mut b, q) = player(4, 7);
        b.mode = crate::progress::Mode::Creative;
        let duration = |l: &Life, owner| {
            if kind == Warden {
                l.darkness(owner)
            } else {
                l.mining_fatigue(owner)
            }
        };
        l.time = period - 1 - id % period;
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        reload(&mut l);
        assert_eq!(duration(&l, a.owner), len);
        assert_eq!(duration(&l, b.owner), 0);
        l.time += u64::from(len) - 1;
        l.tick_players(&mut w, [(&b, &q)]);
        assert!(l.afflictions.empty());
    }
}
#[test]
fn movement_angers_one_suspect_without_sensing_a_sneaking_bystander() {
    for sneak in [false, true] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Warden, 0, 0);
        let (a, mut p) = player(6, 10);
        let (b, q) = player(7, -10);
        p.sneaking = sneak;
        cover(&mut w, Block::Stone);
        for n in 1..=95 {
            p.feet[2] = 0.5 + if n % 2 == 0 { 0.15 } else { 0. };
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            if n == 60 {
                reload(&mut l);
            }
        }
        assert_eq!(
            l.brains[&id].plan.focus,
            (!sneak).then_some(brain::Focus::Player(6))
        );
    }
}
#[test]
fn fatigue_accumulates_fractional_swings_and_affects_only_the_cursed_miner() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, ElderGuardian, -6, 0);
    let (mut a, p) = player(1, 0);
    let (mut b, _) = player(2, 0);
    l.time = 1199 - id % 1200;
    l.tick_players(&mut w, [(&a, &p)]);
    let target = Aim {
        feet: p.feet,
        hit: Some(([0, Y - 1, 0], [0, Y, 0])),
        ..aim(0.)
    };
    for _ in 0..40 {
        for actor in [&mut a, &mut b] {
            l.mine(&mut w, actor, target, None, None, &mut Outcome::default());
        }
    }
    assert!(a.progress > 0. && a.progress < b.progress * 0.05);
    assert_eq!(l.mining_fatigue(b.owner), 0);
    l.afflictions.clear(a.owner);
    assert_eq!(l.mining_fatigue(a.owner), 0);
}
#[test]
fn contact_on_extended_spikes_hurts_the_attacker() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(42, 1);
    l.rules.difficulty = Difficulty::Normal;
    add(&mut l, Guardian, 0, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.attack(
        &mut w,
        Aim {
            feet: p.feet,
            ..aim(0.)
        },
        0,
        &mut a,
        0
    ));
    assert_eq!(a.vitals.health, 18);
}
