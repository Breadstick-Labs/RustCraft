use super::*;

fn charge(life: &mut Life, wear: u64, held: u64, creative: bool) -> Explorer {
    let mut a = Explorer {
        owner: 71,
        ..Explorer::default()
    };
    if creative {
        a.mode = crate::progress::Mode::Creative;
    }
    a.pack.items.belt[0] = Some(Stack {
        id: 531,
        meta: wear,
        count: 1,
    });
    let aim = Aim {
        feet: FEET,
        slot: 0,
        direction: [1., 0., 0.],
        can_place: false,
        hit: None,
    };
    assert!(life.wield(&mut a, aim, Some(Command::Use), [0.; 3]));
    life.time += held;
    assert_eq!(
        a.weapon_progress(life.time),
        (wear < 249).then_some(1 + 2 * held.min(10) as u8)
    );
    assert!(life.wield(&mut a, aim, Some(Command::ReleaseWeapon), [0.; 3]));
    assert_eq!(a.weapon_progress(life.time), None);
    a
}

fn reload(life: &mut Life) {
    assert!(valid(life));
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
    assert!(valid(life));
}

#[test]
fn charge_threshold_and_last_point_keep_the_item_in_hand() {
    for (wear, held) in [(0, 9), (249, 10), (249, 240)] {
        let (_, mut life) = range();
        let a = charge(&mut life, wear, held, false);
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack {
                id: 531,
                meta: wear,
                count: 1
            })
        );
        assert!(life.tridents.is_empty() && life.entities.is_empty());
    }
}

#[test]
fn owner_recovers_the_worn_trident_once_after_impact_even_across_saves() {
    for (wear, creative) in [(0, false), (248, false), (0, true)] {
        let (mut w, mut life) = range();
        let mut a = charge(&mut life, wear, 10, creative);
        let mut stranger = Explorer {
            owner: 72,
            ..Explorer::default()
        };
        let id = *life.tridents.keys().next().unwrap();
        let pickup = [1.6, 112., 0.5];
        for elapsed in 0..=8 {
            if elapsed <= 1 {
                reload(&mut life);
            }
            for observer in [FEET, [5., 112., -4.]] {
                let shots = life.visible(observer);
                let mut seen = shots.iter().filter(|e| e.id == id);
                assert!(matches!(
                    seen.next().unwrap().body,
                    Body::Shot {
                        kind: ShotKind::Trident,
                        ..
                    }
                ));
                assert!(seen.next().is_none());
            }
            life.tick_actor(&mut w, &mut stranger, pickup, false);
            assert!(stranger.pack.items.belt[0].is_none());
            life.tick_actor(&mut w, &mut a, pickup, false);
            if elapsed == 8 {
                break;
            }
            assert_eq!(a.pack.items.belt[0].is_some(), creative);
            life.tick(&mut w, &[FEET]);
            assert_eq!(life.lodged_arrows.len(), 1);
        }
        life.tick(&mut w, &[FEET]);
        life.tick_actor(&mut w, &mut a, pickup, false);
        assert!(life.lodged_arrows.is_empty() && life.tridents.is_empty());
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack {
                id: 531,
                meta: wear + u64::from(!creative),
                count: 1
            })
        );
        assert!(a.pack.items.belt[1].is_none());
    }
}

#[test]
fn launching_a_carrying_cube_counts_for_a_trident_without_claiming_an_arrow_wound() {
    use crate::progress::Goal;
    use rustcraft_voxel::player::Player;

    for trident in [true, false] {
        let (mut w, mut life) = range();
        w.set(2, 113, 0, Block::Air);
        w.set(2, 112, 0, Block::Stone);
        let at = [2.5, 113., 0.5];
        life.entity(at, Body::Creature(Creature::SulfurCube), 8);
        let cube = life.entities[0].id;
        assert!(life.give_block(0, Stack::one(5)));
        let mut a = if trident {
            charge(&mut life, 0, 10, false)
        } else {
            life.launch_projectile(START, [2.5, 0., 0.], 262, Some(71));
            Explorer {
                owner: 71,
                ..Default::default()
            }
        };
        let mut avatar = Player::new(1);
        avatar.feet = FEET;
        reload(&mut life);
        life.tick_players(&mut w, [(&a, &avatar)]);
        life.deliver_progress(&mut a);
        let e = life.entities.iter().find(|e| e.id == cube).unwrap();
        assert!(e.at[0] > at[0]);
        assert_eq!(e.health, 8);
        assert_eq!(life.recent_hits.credited_player(cube, life.time), None);
        assert_eq!(a.journal.has(Goal::ThrowTrident), trident);
        assert!(!a.journal.has(Goal::ShootArrow));
        assert!(!a.journal.has(Goal::Enemy));
    }
}

