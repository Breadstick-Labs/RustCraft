use super::*;

const AIM: Aim = Aim {
    feet: [7.5, 112., 4.5],
    direction: [0., 0., 1.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn open_lane() -> World {
    let mut w = World::new(77);
    for z in 2..=13 {
        for y in 111..=115 {
            w.set(7, y, z, if y == 111 { Block::Stone } else { Block::Air });
        }
    }
    w
}

#[test]
fn spear_all_stage_transitions_are_inclusive_after_windup() {
    let mut l = Life::default();
    let mut a = Explorer::default();
    for (id, [delay, seat, knock, hurt]) in (533..=539).zip([
        [15, 100, 200, 300],
        [14, 90, 180, 275],
        [13, 80, 165, 250],
        [12, 50, 135, 225],
        [14, 70, 170, 275],
        [10, 60, 130, 200],
        [8, 50, 110, 175],
    ]) {
        let tier = profile(id).unwrap();
        a.weapon = Some(WeaponUse {
            hand: crate::life::Hand::Main,
            slot: 0,
            item: id,
            since: 51,
        });
        for boundary in [0, seat, knock, hurt] {
            for step in -1..=1 {
                let t: i32 = boundary + step;
                l.time = 51 + (delay + t) as u64;
                let drive = Drive::start(&l, &a, AIM, None, tier);
                assert_eq!(drive.is_some(), (0..=hurt).contains(&t), "{id} {t}");
                if let Some(mut d) = drive {
                    d.speed = 16.;
                    l.spear_contacts.last.clear();
                    let contact = d.contact(&mut l, Victim::Mob(5), [0.; 3]).unwrap();
                    assert_eq!(contact.unseat, t <= seat);
                    assert_eq!(contact.push, t <= knock);
                    assert!(contact.damage > 0);
                }
            }
        }
    }
}

#[test]
fn spear_charge_effects_depend_on_projected_speed_and_relative_motion() {
    let mut l = Life::default();
    for (id, (damage, threshold)) in (533..=539).zip([
        (5, 14.),
        (5, 13.),
        (5, 12.),
        (6, 11.),
        (5, 13.),
        (7, 10.),
        (8, 9.),
    ]) {
        let mut check = |speed, target| {
            let d = Drive {
                owner: 1,
                since: 0,
                age: 0,
                tier: profile(id).unwrap(),
                speed,
                direction: AIM.direction,
                strength: 0,
            };
            l.spear_contacts.last.clear();
            d.contact(&mut l, Victim::Mob(1), [0.5, 0., target])
        };
        assert_eq!(check(4.59, 0.), None);
        assert!(!check(4.6, 0.).unwrap().push);
        // Incoming targets can run onto a stationary spear. Backpedaling
        // cancels damage even at the same closing speed.
        assert_eq!(check(-1., -0.35), None);
        assert_eq!(check(-0.001, -0.30), None);
        assert_eq!(
            check(0., -0.30),
            Some(Impact {
                damage,
                push: false,
                unseat: false
            })
        );
        assert_eq!(
            check(6., 0.),
            Some(Impact {
                damage,
                push: true,
                unseat: false
            })
        );
        assert_eq!(
            check(5.1, 0.30),
            Some(Impact {
                damage: 0,
                push: true,
                unseat: false
            })
        );
        assert_eq!(check(5.09, 0.30), None);
        assert!(!check(threshold - 0.01, 0.).unwrap().unseat);
        assert!(check(threshold, 0.).unwrap().unseat);
    }
}

#[test]
fn spear_contact_timer_is_per_target_per_use_and_tracks_slow_contacts() {
    let mut l = Life::default();
    let mut d = Drive {
        owner: 9,
        since: 0,
        age: 0,
        tier: profile(539).unwrap(),
        speed: 0.,
        direction: AIM.direction,
        strength: 0,
    };
    let target = Victim::Mob(12);
    assert_eq!(d.contact(&mut l, target, [0.; 3]), None);
    d.speed = 7.;
    for tick in 1..=20 {
        l.track_spears(true);
        l.time = tick;
        assert_eq!(d.contact(&mut l, target, [0.; 3]).is_some(), tick % 10 == 0);
        if tick == 1 {
            assert!(d.contact(&mut l, Victim::Peer(12), [0.; 3]).is_some());
            assert!(d.contact(&mut l, Victim::Mob(13), [0.; 3]).is_some());
            assert!(
                Drive { owner: 10, ..d }
                    .contact(&mut l, target, [0.; 3])
                    .is_some()
            );
            assert!(
                Drive { since: 1, ..d }
                    .contact(&mut l, target, [0.; 3])
                    .is_some()
            );
        }
    }
    l.track_spears(false);
    assert!(l.spear_contacts.last.is_empty());
}

#[test]
fn offhand_spear_spends_only_its_own_durability_and_stops_on_break() {
    let mut w = open_lane();
    for main in [None, Some(Stack::one(1))] {
        for wear in [0, 249] {
            let mut l = Life::default();
            let mut a = Explorer::default();
            a.pack.items.belt[0] = main;
            let mut spear = Stack::one(536);
            spear.meta = wear;
            a.gear.offhand = Some(spear);
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
            assert!(a.charging_spear(0));
            l.spawn_creature([7.5, 112., 7.8], Creature::Zombie);
            l.track_spears(true);
            l.entities[0].at[2] -= 0.3;
            l.time = 12;
            assert!(l.act(&mut w, &mut a, AIM, false, None).thrust.is_some());
            assert_eq!(l.entities[0].health, 15);
            assert_eq!(a.pack.items.belt[0], main);
            assert_eq!(a.gear.offhand.map(|s| s.meta), (wear == 0).then_some(1));
            assert_eq!(a.charging_spear(0), wear == 0);
        }
    }
}

#[test]
fn offhand_spear_cancels_on_release_selection_or_replacement() {
    let mut w = open_lane();
    for (slot, cmd, swap) in [
        (0, Some(Command::EndMeal), false),
        (0, Some(Command::ReleaseWeapon), false),
        (0, Some(Command::CancelWeapon), false),
        (1, None, false),
        (0, None, true),
    ] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.gear.offhand = Some(Stack::one(536));
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(a.charging_spear(0));
        if swap {
            a.gear.offhand = Some(Stack::one(537));
        }
        l.time = 12;
        assert!(
            l.act(&mut w, &mut a, Aim { slot, ..AIM }, false, cmd)
                .thrust
                .is_none()
        );
        assert!(a.weapon.is_none());
    }
}

#[test]
fn offhand_spear_defers_to_main_hand_placement_meal_guard_and_spear() {
    let mut w = open_lane();
    for id in [1, 260, 267, 535] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.vitals.food = 8;
        a.gear.offhand = Some(Stack::one(536));
        a.pack.items.belt[0] = Some(Stack::one(id));
        let aim = if id == 1 {
            Aim {
                hit: Some(([7, 111, 7], [7, 112, 7])),
                can_place: true,
                ..AIM
            }
        } else {
            AIM
        };
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert!(!a.weapon.is_some_and(|u| u.hand == Hand::Off));
        match id {
            1 => assert_eq!(w.loaded_block([7, 112, 7]), Some(Block::Stone)),
            260 => assert!(a.interaction.eating()),
            267 => assert!(a.blocking()),
            _ => assert_eq!(a.weapon.unwrap().item, id),
        }
    }
}

