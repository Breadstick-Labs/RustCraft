use super::*;
use crate::progress::Mode;
use brain::Focus;

fn called() -> (Life, World, Explorer, Player, u64, [u64; 3]) {
    called_at(0)
}

fn called_at(time: u64) -> (Life, World, Explorer, Player, u64, [u64; 3]) {
    let (mut l, mut w) = arena();
    l.time = time;
    let caster = add(&mut l, Evoker, 0, 0);
    let (a, p) = player(35, 6);
    for _ in 0..19 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(pose(&l, caster), MobSignal::Strike(0));
    let children = l
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Vex)))
        .map(|e| e.id)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    (l, w, a, p, caster, children)
}

#[test]
fn standalone_swords_do_not_hunt_the_village_of_their_own_accord() {
    for kind in [Villager, WanderingTrader, IronGolem, Cow] {
        let (mut l, mut w) = arena();
        let (mut a, p) = player(45, -3);
        a.mode = Mode::Creative;
        l.spawn_creature(point(0, 0), Vex);
        let id = l.next_id;
        add(&mut l, kind, 6, 0);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.focus, None, "{kind:?}");
        a.mode = Mode::Survival;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(45)));
    }
}

fn separate(l: &mut Life, w: &mut World, caster: u64) {
    cover(w, Block::Stone);
    for e in &mut l.entities {
        e.at = if e.id == caster {
            point(4, 0)
        } else {
            point(0, 0)
        };
    }
}

#[test]
fn a_new_caster_target_can_send_the_group_through_a_wall_after_reload() {
    // At this phase all three independently choose a charge before
    // wandering, one on the second step and two on the third.
    let (mut l, mut w, mut a, p, caster, children) = called_at(88);
    separate(&mut l, &mut w, caster);
    let (b, q) = player(74, 7);
    a.mode = Mode::Creative;
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    for id in children {
        assert_eq!(l.brains[&id].plan.focus, None, "invalid original target");
    }
    reload(&mut l);
    let mut saved = l.clone();
    for t in 1..=31 {
        l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        saved.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        for id in children {
            assert_eq!(
                l.brains[&id].plan.focus,
                Some(Focus::Player(74)),
                "step {t}"
            );
            assert_eq!(mob(&l, id).at, mob(&saved, id).at);
        }
        if t == 3 {
            assert!(
                children
                    .iter()
                    .all(|id| l.brains[id].plan.goal == Goal::Pursue)
            );
        }
        if t == 12 {
            assert!(children.iter().all(|&id| cell(mob(&l, id).at)[0] == 2));
            reload(&mut saved);
        }
    }
    assert!(children.iter().all(|&id| mob(&l, id).at[0] > 3.));
    l.tick_players(&mut w, [(&a, &p)]);
    for id in children {
        assert_eq!(l.brains[&id].plan.focus, None, "departed player");
    }
}

#[test]
fn a_commission_requires_a_living_caster_and_an_attackable_subject() {
    for kind in [Villager, WanderingTrader, IronGolem, Cow, Sheep] {
        for stopped in [false, true] {
            let (mut l, mut w, mut a, p, caster, children) = called();
            separate(&mut l, &mut w, caster);
            a.mode = Mode::Creative;
            let target = add(&mut l, kind, 8, 0);
            if kind == Sheep {
                l.entities
                    .iter_mut()
                    .find(|e| e.id == target)
                    .unwrap()
                    .fleece = 11;
                l.time = 100;
            }
            l.tick_players(&mut w, [(&a, &p)]);
            let valid = matches!(kind, Villager | WanderingTrader | IronGolem);
            if valid || kind == Sheep {
                assert_eq!(l.brains[&caster].plan.focus, Some(Focus::Creature(target)));
            }
            reload(&mut l);
            if stopped {
                l.entities
                    .iter_mut()
                    .find(|e| e.id == caster)
                    .unwrap()
                    .health = 0;
            }
            l.tick_players(&mut w, [(&a, &p)]);
            for id in children {
                assert_eq!(
                    l.brains[&id].plan.focus,
                    (valid && !stopped).then_some(Focus::Creature(target)),
                    "{kind:?} stopped={stopped}"
                );
            }
        }
    }
}

