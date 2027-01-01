use super::*;
use Creature::{IronGolem, MagmaCube, Slime};
use brain::Focus;

fn cube(l: &mut Life, k: Creature, n: u8) -> u64 {
    let id = add(l, k, 0, 0);
    assert!(l.entities.last_mut().unwrap().set_cube_size(n));
    id
}

fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

#[test]
fn air_time_and_landing_match_each_size_across_a_midair_reload() {
    let (base, mut w) = arena();
    for (kind, n, apex, air) in [
        (Slime, 1, 1.252, 12),
        (Slime, 2, 1.252, 12),
        (Slime, 3, 1.252, 12),
        (Slime, 4, 1.252, 12),
        (MagmaCube, 1, 1.836, 14),
        (MagmaCube, 2, 2.517, 16),
        (MagmaCube, 4, 4.154, 21),
    ] {
        let mut l = base.clone();
        let id = cube(&mut l, kind, n);
        let mut replay = None::<Life>;
        let mut peak = 0f32;
        let mut landed = 0;
        let mut jumps = vec![];
        let mut previous = 0.;
        for t in 1..=115 {
            let target = point(13, 0);
            l.tick(&mut w, &[target]);
            let at = mob(&l, id).at;
            let y = at[1] - Y as f32;
            peak = peak.max(y);
            if previous == 0. && y > 0. {
                jumps.push(t);
            }
            if previous > 0. && y == 0. && landed == 0 {
                landed = t;
            }
            previous = y;
            if let Some(copy) = &mut replay {
                copy.tick(&mut w, &[target]);
                assert_eq!(mob(copy, id).at, at);
            }
            if t == 5 || t == air + 2 {
                replay = Some(reload(&l));
            }
        }
        println!("{kind:?} n={n} apex {peak:.4} landed {landed} jumps {jumps:?}");
        assert!((peak - apex).abs() < 0.002);
        assert_eq!(landed, air);
        assert_eq!(jumps[0], 1);
        let rest = jumps[1] - air;
        let expected = if kind == MagmaCube {
            26..=76
        } else if n == 1 {
            20..=58
        } else {
            6..=18
        };
        assert!(expected.contains(&rest));
    }
}

#[test]
fn damage_and_range_cover_each_size_and_each_player_independently() {
    let (base, mut w) = arena();
    for (kind, n, hit) in [
        (Slime, 1, 0),
        (Slime, 2, 2),
        (Slime, 3, 3),
        (Slime, 4, 4),
        (MagmaCube, 1, 3),
        (MagmaCube, 2, 4),
        (MagmaCube, 4, 6),
    ] {
        for reverse in [false, true] {
            let mut l = base.clone();
            let id = cube(&mut l, kind, n);
            l.rules.difficulty = Difficulty::Normal;
            let (mut a, mut p) = player(2, 1);
            let (mut b, mut q) = player(1, -1);
            // Keep the ten-tick food regeneration cycle out of the damage window.
            a.vitals.food = 16;
            b.vitals.food = 16;
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(1)));
            // Isolate the ground contact window independently of jumping.
            l.entities[0].at = point(0, 0);
            let start = l.time;
            for age in std::iter::once(0).chain(0..=10) {
                l.time = start + age;
                // Reset displacement so both avatars remain in range after recoil.
                p.feet = point(1, 0);
                q.feet = point(-1, 0);
                if reverse {
                    l.tick_avatar(&mut w, &mut b, &mut q, false);
                }
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                if !reverse {
                    l.tick_avatar(&mut w, &mut b, &mut q, false);
                }
                let hp = 20 - if age >= 10 { 2 * hit } else { hit };
                assert_eq!(
                    (a.vitals.health, b.vitals.health),
                    (hp, hp),
                    "{kind:?} {n} t={age}"
                );
                l = reload(&l);
                if hit > 0 && age == 0 {
                    assert_eq!(
                        l.brains[&id].signal(l.time),
                        Some((MobSignal::Strike(0), point(-1, 0)))
                    );
                }
            }
            let mut remote = player(3, 0).0;
            let reach = 1.1 + 0.26 * f32::from(n);
            let at = point(0, 0);
            let corner = |r: f32| [at[0] + r, at[1], at[2] + r];
            l.tick_actor(&mut w, &mut remote, corner(reach + 0.03), false);
            assert_eq!(remote.vitals.health, 20);
            l.tick_actor(&mut w, &mut remote, corner(reach - 0.03), false);
            assert_eq!(remote.vitals.health, 20 - hit);
        }
    }
}

