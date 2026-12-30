use super::*;
use crate::alchemy::{Delivery, Formula, SPECTRAL};

pub(super) fn input(l: &mut Life, a: &mut Explorer, slot: usize, cmd: Command) {
    let aim = Aim {
        feet: FEET,
        slot,
        direction: [1., 0., 0.],
        can_place: false,
        hit: None,
    };
    assert!(l.wield(a, aim, Some(cmd), [0.; 3]));
}

#[test]
fn both_weapons_draw_from_the_offhand_before_the_belt_and_bag() {
    for weapon in [261, 532] {
        for other in [None, Some(Stack::one(262))] {
            let (_, mut l) = range();
            let mut a = Explorer::default();
            a.pack.items.belt[0] = Some(Stack::one(weapon));
            a.pack.items.belt[2] = other;
            a.pack.items.bag[2] = other;
            let arrow = Stack::one(SPECTRAL);
            a.gear.offhand = Some(arrow);
            input(&mut l, &mut a, 0, Command::Use);
            assert!(a.weapon.is_some());
            l.time += 25;
            input(&mut l, &mut a, 0, Command::ReleaseWeapon);
            assert_eq!(a.gear.offhand, None);
            assert_eq!(a.pack.items.belt[2], other);
            assert_eq!(a.pack.items.bag[2], other);
            if weapon == 532 {
                assert_eq!(a.pack.items.belt[0].unwrap().loaded_arrow(), Some(arrow));
                input(&mut l, &mut a, 0, Command::Use);
            }
            assert_eq!(l.entities.len(), 1);
            assert_eq!(l.alchemy.payloads.get(&l.entities[0].id), Some(&arrow));
        }
    }
}

#[test]
fn removing_the_last_offhand_arrow_mid_draw_does_not_create_ammunition() {
    for weapon in [261, 532] {
        let (_, mut l) = range();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(weapon));
        a.gear.offhand = Some(Stack::one(262));
        input(&mut l, &mut a, 0, Command::Use);
        a.gear.offhand = None;
        l.time += 25;
        input(&mut l, &mut a, 0, Command::ReleaseWeapon);
        assert!(l.entities.is_empty() && a.weapon.is_none());
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(weapon)));
    }
}

#[test]
fn incomplete_draw_cannot_spend_a_point_or_pick_up_an_arrow_retroactively() {
    let (_, mut l) = range();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(532));
    for (has_arrow, t) in [(false, 40), (true, 24)] {
        a.pack.items.belt[2] = has_arrow.then(|| Stack::one(262));
        input(&mut l, &mut a, 0, Command::Use);
        l.time += t;
        a.pack.items.belt[2] = Some(Stack::one(262));
        input(&mut l, &mut a, 0, Command::ReleaseWeapon);
        assert_eq!(a.pack.items.belt[2], Some(Stack::one(262)));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(532)));
        assert!(l.entities.is_empty() && a.weapon.is_none());
    }
}

