//! One visible group per actor. Independent of opacity, block light, and
//! previous frames so rewind, reconnection and Studio all share the effect.
use super::{ActorView, Body, Vertex};
use glam::Vec3;
use std::f32::consts::TAU;

fn crystal(
    out: &mut Vec<Vertex>,
    center: Vec3,
    radius: f32,
    tall: f32,
    tint: Vec3,
    luminous: bool,
) {
    let tip = if luminous {
        tint.lerp(Vec3::ONE, 0.53)
    } else {
        tint
    };
    let high = center + Vec3::Y * (radius * tall);
    let low = center - Vec3::Y * (radius * tall);
    let around = [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z].map(|axis| center + axis * radius);
    for i in 0..4 {
        let next = around[(i + 1) % 4];
        let here = around[i];
        for (at, color) in [
            (high, tip),
            (next, tint),
            (here, tint),
            (low, tint * 0.55),
            (here, tint),
            (next, tint),
        ] {
            out.push(Vertex {
                pos: at.into(),
                color: color.into(),
                tile: 510 | crate::terrain::BRIGHT,
            });
        }
    }
}

pub(super) fn rescue(out: &mut Vec<Vertex>, feet: [f32; 3], progress: f32) {
    // Two interleaved trails. Reconstruct from age alone so a late frame
    // joins the burst in flight without replaying its beginning.
    for i in 0..24 {
        let t = progress + (i % 6) as f32 * 0.055;
        let angle = TAU * (i as f32 / 24. + t * 0.32);
        let radius = 0.38 + 0.48 * (1. - (1. - progress).powi(3));
        let pos = Vec3::from(feet)
            + Vec3::new(angle.cos() * radius, 0.18 + t * 2.1, angle.sin() * radius);
        let tint = if i % 2 == 0 {
            Vec3::new(1., 0.76, 0.24)
        } else {
            Vec3::new(0.15, 0.98, 0.64)
        };
        crystal(out, pos, 0.043 * (1. - progress), 1.7, tint, true);
    }
}

#[test]
fn rescue_sparks_are_bounded_and_repeatable() {
    let mut a = Vec::new();
    let mut b = Vec::new();
    for t in [0., 0.25, 0.75, 0.975] {
        a.clear();
        b.clear();
        rescue(&mut a, [0.; 3], t);
        rescue(&mut b, [0.; 3], t);
        assert_eq!(a.len(), 24 * 24);
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.pos, y.pos);
            let [dx, dy, dz] = x.pos;
            assert!(dx.hypot(dz) < 1. && (0.0..3.).contains(&dy));
        }
    }
}

pub(super) fn particles(out: &mut Vec<Vertex>, e: &ActorView, tick: u64, eye: [f32; 3]) {
    let at = Vec3::from(e.at);
    if e.health == 0 || at.distance_squared(eye.into()) > 64. * 64. {
        return;
    }
    let unit = if matches!(e.body, Body::Young(_)) {
        0.5
    } else {
        0.8
    };
    let seed = e.id.wrapping_mul(37) % 80;
    for n in 0..if e.glow_squid() { 3 } else { 0 } {
        let t = ((tick % 40 + 13 * n + seed) % 40) as f32 / 40.;
        let angle = TAU * ((seed + n * 29) % 80) as f32 / 80. + 0.5 * t;
        let (s, c) = angle.sin_cos();
        let p = at + Vec3::new(c * 0.73, t * 1.12 - 0.12, s * 0.73) * unit;
        let size = unit * (0.008 + 0.035 * (4. * t * (1. - t)));
        crystal(out, p, size, 1.8, Vec3::new(0.54, 0.99, 0.79), true);
    }
    if let Some(age) = e.ink_age() {
        let t = f32::from(age) / 20.;
        for n in 0..16 {
            let theta = n as f32 * 2.3999631 + seed as f32 * TAU / 80.;
            let (s, c) = theta.sin_cos();
            // Expel ink below the mantle. The jet expands rapidly at
            // first, then slows and rises while the droplets disperse.
            let spread = (0.12 + t * (2.12 - 1.05 * t)) * (0.69 + (n % 5) as f32 * 0.14);
            let height = ((n * 7) % 17) as f32 / 17. - 0.5;
            let y = -0.08 + t * (t - 0.64) + height * (0.22 + 0.91 * t);
            let p = at + Vec3::new(c * spread, y, s * spread) * unit;
            let tint = if !e.glow_squid() {
                Vec3::new(0.04, 0.045, 0.11)
            } else if n % 3 == 0 {
                Vec3::new(0.25, 0.93, 0.76)
            } else {
                Vec3::new(0.04, 0.68, 0.65)
            };
            crystal(
                out,
                p,
                unit * (0.086 * (1. - t) + 0.008),
                1.18,
                tint,
                e.glow_squid(),
            );
        }
    }
}

#[test]
fn crystals_replay_and_squirt_disappears_without_leaking_to_distant_views() {
    use rustcraft_survival::life::Creature::GlowSquid;
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(GlowSquid), 10);
    let mut e = life.entities.pop().unwrap();
    let render = |e: &ActorView, tick| {
        let mut out = Vec::new();
        particles(&mut out, e, tick, [0., 0., 4.]);
        assert!(
            out.iter()
                .all(|v| v.tile & 511 == 510 && v.pos.into_iter().all(f32::is_finite))
        );
        out.into_iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    let mut squid = e.clone();
    squid.body = Body::Creature(rustcraft_survival::life::Creature::Squid);
    assert!(render(&squid, 0).is_empty());
    squid.set_ink_age(Some(1));
    let mut ink = Vec::new();
    particles(&mut ink, &squid, 0, [0., 0., 4.]);
    assert_eq!(ink.len(), 16 * 24);
    assert!(ink.iter().all(|v| v.color.iter().all(|c| *c < 0.15)));
    let idle = render(&e, 0);
    assert_eq!(idle.len(), 3 * 24);
    assert_eq!(render(&e, 40), idle);
    assert_ne!(render(&e, 7), idle);
    e.form = rustcraft_survival::life::Form::GlowSquid {
        dark_ticks: 100,
        ink: true,
    };
    let burst = render(&e, 0);
    assert_eq!(burst.len(), 19 * 24);
    assert_eq!(burst, render(&e, 0));
    for (body, unit) in [
        (Body::Creature(GlowSquid), 0.8),
        (Body::Young(GlowSquid), 0.5),
    ] {
        e.body = body;
        e.form = rustcraft_survival::life::Form::GlowSquid {
            dark_ticks: 94,
            ink: true,
        };
        let points = render(&e, 0);
        // A complete visible burst should sit in open water, including
        // when small residents take the same attack.
        let (droplets, rest) = points[3 * 24..].as_chunks::<24>();
        assert!(rest.is_empty());
        let exterior = droplets
            .iter()
            .filter(|p| {
                p.iter()
                    .all(|[x, y, z]| *y < 0. || x.abs() > unit * 0.5 || z.abs() > unit * 0.5)
            })
            .count();
        assert!(exterior >= 12, "{exterior} droplets outside the mantle");
    }
    e.body = Body::Creature(GlowSquid);
    e.form = rustcraft_survival::life::Form::GlowSquid {
        dark_ticks: 80,
        ink: false,
    };
    assert_eq!(render(&e, 0), idle);
    let mut out = vec![];
    particles(&mut out, &e, 0, [0., 0., 65.]);
    assert!(out.is_empty());
}