#[test]
fn eyes_and_ceiling_recheck_after_block_placement() {
    let (mut l, mut w) = arena();
    let id = cube(&mut l, Slime, 2);
    let (mut a, mut p) = player(8, 16);
    p.feet[0] += 0.1;
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.brains[&id].plan.focus.is_none());
    l.entities[0].at = point(0, 0);
    p.feet = point(16, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(8)));
    p.feet = [1.94, Y as f32, 0.5];
    l.entities[0].at = point(0, 0);
    for y in Y..=Y + 3 {
        w.set(1, y, 0, Block::IronBars);
    }
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(a.vitals.health, 20);
    for y in Y..=Y + 3 {
        w.set(1, y, 0, Block::Air);
    }
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(a.vitals.health, 18);
    let (mut l, mut w) = arena();
    let id = cube(&mut l, MagmaCube, 4);
    for x in -3..=10 {
        for z in -4..=4 {
            w.set(x, Y + 3, z, Block::Stone);
        }
    }
    for y in Y..=Y + 3 {
        for z in -4..=4 {
            w.set(3, y, z, Block::Stone);
        }
    }
    for _ in 0..60 {
        l.tick(&mut w, &[point(6, 0)]);
        let e = mob(&l, id);
        assert!(e.at[1] + 2.08 <= Y as f32 + 3.);
        assert!(l.brains[&id].plan.focus.is_none());
        assert!(e.at[0] + 1.04 <= 3.);
    }
}

#[test]
fn golems_are_secondary_targets_and_contact_is_harmless_for_tiny_slimes() {
    for (kind, n, hit) in [(Slime, 1, 0), (Slime, 2, 2), (MagmaCube, 4, 6)] {
        let (mut l, mut w) = arena();
        let id = cube(&mut l, kind, n);
        let iron = add(&mut l, IronGolem, 0, 0);
        // Keep the guard on cooldown during both target-selection ticks.
        let me = Mob::snapshot(mob(&l, iron), &l.environment, true, l.time).unwrap();
        let mut guard = Brain::new(me, l.time);
        guard.next_attack = l.time + 20;
        l.brains.insert(iron, guard);
        let (mut creative, mut p) = player(9, 1);
        creative.mode = crate::progress::Mode::Creative;
        l.tick_players(&mut w, [(&creative, &p)]);
        assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(iron)));
        assert_eq!(mob(&l, iron).health, 20 - hit);
        l.tick_avatar(&mut w, &mut creative, &mut p, false);
        assert_eq!(creative.vitals.health, 20);
        let (a, p) = player(4, 5);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(4)));
    }
}

#[test]
fn shield_cooldown_peaceful_and_old_brain_saves() {
    let (mut l, mut w) = arena();
    let id = cube(&mut l, MagmaCube, 2);
    let (mut actor, mut p) = player(9, 1);
    p.yaw = -std::f32::consts::FRAC_PI_2;
    actor.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
    l.act(
        &mut w,
        &mut actor,
        Aim {
            feet: p.feet,
            direction: [-1., 0., 0.],
            can_place: true,
            ..aim(1.)
        },
        false,
        Some(Command::Use),
    );
    l.time += 8;
    l.tick_players(&mut w, [(&actor, &p)]);
    let old = serde_json::to_string(&l).unwrap();
    assert!(!old.contains("cube_contacts"));
    l = serde_json::from_str(&old).unwrap();
    for _ in 0..2 {
        l.tick_avatar(&mut w, &mut actor, &mut p, false);
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.pack.items.belt[0].unwrap().meta, 5);
        l = reload(&l);
    }
    assert_eq!(
        l.brains[&id].signal(l.time).unwrap().0,
        MobSignal::Strike(0)
    );
    l.rules.difficulty = Difficulty::Peaceful;
    l.time += 10;
    l.tick_avatar(&mut w, &mut actor, &mut p, false);
    assert_eq!(actor.pack.items.belt[0].unwrap().meta, 5);
    l.tick_players(&mut w, [(&actor, &p)]);
    assert!(l.entities.iter().all(|e| e.id != id));
}

#[test]
fn observed_springs_have_short_lived_edges_without_altering_body_or_saves() {
    use crate::life::CubePulse::{Jump, Land};
    use Creature::SulfurCube;
    let (base, mut w) = arena();
    for (kind, n, air) in [
        (Slime, 3, 12),
        (MagmaCube, 4, 21),
        (SulfurCube, 2, 12),
        (SulfurCube, 1, 12),
    ] {
        let mut l = base.clone();
        let id = if kind == SulfurCube {
            let id = add(&mut l, kind, 0, 0);
            if n == 1 {
                l.entities.last_mut().unwrap().body = Body::Young(kind);
            }
            id
        } else {
            cube(&mut l, kind, n)
        };
        let seen = |l: &Life| {
            l.visible(point(0, 0))
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
        };
        let size = mob(&l, id).cube_size();
        let mut peak = 0f32;
        for t in 1..=air + 3 {
            l.tick(&mut w, &[point(13, 0)]);
            let e = seen(&l);
            peak = peak.max(e.at[1] - Y as f32);
            let pulse = if t <= 3 {
                Some(Jump(t - 1))
            } else if (air..air + 3).contains(&t) {
                Some(Land(t - air))
            } else {
                None
            };
            assert_eq!(e.cube_pulse(), pulse, "{kind:?} {n} tick {t} at {:?}", e.at);
            assert_eq!(e.cube_size(), size);
            assert_eq!(mob(&l, id).as_view().cube_pulse(), None);
            if t == 1 || t == air {
                assert_eq!(seen(&reload(&l)).cube_pulse(), None);
            }
        }
        if kind == SulfurCube {
            assert!((peak - 1.2522).abs() < 0.002);
        }
    }
}
