//! Moving items in local space, with -Z pointing along the flight path.
//! Geometry is built at most once per appearance. Only the rigid transform
//! changes as a shot climbs, falls or reverses direction.
use super::{Vertex, cuboid};
use crate::item_art;
use glam::{Mat3, Quat, Vec3};
use rustcraft_survival::{
    Stack,
    life::{ActorView, Body, Point, ShotKind},
};
use std::sync::OnceLock;

mod magic;
pub(crate) use magic::casting;

#[derive(Clone, Copy)]
enum Model {
    Arrow,
    SkeletonArrow,
    Snowball,
    GolemSnowball,
    Spit,
    Egg,
    BlueEgg,
    BrownEgg,
    Pearl,
    Splash,
    Ghast,
    Blaze,
    Eye,
    IceBall,
    ShulkerBullet,
    Trident,
    WindCharge,
    Skull,
    BlueSkull,
    Dragon,
    Jaw,
}

pub(super) fn draw(vertices: &mut Vec<Vertex>, e: &ActorView, ornate: bool) {
    let (model, velocity) = match e.body {
        Body::Shot { kind, velocity } => (
            match kind {
                ShotKind::Spit => Model::Spit,
                ShotKind::Trident => Model::Trident,
                ShotKind::IceBall => Model::IceBall,
                ShotKind::WindCharge => Model::WindCharge,
                ShotKind::Potion => Model::Splash,
                ShotKind::SmallFireball => Model::Blaze,
                ShotKind::Fireball => Model::Ghast,
                ShotKind::Skull => Model::Skull,
                ShotKind::BlueSkull => Model::BlueSkull,
                ShotKind::DragonFireball => Model::Dragon,
                ShotKind::Fangs => return magic::bite(vertices, e, ornate),
            },
            velocity,
        ),
        Body::ShulkerBullet { velocity } => (Model::ShulkerBullet, velocity),
        Body::Missile { arrow, velocity } => (
            if arrow {
                Model::SkeletonArrow
            } else {
                Model::GolemSnowball
            },
            velocity,
        ),
        Body::Thrown { item, velocity } => (
            match item {
                262 => Model::Arrow,
                344 => match e.form.egg_color() {
                    1 => Model::BlueEgg,
                    2 => Model::BrownEgg,
                    _ => Model::Egg,
                },
                368 => Model::Pearl,
                373 => Model::Splash,
                51 => Model::Ghast,
                377 => Model::Blaze,
                _ => Model::Snowball,
            },
            velocity,
        ),
        _ => unreachable!("only airborne items have a flight model"),
    };
    let mut basis = orientation(velocity);
    if let Body::Shot { kind, .. } = e.body {
        match kind {
            ShotKind::WindCharge => {
                basis *= Mat3::from_rotation_z(
                    (e.projectile_sample().unwrap().1 % 20) as f32 * std::f32::consts::TAU * 3.
                        / 20.,
                )
            }
            // Match the full-size cinder's one-block contact envelope.
            ShotKind::Fireball => basis *= 3.3,
            _ => {}
        }
    }
    model.append(vertices, e.at, basis, ornate);
}

// Keep the leading drop inside the quarter-block contact box. Tiny
// flecks peel away behind it, along local +Z, even on a steep arc.
fn spit(out: &mut Vec<Vertex>, ornate: bool) {
    let foam = if ornate {
        [1., 0.96, 0.77]
    } else {
        [0.94, 0.98, 0.93]
    };
    let shadow = if ornate {
        [0.62, 0.79, 0.62]
    } else {
        [0.65, 0.83, 0.79]
    };
    block(out, [0.; 3], [0.074, 0.07, 0.084], foam);
    block(out, [0., -0.063, 0.032], [0.056, 0.033, 0.064], shadow);
    block(out, [0.053, 0.046, -0.069], [0.045, 0.04, 0.037], [1.; 3]);
    block(out, [-0.065, 0.024, 0.087], [0.041, 0.039, 0.055], foam);
    for (pos, extent) in [
        ([0.066, -0.037, 0.16], 0.031),
        ([-0.024, 0.072, 0.24], 0.024),
    ] {
        block(out, pos, [extent; 3], foam);
    }
    if ornate {
        block(out, [-0.09, -0.06, 0.29], [0.018; 3], shadow);
    }
}

// The middle point is at the swept contact, with the grip one block
// behind. The thrown and held fork share all their geometry and color.
fn trident(out: &mut Vec<Vertex>, ornate: bool) {
    let bronze = [0.26, 0.58, 0.57];
    let edge = if ornate {
        [0.72, 0.97, 0.88]
    } else {
        [0.49, 0.87, 0.82]
    };
    block(out, [0., 0., 0.88], [0.029, 0.029, 0.58], bronze);
    block(out, [0., 0., 0.31], [0.173, 0.039, 0.045], bronze);
    for x in [-0.143, 0., 0.143] {
        let tip = if x == 0. { 0. } else { 0.048 };
        block(out, [x, 0., 0.19], [0.029, 0.024, 0.103], bronze);
        block(
            out,
            [x, 0., (tip + 0.115) * 0.5],
            [0.036, 0.03, (0.115 - tip) * 0.5],
            edge,
        );
    }
    block(out, [0., 0., 1.], [0.034, 0.034, 0.134], [0.17, 0.29, 0.32]);
    if ornate {
        for z in [0.38, 0.86, 1.14, 1.44] {
            block(out, [0., 0., z], [0.044, 0.044, 0.021], [0.89, 0.69, 0.33]);
        }
    }
}

/// Oak shaft, wrapped grip and a ridged point. Model units are texels
/// relative to the palm, with the blade facing down the local -Z axis.
pub(crate) fn spear(out: &mut Vec<Vertex>, id: u16) {
    let [shadow, face, edge] =
        crate::item_art::spear_head(id).map(|rgb| rgb.map(|v| f32::from(v) / 255.));
    block(out, [0., 0., -5.], [0.78, 0.78, 24.], [0.55, 0.31, 0.16]);
    block(out, [0., 0., 0.], [0.88, 0.88, 5.], [0.24, 0.12, 0.1]);
    for z in [-27., -5., 5., 18.] {
        block(out, [0., 0., z], [1., 1., 0.52], [0.84, 0.62, 0.35]);
    }
    for (z, width) in [(-30., 2.2), (-33., 1.5), (-36., 0.75)] {
        block(out, [0., 0., z], [width, 0.55, 1.5], face);
        block(out, [0., 0.6, z], [width * 0.38, 0.14, 1.5], edge);
        block(out, [0., -0.6, z], [width * 0.38, 0.14, 1.5], shadow);
    }
}

pub(crate) fn in_hand(out: &mut Vec<Vertex>, fork: bool, ornate: bool) {
    let start = out.len();
    if fork {
        trident(out, ornate);
    } else {
        for axis in 0..3 {
            let mut d = [0.101; 3];
            d[axis] = 0.125;
            block(
                out,
                [0., 0., 0.89],
                d,
                [[0.33, 0.67, 0.86], [0.78, 0.93, 1.], [0.51, 0.84, 0.96]][axis],
            );
        }
    }
    for v in &mut out[start..] {
        v.pos = ((Vec3::from(v.pos) - Vec3::Z) * 32.).into();
    }
}