#[test]
fn a_visible_attacker_takes_priority_over_a_caster_order() {
    let (mut l, mut w, a, p, caster, children) = called();
    separate(&mut l, &mut w, caster);
    let (b, q) = player(71, -3);
    let mut peaceful = l.clone();
    l.alarm(children[0], b.owner, q.feet);
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    peaceful.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(l.brains[&children[0]].plan.focus, Some(Focus::Player(71)));
    assert_eq!(
        peaceful.brains[&children[0]].plan.focus,
        Some(Focus::Player(35))
    );
}

#[test]
fn saved_life_is_bounded_and_never_serializes_a_fresh_order() {
    let (mut l, mut w, a, p, caster, children) = called();
    l.tick_players(&mut w, [(&a, &p)]);
    let mut value = serde_json::to_value(&l.brains[&children[0]]).unwrap();
    assert_eq!(value["summoned"]["caster"], caster);
    assert!(value["summoned"].get("order").is_none());
    for n in [0, 1, 2380, 2381, 65535] {
        value["summoned"]["ticks"] = n.into();
        assert_eq!(
            serde_json::from_value::<Brain>(value.clone()).is_ok(),
            (1..=2380).contains(&n)
        );
    }
}

#[test]
fn caster_death_and_dormant_ticks_leave_each_lifespan_intact() {
    let (mut l, mut w, _, _, caster, children) = called();
    l.entities
        .iter_mut()
        .find(|e| e.id == caster)
        .unwrap()
        .health = 0;
    l.spawn_creature(point(0, 0), Vex);
    let other = l.next_id;
    l.time += 2700;
    l.wildlife_step(&mut w, &[Observer::at(point(200, 0))]);
    reload(&mut l);
    let mut hits = [Vec::new(), Vec::new(), Vec::new()];
    for t in 1..=2660 {
        for e in &mut l.entities {
            e.at = point(0, 0);
        }
        l.time += 1;
        l.wildlife_step(&mut w, &[Observer::at(point(8, 0))]);
        assert_eq!(mob(&l, other).health, 14);
        for (id, changes) in children.into_iter().zip(&mut hits) {
            let hp = l
                .entities
                .iter()
                .find(|e| e.id == id)
                .map_or(0, |e| e.health);
            if hp + (changes.len() as u16) < 14 {
                assert_eq!(hp + (changes.len() as u16), 13, "single point decay");
                assert!(t >= 600, "decay at active step {t}");
                changes.push(t);
                if changes.len() == 1 {
                    l.time += 120;
                    reload(&mut l);
                }
            }
        }
    }
    for changes in hits {
        assert_eq!(changes.len(), 14);
        assert!((600..=2380).contains(&changes[0]) && changes[0] % 20 == 0);
        assert!(changes.windows(2).all(|p| p[1] == p[0] + 20));
    }
}

#[test]
fn a_vex_with_an_old_deadline_still_decays_while_riding() {
    use rustcraft_voxel::vehicles::VehicleKind;
    let (mut l, mut w) = arena();
    w.set(5, Y, 0, Block::Rail);
    l.fleet
        .launch(&mut w, VehicleKind::Cart, [5, Y, 0], [0., 0., 1.])
        .unwrap();
    let at = point(5, 0);
    l.spawn_creature(at, Vex);
    let id = l.next_id;
    let mut brain = Brain::new(
        Mob {
            id,
            ..Mob::unowned(Vex, at, false)
        },
        l.time,
    );
    brain.wake_at = Some(l.time + 3);
    l.brains.insert(id, brain);
    reload(&mut l);
    for t in 1..=23 {
        l.tick(&mut w, &[point(5, -3)]);
        assert!(l.vehicle_passenger(id));
        assert_eq!(
            mob(&l, id).health,
            if t < 3 {
                14
            } else if t < 23 {
                13
            } else {
                12
            }
        );
        if t == 2 || t == 3 {
            reload(&mut l);
        }
    }
}
