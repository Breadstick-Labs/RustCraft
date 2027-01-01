//! Moving items in local space, with -Z pointing along the flight path.
//! Geometry is built at most once per appearance. Only the rigid transform
//! changes as a shot climbs, falls or reverses direction.
use super::{Vertex, cuboid};
use crate::item_art::{self, panels::Flight};
use glam::{Mat3, Quat, Vec3};
use rustcraft_survival::{
    Stack,
    life::{ActorView, Body, Point, ShotKind},
};
use std::sync::OnceLock;

mod fireworks;
mod magic;
pub(crate) use fireworks::rocket;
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
    Experience,
    Rocket,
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

pub(super) fn draw(vertices: &mut Vec<Vertex>, e: &ActorView) {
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
                ShotKind::Fangs => return magic::bite(vertices, e),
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
        Body::Thrown {
            item: rustcraft_survival::fireworks::ROCKET,
            velocity,
        } => {
            return fireworks::draw(vertices, e, velocity);
        }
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
                841 => Model::Experience,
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
    model.append(vertices, e.at, basis);
}

// Keep the leading drop inside the quarter-block contact box. Tiny
// flecks peel away behind it, along local +Z, even on a steep arc.
fn spit(out: &mut Vec<Vertex>) {
    let foam = [0.94, 0.98, 0.93];
    let shadow = [0.65, 0.83, 0.79];
    painted(out, [0.; 3], [0.074, 0.07, 0.084], [Flight::Foam; 3]);
    block(out, [0., -0.063, 0.032], [0.056, 0.033, 0.064], shadow);
    block(out, [0.053, 0.046, -0.069], [0.045, 0.04, 0.037], [1.; 3]);
    block(out, [-0.065, 0.024, 0.087], [0.041, 0.039, 0.055], foam);
    for (pos, extent) in [
        ([0.066, -0.037, 0.16], 0.031),
        ([-0.024, 0.072, 0.24], 0.024),
    ] {
        block(out, pos, [extent; 3], foam);
    }
}

// The middle point is at the swept contact, with the grip one block
// behind. The thrown and held fork share all their geometry and color.
fn trident(out: &mut Vec<Vertex>) {
    let patina = [0.065, 0.36, 0.39];
    let bronze = [0.17, 0.66, 0.62];
    let edge = [0.56, 0.95, 0.82];
    let brass = [0.95, 0.67, 0.27];
    // A dark grip between beaten collars. The head and the pommel
    // share the same green metal, including the band on the back.
    block(out, [0., 0., 0.881], [0.026, 0.026, 0.557], bronze);
    block(
        out,
        [0., 0., 1.],
        [0.032, 0.032, 0.14],
        [0.095, 0.215, 0.26],
    );
    for z in [0.39, 0.86, 1.14, 1.4] {
        block(out, [0., 0., z], [0.037, 0.037, 0.017], brass);
    }
    block(out, [0., 0., 1.44], [0.038, 0.038, 0.02], patina);
    block(out, [0., 0., 0.321], [0.17, 0.038, 0.032], patina);
    block(out, [0., 0., 0.293], [0.166, 0.043, 0.016], bronze);
    block(out, [0., 0., 0.323], [0.052, 0.053, 0.044], bronze);
    block(out, [0., 0., 0.325], [0.027, 0.059, 0.023], edge);
    for x in [-0.14, 0., 0.14] {
        let tip = if x == 0. { 0. } else { 0.048 };
        block(out, [x, 0., 0.194], [0.027, 0.026, 0.102], bronze);
        block(out, [x, 0., 0.192], [0.012, 0.03, 0.08], patina);
        let shoulder = tip + 0.061;
        block(
            out,
            [x, 0., (shoulder + 0.124) / 2.],
            [0.035, 0.031, (0.124 - shoulder) / 2.],
            bronze,
        );
        block(out, [x, 0., tip + 0.031], [0.024, 0.024, 0.031], edge);
    }
}