// Six hooked ivory prongs around an amethyst seed. The longer edges
// sweep in different planes, leaving the center visible as the bolt spins.
fn bullet(out: &mut Vec<Vertex>, ornate: bool) {
    // End the stem and gold tip exactly at the inner edge of the ivory bar.
    // All three have the same thickness, so extending into it makes their
    // side faces fight for depth as the bullet rotates.
    const JOINT: f32 = 0.11625;
    let ivory = if ornate {
        [1., 0.94, 0.79]
    } else {
        [0.96, 0.98, 1.]
    };
    let start = out.len();
    block(out, [0.; 3], [0.068; 3], [0.59, 0.21, 0.79]);
    for axis in 0..3 {
        for sign in [-1., 1.] {
            let mut hook = |d: f32, shift: f32, span, color| {
                let mut at = [0.; 3];
                let mut half = [0.022; 3];
                at[axis] = sign * d;
                at[(axis + 1) % 3] = sign * shift;
                half[axis] = (d - JOINT).abs();
                half[(axis + 1) % 3] = span;
                block(out, at, half, color);
            };
            hook(0.089125, 0., 0.022, [0.83, 0.58, 1.]);
            hook(0.13625, 0.027, 0.075, ivory);
            if ornate {
                hook(0.100125, 0.084, 0.018, [1., 0.76, 0.43]);
            }
        }
    }
    luminous(&mut out[start..]);
}

pub(crate) fn guided(
    out: &mut Vec<Vertex>,
    at: Point,
    velocity: Point,
    ornate: bool,
    tick: u64,
    id: u64,
    prior: Point,
) {
    let phase = ((tick % 80 + id % 80) % 80) as f32 * std::f32::consts::TAU / 80.;
    let spin = Mat3::from_rotation_z(phase * 7.) * Mat3::from_rotation_y(phase * 3.);
    Model::ShulkerBullet.append(out, at, orientation(velocity) * spin, ornate);
    let step = (Vec3::from(at) - Vec3::from(prior)).clamp_length_max(0.25);
    if step.length_squared() > 0.0001 {
        let start = out.len();
        for n in 1..=3 {
            let t = n as f32;
            let offset = Vec3::new((phase * 5. + t).sin(), (phase * 3. + t).cos(), 0.) * 0.025;
            let spark = Vec3::from(at) - step * t + offset;
            block(out, spark.into(), [0.034 - t * 0.007; 3], [1.; 3]);
        }
        luminous(&mut out[start..]);
    }
}

fn orientation([x, y, z]: Point) -> Mat3 {
    let horizontal = x.hypot(z);
    let yaw = if horizontal > 0. { -x.atan2(-z) } else { 0. };
    let pitch = y.atan2(horizontal);
    let rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
    Mat3::from_quat(rotation)
}

// An inserted eye shows the same iris on the upward face of its socket.
pub(crate) fn eye(vertices: &mut Vec<Vertex>, at: Point, inserted: bool, ornate: bool) {
    let transform = if inserted {
        Mat3::from_quat(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
    } else if ornate {
        Mat3::IDENTITY
    } else {
        // In flight the Classic eye is the size of other thrown items.
        // It fills a half-block socket once placed.
        Mat3::from_diagonal(Vec3::splat(0.5))
    };
    Model::Eye.append(vertices, at, transform, ornate);
}

impl Model {
    fn append(self, out: &mut Vec<Vertex>, at: Point, transform: Mat3, ornate: bool) {
        let at = Vec3::from(at);
        out.extend(self.mesh(ornate).iter().map(|vertex| Vertex {
            pos: (at + transform * Vec3::from(vertex.pos)).to_array(),
            ..*vertex
        }));
    }

    fn mesh(self, ornate: bool) -> &'static [Vertex] {
        const MODELS: usize = Model::Jaw as usize + 1;
        static CACHE: [[OnceLock<Vec<Vertex>>; 2]; MODELS] =
            [const { [const { OnceLock::new() }; 2] }; MODELS];
        CACHE[self as usize][usize::from(ornate)].get_or_init(|| {
            let mut mesh = Vec::new();
            match self {
                Self::Skull | Self::BlueSkull => {
                    magic::skull(&mut mesh, ornate, matches!(self, Self::BlueSkull))
                }
                Self::Spit => spit(&mut mesh, ornate),
                Self::Dragon => dragon(&mut mesh, ornate),
                Self::Jaw => magic::jaw(&mut mesh, ornate),
                Self::WindCharge => wind(&mut mesh, ornate),
                Self::Trident => trident(&mut mesh, ornate),
                Self::ShulkerBullet => bullet(&mut mesh, ornate),
                Self::Arrow => arrow(&mut mesh, false, ornate, None),
                Self::SkeletonArrow => arrow(&mut mesh, true, ornate, None),
                Self::Ghast => fireball(&mut mesh, false, ornate),
                Self::Blaze => fireball(&mut mesh, true, ornate),
                Self::Splash => splash(&mut mesh, ornate, None),
                Self::Snowball
                | Self::GolemSnowball
                | Self::IceBall
                | Self::Pearl
                | Self::Egg
                | Self::BlueEgg
                | Self::BrownEgg
                | Self::Eye => round(&mut mesh, self, ornate),
            }
            mesh
        })
    }
}

// The actor shader treats 510 as self-lit solid color. Unlike packed light,
// this flag survives the renderer's terrain-light sample for a moving item.
pub(crate) fn luminous(vertices: &mut [Vertex]) {
    for vertex in vertices {
        vertex.tile = 510 | crate::terrain::BRIGHT;
    }
}

fn block(out: &mut Vec<Vertex>, center: Point, half: Point, color: [f32; 3]) {
    cuboid(out, [0.; 3], 0., center, half, color);
}

// Single face for painted glints and flecks. Local U cross V points out.
fn mark(out: &mut Vec<Vertex>, center: Vec3, u: Vec3, v: Vec3, color: [f32; 3]) {
    let points = [
        center - u - v,
        center + u - v,
        center + u + v,
        center - u + v,
    ];
    out.extend([0, 1, 2, 0, 2, 3].map(|i| Vertex {
        pos: points[i].to_array(),
        tile: u32::MAX,
        color,
    }));
}

