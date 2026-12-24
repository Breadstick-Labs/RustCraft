use super::*;

fn pond() -> (Life, World) {
    let (mut l, mut w) = arena();
    pond_lane(&mut w);
    l.entity(point(0, 0), Body::Creature(Axolotl), 14);
    l.entities[0].fleece = 3;
    (l, w)
}

fn view(l: &Life, id: u64) -> Entity {
    l.visible(point(0, 5))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

#[test]
fn hunting_includes_only_wet_visible_prey_and_prioritizes_a_distant_guardian() {
    let (base, mut w) = pond();
    let id = base.next_id;
    for (body, eligible) in [
        (Body::Creature(Cod), true),
        (Body::Creature(Salmon), true),
        (Body::Creature(Pufferfish), true),
        (Body::Creature(TropicalFish), true),
        (Body::Creature(GlowSquid), true),
        (Body::Creature(Squid), true),
        (Body::Creature(Drowned), true),
        (Body::Creature(Guardian), true),
        (Body::Creature(ElderGuardian), true),
        (Body::Young(Frog), true),
        (Body::Creature(Frog), false),
        (Body::Creature(Dolphin), false),
        (Body::Creature(Turtle), false),
        (Body::Creature(Axolotl), false),
    ] {
        let mut l = base.clone();
        l.entity(point(5, 0), body, 6);
        let other = l.next_id;
        ticks(&mut l, &mut w, point(10, 5), 1);
        assert_eq!(
            l.brains[&id].plan.focus,
            eligible.then_some(Focus::Creature(other)),
            "{body:?}"
        );
    }
    let mut l = base.clone();
    add(&mut l, Cod, 2, 0);
    let guardian = add(&mut l, Guardian, -8, 0);
    ticks(&mut l, &mut w, point(10, 5), 1);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(guardian)));
    for target in [point(9, 0), point(0, 4), point(4, 0)] {
        let mut l = base.clone();
        l.entity(target, Body::Creature(Cod), 3);
        w.set(2, Y, 0, Block::Stone);
        ticks(&mut l, &mut w, point(10, 5), 1);
        assert_eq!(l.brains[&id].plan.focus, None, "{target:?}");
    }
}

#[test]
fn contact_charges_two_health_and_the_kill_delays_passive_hunting_only() {
    for body in [Body::Creature(Axolotl), Body::Young(Axolotl)] {
        let (mut l, mut w) = pond();
        l.entities[0].body = body;
        let id = l.next_id;
        let viewer = point(10, 5);
        l.entity(point(1, 0), Body::Creature(Cod), 3);
        let prey = l.next_id;
        let mut contact = |l: &mut Life| {
            l.entities.iter_mut().find(|e| e.id == prey).unwrap().at = point(1, 0);
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            ticks(l, &mut w, viewer, 1);
        };
        for _ in 0..20 {
            contact(&mut l);
            if mob(&l, prey).health == 1 {
                break;
            }
        }
        assert_eq!(mob(&l, prey).health, 1);
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(0));
        assert_eq!(l.brains[&id].next_attack, l.time + 21);
        assert!(l.families.hunt_pause.is_empty());
        l = reload(&l);
        // Pin both swimmers to sample contact on either side of the cooldown.
        for remaining in (0..=20).rev() {
            contact(&mut l);
            if remaining > 0 {
                assert_eq!(mob(&l, prey).health, 1);
            }
        }
        assert_eq!(l.families.hunt_pause[&id], l.time + 2400);
        l = reload(&l);
        let fish = add(&mut l, Salmon, 3, 0);
        ticks(&mut l, &mut w, viewer, 1);
        assert_eq!(l.brains[&id].plan.focus, None);
        let mut relaxed = l.clone();
        relaxed.families.hunt_pause.insert(id, l.time + 1);
        ticks(&mut relaxed, &mut w, viewer, 1);
        assert_eq!(relaxed.brains[&id].plan.focus, Some(Focus::Creature(fish)));
        let drowned = add(&mut l, Drowned, 4, 0);
        ticks(&mut l, &mut w, viewer, 1);
        assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(drowned)));
    }
}