/// Oak shaft, wrapped grip and a ridged point. Model units are texels
/// relative to the palm, with the blade facing down the local -Z axis.
pub(crate) fn spear(out: &mut Vec<Vertex>, id: u16) {
    let [shadow, face, edge] =
        crate::item_art::spear_head(id).map(|rgb| rgb.map(|v| f32::from(v) / 255.));
    let ferrule = [0.9, 0.62, 0.28];
    block(out, [0., 0., -5.], [0.74, 0.74, 24.], [0.58, 0.31, 0.14]);
    block(out, [0., 0., 0.], [0.87, 0.87, 5.], [0.26, 0.12, 0.105]);
    for z in [-27., -5., 5., 18.] {
        block(out, [0., 0., z], [0.98, 0.98, 0.5], ferrule);
    }
    // Bind the socket into the shaft. A broad leaf tapers to a
    // bright tip with a raised central ridge on both faces.
    block(out, [0., 0., -28.3], [0.94, 0.94, 0.8], shadow);
    block(out, [0., 0., -29.45], [1.45, 0.53, 0.5], face);
    for (z, width, half) in [
        (-31., 2.22, 1.06),
        (-33., 1.7, 0.94),
        (-34.72, 1.1, 0.78),
        (-36.16, 0.55, 0.66),
    ] {
        block(out, [0., 0., z], [width, 0.48, half], face);
        block(out, [0., 0., z], [width * 0.33, 0.68, half - 0.01], edge);
        for sign in [-1., 1.] {
            block(out, [sign * width, 0., z], [0.18, 0.29, half - 0.02], edge);
        }
    }
    block(out, [0., 0., -37.16], [0.34, 0.35, 0.34], edge);
}