// Read the painted inventory pixels on both caps of the rounded shell. The
// chamfer and the equatorial facets keep the silhouette visible edge-on.
// The narrower crown of the egg extends further than its rounded base.
fn round(out: &mut Vec<Vertex>, model: Model, ornate: bool) {
    let bevel = if ornate { 0.38 } else { 0.5 };
    let gem = [
        [-bevel, 1.],
        [bevel, 1.],
        [1., bevel],
        [1., -bevel],
        [bevel, -1.],
        [-bevel, -1.],
        [-1., -bevel],
        [-1., bevel],
    ];
    const EGG: &[[f32; 2]] = &[
        [-0.20, 1.],
        [0.20, 1.],
        [0.68, 0.60],
        [1., 0.01],
        [0.96, -0.50],
        [0.64, -0.86],
        [0.27, -1.],
        [-0.27, -1.],
        [-0.64, -0.86],
        [-0.96, -0.50],
        [-1., 0.01],
        [-0.68, 0.60],
    ];
    // Trim off the outline used by flat inventory icons. At a grazing
    // angle a single outline pixel would become a dark stripe on the shell.
    let (id, size, extent) = match model {
        Model::Egg | Model::BlueEgg | Model::BrownEgg => {
            let size = if ornate {
                [0.082, 0.116, 0.082]
            } else {
                [0.090, 0.112, 0.090]
            };
            (344, size, [3.95, 5.95])
        }
        // The wider Classic corners otherwise touch the pearl’s dark rim.
        Model::Pearl => (368, [0.104; 3], [if ornate { 5.95 } else { 5.30 }; 2]),
        Model::Eye => (381, [0.25, 0.25, 0.126], [5.95; 2]),
        Model::GolemSnowball => (332, [0.096; 3], [4.95; 2]),
        Model::IceBall => (rustcraft_survival::alchemy::ICE_BALL, [0.125; 3], [4.8; 2]),
        _ => (332, [0.092; 3], [4.95; 2]),
    };
    let outline = if id == 344 { EGG } else { &gem };
    let size = Vec3::from(size);
    let meta = match model {
        Model::BlueEgg => 1,
        Model::BrownEgg => 2,
        _ => 0,
    };
    let [u, v] = item_art::sprite_origin(Stack {
        meta,
        ..Stack::one(id)
    })
    .map(|n| n as f32 + 8.);
    // Eyes retain some light in dark portal rooms. Other items pick up the
    // same terrain light as nearby actors when their instance is submitted.
    let light = match (model, ornate) {
        (Model::Eye, true) => 0xfc << 9,
        (Model::Eye, false) => 0xf9 << 9,
        _ => crate::terrain::BRIGHT,
    };
    let depth = Vec3::Z * if ornate { 0.18 } else { 0.34 };
    let radius = if ornate { 0.47 } else { 0.60 };
    for (i, &[x, y]) in outline.iter().enumerate() {
        let [nx, ny] = outline[(i + 1) % outline.len()];
        let a = Vec3::new(x, y, 0.);
        let b = Vec3::new(nx, ny, 0.);
        for side in [-1., 1.] {
            let face = |p: Vec3| Vertex {
                pos: (size * p).to_array(),
                tile: 480 | light,
                color: [u + side * p.x * extent[0], v - p.y * extent[1], 1.],
            };
            let (a, b) = if side < 0. { (a, b) } else { (b, a) };
            let pole = Vec3::Z * side;
            let a0 = face(a * radius + pole);
            let b0 = face(b * radius + pole);
            let a2 = face(a + depth * side);
            let b2 = face(b + depth * side);
            out.extend([face(pole), a0, b0]);
            if ornate {
                let a1 = face(a * 0.875 + pole * 0.61);
                let b1 = face(b * 0.875 + pole * 0.61);
                out.extend([a0, a1, b1, a0, b1, b0]);
                out.extend([a1, a2, b2, a1, b2, b1]);
            } else {
                out.extend([a0, a2, b2, a0, b2, b0]);
            }
        }
        let tone = 0.91 + 0.12 * (y + ny) + 0.035 * (x + nx);
        // Carry the material around the equator. Project this narrow strip
        // along X, tapering the projection to a point at either pole. The
        // eye keeps its jade edge instead of repeating the pupil sideways.
        let band = |p: Vec3| {
            if matches!(model, Model::Eye | Model::GolemSnowball) {
                let edge = match model {
                    Model::Eye => [0.14, 0.48, 0.39],
                    _ => [0.57, 0.81, 0.93],
                };
                Vertex {
                    pos: (size * p).to_array(),
                    tile: u32::MAX,
                    color: edge.map(|c: f32| (c * tone).min(1.)),
                }
            } else {
                Vertex {
                    pos: (size * p).to_array(),
                    tile: 480 | light,
                    color: [u + p.x * p.z * 1.3 * extent[0], v - p.y * extent[1], 1.],
                }
            }
        };
        let [a0, a1, b1, b0] = [a - depth, a + depth, b + depth, b - depth].map(band);
        out.extend([a0, a1, b1, a0, b1, b0]);
    }
    for s in [-1., 1.] {
        // All these patches lie on a flat part of the shell.
        let tint = match model {
            Model::Eye | Model::Pearl => Some([0.43, 0.83, 0.69]),
            Model::GolemSnowball => Some([0.91, 0.98, 1.]),
            _ => None,
        };
        if let Some(tint) = tint {
            for (z, y, r) in [(0.041, 0.16, 0.075), (-0.080, 0.048, 0.038)] {
                if !ornate && z < 0. {
                    continue;
                }
                mark(
                    out,
                    Vec3::new(s * (size.x + 0.0008), y * size.x, -s * z * size.z),
                    Vec3::Y * (r * size.x),
                    Vec3::Z * (s * r * size.z),
                    tint,
                );
            }
        }
        let mut spot = |x: f32, y: f32, w: f32, h: f32, color| {
            mark(
                out,
                Vec3::new(x * s, y, s * (size.z + 0.0008)),
                Vec3::X * (s * w),
                Vec3::Y * h,
                color,
            );
        };
        match model {
            Model::Egg | Model::BlueEgg | Model::BrownEgg if ornate => {
                let speckle = match meta {
                    1 => [0.21, 0.45, 0.57],
                    2 => [0.48, 0.24, 0.15],
                    _ => [0.72, 0.52, 0.36],
                };
                for (x, y, h) in [
                    (0.014, -0.026, 0.005),
                    (-0.006, -0.036, 0.004),
                    (0.022, -0.009, 0.003),
                ] {
                    spot(x, y, h, h, speckle);
                }
            }
            Model::GolemSnowball if ornate => {
                // Packed snow carries a frost rosette and a colder blue edge.
                let frost = [0.34, 0.68, 0.86];
                for sign in [-1., 1.] {
                    spot(0., sign * 0.022, 0.005, 0.013, frost);
                    spot(sign * 0.022, 0., 0.013, 0.005, frost);
                    for side in [-1., 1.] {
                        spot(side * 0.013, sign * 0.013, 0.004, 0.004, [0.48, 0.81, 0.93]);
                    }
                }
                spot(0., 0., 0.009, 0.009, [1.; 3]);
            }
            Model::GolemSnowball => {
                spot(0.020, -0.014, 0.006, 0.006, [0.64, 0.78, 0.86]);
                spot(0.005, -0.023, 0.004, 0.004, [0.64, 0.78, 0.86]);
            }
            _ => {}
        }
    }
}

// The simulation tracks the point of contact. Bury only the end of the
// broadhead so an impact leaves the length of the shaft outside the wall.
const POINT: f32 = 0.04;
const NOCK: f32 = 0.84;

// Store the unscaled shaft in the archer's model grid, close to the
// torso so hidden ammunition cannot move the resting preview bounds.
pub(super) fn archer_nock(out: &mut Vec<Vertex>, ornate: bool) {
    Model::SkeletonArrow.append(out, [0., 32., -NOCK], Mat3::IDENTITY, ornate);
}

pub(crate) fn nocked_arrow(out: &mut Vec<Vertex>, nock: Vec3) {
    // The held bow is measured in texels and faces -X. Keep the same
    // silhouette from the instant it touches the string to its first hit.
    let scale = 16. / (POINT + NOCK);
    let turn = Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2);
    Model::Arrow.append(
        out,
        (nock - Vec3::X * (NOCK * scale)).to_array(),
        turn * scale,
        false,
    );
}

