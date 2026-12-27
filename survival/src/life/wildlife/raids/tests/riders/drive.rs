use super::*;
use rustcraft_voxel::player::Player;

const START: Point = [3.5, 116., 5.5];
const TARGET: Point = [12.5, 116., 5.5];

fn pair(kind: Creature) -> (Life, World, Jockey) {
    let wave = if kind == Pillager { 5 } else { 7 };
    let (mut l, mut w) = ready(wave);
    advance(&mut l, &mut w, 1);
    let &j = l
        .jockeys
        .iter()
        .find(|j| matches!(actor(&l, j.rider).body,Body::Creature(k) if k==kind))
        .unwrap();
    l.entities.retain(|e| j.contains(e.id));
    let event = &mut l.raids.0[0];
    event.members.retain(|&id| j.contains(id));
    event.total_health = l.entities.iter().map(|e| u32::from(e.health)).sum();
    l.entities.iter_mut().find(|e| e.id == j.mount).unwrap().at = START;
    l.sync_jockeys();
    assert_eq!(l.jockeys, [j]);
    (l, w, j)
}

fn step(l: &mut Life, w: &mut World, p: Observer) {
    l.time += 1;
    l.wildlife_step(w, &[p]);
}

#[test]
fn crossbows_charge_on_a_stationary_beast_but_other_riders_close_the_gap() {
    for (kind, armed) in [
        (Evoker, true),
        (Vindicator, true),
        (Pillager, false),
        (Pillager, true),
    ] {
        let (mut l, mut w, j) = pair(kind);
        if !armed {
            let r = l.entities.iter_mut().find(|e| e.id == j.rider).unwrap();
            r.kit = r.kit.with_weapon(Weapon::Bare);
        }
        let mut fired = false;
        let mut summoned = false;
        for t in 1..=100 {
            step(&mut l, &mut w, Observer::at(TARGET));
            if t == 20 {
                l = reload(&l);
                l.entities.reverse();
            }
            assert_eq!(l.jockeys, [j]);
            assert!(j.linked(&l.entities));
            fired |= l
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Missile { .. }));
            summoned |= l
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Vex)));
        }
        let x = actor(&l, j.mount).at[0];
        let shooting = kind == Pillager && armed;
        assert_eq!(fired, shooting);
        assert_eq!(summoned, kind == Evoker);
        assert!(
            if shooting {
                (4.5..8.).contains(&x)
            } else {
                x > 10.
            },
            "{kind:?} {x}"
        );
    }
}

#[test]
fn nearby_creaking_does_not_reverse_a_charging_beast() {
    for kind in [Pillager, Vindicator, Evoker] {
        let (mut l, mut w, j) = pair(kind);
        l.spawn_creature([6.5, 116., 5.5], Creaking);
        let player = Observer::at([9.5, 116., 5.5]);
        for t in 1..=30 {
            step(&mut l, &mut w, player);
            if t == 1 && kind != Evoker {
                assert_eq!(l.brains[&j.rider].plan.goal, Goal::Flee);
            }
        }
        let x = actor(&l, j.mount).at[0];
        assert!(x > 6.5, "{kind:?} {x}");
        assert!(j.linked(&l.entities));
    }
}

#[test]
fn a_loading_passenger_does_not_disable_the_beasts_bite() {
    let (mut l, mut w, j) = pair(Pillager);
    let mut a = Explorer {
        owner: 29,
        ..Default::default()
    };
    let mut p = Player::in_world(&w);
    p.feet = [5.1, 116., 5.5];
    for _ in 0..10 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(l.brains[&j.rider].plan.speed, 0.);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert!(a.vitals.health < 20);
    assert!(l.brains[&j.mount].next_attack > l.time);
}

#[test]
fn riders_need_headroom_to_advance() {
    let (mut l, mut w, j) = pair(Vindicator);
    for y in [119, 120] {
        for x in 7..16 {
            for z in 0..16 {
                w.set(x, 119, z, Block::Air);
                w.set(x, y, z, Block::Stone);
            }
        }
        for _ in 0..65 {
            step(&mut l, &mut w, Observer::at(TARGET));
        }
        let x = actor(&l, j.mount).at[0];
        assert!(
            if y == 119 {
                (5.5..6.71).contains(&x)
            } else {
                x > 10.
            },
            "y={y} x={x}"
        );
        assert!(j.linked(&l.entities));
    }
}

#[test]
fn a_submerged_passenger_lands_above_the_beast_when_there_is_room() {
    for blocked in [false, true] {
        let (mut l, mut w, j) = pair(Pillager);
        for y in 116..120 {
            w.set(3, y, 5, Block::Water);
        }
        if blocked {
            w.set(3, 120, 5, Block::Stone);
        }
        let count = w.loaded_count();
        let mut seats = l.sync_jockeys();
        let seat = actor(&l, j.rider).at;
        assert!(
            l.ravager_riders(&mut w, &mut seats, &[Observer::at(TARGET)])
                .is_empty()
        );
        assert!(seats.is_empty() && l.jockeys.is_empty());
        let at = actor(&l, j.rider).at;
        assert_eq!(at, if blocked { seat } else { [3.5, 118.2, 5.5] });
        assert_eq!(w.loaded_count(), count);
        assert!(l.raids.contains(j.rider) && l.raids.contains(j.mount));
    }
}