pub(crate) fn in_hand(out: &mut Vec<Vertex>, fork: bool) {
    let start = out.len();
    if fork {
        trident(out);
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
fn bullet(out: &mut Vec<Vertex>) {
    // End the stem and gold tip exactly at the inner edge of the ivory bar.
    // All three have the same thickness, so extending into it makes their
    // side faces fight for depth as the bullet rotates.
    const JOINT: f32 = 0.11625;
    let ivory = [1., 0.96, 0.83];
    let start = out.len();
    block(out, [0.; 3], [0.068; 3], [0.66, 0.22, 0.83]);
    for v in &mut out[start..] {
        let [x, y, z] = v.pos;
        let edge = (0.43 + 2. * y - x + 2. * z).clamp(0., 1.);
        v.color = Vec3::new(0.35, 0.08, 0.48)
            .lerp(Vec3::new(1., 0.61, 1.), edge)
            .into();
    }
    for axis in 0..3 {
        for sign in [-1., 1.] {
            let mut hook = |d: f32, shift: f32, span, color| {
                let mut at = [0.; 3];
                let mut half = [0.022; 3];
                at[axis] = sign * d;
                at[(axis + 1) % 3] = sign * shift;
                half[axis] = (d - JOINT).abs();
                half[(axis + 1) % 3] = span;
                let joint = out.len();
                block(out, at, half, color);
                // Pinch the trailing corner where the hook turns away.
                for v in &mut out[joint..] {
                    if span > 0.05 && v.pos[(axis + 1) % 3] * sign > 0.08 {
                        v.pos[(axis + 2) % 3] *= 0.55;
                        v.color = [1., 1., 0.99];
                    }
                }
            };
            hook(0.089125, 0., 0.022, [0.83, 0.58, 1.]);
            hook(0.13625, 0.027, 0.075, ivory);
        }
    }
    luminous(&mut out[start..]);
}

pub(crate) fn guided(
    out: &mut Vec<Vertex>,
    at: Point,
    velocity: Point,

    tick: u64,
    id: u64,
    prior: Point,
) {
    let phase = ((tick % 80 + id % 80) % 80) as f32 * std::f32::consts::TAU / 80.;
    let spin = Mat3::from_rotation_z(phase * 7.) * Mat3::from_rotation_y(phase * 3.);
    Model::ShulkerBullet.append(out, at, orientation(velocity) * spin);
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

const EYE_HALF_DEPTH: f32 = 0.126;

// An inserted eye shows the same iris on the upward face of its socket.
pub(crate) fn eye(vertices: &mut Vec<Vertex>, at: Point, inserted: bool) {
    let transform = if inserted {
        // Fit the model between the rim and the top
        // of the cell while leaving a thrown eye unchanged.
        let half = (16. - f32::from(rustcraft_voxel::shape::END_FRAME_HEIGHT)) / 32.;
        Mat3::from_quat(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
            * Mat3::from_diagonal(Vec3::new(1., 1., half / EYE_HALF_DEPTH))
    } else {
        // In flight the Classic eye is the size of other thrown items.
        // It fills a half-block socket once placed.
        Mat3::from_diagonal(Vec3::splat(0.5))
    };
    Model::Eye.append(vertices, at, transform);
}

impl Model {
    fn append(self, out: &mut Vec<Vertex>, at: Point, transform: Mat3) {
        let at = Vec3::from(at);
        out.extend(self.mesh().iter().map(|vertex| Vertex {
            pos: (at + transform * Vec3::from(vertex.pos)).to_array(),
            ..*vertex
        }));
    }

    fn mesh(self) -> &'static [Vertex] {
        const MODELS: usize = Model::Jaw as usize + 1;
        static CACHE: [OnceLock<Vec<Vertex>>; MODELS] = [const { OnceLock::new() }; MODELS];
        CACHE[self as usize].get_or_init(|| {
            let mut mesh = Vec::new();
            match self {
                Self::Skull | Self::BlueSkull => {
                    magic::skull(&mut mesh, matches!(self, Self::BlueSkull))
                }
                Self::Spit => spit(&mut mesh),
                Self::Dragon => fireball(&mut mesh, Flight::Dragon),
                Self::Jaw => magic::jaw(&mut mesh),
                Self::WindCharge => wind(&mut mesh),
                Self::Trident => trident(&mut mesh),
                Self::ShulkerBullet => bullet(&mut mesh),
                Self::Arrow => arrow(&mut mesh, false, None),
                Self::SkeletonArrow => arrow(&mut mesh, true, None),
                Self::Ghast => fireball(&mut mesh, Flight::Cinder),
                Self::Blaze => fireball(&mut mesh, Flight::Flare),
                Self::Splash => splash(&mut mesh, None, false),
                Self::Experience => splash(&mut mesh, None, true),
                Self::Rocket => fireworks::shell(&mut mesh),
                Self::Snowball
                | Self::GolemSnowball
                | Self::IceBall
                | Self::Pearl
                | Self::Egg
                | Self::BlueEgg
                | Self::BrownEgg
                | Self::Eye => round(&mut mesh, self),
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

// Front, sides and crown in local space. Use the same outward winding as
// block(), keeping the crown grain and vertical edges aligned at the seams.
fn painted(out: &mut Vec<Vertex>, center: Point, half: Point, [front, side, top]: [Flight; 3]) {
    let start = out.len();
    block(out, center, half, [1.; 3]);
    for quad in out[start..].as_chunks_mut::<6>().0 {
        let [a, b, c] = [0, 1, 2].map(|i: usize| Vec3::from(quad[i].pos));
        let n = (b - a).cross(c - a).normalize();
        for v in quad {
            let p = (Vec3::from(v.pos) - Vec3::from(center)) / Vec3::from(half);
            let (panel, u, w) = if n.y.abs() > 0.5 {
                (top, p.x, p.z * n.y)
            } else if n.x.abs() > 0.5 {
                (side, -p.z * n.x, -p.y)
            } else {
                (if n.z < 0. { front } else { side }, p.x * n.z, -p.y)
            };
            v.tile = 480 | crate::terrain::BRIGHT;
            v.color = panel.ink([8. + 8. * u, 8. + 8. * w]);
        }
    }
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
fn round(out: &mut Vec<Vertex>, model: Model) {
    let bevel = 0.5;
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
            let size = [0.090, 0.112, 0.090];
            (344, size, [3.95, 5.95])
        }
        // The wider Classic corners otherwise touch the pearl’s dark rim.
        Model::Pearl => (368, [0.104; 3], [5.30; 2]),
        Model::Eye => (381, [0.25, 0.25, EYE_HALF_DEPTH], [5.95; 2]),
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
    let light = match model {
        Model::Eye => 0xf9 << 9,
        _ => crate::terrain::BRIGHT,
    };
    let depth = Vec3::Z * 0.34;
    let radius = 0.60;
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

            out.extend([a0, a2, b2, a0, b2, b0]);
        }

        // Carry the material around the equator. Project this narrow strip
        // along X, tapering the projection to a point at either pole. The
        // eye keeps its jade edge instead of repeating the pupil sideways.
        let band = |p: Vec3, t: f32| {
            if matches!(model, Model::Eye | Model::GolemSnowball) {
                let rim = if matches!(model, Model::Eye) {
                    Flight::Jade
                } else {
                    Flight::Frost
                };

                Vertex {
                    pos: (size * p).to_array(),
                    tile: 480 | light,
                    color: rim.ink([4. * ((i % 4) as f32 + t), 8. + p.z / depth.z * 8.]),
                }
            } else {
                Vertex {
                    pos: (size * p).to_array(),
                    tile: 480 | light,
                    color: [u + p.x * p.z * 1.3 * extent[0], v - p.y * extent[1], 1.],
                }
            }
        };
        let (a0, a1) = (band(a - depth, 0.), band(a + depth, 0.));
        let (b0, b1) = (band(b - depth, 1.), band(b + depth, 1.));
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
            let (z, y, r) = (0.041, 0.16, 0.075);
            mark(
                out,
                Vec3::new(s * (size.x + 0.0008), y * size.x, -s * z * size.z),
                Vec3::Y * (r * size.x),
                Vec3::Z * (s * r * size.z),
                tint,
            );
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
        if let Model::GolemSnowball = model {
            spot(0.020, -0.014, 0.006, 0.006, [0.64, 0.78, 0.86]);
            spot(0.005, -0.023, 0.004, 0.004, [0.64, 0.78, 0.86]);
        }
    }
}

// The simulation tracks the point of contact. Bury only the end of the
// broadhead so an impact leaves the length of the shaft outside the wall.
const POINT: f32 = 0.04;
const NOCK: f32 = 0.84;

// Store the unscaled shaft in the archer's model grid, close to the
// torso so hidden ammunition cannot move the resting preview bounds.
pub(super) fn archer_nock(out: &mut Vec<Vertex>) {
    Model::SkeletonArrow.append(out, [0., 32., -NOCK], Mat3::IDENTITY);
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
    );
}

// The bow points along -X, but the crossbow channel and world shots
// both point along -Z. Seat the actual payload against the moving string.
pub(crate) fn on_rail(out: &mut Vec<Vertex>, nock: Vec3, ammo: Stack) {
    if ammo.id == rustcraft_survival::fireworks::ROCKET {
        // Rest the bottom of the paper cylinder on the stock. The
        // stabilizer sits at the string and the fuse is still unlit.
        rocket(
            out,
            ammo.meta,
            nock + Vec3::new(0., 0.74, -3.56),
            Mat3::IDENTITY * 14.,
        );

        return;
    }
    let mesh = loaded(ammo).unwrap_or_else(|| Model::Arrow.mesh());
    let scale = 16. / (POINT + NOCK);
    out.extend(mesh.iter().map(|v| Vertex {
        pos: (nock + (Vec3::from(v.pos) - Vec3::Z * NOCK) * scale).into(),
        ..*v
    }));
}

// Validated payloads extend the original arrow, snowball and splash bodies.
// Aliases share a mesh. The bounded cache retains one per delivery and
// registered formula, plus spectral arrows.
fn loaded(stack: Stack) -> Option<&'static [Vertex]> {
    use rustcraft_survival::alchemy::{BREATH, Delivery, Formula, SPECTRAL};
    static CACHE: OnceLock<Vec<OnceLock<Vec<Vertex>>>> = OnceLock::new();
    let seeds = Formula::all().len();
    let formula = Formula::read(stack);
    let index = match stack.id {
        SPECTRAL => 3 * seeds,
        BREATH => return Some(Model::Dragon.mesh()),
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
    let cache = CACHE.get_or_init(|| (0..3 * seeds + 1).map(|_| Default::default()).collect());
    Some(cache[index].get_or_init(|| {
        let mut mesh = Vec::new();
        if stack.id == SPECTRAL {
            arrow(&mut mesh, false, Some(ProjectileInk::Spectral));
            luminous(&mut mesh);
        } else if let Some((f, form)) = formula {
            if form == Delivery::Tipped {
                arrow(&mut mesh, false, Some(ProjectileInk::Coated(f)));
            } else {
                splash(&mut mesh, Some((f, form)), false);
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

pub(crate) fn payload(vertices: &mut Vec<Vertex>, e: &ActorView, stack: Stack) -> bool {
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
        Model::IceBall.append(vertices, e.at, orientation(velocity));
        return true;
    }
    let Some(mesh) = loaded(stack) else {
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

fn arrow(out: &mut Vec<Vertex>, skeleton: bool, ink: Option<ProjectileInk>) {
    let (wood, steel, feather, band) = match skeleton {
        false => (
            [0.56, 0.36, 0.21],
            [0.62, 0.69, 0.73],
            [0.88, 0.87, 0.78],
            [0.37, 0.24, 0.17],
        ),
        true => (
            [0.35, 0.28, 0.25],
            [0.66, 0.65, 0.60],
            [0.69, 0.62, 0.51],
            [0.44, 0.35, 0.28],
        ),
    };
    let (wood, tip, feather, band) = match ink {
        None => (wood, steel, feather, band),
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
    // Tuck the first binding under the socket so no sliver of bare
    // shaft pokes through the joint when the arrow turns.
    for z in [0.094, 0.565, 0.81] {
        block(out, [0., 0., z], [0.028, 0.028, 0.016], band);
    }
    // Dip only the cutting faces. Dark brews such as Weakness would
    // otherwise make the rear bevel disappear on a charcoal background.
    let socket = match ink {
        Some(ProjectileInk::Coated(_)) => steel,
        _ => tip,
    };
    let [width, height] = match skeleton {
        false => [0.053, 0.082],
        true => [0.058, 0.071],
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
        let tone = [1.28, 0.89, 0.72, 1.06][i];
        face(
            out,
            [a, b, Vec3::NEG_Z * POINT],
            tip.map(|v| (v * tone).min(1.)),
        );
        face(out, [b, a, Vec3::Z * 0.099], socket.map(|v| v * 0.56));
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
    let crest = 0.094;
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

    recipe: Option<(
        rustcraft_survival::alchemy::Formula,
        rustcraft_survival::alchemy::Delivery,
    )>,
    experience: bool,
) {
    // Original projectiles have no associated dose. Preserve the violet
    // glass in old worlds and ungraded Studio shots.
    use rustcraft_survival::alchemy::{Delivery, Grade};
    let glass = [0.65, 0.78, 0.81];
    let shine = [0.95, 1., 1.];
    let outline: &[[f32; 2]] = &[
        [-0.42, -1.],
        [-1., -0.42],
        [-1., 0.42],
        [-0.42, 1.],
        [0.42, 1.],
        [1., 0.42],
        [1., -0.42],
        [0.42, -1.],
    ];
    // Each row starts a band of glass, fluid or cork, bottom to top.
    let uncraftable =
        recipe.is_some_and(|(f, _)| f.kind() == rustcraft_survival::alchemy::Kind::Uncraftable);
    let [base, dose, rim] = if experience {
        [[0.08, 0.34, 0.34], [0.38, 0.83, 0.25], [0.90, 1., 0.43]]
    } else if let Some((f, _)) = recipe {
        let dye = item_art::solution(f).map(|n| f32::from(n) / 255.);
        [dye.map(|v| v * 0.62), dye, dye.map(|v| v * 0.68 + 0.32)]
    } else {
        [[0.34, 0.26, 0.49], [0.51, 0.37, 0.65], [0.68, 0.53, 0.78]]
    };
    // A pale seal distinguishes a command-only bottle in flight. Its
    // liquid keeps the same blue as a bottle of ordinary water.
    let rim = if uncraftable { [1., 0.97, 0.84] } else { rim };
    let bands: &[(f32, f32, [f32; 3])] = &[
        (-0.115, 0.045, base),
        (-0.093, 0.074, dose),
        (-0.024, 0.074, rim),
        (-0.011, 0.074, glass),
        (0.020, 0.055, shine),
        (0.029, 0.030, [0.41, 0.61, 0.69]),
        (0.060, 0.030, glass),
        (0.060, 0.040, glass),
        (0.077, 0.040, glass),
    ];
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
            if x < 0. {
                continue;
            }
            let radius = 0.075;
            let x = 0.022;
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
    let tilt = Quat::from_rotation_z(if cloud { 0. } else { 0.26 });
    for v in out {
        v.pos = (tilt * Vec3::from(v.pos)).to_array();
    }
}

// Two spiralling trails wrap around a bright core. Author the swirl
// once, then roll the complete mesh about its flight direction.
fn wind(out: &mut Vec<Vertex>) {
    painted(out, [0.; 3], [0.054; 3], [Flight::Wind; 3]);
    // Two tapering streamers turn through the roll axis. Adjacent steps
    // overlap at the root and break away in the slipstream.
    for side in [-1., 1.] {
        for i in 0..7 {
            let t = i as f32 / 6.;
            let r = 0.099 + 0.027 * t;
            let h = 0.022 - 0.012 * t;
            let rot = Mat3::from_rotation_z(2.85 * t);
            let start = out.len();
            let tint = Vec3::new(0.97, 1., 1.).lerp(Vec3::new(0.43, 0.68, 0.99), t);
            block(
                out,
                [side * r, 0., 0.19 * t - 0.09],
                [h, h * 1.36, h * 0.96],
                tint.into(),
            );
            for v in &mut out[start..] {
                v.pos = (rot * Vec3::from(v.pos)).into();
            }
        }
    }
}

fn fireball(out: &mut Vec<Vertex>, skin: Flight) {
    // The flare has the longest tail. The dragon's charge casts purple
    // light across a dark core instead of the ghast's red-hot center.
    let (radius, tail, fire, gold) = match skin {
        Flight::Flare => (0.095, 2.0, [1., 0.59, 0.05], [1., 0.97, 0.54]),
        Flight::Dragon => (0.35, 1.5, [0.61, 0.12, 0.78], [1., 0.45, 0.88]),
        _ => (0.24, 1.4, [0.91, 0.23, 0.04], [1., 0.67, 0.09]),
    };
    let outline = [
        [-0.56, 1.],
        [0.56, 1.],
        [1., 0.56],
        [1., -0.56],
        [0.56, -1.],
        [-0.56, -1.],
        [-1., -0.56],
        [-1., 0.56],
    ];
    let path = |i: usize| {
        let [x, y] = outline[i];
        let spoke = Vec3::new(x, y, 0.);
        [
            spoke * 0.42 - Vec3::Z,
            spoke * 0.72 - Vec3::Z * 0.84,
            spoke - Vec3::Z * 0.43,
            spoke + Vec3::Z * 0.47,
            spoke * 0.45 + Vec3::Z * 1.06,
        ]
    };
    let cap = |p: Vec3| Vertex {
        pos: (p * radius).into(),
        tile: 480 | crate::terrain::BRIGHT,
        color: skin.ink([8. + 8. * p.x * p.z.signum(), 8. - 8. * p.y]),
    };
    for i in 0..8 {
        let a = path(i);
        let b = path((i + 1) % 8);
        out.extend([Vec3::NEG_Z, a[0], b[0]].map(cap));
        for n in 0..4 {
            let ring = [a[n], a[n + 1], b[n + 1], a[n], b[n + 1], b[n]];
            if n == 1 || n == 2 {
                // Project across the whole flank so the hot patch turns
                // with the shell. A separate projection on every facet
                // would repeat the bright center in a continuous stripe.
                let vertical = if i == 0 || i == 4 { Vec3::X } else { Vec3::Y };
                out.extend(ring.map(|p| Vertex {
                    pos: (p * radius).into(),
                    tile: 480 | crate::terrain::BRIGHT,
                    color: skin.ink([9. + 8. * p.z, 8. - 8. * p.dot(vertical)]),
                }));
            } else {
                out.extend(ring.map(cap));
            }
        }
        out.extend([b[4], a[4], Vec3::Z * 1.21].map(cap));
    }

    let bright = out.len();
    let mut wisp = |root: [f32; 2], tip: [f32; 2], end: f32, color| {
        let first = out.len();
        block(out, [0.; 3], [1.; 3], color);
        for v in &mut out[first..] {
            let [x, y, z] = v.pos;
            let ([cx, cy], half, depth) = if z < 0. {
                (root, 0.25, 0.35)
            } else {
                (tip, 0.06, end * tail)
            };
            v.pos = [
                (cx + x * half) * radius,
                (cy + y * half) * radius,
                depth * radius,
            ];
        }
    };
    wisp([-0.39, 0.65], [-0.65, 0.56], 0.84, fire);
    wisp([-0.32, -0.66], [-0.51, -0.39], 0.95, fire);
    wisp([0.64, 0.25], [0.39, 0.43], 1., gold);
    block(
        out,
        [-0.70 * radius, 0.46 * radius, (tail + 0.25) * radius],
        [0.10 * radius; 3],
        gold,
    );
    luminous(&mut out[bright..]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::life::Life;

    #[test]
    fn shulker_bullet_prongs_meet_without_overlapping_coplanar_sides() {
        {
            let mesh = Model::ShulkerBullet.mesh();
            let (parts, remainder) = mesh.as_chunks::<36>();
            let stride = 2;
            assert!(remainder.is_empty());
            assert_eq!(parts.len(), 1 + 6 * stride);
            // Skip the central seed. Measure each prong along its own axis,
            // folding negative directions back onto the positive half.
            for (i, prong) in parts[1..].chunks_exact(stride).enumerate() {
                let distance = |v: &Vertex| v.pos[i / 2].abs();
                let join = prong[1].iter().map(distance).fold(f32::INFINITY, f32::min);
                for part in prong.iter().step_by(2) {
                    let end = part.iter().map(distance).fold(0., f32::max);
                    assert_eq!(end, join, " prong={i}");
                }
            }
        }
    }

    #[test]
    fn shulker_bullet_spins_about_its_center_and_leaves_a_trail_only_in_flight() {
        {
            let at = [1.5, 4.5, -3.5];
            for direction in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
                let frame = |tick, prior| {
                    let mut vertices = Vec::new();
                    guided(&mut vertices, at, direction.into(), tick, 80, prior);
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
        {
            let mut plain = Vec::new();
            let mut loaded = Vec::new();
            draw(&mut plain, body);
            assert!(!payload(&mut loaded, body, Stack { count: 2, ..ice },));
            assert!(loaded.is_empty());
            assert!(payload(&mut loaded, body, ice));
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
    fn tipped_arrows_keep_a_steel_socket_across_all_brews() {
        let bevels = |ink| {
            let mut mesh = Vec::new();
            arrow(&mut mesh, false, ink);
            // Only the forward and rear peaks of the four facets lie on the axis.
            mesh.into_iter()
                .filter(|v| v.pos[0] == 0. && v.pos[1] == 0.)
                .partition::<Vec<_>, _>(|v| v.pos[2] < 0.)
        };
        let (blade, socket) = bevels(None);
        assert_eq!((blade.len(), socket.len()), (4, 4));
        for f in rustcraft_survival::alchemy::Formula::all() {
            let (coated, bare) = bevels(Some(ProjectileInk::Coated(f)));
            assert!(coated.iter().zip(&blade).any(|(a, b)| a.color != b.color));
            assert!(
                bare.iter()
                    .map(|v| v.color)
                    .eq(socket.iter().map(|v| v.color))
            );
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
        {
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
                assert!(!payload(&mut mesh, &l.entities[usize::from(arrow)], stack,));
                assert!(mesh.is_empty());
                assert!(payload(&mut mesh, &l.entities[usize::from(!arrow)], stack,));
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
                if stack.id == SPECTRAL {
                    assert!(mesh.iter().all(|v| v.tile & 511 == 510));
                } else if stack.id == BREATH {
                    // A luminous painting carries absolute pixel coordinates
                    // and z=2. The sparks keep their solid emissive material.
                    let [x, y, _] = Flight::Dragon.ink([0., 0.]).map(f32::floor);
                    assert!(mesh.iter().any(|v| v.tile & 511 == 480));
                    assert!(mesh.iter().all(|v| match v.tile & 511 {
                        510 => true,
                        480 =>
                            v.color[2] == 2.
                                && (x..x + 16.).contains(&v.color[0])
                                && (y..y + 16.).contains(&v.color[1]),
                        _ => false,
                    }));
                }
                let pixels = mesh
                    .iter()
                    .map(|v| (v.tile, v.color.map(f32::to_bits)))
                    .collect::<Vec<_>>();
                assert!(styles.insert(pixels), "duplicate flight {stack:?}");
            }
            assert_eq!(styles.len(), 149);
        }
    }

    #[test]
    fn chicken_egg_projectiles_sample_their_own_shell() {
        let mut life = Life::default();
        life.throw_item([0.; 3], [0., 0., -1.], 344, None);
        let shot = &mut life.visible([0.; 3])[0];
        for meta in 0..=2 {
            shot.form = rustcraft_survival::life::Form::Egg { color: meta };
            let [u, v] = item_art::sprite_origin(Stack {
                meta: meta.into(),
                ..Stack::one(344)
            });
            {
                let mut mesh = Vec::new();
                draw(&mut mesh, shot);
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
            Model::Experience,
            Model::Rocket,
            Model::Ghast,
            Model::Blaze,
            Model::Dragon,
            Model::Skull,
            Model::BlueSkull,
            Model::WindCharge,
            Model::Eye,
        ] {
            {
                let mesh = model.mesh();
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
        eye(&mut iris, [0.; 3], false);
        assert!((0.24..0.27).contains(&width(&iris)));
        {
            iris.clear();
            eye(&mut iris, [0.; 3], true);
            assert!((0.49..0.51).contains(&width(&iris)));
        }

        let flare = width(Model::Blaze.mesh());
        let cinder = width(Model::Ghast.mesh());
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
                {
                    let mut vertices = Vec::new();
                    draw(&mut vertices, &life.entities[0]);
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
            {
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        assert!(model.mesh().iter().any(|v| v.pos[2] > 0.6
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
    {
        let mut held = vec![];
        in_hand(&mut held, true);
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
            draw(&mut mesh, &life.entities[0]);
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
    {
        for (i, e) in life.entities.iter().enumerate() {
            for delivery in [
                Delivery::Splash,
                Delivery::Lingering,
                Delivery::Tipped,
                Delivery::Drink,
            ] {
                let mut mesh = vec![];
                let accepted = payload(&mut mesh, e, formula.stack(delivery));
                assert_eq!(accepted, i == 0 && delivery == Delivery::Splash);
                assert_eq!(mesh.is_empty(), !accepted);
            }
            let mut mesh = vec![];
            draw(&mut mesh, e);
            assert!(!mesh.is_empty());
            assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
            #[cfg(feature = "item-studio")]
            if i == 1 {
                let mut e = e.clone();
                let mut next = vec![];
                e.stage_bow_step();
                e.at = [0.; 3];
                draw(&mut next, &e);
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
