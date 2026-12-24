use super::*;
use Creature::{Donkey, Llama, Mule, SkeletonHorse, TraderLlama, ZombieHorse};

const EXTRA: [Creature; 6] = [Donkey, Mule, SkeletonHorse, ZombieHorse, Llama, TraderLlama];

fn adult(l: &mut Life, kind: Creature, p: Point, tame: bool) -> u64 {
    l.entity(p, Body::Creature(kind), kind.max_hp());
    let id = l.next_id;
    if tame {
        let h = l.horses.entry(id).or_insert_with(|| Horse::stock(kind, id));
        h.tamer = Some(801);
    }
    id
}

#[test]
fn diet_and_temper_are_species_specific_and_zombie_horses_do_not_grow_from_food() {
    for (kind, item, heal, growth, temper) in [
        (Donkey, 701, 10, 4800, 10),
        (Mule, 584, 4, 1200, 5),
        (Llama, 296, 2, 200, 3),
        (TraderLlama, 4099, 10, 1800, 6),
        (ZombieHorse, 40, 3, 0, 3),
    ] {
        let mut h = Horse::stock(kind, 1);
        let (mut health, mut age) = (1, 0);
        assert!(kind.accepts_food(item));
        assert_eq!(
            h.feed(kind, item, &mut health, &mut age, true, true),
            Feed::Ate
        );
        assert_eq!((health, age, h.temper), (1 + heal, growth, temper));
        assert_eq!(
            h.feed(kind, 319, &mut health, &mut age, true, true),
            Feed::Refused
        );
    }
    assert!(!SkeletonHorse.accepts_food(296));
    assert!(!ZombieHorse.accepts_food(296));
    assert!(!Llama.accepts_food(322));
    assert!(!Donkey.accepts_food(40));
}

#[test]
fn a_guest_can_raise_temper_and_ride_through_reload_but_cannot_steal_a_seat() {
    for (kind, meal, count, limit) in [
        (Donkey, 701, 10, 100),
        (Mule, 322, 10, 100),
        (Llama, 4099, 5, 30),
        (TraderLlama, 296, 10, 30),
        (ZombieHorse, 40, 34, 100),
    ] {
        let (mut l, mut w, mut a) = yard();
        let id = adult(&mut l, kind, PLACE, false);
        assert!(l.valid_horses() && l.horses.is_empty());
        let visible = l.visible(FEET);
        assert!(l.horse_view(FEET, &visible, &a, []).valid(&visible, &a, 0));
        a.owner = 7;
        for _ in 0..count {
            a.pack.items.belt[0] = Some(Stack::one(meal));
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
            assert!(a.pack.items.belt[0].is_none(), "{kind:?}");
        }
        assert_eq!(l.horses[&id].temper, limit);
        a.pack.items.belt[0] = Some(Stack::one(meal));
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].take(), Some(Stack::one(meal)));
        let mut feet = l
            .act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use))
            .teleport
            .expect("mount");
        (l, a) = checkpoint(&l, &a);
        assert!(l.valid_horses());
        let stranger = Explorer {
            owner: 8,
            mount: Some(Ride::Horse(id)),
            ..Explorer::default()
        };
        assert!(l.follow_horse(id, stranger.owner).is_none());
        let visible = l.visible(FEET);
        let view = l.horse_view(FEET, &visible, &a, []);
        assert!(view.valid(&visible, &a, 0));
        let bad = l.horse_view(FEET, &visible, &stranger, []);
        assert!(!bad.valid(&visible, &stranger, 0));
        for _ in 0..2000 {
            l.tick(&mut w, &[feet]);
            feet = l
                .act(&mut w, &mut a, aim(feet, PLACE), false, None)
                .teleport
                .expect("live rider");
            if l.horses[&id].tamer.is_some() {
                break;
            }
        }
        assert_eq!(l.horses[&id].tamer, Some(a.owner), "{kind:?}");
        assert!(matches!(entity(&l,id).body,Body::Creature(k) if k==kind));
    }
}

#[test]
fn hybrid_and_llama_pairs_produce_an_untamed_foal_and_mules_remain_sterile() {
    for (first, second, baby) in [
        (Creature::Horse, Donkey, Some(Mule)),
        (Donkey, Creature::Horse, Some(Mule)),
        (Donkey, Donkey, Some(Donkey)),
        (TraderLlama, Llama, Some(TraderLlama)),
        (Llama, TraderLlama, Some(Llama)),
        (Llama, Llama, Some(Llama)),
        (Mule, Mule, None),
        (Mule, Donkey, None),
        (Llama, Donkey, None),
    ] {
        let (mut l, mut w, mut a) = yard();
        for (kind, x) in [(first, -0.25), (second, 1.25)] {
            let p = [x, 109., -0.5];
            let id = adult(&mut l, kind, p, true);
            a.pack.items.belt[0] = Some(Stack::one(if matches!(kind, Llama | TraderLlama) {
                4099
            } else {
                701
            }));
            l.act(
                &mut w,
                &mut a,
                aim([x, 109., 2.5], p),
                false,
                Some(Command::Use),
            );
            assert!(l.environment.love.contains_key(&id), "{kind:?}");
        }
        for _ in 0..25 {
            l.tick(&mut w, &[FEET]);
        }
        (l, a) = checkpoint(&l, &a);
        l.entities.reverse();
        for _ in 0..30 {
            l.tick(&mut w, &[FEET]);
        }
        let child = l.entities.iter().find_map(|e| match e.body {
            Body::Young(k) => Some(k),
            _ => None,
        });
        assert_eq!(child, baby, "{first:?}/{second:?}");
        assert_eq!(
            l.environment.cooldown.len(),
            if baby.is_some() { 2 } else { 0 }
        );
        assert!(l.valid_horses());
        let visible = l.visible(FEET);
        assert!(l.horse_view(FEET, &visible, &a, []).valid(&visible, &a, 0));
    }
}