#[test]
fn a_single_loaded_arrow_survives_an_inventory_move_and_world_restart() {
    for arrow in [
        Stack::one(262),
        Stack::one(SPECTRAL),
        Formula::from_index(7).unwrap().stack(Delivery::Tipped),
    ] {
        for wear in [0, 464] {
            let (_, mut l) = range();
            let mut a = Explorer {
                owner: 75,
                ..Explorer::default()
            };
            a.pack.items.belt[0] = Some(Stack {
                meta: wear,
                ..Stack::one(532)
            });
            a.pack.items.belt[1] = Some(arrow);
            input(&mut l, &mut a, 0, Command::Use);
            assert_eq!(a.weapon_progress(l.time), Some(1));
            l.time += 24;
            l.finish_loading(&mut a);
            assert_eq!(a.pack.items.belt[1], Some(arrow));
            assert_eq!(a.weapon_progress(l.time), Some(20));
            l.time += 1;
            l.finish_loading(&mut a);
            assert!(a.weapon.is_none());
            input(&mut l, &mut a, 0, Command::ReleaseWeapon);
            assert!(l.entities.is_empty());
            assert!(a.pack.items.belt[1].is_none());
            a.pack.items.belt.swap(0, 3);
            a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
            assert_eq!(a.pack.items.belt[3].unwrap().loaded_arrow(), Some(arrow));
            assert!(!a.journal.has(crate::progress::Goal::ShootCrossbow));
            l.time += 150;
            input(&mut l, &mut a, 3, Command::Use);
            assert_eq!(l.entities.len(), 1);
            assert!(a.journal.has(crate::progress::Goal::ShootCrossbow));
            assert!(!a.journal.has(crate::progress::Goal::ShootArrow));
            let e = &l.entities[0];
            assert!(l.arrow_flights[&e.id].crossbow);
            assert!(matches!(e.body,Body::Thrown{item:262,velocity} if velocity==[3.15,0.,0.]));
            assert_eq!(l.drawn_arrows[&e.id], (true, true));
            assert_eq!(l.throwers[&e.id], 75);
            assert_eq!(
                l.alchemy.payloads.get(&e.id).copied(),
                (arrow.id != 262).then_some(arrow)
            );
            assert_eq!(
                a.pack.items.belt[3],
                (wear == 0).then_some(Stack {
                    meta: 1,
                    ..Stack::one(532)
                })
            );
            input(&mut l, &mut a, 3, Command::ReleaseWeapon);
            assert_eq!(l.entities.len(), 1);
        }
    }
}

#[test]
fn creative_shots_spend_the_charge_once_even_after_the_action_restores_items() {
    for wear in [0, 464] {
        let (mut w, mut l) = range();
        let mut a = Explorer {
            mode: crate::progress::Mode::Creative,
            ..Explorer::default()
        };
        let aim = Aim {
            feet: FEET,
            direction: [1., 0., 0.],
            slot: 0,
            can_place: false,
            hit: None,
        };
        let empty = Stack {
            meta: wear,
            ..Stack::one(532)
        };
        a.pack.items.belt[0] = Some(empty);
        a.gear.offhand = Some(Stack::one(SPECTRAL));
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        l.time += 25;
        l.act(&mut w, &mut a, aim, false, Some(Command::ReleaseWeapon));
        assert_eq!(a.pack.items.belt[0].unwrap().loaded_arrow(), a.gear.offhand);
        for _ in 0..2 {
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(l.entities.len(), 1);
            assert_eq!(a.pack.items.belt[0], Some(empty));
            assert_eq!(a.gear.offhand, Some(Stack::one(SPECTRAL)));
        }
        assert!(a.weapon.is_some());
    }
}

#[test]
fn ready_creative_and_full_world_shots_never_produce_free_pickups() {
    let (_, mut l) = range();
    let mut a = Explorer {
        mode: crate::progress::Mode::Creative,
        ..Explorer::default()
    };
    a.pack.items.belt[0] = Some(Stack::one(532));
    input(&mut l, &mut a, 0, Command::Use);
    l.time += 25;
    input(&mut l, &mut a, 0, Command::ReleaseWeapon);
    for _ in 0..256 {
        l.entity(FEET, Body::Drop(Stack::one(1)), 1);
    }
    input(&mut l, &mut a, 0, Command::Use);
    assert_eq!(
        a.pack.items.belt[0].unwrap().loaded_arrow(),
        Some(Stack::one(262))
    );
    l.entities.clear();
    input(&mut l, &mut a, 0, Command::Use);
    assert_eq!(l.drawn_arrows[&l.entities[0].id], (true, false));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(532)));
}