#[test]
fn spear_passive_charge_hits_incoming_foes_without_pushing_or_resetting_jab() {
    let mut w = open_lane();
    for (creative, wall) in [(false, false), (false, true), (true, false)] {
        w.set(7, 113, 7, if wall { Block::Stone } else { Block::Air });
        let mut l = Life::default();
        let mut a = Explorer::default();
        if creative {
            a.mode = crate::progress::Mode::Creative;
        }
        a.pack.items.belt[0] = Some(Stack::one(536));
        a.record_attack(0);
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(a.sprinting(true, 1., false));
        assert_eq!(a.movement_speed(true), 1.3);
        l.spawn_creature([7.5, 112., 7.8], Creature::Zombie);
        l.spawn_creature([7.5, 112., 8.8], Creature::Zombie);
        l.time = 11;
        assert!(l.act(&mut w, &mut a, AIM, false, None).thrust.is_none());
        l.track_spears(true);
        for e in &mut l.entities {
            e.at[2] -= 0.30;
        }
        l.time += 1;
        assert!(l.act(&mut w, &mut a, AIM, false, None).thrust.is_some());
        assert_eq!(a.attack_elapsed(l.time), Some(l.time));
        for (e, z) in l.entities.iter().zip([7.5, 8.5]) {
            assert!((e.at[2] - z).abs() < 0.00001);
            assert_eq!(e.health, if wall { 20 } else { 15 });
        }
        assert_eq!(
            a.pack.items.belt[0].unwrap().meta,
            if wall || creative { 0 } else { 2 }
        );
        l.act(&mut w, &mut a, AIM, true, Some(Command::ReleaseWeapon));
        assert!(a.weapon.is_none());
    }
}

