use super::*;

fn pond() -> (Life, World) {
    let (mut l, mut w) = arena();
    pond_lane(&mut w);
    l.entity(point(0, 0), Body::Creature(Axolotl), 14);
    l.entities[0].paint(3);
    (l, w)
}

fn view(l: &Life, id: u64) -> ActorView {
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
        assert_eq!(mob(&l, id).form.coat(), 3);
        assert_eq!(view(&l, id).form.coat(), 3);
        assert!(view(&l, id).playing_dead());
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
        assert_eq!(mob(&l, id).form.coat(), 3);
        l.entities.iter_mut().find(|e| e.id == guardian).unwrap().at = point(6, -2);
        ticks(&mut l, &mut w, viewer, 1);
        assert!(!view(&l, id).playing_dead());
        assert_eq!(view(&l, id).form.coat(), 3);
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
    let mut dead = e.as_view();
    dead.set_playing_dead(true);
    assert!(dead.playing_dead());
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

use crate::alchemy::{Dose, Effect};

fn focused_hunt(young: bool) -> (Life, World, u64, u64) {
    let (mut l, mut w) = pond();
    let id = l.next_id;
    l.entities[0].at = point(4, -2);
    if young {
        l.entities[0].body = Body::Young(Axolotl);
    }
    l.entity(point(0, -2), Body::Creature(Cod), 3);
    let prey = l.next_id;
    ticks(&mut l, &mut w, point(0, 0), 1);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(prey)));
    l.entities.iter_mut().find(|e| e.id == prey).unwrap().at = point(0, -2);
    (l, w, id, prey)
}

fn regen(a: &Explorer) -> Vec<(u8, u16)> {
    a.gear
        .effects
        .iter()
        .filter(|d| d.effect == Effect::Regeneration)
        .map(|d| (d.amplifier, d.ticks))
        .collect()
}

#[test]
fn only_the_killing_blow_can_collect_support_and_clear_fatigue_once_after_reload() {
    let (mut l, mut w, _, target) = focused_hunt(false);
    let (mut a, mut p) = farmer(Survival);
    let (mut guest, q) = player(8, 1);
    p.pitch = -0.64;
    let mut elder = l.entities[0].clone();
    elder.body = Body::Creature(ElderGuardian);
    elder.id = 1200 - l.time;
    l.afflictions.aura(
        &elder,
        l.time,
        &[Observer::new(&a, &p), Observer::new(&guest, &q)],
    );
    l.afflictions.blind(a.owner, l.time);
    assert!(l.mining_fatigue(a.owner) > 0);
    let mut weak = l.clone();
    press(&mut weak, &mut w, &mut a.clone(), &p, Command::Attack);
    assert!(weak.families.assists.is_empty());
    assert_eq!(mob(&weak, target).health, 2);
    a.pack.items.belt[0] = Some(Stack::one(267));
    press(&mut l, &mut w, &mut a, &p, Command::Attack);
    assert!(l.families.assists.contains_key(&a.owner));
    l = reload(&l);
    l.tick_effects(&mut guest, q.feet);
    assert!(regen(&guest).is_empty());
    assert!(l.mining_fatigue(guest.owner) > 0);
    l.tick_effects(&mut a, p.feet);
    assert_eq!(l.mining_fatigue(a.owner), 0);
    assert!(a.journal.has(crate::progress::Goal::AxolotlAssist));
    assert!(!guest.journal.has(crate::progress::Goal::AxolotlAssist));
    assert!(l.blindness(a.owner) > 0);
    assert_eq!(regen(&a), [(0, 99)]);
    l.tick_effects(&mut a, p.feet);
    assert_eq!(regen(&a), [(0, 98)]);
    assert!(!serde_json::to_string(&l).unwrap().contains("\"assists\""));
    assert!(reload(&l).families.assists.is_empty());
}

#[test]
fn a_blast_must_kill_the_current_prey_to_earn_axolotl_support() {
    for (owner, health, earned) in [(None, 1, false), (Some(8), 100, false), (Some(8), 1, true)] {
        let (mut l, mut w, id, target) = focused_hunt(false);
        let prey = l.entities.iter_mut().find(|e| e.id == target).unwrap();
        prey.health = health;
        let center = prey.at;
        l.recent_hits.credit(target, l.time, 7, true, false);
        let (mut prior, p) = player(7, -2);
        let (mut hitter, q) = player(8, -1);
        l.apply_blast(
            &mut w,
            rustcraft_voxel::machines::Blast {
                center,
                at: cell(center),
                player: owner,
                power: 1.,
                ..Default::default()
            },
        );
        assert_eq!(mob(&l, target).health == 0, health == 1);
        assert!(mob(&l, id).health > 0);
        l.tick_effects(&mut prior, p.feet);
        l.tick_effects(&mut hitter, q.feet);
        assert!(!prior.journal.has(crate::progress::Goal::AxolotlAssist));
        assert_eq!(
            hitter.journal.has(crate::progress::Goal::AxolotlAssist),
            earned
        );
    }
}

