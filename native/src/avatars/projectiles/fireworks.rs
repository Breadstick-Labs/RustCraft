//! The shell is rigid. Spark trajectories are deterministic from the
//! public actor clock, so joining halfway through a burst needs no history.
use super::*;
use rustcraft_survival::{
    fireworks::{Rocket, Shape},
    life::{Form, form::RocketPath},
};
use std::f32::consts::TAU;

pub(super) fn casing(out: &mut Vec<Vertex>) {
    let red = [0.88, 0.13, 0.08];
    let cream = [0.99, 0.91, 0.7];
    let gold = [1., 0.63, 0.14];
    block(out, [0., 0., 0.], [0.068, 0.068, 0.17], cream);
    for z in [-0.09, 0.06] {
        block(out, [0., 0., z], [0.071, 0.071, 0.03], red);
    }
    for (z, w) in [(-0.18, 0.10), (-0.23, 0.071), (-0.28, 0.04)] {
        block(out, [0., 0., z], [w, w, 0.027], red);
    }
    block(out, [0., 0., 0.16], [0.16, 0.015, 0.043], red);
    block(out, [0., 0., 0.16], [0.015, 0.16, 0.043], red);
    block(out, [0., 0., 0.215], [0.052, 0.052, 0.039], gold);
}

pub(super) fn shell(out: &mut Vec<Vertex>) {
    casing(out);
    let start = out.len();
    block(out, [0., 0., 0.265], [0.04, 0.04, 0.012], [1., 0.65, 0.15]);
    block(out, [0., 0., 0.30], [0.02, 0.02, 0.04], [1., 0.91, 0.49]);
    luminous(&mut out[start..]);
}

fn pigment(mut colors: u16, n: usize) -> Vec3 {
    if colors == 0 {
        return Vec3::ONE;
    }
    for _ in 0..n % colors.count_ones() as usize {
        colors &= colors - 1;
    }
    let rgb = item_art::DYES[15 - colors.trailing_zeros() as usize];
    Vec3::from(rgb.map(|c| ((f32::from(c) + 9.) / 220.).min(1.)))
}

fn vector(shape: Shape, i: usize, total: usize, heading: Mat3) -> Vec3 {
    let part = i as f32 / total as f32;
    let angle = i as f32 * 2.3999631;
    let (s, c) = angle.sin_cos();
    let y = (part * 2. - 1.) + 1. / total as f32;
    let r = (1. - y * y).sqrt();
    let sphere = Vec3::new(r * c, y, r * s);
    match shape {
        Shape::Ball => sphere * 2.25,
        Shape::Large => sphere * 4.1,
        Shape::Burst => heading * (Vec3::NEG_Z * 2.7 + sphere * (0.7 + part * 1.45)),
        Shape::Star => {
            let point = |k: usize| {
                let (x, y) = (TAU * k as f32 / 10.).sin_cos();
                Vec3::new(x, y, 0.) * if k.is_multiple_of(2) { 3.4 } else { 1.53 }
            };
            let n = part * 10.;
            let k = n as usize;
            point(k).lerp(point(k + 1), n.fract())
        }
        Shape::Face => {
            // Trace the round outer edge, then both eyes and the mouth.
            let (a, b) = (phase(i, total) * TAU).sin_cos();
            match i % 4 {
                0 | 1 => Vec3::new(a, b, 0.) * 2.9,
                2 => Vec3::new(
                    if (i / 4).is_multiple_of(2) { -1.1 } else { 1.1 },
                    0.8 + 0.5 * s,
                    0.,
                ),
                _ => Vec3::new(1.45 * a, -1.1 + 0.4 * b, 0.),
            }
        }
    }
}

fn phase(i: usize, total: usize) -> f32 {
    ((i / 4 * 2 + i % 2) as f32 * 2.) / total as f32
}

pub(super) fn draw(out: &mut Vec<Vertex>, e: &ActorView, velocity: Point) {
    let Form::Rocket {
        meta,
        path,
        sparks,
        fuse,
    } = e.form
    else {
        return;
    };
    let basis = orientation(velocity);
    let at = Vec3::from(e.at);
    if sparks == 0 {
        let at = if path == RocketPath::Attached {
            at + basis.z_axis * 0.85
        } else {
            at
        };
        Model::Rocket.append(out, at.to_array(), basis);
        let start = out.len();
        for i in 1..5 {
            let a = (i as f32 + f32::from(fuse)) * 2.1;
            let center =
                at + basis * Vec3::new(a.sin() * 0.04, a.cos() * 0.04, 0.26 + i as f32 * 0.15);
            block(
                out,
                center.to_array(),
                [0.035 - i as f32 * 0.005; 3],
                [1., 0.76, 0.25],
            );
        }
        luminous(&mut out[start..]);
        return;
    }
    let Some(rocket) = Rocket::read(meta) else {
        return;
    };
    let burst = rocket.burst;
    let fade = if burst.fade != 0 {
        burst.fade
    } else {
        burst.colors
    };
    let t = f32::from(21u8.saturating_sub(sparks)) / 20.;
    let start = out.len();
    // Bound the cost of displays even when all five shapes are combined.
    let total = (80 / burst.shapes().count().max(1)).max(24);
    let yaw = Mat3::from_rotation_y((e.id % 12) as f32 * TAU / 12.);
    for shape in burst.shapes() {
        for i in 0..total {
            if burst.twinkle && t > 0.34 && (i + usize::from(sparks)).is_multiple_of(3) {
                continue;
            }
            let dir = yaw * vector(shape, i, total, basis);
            let color =
                pigment(burst.colors, i).lerp(pigment(fade, i), ((t - 0.35) * 2.5).clamp(0., 1.));
            for tail in 0..=usize::from(burst.trail) {
                let time = (t - tail as f32 * 0.075).max(0.);
                let center = at + dir * (time * (2. - time)) - Vec3::Y * (1.65 * time * time);
                let half = (0.057 - time * 0.034) / (1 + tail) as f32;
                block(
                    out,
                    center.to_array(),
                    [half; 3],
                    (color * (1. - 0.55 * time.powi(4))).to_array(),
                );
            }
        }
    }
    luminous(&mut out[start..]);
}

#[test]
fn sparks_preserve_shape_and_dye_and_expire_without_extra_models() {
    use rustcraft_survival::{CraftGrid, Stack};
    let mut shapes = std::collections::HashSet::new();
    for id in [None, Some(385), Some(371), Some(288), Some(4320)] {
        let mut g = CraftGrid::default();
        g.slots[0] = Stack::dye(1);
        g.slots[1] = Some(Stack::one(289));
        g.slots[2] = id.map(Stack::one);
        let star = g.result(true).unwrap();
        g.slots[0] = Some(star);
        g.slots[2] = Some(Stack::one(339));
        let rocket = g.result(true).unwrap();
        let body = Body::Thrown {
            item: 844,
            velocity: [0., 0.3, 0.],
        };
        let form = Form::Rocket {
            meta: rocket.meta,
            path: RocketPath::Rising,
            fuse: 0,
            sparks: 12,
        };
        let shot = ActorView::staged(3, [0.; 3], body, form);
        let mut out = Vec::new();
        super::draw(&mut out, &shot);
        assert!(!out.is_empty() && out.len() <= 80 * 36);
        assert!(out.iter().all(|v| v.pos.iter().all(|n| n.is_finite())
            && v.color[0] > v.color[1]
            && v.tile & 511 == 510));
        assert!(shapes.insert(bytemuck::cast_slice::<Vertex, u8>(&out).to_vec()));
    }
}
