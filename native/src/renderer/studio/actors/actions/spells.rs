//! Deterministic samples of an uninterrupted cast. The reset frame recovers
//! the same host pose, aim, status and projectile age on a backward scrub.
use super::*;
use Creature::*;
use MobSignal::*;
use rustcraft_survival::life::{ActorView, Body, ElixirView, Status};

pub(super) fn caster(actor: Actor) -> Option<Creature> {
    match actor {
        Actor::Mob(Mob::Creature {
            kind: k @ (Guardian | ElderGuardian | Warden | Wither | Evoker | Illusioner),
            young: false,
            ..
        }) => Some(k),
        _ => None,
    }
}

pub(super) fn period(actor: Actor) -> u32 {
    match caster(actor).unwrap() {
        // Leave a ten-tick search interval between guardian locks.
        Guardian | Evoker => 100,
        ElderGuardian => 80,
        Warden => 102,
        Wither => 40,
        Illusioner => 80,
        _ => unreachable!(),
    }
}

pub(super) fn pose(actor: Actor, frame: u32) -> MobSignal {
    let f = frame % period(actor);
    let (start, release) = match caster(actor).unwrap() {
        Guardian => (10, 90),
        ElderGuardian => (10, 70),
        Warden => (0, 35),
        Wither => (0, 20),
        Evoker | Illusioner => (1, 19),
        _ => unreachable!(),
    };
    if (start..release).contains(&f) {
        Draw(((f - start) * 20 / (release - start)) as u8)
    } else if (release..release + 8).contains(&f) {
        Strike((f - release) as u8)
    } else {
        Follow
    }
}

pub(in super::super) fn bounds(actor: Actor) -> (Vec3, f32) {
    match caster(actor).unwrap() {
        Wither => (Vec3::new(0., 1.72, -0.54), 2.7),
        Evoker => (Vec3::Y, 3.32),
        Illusioner => (Vec3::Y * 1.36, 4.75),
        Warden => (Vec3::new(0., 1.48, -2.72), 3.69),
        Guardian | ElderGuardian => (Vec3::new(0., 1., -2.1), 3.12),
        _ => unreachable!(),
    }
}

pub(in super::super) fn mirrors(cast: &Cast) -> ElixirView {
    ElixirView {
        creatures: vec![(
            cast.entities[0].id,
            Status {
                invisible: true,
                ..Default::default()
            },
        )],
        ..Default::default()
    }
}

fn shot(cast: &mut Cast, id: u64, at: Vec3, body: Body, yaw: u8, age: u32) {
    let form = if matches!(
        body,
        Body::Shot {
            kind: rustcraft_survival::life::ShotKind::Fangs,
            ..
        }
    ) {
        rustcraft_survival::life::Form::Fangs { yaw }
    } else {
        rustcraft_survival::life::Form::Natural
    };
    let mut s = ActorView::staged(id, at.into(), body, form);
    for _ in 0..age {
        s.stage_bow_step();
    }
    cast.entities.push(s);
}

pub(super) fn enact(actor: Actor, frame: u32, signal: MobSignal, cast: &mut Cast) {
    let k = caster(actor).unwrap();
    let f = frame % period(actor);
    let e = &mut cast.entities[0];
    let id = e.id;
    let origin = Vec3::from(e.at);
    let distance = match k {
        Warden => 6.,
        Guardian | ElderGuardian => 4.5,
        Evoker => 2.,
        _ => 8.,
    };
    let rise = 1.62 - k.species().dimensions(false)[2];
    if matches!(k, Evoker | Illusioner) {
        use rustcraft_survival::life::Spell;
        e.set_spell(
            matches!(signal, Draw(_) | Strike(_)).then_some(if k == Evoker {
                Spell::Fangs
            } else {
                Spell::Mirror
            }),
        );
    } else if matches!(k, Guardian | ElderGuardian | Warden) {
        e.set_beam_length(if matches!(signal, Draw(_) | Strike(_)) {
            rise.hypot(distance)
        } else {
            0.
        });
    } else if k == Wither {
        e.health = 300;
    }
    *e = e
        .clone()
        .with_mob_pose(signal, 0., rise.atan2(distance), false);
    match k {
        Evoker => {
            // Two staggered rings on a flat floor. The outside ring starts
            // three ticks later. Both use the live jaw pivot and snap tick.
            for (first, count, radius, angle_offset, delay) in
                [(1, 5, 1.5, 0., 0), (6, 8, 2.5, 0.6, 3)]
            {
                let Some(age @ 0..=21) = f.checked_sub(19 + delay) else {
                    continue;
                };
                for i in 0..count {
                    let bearing = (i as f32 + angle_offset) / count as f32;
                    let angle = std::f32::consts::TAU * bearing;
                    let place = origin + Vec3::new(angle.sin(), 0., -angle.cos()) * radius;
                    shot(
                        cast,
                        id + first + i,
                        place,
                        Body::Shot {
                            kind: ShotKind::Fangs,
                            velocity: [0.; 3],
                        },
                        (bearing * 256.).round() as u8,
                        age,
                    );
                }
            }
        }
        Wither => {
            // The two side heads choose their own lock and cadence.
            for (number, x, y, start) in [(1, 0., 3., 20), (2, 1.3, 2.2, 4), (3, -1.3, 2.2, 12)] {
                let Some(age @ 0..=5) = f.checked_sub(start) else {
                    continue;
                };
                let position = Vec3::new(x, y, 0.);
                let velocity =
                    ((Vec3::new(0., 0.81, -distance) - position).normalize() * 0.1).into();
                shot(
                    cast,
                    id + number,
                    origin + position,
                    Body::Shot {
                        kind: ShotKind::Skull,
                        velocity,
                    },
                    0,
                    age,
                );
            }
        }
        _ => {}
    }
}