// Validated payloads extend the original arrow, snowball and splash bodies.
// Aliases share a mesh. The bounded cache retains one per delivery and
// registered formula in each look, plus breath and spectral arrows.
fn loaded(stack: Stack, ornate: bool) -> Option<&'static [Vertex]> {
    use rustcraft_survival::alchemy::{BREATH, Delivery, Formula, SPECTRAL};
    static CACHE: OnceLock<Vec<[OnceLock<Vec<Vertex>>; 2]>> = OnceLock::new();
    let seeds = Formula::all().len();
    let formula = Formula::read(stack);
    let index = match stack.id {
        SPECTRAL => 3 * seeds,
        BREATH => 3 * seeds + 1,
        _ => {
            let (f, kind) = formula?;
            let offset = match kind {
                Delivery::Splash => 0,
                Delivery::Lingering => 1,
                Delivery::Tipped => 2,
                Delivery::Drink => return None,
            };
            seeds * offset + usize::from(f.index())
        }
    };
    let cache = CACHE.get_or_init(|| (0..3 * seeds + 2).map(|_| Default::default()).collect());
    Some(cache[index][usize::from(ornate)].get_or_init(|| {
        let mut mesh = Vec::new();
        if stack.id == BREATH {
            dragon(&mut mesh, ornate);
        } else if stack.id == SPECTRAL {
            arrow(&mut mesh, false, ornate, Some(ProjectileInk::Spectral));
            luminous(&mut mesh);
        } else if let Some((f, form)) = formula {
            if form == Delivery::Tipped {
                arrow(&mut mesh, false, ornate, Some(ProjectileInk::Coated(f)));
            } else {
                splash(&mut mesh, ornate, Some((f, form)));
            }
        }
        mesh
    }))
}

#[derive(Clone, Copy)]
enum ProjectileInk {
    Spectral,
    Coated(rustcraft_survival::alchemy::Formula),
}

pub(crate) fn payload(
    vertices: &mut Vec<Vertex>,
    e: &ActorView,
    stack: Stack,
    ornate: bool,
) -> bool {
    let (item, velocity) = match e.body {
        Body::Thrown { item, velocity } => (item, velocity),
        Body::Shot {
            kind: ShotKind::Potion,
            velocity,
        } => {
            use rustcraft_survival::alchemy::{Delivery, Formula};
            if !matches!(Formula::read(stack), Some((_, Delivery::Splash))) {
                return false;
            }
            (373, velocity)
        }
        _ => return false,
    };
    if rustcraft_survival::alchemy::projectile_body(stack) != Some(item) {
        return false;
    }
    if stack.id == rustcraft_survival::alchemy::ICE_BALL {
        Model::IceBall.append(vertices, e.at, orientation(velocity), ornate);
        return true;
    }
    let Some(mesh) = loaded(stack, ornate) else {
        return false;
    };
    let at = Vec3::from(e.at);
    let transform = orientation(velocity);
    vertices.extend(mesh.iter().map(|v| Vertex {
        pos: (at + transform * Vec3::from(v.pos)).into(),
        ..*v
    }));
    true
}

fn dragon(mesh: &mut Vec<Vertex>, ornate: bool) {
    let dark = if ornate {
        [0.30, 0.07, 0.42]
    } else {
        [0.22, 0.08, 0.32]
    };
    let spark = if ornate {
        [1., 0.59, 0.96]
    } else {
        [0.94, 0.39, 0.85]
    };
    for (center, size, color) in [
        ([0.; 3], [0.29; 3], dark),
        ([0.; 3], [0.34, 0.2, 0.2], [0.57, 0.15, 0.66]),
        ([0.; 3], [0.21, 0.35, 0.21], [0.64, 0.17, 0.73]),
        ([0.; 3], [0.17, 0.17, 0.36], [0.76, 0.22, 0.72]),
        ([0.03, 0., -0.37], [0.09, 0.11, 0.03], spark),
        ([-0.12, 0.13, 0.24], [0.095, 0.08, 0.20], spark),
        ([0.15, -0.08, 0.29], [0.08, 0.08, 0.21], [0.87, 0.23, 0.79]),
    ] {
        block(mesh, center, size, color);
    }
    luminous(mesh);
}

fn arrow(out: &mut Vec<Vertex>, skeleton: bool, ornate: bool, ink: Option<ProjectileInk>) {
    let (wood, tip, feather, band) = match (ornate, skeleton) {
        (false, false) => (
            [0.56, 0.36, 0.21],
            [0.62, 0.69, 0.73],
            [0.88, 0.87, 0.78],
            [0.37, 0.24, 0.17],
        ),
        (false, true) => (
            [0.35, 0.28, 0.25],
            [0.66, 0.65, 0.60],
            [0.69, 0.62, 0.51],
            [0.44, 0.35, 0.28],
        ),
        (true, false) => (
            [0.63, 0.40, 0.21],
            [0.63, 0.77, 0.84],
            [0.98, 0.96, 0.84],
            [0.12, 0.55, 0.53],
        ),
        (true, true) => (
            [0.27, 0.24, 0.34],
            [0.82, 0.78, 0.63],
            [0.58, 0.52, 0.70],
            [0.84, 0.35, 0.22],
        ),
    };
    let (wood, tip, feather, band) = match ink {
        None => (wood, tip, feather, band),
        Some(ProjectileInk::Spectral) => (
            [0.94, 0.58, 0.08],
            [1., 0.94, 0.48],
            [1., 0.81, 0.17],
            [1., 0.98, 0.74],
        ),
        Some(ProjectileInk::Coated(f)) => {
            let dye = item_art::solution(f).map(|n| f32::from(n) / 255.);
            let ring = match f.grade() {
                rustcraft_survival::alchemy::Grade::Base
                    if f.kind() == rustcraft_survival::alchemy::Kind::Uncraftable =>
                {
                    [1., 0.97, 0.84]
                }
                rustcraft_survival::alchemy::Grade::Base => dye,
                rustcraft_survival::alchemy::Grade::Strong => [1., 0.76, 0.14],
                rustcraft_survival::alchemy::Grade::Long => [0.18, 0.85, 0.72],
            };
            (wood, dye, feather, ring)
        }
    };
    block(out, [0., 0., 0.45], [0.022, 0.022, NOCK - 0.45], wood);
    for z in [0.106, 0.565, 0.81] {
        block(out, [0., 0., z], [0.028, 0.028, 0.016], band);
    }
    // Beveled steel broadhead and darker socket.
    let [width, height] = match (ornate, skeleton) {
        (false, false) => [0.053, 0.082],
        (false, true) => [0.058, 0.071],
        (true, false) => [0.061, 0.094],
        (true, true) => [0.052, 0.102],
    };
    let rim = [
        Vec3::new(0., height, 0.062),
        Vec3::new(width, 0., 0.062),
        Vec3::new(0., -height, 0.062),
        Vec3::new(-width, 0., 0.062),
    ];
    for i in 0..4 {
        let a = rim[i];
        let b = rim[(i + 1) % 4];
        for (points, tone) in [
            ([a, b, Vec3::NEG_Z * POINT], [1.28, 0.89, 0.72, 1.06][i]),
            ([b, a, Vec3::Z * 0.099], 0.56),
        ] {
            face(out, points, tip.map(|v: f32| (v * tone).min(1.)));
        }
    }
    for sign in [-1., 1.] {
        for (z, half, y, light) in [(0.23, 0.082, 0.008, 1.30), (0.411, 0.055, -0.009, 0.68)] {
            mark(
                out,
                Vec3::new(0.0225 * sign, y, z),
                Vec3::Y * 0.005,
                Vec3::Z * (half * sign),
                wood.map(|c| c * light),
            );
        }
    }
    // Four swept, stepped vanes read as a pale diagonal cross from
    // directly behind. The narrower lower step exposes the binding.
    let first = out.len();
    let fringe = feather.map(|c| c * if skeleton { 0.69 } else { 0.83 });
    let crest = if ornate { 0.103 } else { 0.094 };
    for sign in [-1., 1.] {
        for (z, lift, length, depth, color) in [
            (0.676, 0.046, 0.093, 0.014, feather),
            (0.73, crest, 0.062, 0.012, fringe),
        ] {
            block(out, [0., lift * sign, z], [depth, 0.029, length], color);
            block(out, [lift * sign, 0., z], [0.029, depth, length], color);
        }
    }
    let cant = Mat3::from_rotation_z(std::f32::consts::FRAC_PI_4);
    for vertex in &mut out[first..] {
        vertex.pos = (cant * Vec3::from(vertex.pos)).to_array();
    }
}