#[test]
fn spear_skips_both_kinds_of_passenger_on_the_attackers_mount() {
    for shared in [false, true] {
        let mut w = open_lane();
        let mut l = Life::default();
        l.rules.pvp = true;
        let mut a = Explorer {
            owner: 17,
            mount: Some(Ride::Horse(42)),
            ..Default::default()
        };
        a.pack.items.belt[0] = Some(Stack::one(536));
        let at = [7.5, 112., 7.5];
        l.spawn_creature(at, Creature::Husk);
        let mount = if shared { 42 } else { 43 };
        l.jockeys.push(crate::life::Jockey {
            mount,
            rider: l.entities[0].id,
        });
        let mut b = Explorer {
            owner: 19,
            mount: Some(Ride::Horse(mount)),
            ..Default::default()
        };
        let mut body = Player::new(19);
        body.relocate(at);
        let thrust = l
            .thrust(&mut w, &mut a, AIM, None, profile(536).unwrap())
            .unwrap();
        assert_eq!(thrust.mob_contacts, usize::from(!shared));
        assert_eq!(thrust.hit_peer(&mut l, &mut w, &mut b, &mut body), !shared);
    }
}

#[test]
fn spear_compares_boats_by_hull_instead_of_seat_ticket() {
    use rustcraft_voxel::vehicles::VehicleKind;
    let mut w = open_lane();
    let mut l = Life::default();
    w.set(7, 112, 7, Block::Water);
    let id = l
        .fleet
        .launch(&mut w, VehicleKind::Boat, [7, 112, 7], AIM.direction)
        .unwrap();
    let (front, _) = l.fleet.board_boat(&mut w, id, 1).unwrap();
    let (back, _) = l.fleet.board_boat(&mut w, id, 2).unwrap();
    assert_ne!(front, back);
    let hull = Vehicle::of(&l, Some(Ride::Craft(front))).unwrap();
    assert!(Vehicle::of(&l, Some(Ride::Craft(back))) == Some(hull));
    assert!(Vehicle::of(&l, Some(Ride::Horse(id))) != Some(hull));
}

#[test]
fn spear_cart_ejection_frees_the_ticket_and_blocks_immediate_pickup() {
    use rustcraft_voxel::vehicles::VehicleKind;
    for age in [12, 62, 63] {
        let mut w = open_lane();
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(536));
        w.set(7, 112, 7, Block::Rail);
        l.fleet
            .launch(&mut w, VehicleKind::Cart, [7, 112, 7], AIM.direction)
            .unwrap();
        l.spawn_creature([7.5, 112., 7.5], Creature::Zombie);
        let rider = l.entities[0].id;
        l.ride_passengers(&mut w, &[AIM.feet]);
        let ticket = l.passengers[&rider];
        l.spawn_creature([7.5, 112., 3.9], Creature::Horse);
        a.mount = Some(Ride::Horse(l.entities[1].id));
        a.weapon = Some(WeaponUse {
            hand: crate::life::Hand::Main,
            slot: 0,
            item: 536,
            since: 0,
        });
        l.track_spears(true);
        l.entities[1].at[2] += 0.6;
        l.time = age;
        let aim = Aim {
            direction: [0., -0.17364818, 0.9848077],
            ..AIM
        };
        l.thrust(&mut w, &mut a, aim, None, profile(536).unwrap())
            .unwrap();
        assert!(matches!(l.entities[0].health, 1..=19));
        assert_eq!(l.fleet.rider_view(ticket).is_some(), age > 62);
        assert_eq!(l.cart_ejections.contains_key(&rider), age <= 62);
        l.time += 1;
        l.ride_passengers(&mut w, &[AIM.feet]);
        assert_eq!(l.vehicle_passenger(rider), age > 62);
    }
}

#[test]
fn spear_riding_velocity_ejects_passenger_without_hitting_own_mount() {
    let mut w = open_lane();
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(536));
    l.spawn_creature([7.5, 112., 3.9], Creature::Horse);
    l.spawn_creature([7.5, 112., 7.5], Creature::Zombie);
    l.spawn_creature([7.5, 111., 7.5], Creature::Chicken);
    let own = l.entities[0].id;
    let rider = l.entities[1].id;
    l.jockeys.push(Jockey {
        mount: l.entities[2].id,
        rider,
    });
    a.mount = Some(Ride::Horse(own));
    a.weapon = Some(WeaponUse {
        hand: crate::life::Hand::Main,
        slot: 0,
        item: 536,
        since: 0,
    });
    l.track_spears(true);
    l.entities[0].at[2] += 0.60;
    l.time = 12;
    l.thrust(&mut w, &mut a, AIM, None, profile(536).unwrap())
        .unwrap();
    assert!(l.jockeys.is_empty());
    assert!(l.entities[1].at[2] > 7.5);
    assert_eq!(l.entities[1].health, 9);
    assert_eq!(a.pack.items.belt[0].unwrap().meta, 1);
}

