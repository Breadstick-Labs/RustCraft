//! The shell is rigid. Spark trajectories are deterministic from the
//! public actor clock, so joining halfway through a burst needs no history.
use super::*;
use rustcraft_survival::{
    fireworks::{Rocket, Shape},
    life::{Form, form::RocketPath},
};
use std::f32::consts::TAU;

// Cache the unlit paper tube, pointed cap and four folded fins. Color
// bands are a property of each stack and travel with it off the rail.
pub(super) fn shell(out: &mut Vec<Vertex>) {
    let red = [0.84, 0.16, 0.18];
    let dark = [0.52, 0.08, 0.15];
    let gold = [1., 0.67, 0.20];
    block(out, [0.; 3], [0.068, 0.068, 0.17], [1., 0.94, 0.81]);
    block(out, [0., 0., -0.15], [0.105, 0.105, 0.014], dark);
    for (z, w, h, tint) in [
        (-0.183, 0.097, 0.023, red),
        (-0.229, 0.073, 0.023, [0.96, 0.24, 0.20]),
        (-0.273, 0.045, 0.021, red),
        (-0.302, 0.022, 0.008, gold),
    ] {
        block(out, [0., 0., z], [w, w, h], tint);
    }
    for axis in 0..2 {
        let first = out.len();
        let mut half = [0.012, 0.012, 0.052];
        half[axis] = 0.148;
        block(out, [0., 0., 0.15], half, red);
        for v in &mut out[first..] {
            if v.pos[2] < 0.15 {
                v.pos[axis] *= 0.56;
            } else {
                v.color = dark;
            }
        }
    }
    block(out, [0., 0., 0.180], [0.061, 0.061, 0.019], gold);
    block(
        out,
        [0., 0., 0.213],
        [0.036, 0.036, 0.014],
        [0.34, 0.23, 0.24],
    );
    block(
        out,
        [0., 0., 0.240],
        [0.012, 0.012, 0.013],
        [0.72, 0.48, 0.29],
    );
}

// Use the same dye mixture and charge count as the inventory wrapper.
// No per-stack meshes are retained, even for rockets with several stars.
pub(crate) fn rocket(out: &mut Vec<Vertex>, meta: u64, at: Vec3, basis: Mat3) {
    Model::Rocket.append(out, at.into(), basis);
    let Some(rocket) = Rocket::read(meta) else {
        return;
    };
    let ink = |bits| item_art::firework_dye(bits).map(|rgb| rgb.map(|c| f32::from(c) / 255.));
    let dye = ink(rocket.burst.colors);
    let start = out.len();
    for i in 0..rocket.flight {
        let z = -0.096 + f32::from(i) * 0.073;
        block(
            out,
            [0., 0., z],
            [0.070, 0.070, 0.018],
            dye.unwrap_or([0.90, 0.21, 0.20]),
        );
    }
    if let Some(dye) = dye {
        block(out, [0., 0., -0.184], [0.098, 0.098, 0.015], dye);
    }
    if let Some(fade) = ink(rocket.burst.fade) {
        block(out, [0., 0., 0.180], [0.063, 0.063, 0.012], fade);
    }
    for v in &mut out[start..] {
        v.pos = (at + basis * Vec3::from(v.pos)).into();
    }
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
        rocket(out, meta, at, basis);
        let start = out.len();
        for (z, r, tint) in [
            (0.265, 0.038, [1., 0.55, 0.07]),
            (0.307, 0.023, [1., 0.95, 0.53]),
        ] {
            block(out, (at + basis.z_axis * z).into(), [r; 3], tint);
        }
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
                // Draw each ember as one tapering spark. The narrow end
                // points back along its trajectory and cools more rapidly.
                let first = out.len();
                let glow = color * (1. - 0.55 * time.powi(4));
                let motion = dir * (2. - 2. * time) - Vec3::Y * 3.30 * time;
                let mag = motion.abs();
                let axis = if mag.x >= mag.y.max(mag.z) {
                    0
                } else if mag.y >= mag.z {
                    1
                } else {
                    2
                };
                let stroke = motion * (0.006 + 0.009 * tail as f32);
                block(out, [0.; 3], [1.; 3], glow.into());
                for v in &mut out[first..] {
                    let p = Vec3::from(v.pos);
                    let tip = p[axis] * motion[axis] >= 0.;
                    if tip {
                        v.pos = (center + p * half).into();
                        v.color = glow.lerp(Vec3::ONE, 0.22 * (1. - time)).into();
                    } else {
                        v.pos = (center + p * (half * 0.58) - stroke).into();
                        v.color = (glow * 0.71).into();
                    }
                }
            }
        }
    }
    luminous(&mut out[start..]);
}

#[test]
fn painted_fuses_follow_their_stack_from_the_rail_to_flight() {
    use rustcraft_survival::{CraftGrid, Stack};
    let mut coatings = std::collections::HashSet::new();
    for dye in [None, Some(4), Some(1)] {
        for powder in 1..=3 {
            let mut grid = CraftGrid::default();
            grid.slots[0] = Stack::dye(dye.unwrap_or(1));
            grid.slots[1] = Some(Stack::one(289));
            let star = grid.result(false);
            grid.slots[0] = Some(Stack::one(339));
            grid.slots[1..=powder].fill(Some(Stack::one(289)));
            if dye.is_some() {
                grid.slots[4] = star;
            }
            let load = grid.result(true).unwrap();
            assert_eq!(load.id, rustcraft_survival::fireworks::ROCKET);
            let shot = ActorView::staged(
                3,
                [0.; 3],
                Body::Thrown {
                    item: load.id,
                    velocity: [0., 0., -1.],
                },
                Form::Rocket {
                    meta: load.meta,
                    path: RocketPath::Rising,
                    fuse: 5,
                    sparks: 0,
                },
            );
            let mut flight = Vec::new();
            let mut rail = Vec::new();
            on_rail(&mut rail, Vec3::ZERO, load);
            draw(&mut flight, &shot, [0., 0., -1.]);
            assert!(rail.len() < flight.len() && rail.len() <= 16 * 36);
            assert!(flight[rail.len()..].iter().all(|v| v.tile & 511 == 510));
            assert!(
                rail.iter()
                    .zip(&flight)
                    .all(|(a, b)| a.color == b.color && a.tile == b.tile)
            );
            assert!(coatings.insert(bytemuck::cast_slice::<Vertex, u8>(&rail).to_vec()));
        }
    }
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