fn face(out: &mut Vec<Vertex>, points: [Vec3; 3], color: [f32; 3]) {
    out.extend(points.map(|p| Vertex {
        pos: p.to_array(),
        tile: u32::MAX,
        color,
    }));
}

fn splash(
    out: &mut Vec<Vertex>,
    ornate: bool,
    recipe: Option<(
        rustcraft_survival::alchemy::Formula,
        rustcraft_survival::alchemy::Delivery,
    )>,
) {
    // Original projectiles have no associated dose. Preserve the violet
    // glass in old worlds and ungraded Studio shots.
    use rustcraft_survival::alchemy::{Delivery, Grade};
    let glass = if ornate {
        [0.62, 0.84, 0.93]
    } else {
        [0.65, 0.78, 0.81]
    };
    let shine = [0.95, 1., 1.];
    let outline: &[[f32; 2]] = if ornate {
        &[
            [-0.58, -1.],
            [-1., -0.58],
            [-1., 0.58],
            [-0.58, 1.],
            [0.58, 1.],
            [1., 0.58],
            [1., -0.58],
            [0.58, -1.],
        ]
    } else {
        &[
            [-0.42, -1.],
            [-1., -0.42],
            [-1., 0.42],
            [-0.42, 1.],
            [0.42, 1.],
            [1., 0.42],
            [1., -0.42],
            [0.42, -1.],
        ]
    };
    // Each row starts a band of glass, fluid or cork, bottom to top.
    let uncraftable =
        recipe.is_some_and(|(f, _)| f.kind() == rustcraft_survival::alchemy::Kind::Uncraftable);
    let [base, dose, rim] = if let Some((f, _)) = recipe {
        let dye = item_art::solution(f).map(|n| f32::from(n) / 255.);
        [dye.map(|v| v * 0.62), dye, dye.map(|v| v * 0.68 + 0.32)]
    } else if ornate {
        [[0.37, 0.20, 0.61], [0.62, 0.30, 0.81], [0.84, 0.53, 0.95]]
    } else {
        [[0.34, 0.26, 0.49], [0.51, 0.37, 0.65], [0.68, 0.53, 0.78]]
    };
    // A pale seal distinguishes a command-only bottle in flight. Its
    // liquid keeps the same blue as a bottle of ordinary water.
    let rim = if uncraftable { [1., 0.97, 0.84] } else { rim };
    let bands: &[(f32, f32, [f32; 3])] = if ornate {
        &[
            (-0.102, 0.049, [0.32, 0.45, 0.70]),
            (-0.089, 0.069, base),
            (-0.067, 0.082, dose),
            (-0.013, 0.082, rim),
            (-0.003, 0.080, glass),
            (0.035, 0.040, [0.41, 0.66, 0.79]),
            (0.055, 0.031, [0.34, 0.55, 0.66]),
            (0.062, 0.043, glass),
            (0.077, 0.043, glass),
        ]
    } else {
        &[
            (-0.115, 0.045, base),
            (-0.093, 0.074, dose),
            (-0.024, 0.074, rim),
            (-0.011, 0.074, glass),
            (0.020, 0.055, shine),
            (0.029, 0.030, [0.41, 0.61, 0.69]),
            (0.060, 0.030, glass),
            (0.060, 0.040, glass),
            (0.077, 0.040, glass),
        ]
    };
    for (i, &[x, z]) in outline.iter().enumerate() {
        let [nx, nz] = outline[(i + 1) % outline.len()];
        let point = |x: f32, z: f32, y: f32, r: f32| Vec3::new(x * r, y, z * r);
        let mut prior = None;
        for &(y, r, pigment) in bands {
            let a = point(x, z, y, r);
            let b = point(nx, nz, y, r);
            if let Some((c, d, color)) = prior {
                face(out, [c, d, b], color);
                face(out, [c, b, a], color);
            } else {
                face(out, [b, a, Vec3::Y * y], [0.25, 0.38, 0.56]);
            }
            let tone = [0.94, 0.77, 0.83, 0.68, 0.97, 0.89, 1.10, 0.83][i];
            prior = Some((a, b, pigment.map(|n: f32| (n * tone).min(1.))));
        }
        let (a, b, _) = prior.unwrap();
        face(out, [a, b, Vec3::Y * a.y], shine);
    }
    // Long highlights break into a pair of sparkles at the bottom of the glass.
    for sign in [-1., 1.] {
        for (x, y, r, h) in [
            (0.029, -0.031, 0.006, 0.016),
            (-0.025, -0.052, 0.005, 0.005),
        ] {
            if !ornate && x < 0. {
                continue;
            }
            let radius = if ornate { 0.083 } else { 0.075 };
            let x = if ornate { x } else { 0.022 };
            let front = Vec3::new(x * sign, y, radius * sign);
            let u = Vec3::X * (r * sign);
            let v = Vec3::Y * h;
            mark(out, front, u, v, shine);
            mark(
                out,
                Vec3::new(front.z, y, -front.x),
                -Vec3::Z * (r * sign),
                v,
                shine,
            );
        }
    }
    block(
        out,
        [0., 0.086, 0.],
        [0.026, 0.017, 0.026],
        [0.66, 0.30, 0.14],
    );
    let top = match recipe.map(|(f, _)| f.grade()) {
        Some(Grade::Base) if uncraftable => [1., 0.97, 0.84],
        Some(Grade::Strong) => [1., 0.82, 0.17],
        Some(Grade::Long) => [0.32, 0.92, 0.79],
        _ => [0.96, 0.66, 0.32],
    };
    block(out, [0., 0.103, 0.], [0.028, 0.006, 0.028], top);
    let cloud = recipe.is_some_and(|(_, form)| form == Delivery::Lingering);
    if cloud {
        block(out, [0., 0.06, 0.], [0.042, 0.009, 0.042], rim);
        for v in out.iter_mut() {
            v.pos = (Vec3::from(v.pos) * Vec3::new(1.27, 0.87, 1.27)).into();
        }
    }
    let tilt = Quat::from_rotation_z(if cloud {
        0.
    } else if ornate {
        0.53
    } else {
        0.26
    });
    for v in out {
        v.pos = (tilt * Vec3::from(v.pos)).to_array();
    }
}

