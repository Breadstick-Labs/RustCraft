//! Repeatable ranged rehearsals. Use a six-block stationary target,
//! representative hold/cooldown choices and the live projectile integrator.
use super::*;
use Creature::*;
use MobSignal::*;

pub(super) fn caster(actor: Actor) -> Option<Creature> {
    match actor {
        Actor::Mob(Mob::Creature {
            kind: k @ (Piglin | Pillager | Witch | Blaze | Breeze | Shulker | Ghast | SnowGolem),
            young: false,
            ..
        }) => Some(k),
        Actor::Mob(Mob::Creature {
            kind: k @ (Llama | TraderLlama),
            ..
        }) => Some(k),
        _ => None,
    }
}

pub(in super::super) fn hands(actor: Actor) -> bool {
    matches!(caster(actor), Some(Piglin | Pillager | Witch))
        || super::spells::caster(actor) == Some(Illusioner)
}

pub(super) fn period(actor: Actor) -> u32 {
    match caster(actor).unwrap() {
        Pillager => 62,
        Piglin => 55,
        Blaze => 172,
        Breeze => 36,
        Ghast | Witch => 60,
        Shulker => 80,
        SnowGolem => 48,
        Llama | TraderLlama => 88,
        _ => unreachable!(),
    }
}

pub(super) fn pose(actor: Actor, frame: u32) -> MobSignal {
    let k = caster(actor).unwrap();
    let period = period(actor);
    let f = frame % period;
    if matches!(k, SnowGolem | Llama | TraderLlama) {
        // Acquire on frame zero. Replay two full windups and the last
        // follow-through, then start a new engagement on the next loop.
        let interval = (period - 8) / 2;
        let phase = f % interval;
        return if f >= interval && phase < 8 {
            Strike(phase as u8)
        } else if phase >= interval - 8 {
            Draw(((phase + 8 - interval) * 19 / 7) as u8)
        } else {
            Follow
        };
    }
    if matches!(k, Pillager | Piglin) {
        // A new load begins during the previous follow-through.
        // Display that release first, then join the draw in progress.
        return match f {
            0..=6 => Strike((f + 1) as u8),
            7..=24 => Draw((f * 20 / 25) as u8),
            _ if f + 1 == period => Strike(0),
            _ => Draw(20),
        };
    }
    let (release, windup) = match k {
        Blaze => (60, 60),
        Breeze => (30, 15),
        Ghast => (19, 9),
        Witch => (0, 15),
        Shulker => (19, 19),
        _ => unreachable!(),
    };
    let age = (f + period - release) % period;
    if k == Blaze && age < 20 {
        Strike(if age < 12 { age % 6 } else { age - 12 } as u8)
    } else if age < 8 {
        Strike(age as u8)
    } else if age >= period - windup {
        Draw(((age + windup - period) * 20 / windup) as u8)
    } else {
        Follow
    }
}

fn axis(shell: ShulkerShell) -> Vec3 {
    match shell.face {
        1 => -Vec3::Y,
        2 => Vec3::Z,
        3 => -Vec3::Z,
        4 => Vec3::X,
        5 => -Vec3::X,
        _ => Vec3::Y,
    }
}

pub(in super::super) fn bounds(actor: Actor) -> (Vec3, f32) {
    match caster(actor).unwrap() {
        Ghast => (Vec3::new(0., 1.95, -1.55), 4.27),
        Shulker => {
            let Actor::Mob(mob) = actor else {
                unreachable!()
            };
            (Vec3::Y * 0.5 + axis(mob.form().shell()) * 0.5, 1.53)
        }
        SnowGolem | Llama | TraderLlama => (Vec3::new(0., 1.02, -0.83), 2.08),
        Witch => (Vec3::new(0., 1.25, -0.43), 1.62),
        _ => (Vec3::new(0., 1.03, -0.38), 1.45),
    }
}

pub(super) fn enact(actor: Actor, signal: MobSignal, cast: &mut Cast) {
    let k = caster(actor).unwrap();
    let e = &mut cast.entities[0];
    let young = matches!(e.body, Body::Young(_));
    let pitch = (1.62 - k.species().dimensions(young)[2]).atan2(6.);
    *e = e.clone().with_mob_pose(signal, 0., pitch, false);
    if k == Shulker && matches!(signal, Draw(_) | Strike(_)) {
        let mut shell = e.form.shell();
        shell.open = true;
        e.form = rustcraft_survival::life::Form::Shulker(shell);
    }
    let Strike(age) = signal else { return };
    let at = Vec3::from(e.at);
    let mut start = at;
    let (body, last) = if k == Shulker {
        let up = axis(e.form.shell());
        let dir = if up.z != 0. { Vec3::X } else { -Vec3::Z };
        // Straight first segment of the guided shot. At release its
        // velocity is zero, then it closes on a growing target speed.
        start += Vec3::Y * 0.5 + up * 0.5;
        let mut speed = 0.;
        let mut goal = 0.1536;
        for _ in 0..age {
            speed = speed * 0.8 + goal * 0.2;
            goal *= 1.025;
            start += dir * speed;
        }
        let velocity = dir * speed;
        (
            Body::ShulkerBullet {
                velocity: velocity.into(),
            },
            7,
        )
    } else {
        let (height, forward, rise, speed, kind, last) = match k {
            Pillager | Piglin => {
                let h = k.species().dimensions(false)[2] - 0.1;
                (h, 0., 0.6 - h + 1.2, 1.6, None, 1)
            }
            SnowGolem => (1.6, 0., 1.62 - 1.1 - 1.6 + 1.2, 1.6, None, 1),
            Llama | TraderLlama => {
                let (h, lead) = if young {
                    (0.78825, 0.725)
                } else {
                    (1.6765, 0.95)
                };
                (
                    h,
                    lead,
                    0.6 - h + (6. - lead) * 0.2,
                    1.5,
                    Some(ShotKind::Spit),
                    1,
                )
            }
            Witch => (1.52, 0., 1.62 - 1.1 + 1.2, 0.75, Some(ShotKind::Potion), 3),
            Blaze => (1.4, 0., 0., 0.1, Some(ShotKind::SmallFireball), 5),
            Breeze => (1.185, 0., 0.6 - 1.185, 0.7, Some(ShotKind::WindCharge), 3),
            Ghast => (2.5, 4., 0.9 - 2.5, 0.1, Some(ShotKind::Fireball), 4),
            _ => unreachable!(),
        };
        start += Vec3::new(0., height, -forward);
        let velocity = (Vec3::new(0., rise, forward - 6.).normalize() * speed).into();
        (
            match kind {
                None => Body::Missile {
                    arrow: k != SnowGolem,
                    velocity,
                },
                Some(kind) => Body::Shot { kind, velocity },
            },
            last,
        )
    };
    if age <= last {
        // Stable IDs allow the same sub-tick interpolation after a scrub.
        let mut shot = rustcraft_survival::life::ActorView::staged(
            e.id + 1,
            start.into(),
            body,
            rustcraft_survival::life::Form::Natural,
        );
        for _ in 0..age {
            shot.stage_bow_step();
        }
        cast.entities.push(shot);
    }
}