#[test]
fn wrong_tack_is_rejected_in_hand_dispenser_station_and_snapshot() {
    for kind in EXTRA {
        for (item, slot) in [(419, TackSlot::Armor), (329, TackSlot::Saddle)] {
            let (mut l, mut w, mut a) = yard();
            let id = adult(&mut l, kind, PLACE, true);
            let piece = Stack::one(item);
            let allowed = match slot {
                TackSlot::Armor => kind == ZombieHorse,
                TackSlot::Saddle => !matches!(kind, Llama | TraderLlama),
            };
            a.pack.items.belt[0] = Some(piece);
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0].is_none(), allowed, "{kind:?}");
            let visible = l.visible(FEET);
            let mut v = l.horse_view(FEET, &visible, &a, []);
            assert!(v.valid(&visible, &a, 0));
            if !allowed {
                assert!(!l.dispense_tack([0, 109, -1], piece));
                a.station = Station::Horse(id);
                a.pack.cursor = Some(piece);
                l.exchange_tack(&mut a, id, slot, None);
                assert_eq!(a.pack.cursor, Some(piece));
                let tack = &mut v.animals[0].tack;
                match slot {
                    TackSlot::Armor => tack.armor = Some(piece),
                    TackSlot::Saddle => tack.saddle = Some(piece),
                }
                l.horses.get_mut(&id).unwrap().tack = *tack;
                assert!(!l.valid_horses());
                assert!(!v.valid(&visible, &a, 0));
            }
        }
    }
}

#[test]
fn a_mount_is_transparent_to_its_rider_alone_and_other_targets_remain_exposed() {
    for kind in EXTRA {
        let (mut l, mut w, _) = yard();
        let id = adult(&mut l, kind, PLACE, true);
        assert!(l.horses.get_mut(&id).unwrap().board(kind, 42, 0, false, 1));
        let other = adult(&mut l, kind, [0.5, 109., -3.5], false);
        for owner in [42, 41] {
            let before = entity(&l, other).health;
            l.launch_projectile([0.5, 110., 1.5], [0., 0., -1.6], 262, Some(owner));
            for _ in 0..5 {
                l.time += 1;
                l.step_machines(&mut w, &[FEET]);
            }
            assert_eq!(
                entity(&l, id).health == kind.max_hp(),
                owner == 42,
                "{kind:?}"
            );
            assert_eq!(entity(&l, other).health < before, owner == 42, "{kind:?}");
        }
    }
}

#[test]
fn a_stationary_llama_is_narrower_than_a_donkey() {
    for kind in [Llama, TraderLlama, Donkey] {
        let (mut l, mut w, _) = yard();
        let id = adult(&mut l, kind, PLACE, true);
        l.launch_projectile([1., 110., 1.5], [0., 0., -1.6], 262, Some(41));
        for _ in 0..4 {
            l.time += 1;
            l.step_machines(&mut w, &[FEET]);
        }
        assert_eq!(entity(&l, id).health < kind.max_hp(), kind == Donkey);
    }
}

#[test]
fn only_the_valid_rider_can_steer_and_receive_the_landing_result() {
    for kind in EXTRA {
        let (mut l, mut w, mut a) = yard();
        let id = adult(&mut l, kind, PLACE, true);
        let steer = TackSlot::Saddle.allowed(kind);
        if steer {
            a.pack.items.belt[0] = Some(Stack::one(329));
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        }
        let mut p = Player::new(25);
        p.yaw = 0.;
        let mount = l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        p.relocate(mount.teleport.unwrap());
        let mut outsider = Explorer {
            owner: a.owner + 1,
            mount: Some(Ride::Horse(id)),
            ..Explorer::default()
        };
        for _ in 0..6 {
            l.control_horse(&a, &p, Some(([0., 1.], false)));
            l.control_horse(&outsider, &p, Some(([0., -1.], true)));
            l.tick_players(&mut w, [(&a, &p)]);
            p.relocate(l.follow_horse(id, a.owner).expect("seat"));
        }
        assert_eq!(entity(&l, id).at[2] < PLACE[2] - 0.5, steer, "{kind:?}");
        if steer {
            l.horse_steps.insert(
                id,
                (
                    a.owner,
                    RideStep::Moving {
                        jumped: true,
                        fall: 3,
                    },
                ),
            );
            l.rider_landing(&mut outsider);
            assert_eq!(outsider.pending_fall, 0);
            l.rider_landing(&mut a);
            assert_eq!(a.pending_fall, 7);
            assert_eq!(a.journal.jumps, 1);
        }
    }
}
