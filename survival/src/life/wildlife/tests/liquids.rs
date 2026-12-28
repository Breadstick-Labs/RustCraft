//! Full world turns in paired source and continuously fed stream pens.
use super::*;
use Block::{Air, Lava, Stone, Water};
use Creature::{Cow, Strider};

const OBSERVER: Point = [12.5, Y as f32, 0.5];

/// A narrow pen. Open the back at floor level to supply a stream from a
/// separate source. Tick zero for each subject is after the first spread.
fn pen(liquid: Block, stream: bool) -> (Life, World) {
    let (mut life, mut w) = arena();
    for y in Y..=Y + 2 {
        for x in -2..=1 {
            for z in -1..=1 {
                if z != 0 || x != 0 && !(stream && x == -1 && y == Y) {
                    w.set(x, y, z, Stone);
                }
            }
        }
    }
    if liquid != Air {
        let bucket = if liquid == Lava { 327 } else { 326 };
        let source = [-i32::from(stream), Y, 0];
        assert_eq!(life.use_bucket(&mut w, source, bucket), Some(325));
        if stream {
            ticks(&mut life, &mut w, OBSERVER, 30);
            let flow = w.get(0, Y, 0);
            assert!(flow.is_fluid() && flow != liquid);
            assert_eq!(flow.is_water(), liquid.is_water());
        }
    }
    (life, w)
}

fn reload(life: &mut Life, w: &mut World) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    for x in -2..=1 {
        for z in -1..=0 {
            w.install(
                rustcraft_voxel::ChunkPos { x, z },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn lava_damage_and_immunity_follow_the_same_clock_in_a_source_and_a_stream() {
    for (liquid, stream) in [(Air, false), (Lava, false), (Lava, true)] {
        for kind in [Cow, Strider] {
            let (mut life, mut w) = pen(liquid, stream);
            life.entity(point(0, 0), Body::Creature(kind), kind.max_hp());
            let id = life.next_id;
            let burns = kind == Cow && liquid == Lava;
            for tick in 1..=25 {
                life.tick(&mut w, &[OBSERVER]);
                if tick == 5 {
                    reload(&mut life, &mut w);
                }
                let hp = life.entities.iter().find(|e| e.id == id).map(|e| e.health);
                let expected = match tick {
                    _ if !burns => Some(kind.max_hp()),
                    1..=10 => Some(6),
                    11..=20 => Some(2),
                    _ => None,
                };
                assert_eq!(hp, expected, "{kind:?} {liquid:?} stream={stream} t={tick}");
                assert_eq!(life.burning.contains_key(&id), burns && hp.is_some());
                if let Some(hp) = hp {
                    let frame = life.visible(OBSERVER);
                    let visible = frame.iter().find(|e| e.id == id).unwrap();
                    assert_eq!(visible.health, hp);
                    assert_eq!(visible.flame_bounds().is_some(), burns);
                }
            }
        }
    }
}

#[test]
fn lava_burns_unprotected_players_until_they_enter_water() {
    use crate::alchemy::{Dose, Effect};
    for stream in [false, true] {
        for protected in [false, true] {
            let (mut life, mut w) = pen(Lava, stream);
            life.rules.natural_regeneration = false;
            let mut actor = Explorer::default();
            if protected {
                actor.gear.effects.push(Dose {
                    effect: Effect::FireResistance,
                    ticks: 100,
                    amplifier: 0,
                    splash: false,
                });
            }
            for tick in 1..=25 {
                life.tick(&mut w, &[point(0, 0)]);
                life.tick_actor(&mut w, &mut actor, point(0, 0), false);
                let hits = if protected { 0 } else { 1 + (tick - 1) / 10 };
                assert_eq!(
                    actor.vitals.health,
                    20 - 4 * hits,
                    "stream={stream} t={tick}"
                );
                assert_eq!(actor.vitals.fire_ticks, if protected { 0 } else { 300 });
            }
            life.tick_actor(&mut w, &mut actor, OBSERVER, false);
            assert_eq!(actor.vitals.fire_ticks, if protected { 0 } else { 299 });
            let hp = actor.vitals.health;
            w.set(12, Y, 0, Water);
            life.tick_actor(&mut w, &mut actor, OBSERVER, false);
            w.set(12, Y, 0, Air);
            for _ in 0..30 {
                life.tick_actor(&mut w, &mut actor, OBSERVER, false);
            }
            assert_eq!((actor.vitals.fire_ticks, actor.vitals.health), (0, hp));
        }
    }
}

#[test]
fn wet_striders_are_hurt_on_contact_and_every_ten_ticks_even_after_reload() {
    for stream in [false, true] {
        let (mut life, mut w) = pen(Water, stream);
        let id = add(&mut life, Strider, 0, 0);
        for tick in 1..=30 {
            life.tick(&mut w, &[OBSERVER]);
            if tick == 5 {
                reload(&mut life, &mut w);
            }
            assert_eq!(
                mob(&life, id).health,
                19 - (tick - 1) / 10,
                "stream={stream} t={tick}"
            );
            assert!(!life.burning.contains_key(&id));
        }
    }
}

#[test]
fn a_strider_above_a_trickle_stays_dry_until_its_body_touches_water() {
    for (gap, health) in [(0.25, 20), (0.02, 19)] {
        let (mut life, mut w) = arena();
        w.set(0, Y, 0, Block::WaterFlow7);
        life.entity([0.5, Y as f32 + gap, 0.5], Body::Creature(Strider), 20);
        let id = life.next_id;
        life.tick(&mut w, &[OBSERVER]);
        assert_eq!(mob(&life, id).health, health, "gap={gap}");
    }
}

#[test]
fn experience_and_drops_float_and_pay_once() {
    check_rewards(false);
}

#[test]
fn experience_and_drops_drift_and_pay_once() {
    check_rewards(true);
}

fn check_rewards(channel: bool) {
    let (mut life, mut w) = arena();
    for x in -1..=8 {
        for z in -1..=1 {
            for y in Y..=Y + 1 {
                if z != 0 || x == -1 || x == 8 {
                    w.set(x, y, z, Stone);
                } else if !channel || (x == 0 && y == Y) {
                    life.change(&mut w, [x, y, z], Water);
                }
            }
        }
    }
    let away = point(-12, 0);
    ticks(&mut life, &mut w, away, 50);
    let start = point(1, 0);
    life.encounter.drop_experience(5, start, life.time);
    life.drop_stack(start, Stack::one(3));
    ticks(&mut life, &mut w, away, 20);
    reload(&mut life, &mut w);
    ticks(&mut life, &mut w, away, 40);
    let reward = life.encounter.view(away).rewards[0];
    let drop = life
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Drop(_)))
        .unwrap()
        .at;
    let axis = if channel { 0 } else { 1 };
    assert!(
        drop[axis] > start[axis] + 1.,
        "channel={channel} drop={drop:?}"
    );
    assert!(
        reward[axis] > start[axis] + 1.,
        "channel={channel} reward={reward:?}"
    );
    let mut actor = Explorer::default();
    for at in [reward, drop, reward, drop] {
        life.tick_actor(&mut w, &mut actor, at, false);
    }
    assert_eq!(actor.gear.progress, 5);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(3)));
    assert!(life.encounter.view(away).rewards.is_empty());
}