#[test]
fn hit_spends_the_point_once_then_returns_the_same_weapon_from_the_ground() {
    for player in [false, true] {
        let (mut w, mut life) = range();
        life.rules.pvp = true;
        w.set(2, 113, 0, Block::Air);
        for x in -3..=4 {
            w.set(x, 111, 0, Block::Stone);
        }
        let target = [2.5, 112., 0.5];
        if !player {
            life.entity(target, Body::Creature(Creature::Zombie), 20);
        }
        let mut a = charge(&mut life, 99, 10, false);
        assert!(!a.journal.has(crate::progress::Goal::ThrowTrident));
        let id = *life.tridents.keys().next().unwrap();
        if player {
            assert_eq!(
                life.hit_arrows(&mut w, &[(72, target)]),
                vec![(72, 8, None)]
            );
        }
        life.tick(&mut w, &[FEET]);
        assert!(life.tridents[&id].spent);
        if !player {
            // The eight-point strike leaves 12.128 after inherent armor.
            assert_eq!(life.entities[0].health, 13);
        }
        reload(&mut life);
        for _ in 0..24 {
            assert!(life.hit_arrows(&mut w, &[(72, target)]).is_empty());
            life.tick(&mut w, &[FEET]);
            if !player {
                assert_eq!(life.entities[0].health, 13);
            }
        }
        let ground = life.lodged_arrows[0].arrow.at;
        assert_eq!(ground[1], 112.);
        life.tick_actor(&mut w, &mut a, ground, false);
        assert!(!a.journal.has(crate::progress::Goal::ShootArrow));
        // The position-only PvP helper reports a possible hit for a caller
        // to resolve. Only the actual mob impact has inflicted damage here.
        assert_eq!(a.journal.has(crate::progress::Goal::ThrowTrident), !player);
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack {
                id: 531,
                meta: 100,
                count: 1
            })
        );
    }
}

// Straight, level throw from eye height. The point turns back on impact,
// then reaches the floor eight ticks later without hitting another body.
#[test]
fn rebound_applies_gravity_on_the_impact_step() {
    let (mut w, mut life) = range();
    w.set(2, 113, 0, Block::Air);
    for x in 0..4 {
        w.set(x, 111, 0, Block::Stone);
    }
    life.entity([2.5, 112., 0.5], Body::Creature(Creature::Husk), 20);
    let mut a = charge(&mut life, 0, 10, false);
    let id = *life.tridents.keys().next().unwrap();
    let e = life.entities.iter_mut().find(|e| e.id == id).unwrap();
    e.body = Body::Thrown {
        item: 262,
        velocity: [2.5, 0., 0.],
    };
    for t in 1..=16 {
        life.tick(&mut w, &[FEET]);
        if t == 1 {
            let e = life.entities.iter().find(|e| e.id == id).unwrap();
            let v = e.arrow_sample().unwrap().0;
            assert!(
                (v[0] + 0.02475).abs() < 0.000001 && (v[1] + 0.05).abs() < 0.000001,
                "{v:?}"
            );
        }
        assert_eq!(life.lodged_arrows.len(), usize::from(t >= 9), "{t}");
        life.tick_actor(&mut w, &mut a, [2., 112., 0.5], false);
        assert_eq!(a.pack.items.belt[0].is_some(), t == 16);
    }
}

#[test]
fn no_space_or_removed_support_never_turns_the_weapon_into_an_arrow() {
    let (mut w, mut life) = range();
    for x in 0..4 {
        w.set(x, 111, 0, Block::Stone);
    }
    let mut a = charge(&mut life, 17, 12, false);
    let id = *life.tridents.keys().next().unwrap();
    a.pack.items.belt.fill(Some(Stack::one(531)));
    a.pack.items.bag.fill(Some(Stack::one(531)));
    let feet = [2., 112., 0.5];
    for _ in 0..12 {
        life.tick(&mut w, &[FEET]);
        life.tick_actor(&mut w, &mut a, feet, false);
    }
    assert_eq!(life.lodged_arrows[0].arrow.id, id);
    w.set(2, 113, 0, Block::Air);
    life.tick(&mut w, &[FEET]);
    assert!(life.lodged_arrows.is_empty());
    reload(&mut life);
    for _ in 0..20 {
        life.tick(&mut w, &[FEET]);
    }
    assert_eq!(life.lodged_arrows[0].arrow.id, id);
    a.pack.items.belt[3] = None;
    life.tick_actor(&mut w, &mut a, feet, false);
    assert_eq!(
        a.pack.items.belt[3],
        Some(Stack {
            id: 531,
            meta: 18,
            count: 1
        })
    );
    assert!(life.tridents.is_empty());
}