#[test]
fn only_a_crossbow_can_load_the_offhand_rocket_and_the_bolt_survives_a_save() {
    let (_, mut l) = range();
    let mut a = Explorer::default();
    a.gear.offhand = Stack::checked(844, 2, 2);
    a.pack.items.belt[0] = Some(Stack::one(261));
    input(&mut l, &mut a, 0, Command::Use);
    assert!(a.weapon.is_none());
    a.pack.items.belt[0] = Some(Stack::one(532));
    input(&mut l, &mut a, 0, Command::Use);
    l.time += 25;
    input(&mut l, &mut a, 0, Command::ReleaseWeapon);
    let mut a: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    assert_eq!(a.gear.offhand, Stack::checked(844, 2, 1));
    assert_eq!(a.pack.items.belt[0].unwrap().loaded_arrow(), a.gear.offhand);
    input(&mut l, &mut a, 0, Command::Use);
    assert!(a.journal.has(crate::progress::Goal::ShootCrossbow));
    assert_eq!(a.pack.items.belt[0], Stack::checked(532, 3, 1));
    let shot = l.entities.last().unwrap();
    assert!(matches!(shot.body, Body::Thrown { item: 844, .. }));
    assert!(matches!(
        shot.form,
        Form::Rocket {
            path: form::RocketPath::Straight,
            meta: 2,
            fuse: 40..=51,
            ..
        }
    ));
    assert_eq!(l.throwers[&shot.id], a.owner);
}

#[test]
fn a_tipped_bolt_separates_direct_hits_from_instant_magic() {
    use crate::{
        alchemy::{Grade, Kind},
        progress::Goal,
    };
    use rustcraft_voxel::player::Player;

    for (kind, tip) in [
        (Creature::Pillager, Kind::Harming),
        (Creature::Skeleton, Kind::Healing),
    ] {
        // The bolt deals 7–11, then the tip tops up to 12. If recovery
        // refuses the bolt, the coating never reaches its target.
        for (hp, recovering, direct_kill) in
            [(1, false, true), (12, false, false), (1, true, false)]
        {
            let (mut w, mut l) = range();
            w.set(2, 113, 0, Block::Air);
            let mut a = Explorer {
                owner: 75,
                ..Default::default()
            };
            let mut avatar = Player::new(77);
            avatar.feet = [52.5, 112., 0.5];
            l.entity([2.5, 112., 0.5], Body::Creature(kind), hp);
            if recovering {
                l.creature_recovery.insert(l.next_id, (l.time, 11));
            }
            let arrow = Formula::find(tip, Grade::Strong)
                .unwrap()
                .stack(Delivery::Tipped);
            let mut tool = Stack::one(532);
            tool.load_arrow(arrow);
            a.pack.items.belt[0] = Some(tool);
            input(&mut l, &mut a, 0, Command::Use);
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.tick_players(&mut w, [(&a, &avatar)]);
            l.record_progress(&mut a, avatar.feet);
            assert_eq!(a.journal.has(Goal::Enemy), !recovering, "{kind:?} {hp}");
            if recovering {
                assert!(
                    l.entities
                        .iter()
                        .any(|e| matches!(e.body, Body::Creature(k) if k == kind) && e.health == 1)
                );
            }
            assert_eq!(a.journal.has(Goal::ShootArrow), !recovering);
            assert_eq!(
                a.journal.has(Goal::PillagerShot),
                direct_kill && kind == Creature::Pillager
            );
            assert_eq!(
                a.journal.has(Goal::Snipe),
                direct_kill && kind == Creature::Skeleton
            );
        }
    }
}

#[test]
fn a_pillager_requires_a_crossbow_kill_even_after_a_shaft_is_saved() {
    use crate::progress::Goal;
    for (charged, kind) in [
        (false, Creature::Pillager),
        (true, Creature::Pillager),
        (true, Creature::Skeleton),
    ] {
        let (mut w, mut l) = range();
        let mut a = Explorer {
            owner: 75,
            ..Default::default()
        };
        w.set(2, 113, 0, Block::Air);
        l.entity([2.5, 112., 0.5], Body::Creature(kind), 1);
        if charged {
            a.pack.items.belt[0] = Some(Stack::charged_crossbow());
            input(&mut l, &mut a, 0, Command::Use);
        } else {
            l.launch_projectile(START, SPEED, 262, Some(75));
        }
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(!a.journal.has(Goal::PillagerShot));
        l.tick(&mut w, &[FEET]);
        l.record_progress(&mut a, FEET);
        assert!(a.journal.has(Goal::ShootArrow));
        assert!(a.journal.has(Goal::Enemy));
        assert_eq!(
            a.journal.has(Goal::PillagerShot),
            charged && kind == Creature::Pillager
        );
    }
}