#[test]
fn a_crossing_arrow_only_assists_its_shooter_with_a_current_combat_target() {
    let (base, mut w, _, target) = focused_hunt(false);
    for (owner, delay, earned) in [(None, 0, false), (Some(8), 0, true), (Some(8), 2, false)] {
        let mut l = base.clone();
        let (mut a, mut p) = player(7, -2);
        let (mut b, mut q) = player(8, -1);
        l.launch_projectile(above(point(-2, -2), 0.2), [5., 0., 0.], 262, owner);
        l = reload(&l);
        l.time += delay;
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        assert!(!l.entities.iter().any(|e| e.id == target && e.health > 0));
        l = reload(&l);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        l.tick_avatar(&mut w, &mut b, &mut q, false);
        assert!(regen(&a).is_empty());
        assert_eq!(!regen(&b).is_empty(), earned, "{owner:?} delay {delay}");
        assert!(l.families.assists.is_empty());
    }
}

#[test]
fn support_intersects_each_age_box_and_ignores_former_or_late_claims() {
    for (young, d, ok) in [
        (false, 20.67, true),
        (false, 20.68, false),
        (true, 20.45, true),
        (true, 20.5, false),
    ] {
        let (mut l, _, id, target) = focused_hunt(young);
        let mut prey = mob(&l, target).clone();
        prey.health = 0;
        l.families.assist(&l.brains, &prey, 7, l.time);
        let [x, y, z] = mob(&l, id).at;
        let mut late = reload(&l);
        late.time += 2;
        assert_eq!(late.pond_support(7, [x, y, z]), 0);
        let mut removed = l.clone();
        removed.entities.retain(|e| e.id != id);
        assert_eq!(removed.pond_support(7, [x, y, z]), 0);
        assert_eq!(l.pond_support(7, [x + d, y, z + d]), usize::from(ok));
        assert_eq!(l.pond_support(7, [x, y, z]), 0);
    }
}

#[test]
fn multiple_hunters_extend_only_until_the_cap_and_preserve_stronger_effects() {
    let (mut l, mut w, _, target) = focused_hunt(false);
    add(&mut l, Axolotl, 6, -2);
    ticks(&mut l, &mut w, point(0, 0), 1);
    let mut prey = mob(&l, target).clone();
    prey.health = 0;
    l.families.assist(&l.brains, &prey, 7, l.time);
    for (amp, ticks, expected) in [
        (0, 0, vec![(0, 199)]),
        (0, 2250, vec![(0, 2399)]),
        (0, 2600, vec![(0, 2599)]),
        (1, 120, vec![(1, 119), (0, 219)]),
    ] {
        let mut copy = reload(&l);
        let (mut a, p) = farmer(Survival);
        a.apply(Dose {
            effect: Effect::Regeneration,
            ticks,
            amplifier: amp,
            splash: false,
        });
        copy.tick_effects(&mut a, p.feet);
        assert_eq!(regen(&a), expected);
        assert!(a.journal.has(crate::progress::Goal::AxolotlAssist));
    }
}

#[test]
fn potion_owners_can_rescue_a_hunter_without_awarding_juvenile_kills() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    for (body, effect, paid) in [
        (Body::Young(Frog), Kind::Harming, false),
        (Body::Young(Drowned), Kind::Healing, false),
        (Body::Creature(Drowned), Kind::Healing, true),
        (Body::Creature(Guardian), Kind::Harming, true),
        (Body::Creature(ElderGuardian), Kind::Harming, true),
    ] {
        for form in [Delivery::Splash, Delivery::Lingering] {
            let (mut l, mut w) = pond();
            let id = l.next_id;
            let pos = point(6, 0);
            let viewer = point(12, 4);
            l.entity(pos, body, 1);
            let target = l.next_id;
            ticks(&mut l, &mut w, viewer, 1);
            assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(target)));
            let bottle = Formula::find(effect, Grade::Strong).unwrap().stack(form);
            l.cast_bottle(above(pos, 0.1), [0., -1., 0.], bottle, Some(7), [0.; 3]);
            l = reload(&l);
            for t in 0..=22 {
                l.entities.iter_mut().find(|e| e.id == target).unwrap().at = pos;
                l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
                ticks(&mut l, &mut w, viewer, 1);
                if !l.entities.iter().any(|e| e.id == target && e.health > 0) {
                    break;
                }
                if t == 10 {
                    l = reload(&l);
                }
            }
            assert_eq!(l.pond_support(8, viewer), 0);
            assert_eq!(l.pond_support(7, viewer), 1, "{body:?} {form:?}");
            assert_eq!(
                l.ranged_kills.get(&7).map(|r| r.0),
                paid.then_some(1),
                "{body:?} {form:?}"
            );
            ticks(&mut l, &mut w, viewer, 5);
            assert_eq!(l.pond_support(7, viewer), 0);
            assert_eq!(l.ranged_kills.get(&7).map(|r| r.0), paid.then_some(1));
        }
    }
}