#[test]
fn damage_by_a_player_can_stop_a_guardian_beam_and_regenerate_without_changing_the_saved_coat() {
    for body in [Body::Creature(Axolotl), Body::Young(Axolotl)] {
        let (mut l, mut w) = pond();
        l.entities[0].body = body;
        l.entities[0].at = point(0, -2);
        let id = l.next_id;
        let guardian = add(&mut l, Guardian, 6, -2);
        let viewer = point(-18, 0);
        ticks(&mut l, &mut w, viewer, 1);
        assert_eq!(l.brains[&guardian].plan.focus, Some(Focus::Creature(id)));
        let (mut a, mut p) = farmer(Survival);
        p.pitch = -0.64;
        a.pack.items.belt[0] = Some(Stack::one(267));
        // Suppress movement from the approach while selecting a deterministic successful roll.
        l.entities[0].at = point(0, -2);
        let mut triggered = None;
        for t in 0..64 {
            let mut trial = l.clone();
            trial.time += t;
            let mut actor = a.clone();
            press(&mut trial, &mut w, &mut actor, &p, Command::Attack);
            if view(&trial, id).playing_dead() {
                triggered = Some(trial);
                break;
            }
        }
        let mut l = triggered.expect("injury in water");
        let hurt = mob(&l, id).health;
        assert!((1..14).contains(&hurt));
        assert_eq!(mob(&l, id).fleece, 3);
        assert_eq!(view(&l, id).fleece, 19);
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Rest);
        l.entities[0].at[1] += 1.;
        ticks(&mut l, &mut w, viewer, 1);
        assert!(mob(&l, id).at[1] < Y as f32 + 1.);
        assert_eq!(l.brains[&guardian].plan.focus, None);
        assert_eq!(l.brains[&id].plan.focus, None);
        l = reload(&l);
        ticks(&mut l, &mut w, viewer, 198);
        assert!(view(&l, id).playing_dead());
        assert_eq!(mob(&l, id).health, hurt + 4);
        assert_eq!(mob(&l, id).fleece, 3);
        l.entities.iter_mut().find(|e| e.id == guardian).unwrap().at = point(6, -2);
        ticks(&mut l, &mut w, viewer, 1);
        assert!(!view(&l, id).playing_dead());
        assert_eq!(view(&l, id).fleece, 3);
        assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(guardian)));
    }
}

#[test]
fn dry_lethal_and_unearned_recovery_never_trigger_the_visible_pose() {
    let (l, mut w) = pond();
    let e = &l.entities[0];
    for t in 0..64 {
        for amount in [0, 14, 15] {
            assert!(!Brain::axolotl_impact(
                &mut Default::default(),
                &w,
                e,
                t,
                amount
            ));
        }
    }
    w.set(0, Y, 0, Block::Air);
    for t in 0..64 {
        assert!(!Brain::axolotl_impact(&mut Default::default(), &w, e, t, 5));
    }
    let mut dead = e.clone();
    dead.fleece |= 16;
    dead.health = 0;
    assert!(!dead.playing_dead());
    dead.body = Body::Creature(Wolf);
    dead.health = 10;
    assert!(!dead.playing_dead());
}

#[test]
fn water_flasks_restore_ninety_seconds_of_air_only_to_nearby_axolotls() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    for form in [Delivery::Splash, Delivery::Lingering] {
        let (mut l, mut w) = arena();
        let near = add(&mut l, Axolotl, 0, 0);
        let far = add(&mut l, Axolotl, 8, 0);
        l.entity(point(1, 0), Body::Young(Frog), 6);
        let tadpole = l.next_id;
        ticks(&mut l, &mut w, point(8, 4), 1);
        for id in [near, far] {
            l.brains.get_mut(&id).unwrap().pond_air = Some(2000);
        }
        let flask = Formula::find(Kind::Water, Grade::Base).unwrap().stack(form);
        let at = point(0, 0);
        l.cast_bottle(at, [0., 0., 1.], flask, Some(7), [0.; 3]);
        l.impacts.push(Impact {
            projectile: l.next_id,
            item: 373,
            at,
            owner: Some(7),
        });
        l.release_bottles(&mut w);
        assert_eq!(l.brains[&near].pond_air, Some(200));
        assert_eq!(l.brains[&far].pond_air, Some(2000));
        assert_eq!(l.brains[&tadpole].pond_air, Some(1));
    }
}
