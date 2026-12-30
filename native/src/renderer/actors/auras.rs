//! Ambient effects follow the visible body. A short tick cycle makes
//! seeking and reconnecting independent of the last rendered frame.
use super::{ActorFrame, ActorView, Body, Creature, MAX_ACTORS, motes::Dust};
use crate::item_art::particles::Particle;
use glam::Vec3;
use std::f32::consts::TAU;

pub(super) fn append(dust: &mut Dust<'_>, frame: &ActorFrame<'_>) {
    // Leave the higher-priority effects their usual share of the budget.
    let reserve = dust.left.saturating_sub(256);
    dust.left -= reserve;
    for actor in frame.entities.iter().take(MAX_ACTORS) {
        if dust.left == 0 {
            break;
        }
        draw(dust, actor, || {
            frame
                .elixirs
                .is_some_and(|v| v.creature(actor.id).invisible)
        });
    }
    dust.left += reserve;
}

fn draw(dust: &mut Dust<'_>, actor: &ActorView, hidden: impl FnOnce() -> bool) {
    use Creature::*;
    let (kind, scale, count) = match actor.body {
        Body::Creature(Blaze) => (Blaze, 1., 15),
        Body::Young(Blaze) => (Blaze, 0.58, 12),
        Body::Creature(Enderman) => (Enderman, 1., 12),
        Body::Creature(Endermite) => (Endermite, 1., 7),
        Body::Creature(Wither) => (Wither, 1., 9),
        _ => return,
    };
    let origin = Vec3::from(actor.at);
    if actor.health == 0 || origin.distance_squared(dust.eye) > 24. * 24. || hidden() {
        return;
    }
    let seed = actor.id.wrapping_mul(37) % 80;
    for n in 0..count {
        if dust.left == 0 {
            break;
        }
        let age = (dust.tick % 40 + seed + 17 * n) % 40;
        let t = (age as f32 + 0.5) / 40.;
        let pulse = 4. * t * (1. - t);
        let angle = TAU * ((seed + n * 31) % 80) as f32 / 80.;
        let (s, c) = (angle + 1.65 * t).sin_cos();
        let radial = Vec3::new(c, 0., s);
        let (pattern, offset, radius, color) = match kind {
            Blaze => {
                // Leave the eyes clear. Smoke travels up the open core
                // while sparks curl around the outside of the rods.
                let y = 0.12 + t * 1.62;
                if n % 3 == 0 {
                    (
                        Particle::Ember,
                        radial * (0.34 + 0.15 * t) + Vec3::Y * y,
                        0.078,
                        [255, 158, 37],
                    )
                } else {
                    (
                        Particle::Smoke,
                        radial * (0.09 + 0.16 * s.abs()) + Vec3::Y * y,
                        0.055 + 0.055 * t,
                        [80, 67, 72],
                    )
                }
            }
            Wither => {
                let x = (n % 3) as f32 - 1.;
                let at = Vec3::new(x * 1.06, 1.59 + 1.56 * t, 0.12) + radial * 0.34;
                (Particle::Smoke, at, 0.115, [69, 64, 84])
            }
            _ => {
                let offset = if kind == Endermite {
                    radial * (0.34 - 0.11 * t) + Vec3::Y * (0.12 + 0.18 * t)
                } else {
                    radial * (0.68 - 0.35 * t) + Vec3::Y * (0.14 + 2.34 * t)
                };
                let rgb = if n % 3 == 0 {
                    [242, 137, 255]
                } else {
                    [180, 72, 236]
                };
                (
                    Particle::Trail,
                    offset,
                    if kind == Endermite { 0.039 } else { 0.084 },
                    rgb,
                )
            }
        };
        dust.mote(
            pattern,
            age / 10,
            origin + offset * scale,
            scale * radius * pulse,
            color,
            0.14,
        );
    }
}

#[test]
fn auras_respect_visibility_distance_and_remaining_quads_and_replay_in_place() {
    use Creature::*;
    let render = |actor: &ActorView, tick, left, hidden| {
        let mut vertices = Vec::new();
        let mut dust = Dust {
            vertices: &mut vertices,
            eye: Vec3::Z * 4.,
            tick,
            left,
        };
        draw(&mut dust, actor, || hidden);
        assert_eq!(dust.vertices.len(), (left - dust.left) * 6);
        vertices.into_iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    for body in [
        Body::Creature(Blaze),
        Body::Young(Blaze),
        Body::Creature(Wither),
        Body::Creature(Enderman),
        Body::Creature(Endermite),
    ] {
        let mut cast = crate::avatars::Cast::default();
        cast.entity([0.; 3], body, 10);
        let mut actor = cast.entities.pop().unwrap();
        let full = render(&actor, 1, 64, false);
        assert_ne!(full, render(&actor, 2, 64, false));
        assert_eq!(full, render(&actor, 41, 64, false));
        assert_eq!(&full[..12], render(&actor, 1, 2, false));
        assert!(render(&actor, 1, 0, false).is_empty());
        assert!(render(&actor, 1, 64, true).is_empty());
        actor.at[0] = 32.;
        assert!(render(&actor, 1, 64, false).is_empty());
        actor.at[0] = 0.;
        actor.health = 0;
        assert!(render(&actor, 1, 64, false).is_empty());
    }
}
