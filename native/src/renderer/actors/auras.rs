//! Ambient effects follow the visible body. A short tick cycle makes
//! seeking and reconnecting independent of the last rendered frame.
use super::{
    ActorFrame, ActorView, Body, Creature, CreatureModel, HashMap, MAX_ACTORS, Motion, motes::Dust,
};
use crate::item_art::particles::Particle;
use glam::Vec3;
use std::f32::consts::TAU;

pub(super) fn append(dust: &mut Dust<'_>, frame: &ActorFrame<'_>, motion: &HashMap<u64, Motion>) {
    // Leave the higher-priority effects their usual share of the budget.
    let reserve = dust.left.saturating_sub(256);
    dust.left -= reserve;
    for actor in frame.entities.iter().take(MAX_ACTORS) {
        if dust.left == 0 {
            break;
        }
        draw(dust, actor, motion, || {
            frame
                .elixirs
                .is_some_and(|v| v.creature(actor.id).invisible)
        });
    }
    dust.left += reserve;
}

fn draw(
    dust: &mut Dust<'_>,
    actor: &ActorView,
    motion: &HashMap<u64, Motion>,
    hidden: impl FnOnce() -> bool,
) {
    use Creature::*;
    let (kind, scale, count) = match actor.body {
        Body::Creature(Blaze) => (Blaze, 1., 15),
        Body::Young(Blaze) => (Blaze, CreatureModel::young_scale(Blaze), 12),
        Body::Creature(Enderman) => (Enderman, 1., 12),
        Body::Young(Enderman) => (Enderman, CreatureModel::young_scale(Enderman), 9),
        Body::Creature(Endermite) => (Endermite, 1., 7),
        Body::Creature(Wither) => (Wither, 1., 9),
        _ => return,
    };
    let origin = Vec3::from(actor.at);
    if actor.health == 0 || origin.distance_squared(dust.eye) > 24. * 24. || hidden() {
        return;
    }
    let shoulders = if kind == Wither {
        motion.get(&actor.id)
    } else {
        None
    };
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
                let y = 0.12 + t * 1.47;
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
                let local = Vec3::new(x * 1.06, 1.59 + 1.56 * t, 0.12);
                let at = shoulders.map_or(local, |m| m.body_offset(local)) + radial * 0.34;
                (Particle::Smoke, at, 0.115, [69, 64, 84])
            }
            _ => {
                let offset = if kind == Endermite {
                    radial * (0.28 - 0.105 * t) + Vec3::Y * (0.12 + 0.18 * t)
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
        draw(&mut dust, actor, &HashMap::new(), || hidden);
        assert_eq!(dust.vertices.len(), (left - dust.left) * 6);
        vertices.into_iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    for body in [
        Body::Creature(Blaze),
        Body::Young(Blaze),
        Body::Creature(Wither),
        Body::Creature(Enderman),
        Body::Young(Enderman),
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

#[test]
fn turning_a_wither_moves_ash_between_the_heads_with_the_shoulders() {
    let mut cast = crate::avatars::Cast::default();
    cast.entity([0.; 3], Body::Creature(Creature::Wither), 300);
    let actor = &cast.entities[0];
    // Walk far enough into a right turn to finish the eased rotation.
    let mut pose = None;
    for n in 0..=4 {
        pose = Some(Motion::sample(pose, [n as f32 - 4., 0., 0.], 300, n, 511).0);
    }
    let moving = HashMap::from([(actor.id, pose.unwrap())]);
    let span = |motion| {
        let mut vertices = Vec::new();
        let mut dust = Dust {
            vertices: &mut vertices,
            eye: Vec3::Z * 5.,
            tick: 7,
            left: 16,
        };
        draw(&mut dust, actor, motion, || false);
        let mut extents = Vec3::ZERO;
        for v in vertices {
            extents = extents.max(Vec3::from(v.pos).abs());
        }
        extents
    };
    let stationary = HashMap::new();
    let front = span(&stationary);
    let side = span(&moving);
    assert!(front.x > 1. && front.z < 0.6);
    assert!(side.z > 1. && side.x < 0.6);
}

#[test]
fn a_full_cycle_of_motes_fits_inside_the_turntable_sphere() {
    use Creature::*;
    for kind in [Blaze, Wither, Enderman, Endermite] {
        let mut cast = crate::avatars::Cast::default();
        cast.entity([0.; 3], Body::Creature(kind), 300);
        let mut actor = cast.entities.pop().unwrap();
        let mut mesh = Vec::new();
        crate::avatars::append_entity(&mut mesh, &actor);
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for vertex in &mesh {
            lo = lo.min(vertex.pos.into());
            hi = hi.max(vertex.pos.into());
        }
        let center = (lo + hi) * 0.5;
        // Studio keeps the same adult framing for every age and viewpoint.
        let half = mesh
            .iter()
            .map(|v| Vec3::from(v.pos).distance(center))
            .fold(0., f32::max)
            * 1.16;
        let mut vertices = Vec::new();
        let motion = HashMap::new();
        for body in [Body::Creature(kind), Body::Young(kind)] {
            if matches!(body, Body::Young(_)) && !matches!(kind, Blaze | Enderman) {
                continue;
            }
            actor.body = body;
            for tick in 0..40 {
                for dir in [Vec3::Z, Vec3::X, Vec3::Y] {
                    vertices.clear();
                    let mut dust = Dust {
                        vertices: &mut vertices,
                        eye: center + dir * (half / 16_f32.to_radians().sin()),
                        tick,
                        left: 16,
                    };
                    draw(&mut dust, &actor, &motion, || false);
                    assert!(!vertices.is_empty());
                    for vertex in &vertices {
                        let distance = Vec3::from(vertex.pos).distance(center);
                        assert!(
                            distance < half,
                            "{body:?} frame {tick}, particle at {distance} beyond {half}"
                        );
                    }
                }
            }
        }
    }
}