// Two spiralling trails wrap around a bright core. Author the swirl
// once, then roll the complete mesh about its flight direction.
fn wind(out: &mut Vec<Vertex>, ornate: bool) {
    block(out, [0.; 3], [0.058; 3], [0.90, 0.98, 1.]);
    luminous(out);
    for side in [-1., 1.] {
        for i in 0..if ornate { 7 } else { 5 } {
            let t = i as f32 / 6.;
            let r = 0.092 + 0.025 * t;
            let h = 0.034 - 0.018 * t;
            let rot = Mat3::from_rotation_z(2.63 * t);
            let start = out.len();
            let color = if ornate && i % 3 == 0 {
                [0.48, 0.64, 0.93]
            } else {
                [0.72, 0.91, 1.]
            };
            block(
                out,
                [side * r, 0., 0.24 * t - 0.09],
                [h, h * 1.39, h],
                color,
            );
            for v in &mut out[start..] {
                v.pos = (rot * Vec3::from(v.pos)).into();
            }
        }
    }
}

fn fireball(out: &mut Vec<Vertex>, blaze: bool, ornate: bool) {
    // An uneven crust breaks up around a bright ember. The ghast sends a
    // broad, coal-dark cinder. The blaze sends a smaller, longer gold flare.
    let (hot, gold, fire, rust, ash) = if blaze {
        (
            [1., 1., 0.91],
            [1., 0.95, 0.49],
            [1., 0.72, 0.08],
            [1., 0.42, 0.04],
            [0.89, 0.20, 0.05],
        )
    } else {
        (
            [1., 0.94, 0.56],
            [1., 0.69, 0.11],
            [1., 0.31, 0.045],
            [0.63, 0.16, 0.09],
            [0.27, 0.12, 0.15],
        )
    };
    let start = out.len();
    let radius = if blaze { 0.082 } else { 0.124 };
    let outline = if ornate {
        [
            [-0.37, 0.98],
            [0.54, 0.92],
            [1., 0.32],
            [0.85, -0.53],
            [0.32, -0.89],
            [-0.54, -1.],
            [-1., -0.31],
            [-0.94, 0.54],
        ]
    } else {
        [
            [-0.56, 1.],
            [0.56, 1.],
            [1., 0.56],
            [1., -0.56],
            [0.56, -1.],
            [-0.56, -1.],
            [-1., -0.56],
            [-1., 0.56],
        ]
    };
    let path = |i: usize| {
        let [x, y] = outline[i];
        let spoke = Vec3::new(x, y, 0.) * radius;
        if !ornate {
            return [
                spoke * 0.42 - Vec3::Z * radius,
                spoke * 0.72 - Vec3::Z * (radius * 0.84),
                spoke - Vec3::Z * (radius * 0.43),
                spoke + Vec3::Z * (radius * 0.47),
                spoke * 0.45 + Vec3::Z * (radius * 1.06),
            ];
        }
        let pulse = [1., 0.62, 0.91, 0.78, 0.6, 1., 0.78, 0.87][i];
        [
            spoke * 0.37 + Vec3::NEG_Z * (radius * 0.92),
            spoke * pulse + Vec3::NEG_Z * (radius * 0.64),
            spoke,
            spoke * 0.76 + Vec3::Z * (radius * pulse),
            spoke * 0.36 + Vec3::Z * (0.19 * pulse),
        ]
    };
    for i in 0..8 {
        let a = path(i);
        let b = path((i + 1) % 8);
        let lit = if ornate {
            [hot, gold, hot, hot, gold, hot, gold, hot][i]
        } else {
            hot
        };
        let crust = [rust, ash, fire, rust, ash, fire, ash, rust][i];
        let first = out.len();
        face(out, [Vec3::NEG_Z * radius, a[0], b[0]], lit);
        let bands = if ornate {
            [
                (gold, if i % 2 == 0 { gold } else { fire }),
                (fire, crust),
                (crust, if i % 3 == 0 { fire } else { rust }),
                (gold, fire),
            ]
        } else {
            // Use one shade across both triangles of each broad facet.
            let ember = Vec3::from(fire).lerp(Vec3::from(rust), 0.4).to_array();
            let wall = [fire, ember, fire, rust, ember, fire, ember, fire][i];
            let rear = [ember, fire, ember, rust, fire, ember, fire, ember][i];
            [(gold, gold), (fire, fire), (wall, wall), (rear, rear)]
        };
        for (n, (light, shade)) in bands.into_iter().enumerate() {
            face(out, [a[n], a[n + 1], b[n + 1]], shade);
            face(out, [a[n], b[n + 1], b[n]], light);
            if n == 1 {
                luminous(&mut out[first..]);
            }
        }
        face(
            out,
            [b[4], a[4], Vec3::Z * if ornate { 0.252 } else { 0.19 }],
            rust,
        );
    }
    if !ornate {
        // A broad root tucked under the shell narrows to an offset, square
        // tip. Stagger the tips around the central flame and shed one ember.
        let wisp = |out: &mut Vec<Vertex>, root: [f32; 2], tip: [f32; 2], end: f32, color| {
            let first = out.len();
            block(out, [0.; 3], [1.; 3], color);
            for v in &mut out[first..] {
                let [x, y, z] = v.pos;
                let ([cx, cy], half, depth) = if z < 0. {
                    (root, 0.25, radius * 0.43)
                } else {
                    (tip, 0.06, end)
                };
                v.pos = [(cx + x * half) * radius, (cy + y * half) * radius, depth];
            }
        };
        wisp(out, [-0.39, 0.65], [-0.65, 0.56], 0.123, fire);
        wisp(out, [-0.32, -0.66], [-0.51, -0.39], 0.149, fire);
        let bright = out.len();
        wisp(out, [0.64, 0.25], [0.39, 0.43], 0.172, gold);
        block(
            out,
            [-0.70 * radius, 0.46 * radius, 0.166],
            [0.10 * radius; 3],
            fire,
        );
        luminous(&mut out[bright..]);

        // Keep the wisps and the core in proportion. Bake the larger Classic
        // cinder into the cache once, before applying any flight transforms.
        let core_radius = if blaze { 0.095 } else { 0.24 };
        let scale = core_radius / radius;
        for vertex in &mut out[start..] {
            vertex.pos = vertex.pos.map(|x| x * scale);
        }
        return;
    }
    // Storybook leaves a bright spark behind each lick of flame.
    for (i, z, half, color) in [
        (0, 0.092, 0.066, fire),
        (2, 0.062, 0.055, gold),
        (5, 0.108, 0.079, fire),
        (7, 0.057, 0.043, rust),
    ] {
        let [x, y] = outline[i];
        let center = Vec3::new(x * radius * 0.84, y * radius * 0.84, z);
        let start = out.len();
        block(out, center.to_array(), [0.019, 0.019, half], color);
        let spark = center + Vec3::new(x * 0.012, y * 0.012, half + 0.037);
        block(
            out,
            spark.to_array(),
            [0.011; 3],
            if i == 2 { fire } else { gold },
        );
        luminous(&mut out[start..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::life::Life;

    #[test]
    fn shulker_bullet_prongs_meet_without_overlapping_coplanar_sides() {
        for ornate in [false, true] {
            let mesh = Model::ShulkerBullet.mesh(ornate);
            let (parts, remainder) = mesh.as_chunks::<36>();
            let stride = if ornate { 3 } else { 2 };
            assert!(remainder.is_empty());
            assert_eq!(parts.len(), 1 + 6 * stride);
            // Skip the central seed. Measure each prong along its own axis,
            // folding negative directions back onto the positive half.
            for (i, prong) in parts[1..].chunks_exact(stride).enumerate() {
                let distance = |v: &Vertex| v.pos[i / 2].abs();
                let join = prong[1].iter().map(distance).fold(f32::INFINITY, f32::min);
                for part in prong.iter().step_by(2) {
                    let end = part.iter().map(distance).fold(0., f32::max);
                    assert_eq!(end, join, "ornate={ornate} prong={i}");
                }
            }
        }
    }

    #[test]
    fn shulker_bullet_spins_about_its_center_and_leaves_a_trail_only_in_flight() {
        for ornate in [false, true] {
            let at = [1.5, 4.5, -3.5];
            for direction in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
                let frame = |tick, prior| {
                    let mut vertices = Vec::new();
                    guided(&mut vertices, at, direction.into(), ornate, tick, 80, prior);
                    assert!(
                        vertices
                            .iter()
                            .all(|v| v.tile == 510 | crate::terrain::BRIGHT)
                    );
                    vertices
                        .into_iter()
                        .map(|v| Vec3::from(v.pos) - Vec3::from(at))
                        .collect::<Vec<_>>()
                };
                let still = frame(0, at);
                let spin = frame(1, at);
                assert_eq!(still, frame(80, at));
                assert_ne!(still, spin);
                let mut bounds = Vec3::ZERO;
                for (&a, &b) in still.iter().zip(&spin) {
                    bounds = bounds.max(a.abs());
                    assert!((a.length() - b.length()).abs() < 1e-6);
                }
                assert!(bounds.abs_diff_eq(Vec3::splat(0.15625), 1e-6));
                let moving = frame(0, (Vec3::from(at) - direction * 0.25).into());
                assert_eq!(&moving[..still.len()], &still);
                assert_eq!(moving.len(), still.len() + 3 * 36);
                assert!(
                    moving[still.len()..]
                        .iter()
                        .all(|p| p.dot(direction) < -0.15625)
                );
            }
        }
    }

    #[test]
    fn ice_ball_has_its_own_painted_facets_on_the_legacy_snowball_body() {
        let mut life = Life::default();
        let ice = Stack::one(rustcraft_survival::alchemy::ICE_BALL);
        life.throw_item([0.; 3], [0., 0., -1.], ice.id, Some(17));
        let body = &life.visible([0.; 3])[0];
        for ornate in [false, true] {
            let mut plain = Vec::new();
            let mut loaded = Vec::new();
            draw(&mut plain, body, ornate);
            assert!(!payload(
                &mut loaded,
                body,
                Stack { count: 2, ..ice },
                ornate
            ));
            assert!(loaded.is_empty());
            assert!(payload(&mut loaded, body, ice, ornate));
            let [u, v] = item_art::sprite_origin(ice).map(|n| n as f32);
            let painted = |p: &Vertex| {
                (u..u + 16.).contains(&p.color[0]) && (v..v + 16.).contains(&p.color[1])
            };
            assert!(!loaded.is_empty() && loaded.iter().all(painted));
            assert!(!plain.is_empty() && !plain.iter().any(painted));
            assert!(loaded.iter().all(|p| Vec3::from(p.pos).length() <= 0.2));
        }
    }

    #[test]
    fn live_payloads_preserve_flight_axis_and_cover_both_appearances() {
        use rustcraft_survival::alchemy::{BREATH, Delivery, Formula, SPECTRAL};
        let mut l = crate::avatars::Cast::default();
        let at = [0., 64., 0.];
        let velocity = [1.5, -1., 0.];
        l.entity(
            at,
            Body::Thrown {
                item: 262,
                velocity,
            },
            1,
        );
        l.entity(
            at,
            Body::Thrown {
                item: 373,
                velocity,
            },
            1,
        );
        let axis = Vec3::from(velocity).normalize();
        for ornate in [false, true] {
            let mut styles = std::collections::HashSet::new();
            let stacks = Formula::all()
                .flat_map(|f| {
                    [Delivery::Splash, Delivery::Lingering, Delivery::Tipped]
                        .map(|form| f.stack(form))
                })
                .chain([Stack::one(SPECTRAL), Stack::one(BREATH)]);
            for stack in stacks {
                let arrow = matches!(stack.id, 581 | 582);
                let mut mesh = Vec::new();
                assert!(!payload(
                    &mut mesh,
                    &l.entities[usize::from(arrow)],
                    stack,
                    ornate
                ));
                assert!(mesh.is_empty());
                assert!(payload(
                    &mut mesh,
                    &l.entities[usize::from(!arrow)],
                    stack,
                    ornate
                ));
                assert!(!mesh.is_empty() && mesh.len().is_multiple_of(3));
                assert!(
                    mesh.iter()
                        .all(|v| Vec3::from(v.pos).distance_squared(Vec3::from(at)) < 1.1)
                );
                if arrow {
                    let front = mesh
                        .iter()
                        .map(|v| Vec3::from(v.pos) - Vec3::from(at))
                        .map(|d| axis.dot(d))
                        .fold(0., f32::max);
                    assert!((front - POINT).abs() < 0.001);
                }
                if matches!(stack.id, SPECTRAL | BREATH) {
                    assert!(mesh.iter().all(|v| v.tile & 511 == 510));
                }
                let pixels = mesh
                    .iter()
                    .map(|v| v.color.map(|c| (255. * c) as u8))
                    .collect::<Vec<_>>();
                assert!(styles.insert(pixels), "duplicate flight {stack:?}");
            }
            assert_eq!(styles.len(), 149);
        }
    }

    #[test]
    fn chicken_egg_projectiles_sample_their_own_shell_in_both_styles() {
        let mut life = Life::default();
        life.throw_item([0.; 3], [0., 0., -1.], 344, None);
        let shot = &mut life.visible([0.; 3])[0];
        for meta in 0..=2 {
            shot.form = rustcraft_survival::life::Form::Egg { color: meta };
            let [u, v] = item_art::sprite_origin(Stack {
                meta: meta.into(),
                ..Stack::one(344)
            });
            for ornate in [false, true] {
                let mut mesh = Vec::new();
                draw(&mut mesh, shot, ornate);
                let mut shell = mesh.iter().filter(|p| p.tile & 511 == 480).peekable();
                assert!(shell.peek().is_some());
                for p in shell {
                    assert!((u..u + 16).contains(&(p.color[0] as u32)));
                    assert!((v..v + 16).contains(&(p.color[1] as u32)));
                }
            }
        }
    }

    #[test]
    fn airborne_models_are_distinct_and_round_faces_stay_on_opaque_item_texels() {
        let atlas = item_art::sprite_sheet();
        let mut shapes = std::collections::HashSet::new();
        for model in [
            Model::Arrow,
            Model::SkeletonArrow,
            Model::Snowball,
            Model::GolemSnowball,
            Model::Spit,
            Model::IceBall,
            Model::Egg,
            Model::BlueEgg,
            Model::BrownEgg,
            Model::Pearl,
            Model::Splash,
            Model::Ghast,
            Model::Blaze,
            Model::WindCharge,
            Model::Eye,
        ] {
            for ornate in [false, true] {
                let mesh = model.mesh(ornate);
                assert!(shapes.insert(bytemuck::cast_slice::<Vertex, u8>(mesh)));
                // Keep even the busiest projectile within the cost of 16 cuboids.
                assert!(mesh.len().is_multiple_of(6) && mesh.len() <= 16 * 36);
                for face in mesh.as_chunks::<3>().0 {
                    let [a, b, c] = face.map(|v| Vec3::from(v.pos));
                    let normal = (b - a).cross(c - a);
                    assert!(normal.length_squared() > 0.);
                    if face[0].tile & 511 != 480 {
                        continue;
                    }
                    assert_eq!(crate::terrain::tile_index(face[0].tile), 480);
                    assert!(normal.dot(a) > 0., "cap wound inwards");
                    let [u, v, w] = face.map(|p| Vec3::from(p.color));
                    for i in 0..=12 {
                        for j in 0..=12 - i {
                            let uv = u + ((v - u) * i as f32 + (w - u) * j as f32) / 12.;
                            let pixel = atlas[(uv.x as u32, uv.y as u32)].0;
                            assert_eq!(pixel[3], 255, "{uv}");
                            assert_ne!(pixel, [36, 29, 39, 255], "inventory edge at {uv}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn classic_projectiles_keep_their_relative_sizes_in_world_space() {
        fn width(v: &[Vertex]) -> f32 {
            let (lo, hi) = v
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p.pos[0]), hi.max(p.pos[0]))
                });
            hi - lo
        }
        let mut iris = Vec::new();
        eye(&mut iris, [0.; 3], false, false);
        assert!((0.24..0.27).contains(&width(&iris)));
        for ornate in [false, true] {
            iris.clear();
            eye(&mut iris, [0.; 3], true, ornate);
            assert!((0.49..0.51).contains(&width(&iris)));
        }

        let flare = width(Model::Blaze.mesh(false));
        let cinder = width(Model::Ghast.mesh(false));
        assert!((0.18..0.22).contains(&flare));
        assert!((0.46..0.52).contains(&cinder) && cinder > 2. * flare);
    }

    #[test]
    fn both_arrow_forms_pitch_and_turn_with_their_motion() {
        let at = Vec3::new(8.5, 71., -3.5);
        for dir in [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
            Vec3::new(-1., -2., 3.),
            Vec3::ZERO,
        ] {
            let velocity = dir.to_array();
            for body in [
                Body::Missile {
                    arrow: true,
                    velocity,
                },
                Body::Thrown {
                    item: 262,
                    velocity,
                },
            ] {
                let mut life = crate::avatars::Cast::default();
                life.entity(at.to_array(), body, 1);
                for ornate in [false, true] {
                    let mut vertices = Vec::new();
                    draw(&mut vertices, &life.entities[0], ornate);
                    let forward = dir.try_normalize().unwrap_or(Vec3::NEG_Z);
                    let nose = vertices
                        .iter()
                        .map(|v| Vec3::from(v.pos) - at)
                        .max_by(|a, b| a.dot(forward).total_cmp(&b.dot(forward)))
                        .unwrap();
                    assert!(nose.abs_diff_eq(forward * POINT, 0.0001));
                    let tail = vertices
                        .iter()
                        .map(|v| (at - Vec3::from(v.pos)).dot(forward))
                        .fold(0., f32::max);
                    assert!((tail - NOCK).abs() < 0.0001);
                }
            }
        }
    }

    #[test]
    fn the_nock_tracks_the_draw_and_the_rear_cross_spans_four_quadrants() {
        for x in [3.2, 6.95, 10.7] {
            let mut out = Vec::new();
            nocked_arrow(&mut out, Vec3::X * x);
            let rear = out
                .iter()
                .map(|v| v.pos[0])
                .fold(f32::NEG_INFINITY, f32::max);
            assert!((rear - x).abs() < 0.0001);
            assert!(
                out.iter()
                    .any(|v| Vec3::from(v.pos).abs_diff_eq(Vec3::X * (x - 16.), 0.0001))
            );
        }
        for model in [Model::Arrow, Model::SkeletonArrow] {
            for ornate in [false, true] {
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        assert!(model.mesh(ornate).iter().any(|v| v.pos[2] > 0.6
                            && v.pos[0] * x > 0.075
                            && v.pos[1] * y > 0.075));
                    }
                }
            }
        }
    }
}

#[test]
fn trident_tip_tracks_swept_contact_and_matches_the_gripped_mesh() {
    let target = Vec3::new(-5., 93., 10.);
    for ornate in [false, true] {
        let mut held = vec![];
        in_hand(&mut held, true, ornate);
        for dir in [
            Vec3::X,
            Vec3::NEG_Z,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::new(-1., 2., -3.).normalize(),
        ] {
            let mut life = crate::avatars::Cast::default();
            life.entity(
                target.into(),
                Body::Shot {
                    kind: ShotKind::Trident,
                    velocity: dir.into(),
                },
                1,
            );
            let mut mesh = vec![];
            draw(&mut mesh, &life.entities[0], ornate);
            assert_eq!(held.len(), mesh.len());
            let mut nearest = f32::INFINITY;
            let mut farthest = 0_f32;
            for (a, b) in mesh.iter().zip(&held) {
                let local = Vec3::from(a.pos) - target;
                assert_eq!(a.color, b.color);
                let expected = orientation(dir.into()) * (Vec3::from(b.pos) / 32. + Vec3::Z);
                assert!(expected.abs_diff_eq(local, 1e-5));
                nearest = nearest.min(-local.dot(dir));
                farthest = farthest.max(-local.dot(dir));
            }
            assert!(nearest.abs() < 1e-5 && farthest > 1.4);
        }
    }
}

#[test]
fn ranged_charges_rotate_and_potion_payloads_stay_typed() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};

    let mut life = crate::avatars::Cast::default();
    for kind in [
        ShotKind::Potion,
        ShotKind::WindCharge,
        ShotKind::SmallFireball,
        ShotKind::Fireball,
        ShotKind::Skull,
        ShotKind::BlueSkull,
        ShotKind::DragonFireball,
        ShotKind::Fangs,
    ] {
        life.entity(
            [0.; 3],
            Body::Shot {
                kind,
                velocity: [0., 0., -0.7],
            },
            1,
        );
    }
    let formula = Formula::find(Kind::Poison, Grade::Base).unwrap();
    for ornate in [false, true] {
        for (i, e) in life.entities.iter().enumerate() {
            for delivery in [
                Delivery::Splash,
                Delivery::Lingering,
                Delivery::Tipped,
                Delivery::Drink,
            ] {
                let mut mesh = vec![];
                let accepted = payload(&mut mesh, e, formula.stack(delivery), ornate);
                assert_eq!(accepted, i == 0 && delivery == Delivery::Splash);
                assert_eq!(mesh.is_empty(), !accepted);
            }
            let mut mesh = vec![];
            draw(&mut mesh, e, ornate);
            assert!(!mesh.is_empty());
            assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
            #[cfg(feature = "item-studio")]
            if i == 1 {
                let mut e = e.clone();
                let mut next = vec![];
                e.stage_bow_step();
                e.at = [0.; 3];
                draw(&mut next, &e, ornate);
                let rot = Mat3::from_rotation_z(std::f32::consts::TAU * 3. / 20.);
                assert_eq!(mesh.len(), next.len());
                assert!(
                    mesh.iter()
                        .zip(next)
                        .all(|(a, b)| (rot * Vec3::from(a.pos)).abs_diff_eq(b.pos.into(), 1e-5))
                );
            }
        }
    }
}