#[test]
fn inactive_submerged_riders_wait_for_an_observer_before_dismounting() {
    for kind in [Pillager, Evoker, Vindicator] {
        let (mut l, mut w, j) = pair(kind);
        for y in 116..120 {
            w.set(3, y, 5, Block::Water);
        }
        let far = Observer::at([112.5, 116., 5.5]);
        let count = w.loaded_count();
        for players in [&[][..], &[far][..]] {
            l.time += 1;
            l.wildlife_step(&mut w, players);
            assert_eq!(l.jockeys, [j], "{kind:?}");
            assert_eq!(w.loaded_count(), count);
            l = reload(&l);
        }
        let mut distant = reload(&l);
        step(&mut l, &mut w, Observer::at(TARGET));
        assert!(l.jockeys.is_empty());
        w.unload(ChunkPos::at(3, 5));
        step(&mut distant, &mut w, far);
        assert_eq!(distant.jockeys, [j]);
        assert!(w.loaded(ChunkPos::at(3, 5)).is_none());
    }
}

#[test]
fn submerged_rider_eyes_end_the_link_once() {
    for kind in [Pillager, Evoker, Vindicator] {
        for (top, submerged) in [
            (Block::Air, false),
            (Block::WaterFlow6, false),
            (Block::WaterFlow5, true),
            (Block::Water, true),
        ] {
            let (mut l, mut w, _) = pair(kind);
            for y in 116..119 {
                w.set(3, y, 5, Block::Water);
            }
            w.set(3, 119, 5, top);
            step(&mut l, &mut w, Observer::at(TARGET));
            assert_eq!(l.jockeys.is_empty(), submerged, "{kind:?} {top:?}");
            assert_eq!(l.entities.len(), 2);
            l = reload(&l);
            for y in 116..120 {
                w.set(3, y, 5, Block::Air);
            }
            step(&mut l, &mut w, Observer::at(TARGET));
            assert_eq!(l.jockeys.is_empty(), submerged);
        }
    }
}

fn stun(l: &mut Life, j: Jockey) {
    let m = actor(l, j.mount).collision_body().unwrap();
    let mut brain = Brain::new(m, l.time);
    brain.wake_at = Some(l.time + 50);
    l.brains.insert(j.mount, brain);
}

#[test]
fn stunned_mount_keeps_its_riders_attack_available_against_a_player() {
    for (seated, offset, hit) in [
        (true, [2.103, 0., 0.], true),
        (true, [2.104, 0., 0.], false),
        (true, [0., 0., 2.103], true),
        (true, [0., 0., -2.104], false),
        (true, [1., -1., 0.], false),
        (false, [2., 0., 0.], false),
    ] {
        let (mut l, mut w, j) = pair(Vindicator);
        if !seated {
            l.jockeys.clear();
        }
        stun(&mut l, j);
        let mut a = Explorer {
            owner: 29,
            ..Default::default()
        };
        let mut p = Player::in_world(&w);
        p.feet = std::array::from_fn(|i| START[i] + offset[i]);
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health < 20, hit, "{seated} {offset:?}");
        assert_eq!(actor(&l, j.mount).at, START);
        assert_eq!(l.brains[&j.rider].next_attack > l.time, hit);
    }
}

#[test]
fn a_mounted_axe_reaches_a_villager_but_only_with_body_overlap() {
    for (kind, seated, dx, dy, hit) in [
        (Vindicator, true, 2.103, 0., true),
        (Vindicator, true, 2.104, 0., false),
        (Vindicator, true, 0.75, -1., false),
        (Vindicator, false, 0.75, 0., false),
        (Evoker, true, 0.75, 0., false),
        (Pillager, true, 0.75, 0., false),
    ] {
        let (mut l, mut w, j) = pair(kind);
        if !seated {
            l.jockeys.clear();
        }
        // For the on-foot control, leave the attacker's feet at seat height.
        // Disable the mount's own attack so only the passenger can do damage.
        l.spawn_creature([START[0] + dx, 116. + dy, 5.5], Villager);
        let victim = l.next_id;
        let observed = Observer {
            vulnerable: false,
            ..Observer::at(TARGET)
        };
        stun(&mut l, j);
        step(&mut l, &mut w, observed);
        assert_eq!(
            actor(&l, victim).health < Villager.max_hp(),
            hit,
            "{kind:?} {seated} {dx} {dy}"
        );
    }
}