#[test]
fn offhand_spear_uses_its_own_enchantments_and_only_blocks_mining_during_charge() {
    let mut w = open_lane();
    let mut player = rustcraft_voxel::player::Player::new(77);
    player.relocate(AIM.feet);
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(278));
    let mut spear = Stack::one(536);
    let mut spells = spear.spells();
    spells.add(16, 3);
    spear.enchant(spells);
    assert!(spear.valid());
    let preview =
        |a: &Explorer, w: &mut World| a.mining_increment(w, &player, [7, 111, 7], true, false);
    let increment = preview(&a, &mut w);
    assert!(increment.is_some());
    a.gear.offhand = Some(spear);
    assert_eq!(preview(&a, &mut w), increment);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.charging_spear(0));
    assert_eq!(preview(&a, &mut w), None);
    l.time = 12;
    let thrust = l.act(&mut w, &mut a, AIM, false, None).thrust.unwrap();
    assert_eq!(thrust.damage, 3);
    l.act(&mut w, &mut a, AIM, false, Some(Command::ReleaseWeapon));
    assert_eq!(preview(&a, &mut w), increment);
}

#[test]
fn five_distinct_living_contacts_must_belong_to_the_same_charge() {
    let mut l = Life::default();
    let mut actor = Explorer::default();
    let mut drive = Drive {
        owner: actor.owner,
        since: 0,
        age: 1,
        tier: profile(539).unwrap(),
        speed: 14.,
        direction: AIM.direction,
        strength: 0,
    };
    for victim in [
        Victim::Mob(1),
        Victim::Mob(1),
        Victim::Mob(2),
        Victim::Mob(3),
        Victim::Mob(4),
    ] {
        l.time += 10;
        l.track_spears(true);
        assert!(drive.contact(&mut l, victim, [0.; 3]).is_some());
        drive.affected(&mut l, victim);
    }
    l.record_progress(&mut actor, AIM.feet);
    assert!(!actor.journal.has(crate::progress::Goal::SpearMany));
    drive.since = l.time;
    drive.contact(&mut l, Victim::Mob(5), [0.; 3]).unwrap();
    drive.affected(&mut l, Victim::Mob(5));
    l.record_progress(&mut actor, AIM.feet);
    assert!(!actor.journal.has(crate::progress::Goal::SpearMany));
    for id in 6..=9 {
        drive.contact(&mut l, Victim::Mob(id), [0.; 3]).unwrap();
        drive.affected(&mut l, Victim::Mob(id));
    }
    l.record_progress(&mut actor, AIM.feet);
    assert!(actor.journal.has(crate::progress::Goal::SpearMany));
}

#[test]
fn spear_recovery_and_a_guarded_peer_spend_contacts_without_counting_victims() {
    use crate::progress::Goal;
    let mut w = open_lane();
    let mut l = Life::default();
    l.rules.pvp = true;
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(536));
    l.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
    for z in [7.4, 7.8, 8.2, 8.6, 9.] {
        l.spawn_creature([7.5, 112., z], Creature::Zombie);
    }
    l.track_spears(true);
    for e in &mut l.entities {
        e.at[2] -= 0.24;
    }
    l.time = 12;
    l.creature_recovery.insert(l.entities[4].id, (11, 10));
    let mut thrust = l.act(&mut w, &mut actor, AIM, false, None).thrust.unwrap();
    assert_eq!(l.entities.iter().filter(|e| e.health < 20).count(), 4);
    assert_eq!(thrust.mob_contacts, 5);
    assert!(!actor.journal.has(Goal::SpearMany));
    // Match the same relative speed against two stationary players.
    thrust.drive.as_mut().unwrap().speed = 4.8;
    let mut body = Player::new(7);
    body.relocate([7.5, 112., 7.5]);
    let mut defender = Explorer {
        owner: 77,
        guard_facing: [0., -1.],
        weapon: Some(WeaponUse {
            hand: Hand::Main,
            slot: 0,
            item: SHIELD,
            since: 0,
        }),
        ..Default::default()
    };
    defender.pack.items.belt[0] = Some(Stack::one(SHIELD));
    assert!(thrust.hit_peer(&mut l, &mut w, &mut defender, &mut body));
    assert_eq!(defender.vitals.health, 20);
    l.record_progress(&mut actor, AIM.feet);
    assert!(!actor.journal.has(Goal::SpearMany));
    let mut other = Explorer {
        owner: 78,
        ..Default::default()
    };
    assert!(thrust.hit_peer(&mut l, &mut w, &mut other, &mut body));
    assert!(other.vitals.health < 20);
    l.record_progress(&mut actor, AIM.feet);
    assert!(actor.journal.has(Goal::SpearMany));
}