#[test]
fn authority_resolves_one_claim_even_if_the_defender_leaves() {
    for gone in [true, false] {
        let (mut w, mut life) = range();
        life.rules.pvp = true;
        w.set(2, 113, 0, Block::Air);
        for x in 0..4 {
            w.set(x, 111, 0, Block::Stone);
        }
        let mut owner = Explorer {
            owner: 71,
            ..Default::default()
        };
        owner.pack.items.belt[0] = Some(Stack::one(531));
        let aim = Aim {
            feet: FEET,
            slot: 0,
            direction: [1., 0., 0.],
            can_place: false,
            hit: None,
        };
        life.act(&mut w, &mut owner, aim, false, Some(Command::Use));
        life.time += 10;
        life.act(&mut w, &mut owner, aim, false, Some(Command::ReleaseWeapon));
        assert!(owner.pack.items.belt[0].is_none());
        let mut peer = Explorer {
            owner: 72,
            ..Default::default()
        };
        let mut p = Player::new(7);
        p.feet = FEET;
        let mut q = Player::new(7);
        q.feet = [2.5, 112., 0.5];
        life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
        if !gone {
            life.tick_actor(&mut w, &mut peer, q.feet, false);
        }
        for _ in 0..20 {
            life.tick_players(&mut w, [(&owner, &p)]);
        }
        life.tick_actor(&mut w, &mut peer, q.feet, false);
        assert_eq!(peer.vitals.health, if gone { 20 } else { 12 });
        let ground = life.lodged_arrows[0].arrow.at;
        life.tick_actor(&mut w, &mut owner, ground, false);
        assert_eq!(
            owner.pack.items.belt[0],
            Some(Stack {
                id: 531,
                meta: 1,
                count: 1
            })
        );
    }
}

fn valid(l: &Life) -> bool {
    Life::check_custody(
        [(crate::travel::Dimension::Overworld, l)].into_iter(),
        std::iter::empty(),
    )
    .is_ok()
}

#[test]
fn restored_ownership_requires_one_matching_shaft_and_no_second_payload() {
    let (mut w, mut life) = range();
    let _ = charge(&mut life, 19, 12, false);
    let id = *life.tridents.keys().next().unwrap();
    assert!(valid(&life));
    life.throwers.insert(id, 72);
    assert!(!valid(&life));
    life.throwers.insert(id, 71);
    life.tick(&mut w, &[FEET]);
    reload(&mut life);
    assert!(valid(&life));
    let shot = life.lodged_arrows[0].clone();
    life.lodged_arrows.push(shot.clone());
    assert!(!valid(&life));
    life.lodged_arrows.pop();
    life.lodged_arrows[0].recoverable = false;
    assert!(!valid(&life));
    life.lodged_arrows.clear();
    assert!(!valid(&life));
    life.lodged_arrows.push(shot);
    life.alchemy.payloads.insert(id, Stack::one(262));
    assert!(!valid(&life));
    life.alchemy.payloads.remove(&id);
    assert!(valid(&life));
    life.tridents.get_mut(&id).unwrap().stack = Some(Stack::one(264));
    assert!(!valid(&life));
    assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&life).unwrap()).is_err());
}

#[test]
fn a_shattered_pot_releases_the_weapon_to_the_floor() {
    let (mut w, mut life) = range();
    for x in 0..4 {
        w.set(x, 111, 0, Block::Stone);
    }
    w.set(2, 113, 0, Block::DecoratedPot);
    let mut a = charge(&mut life, 19, 12, false);
    for t in 1..=22 {
        life.tick(&mut w, &[FEET]);
        assert_ne!(w.get(2, 113, 0), Block::DecoratedPot);
        assert!(valid(&life), "failed save at {t}");
        assert_eq!(life.tridents.len(), 1, "lost at {t}");
        if t <= 3 {
            reload(&mut life);
        }
    }
    let ground = life.lodged_arrows[0].arrow.at;
    assert_eq!(ground[1], 112.);
    life.tick_actor(&mut w, &mut a, ground, false);
    assert_eq!(
        a.pack.items.belt[0],
        Some(Stack {
            id: 531,
            meta: 20,
            count: 1
        })
    );
    assert!(life.tridents.is_empty() && valid(&life));
}

#[test]
fn expiring_flight_and_lodging_have_no_orphaned_claim_at_save_time() {
    for lodged in [false, true] {
        let (mut w, mut life) = range();
        let _ = charge(&mut life, 10, 10, false);
        if lodged {
            life.tick(&mut w, &[FEET]);
            life.lodged_arrows[0].settled = LIFETIME - 1;
        } else {
            w.set(2, 113, 0, Block::Air);
            life.entities[0].age = 120;
        }
        life.tick(&mut w, &[FEET]);
        assert!(valid(&life) && life.tridents.is_empty());
    }
}

#[test]
fn dormant_throw_resumes_when_the_owner_returns() {
    let (mut w, mut life) = range();
    let mut owner = charge(&mut life, 24, 10, false);
    for _ in 0..180 {
        life.tick(&mut w, &[[129.5, 112., 0.5]]);
    }
    reload(&mut life);
    for _ in 0..8 {
        life.tick(&mut w, &[FEET]);
    }
    life.tick_actor(&mut w, &mut owner, [1.6, 112., 0.5], false);
    assert_eq!(
        owner.pack.items.belt[0],
        Some(Stack {
            id: 531,
            meta: 25,
            count: 1
        })
    );
}
