use crate::{avatars::cuboid, terrain::Vertex};
use rustcraft_voxel::{Block, vehicles::VehicleKind as Kind};

pub(crate) mod dust;
mod fleet;
use fleet::build_vehicle;

pub const fn special(b: Block) -> bool {
    matches!(
        b.launch_id(),
        27 | 28 | 55 | 63 | 66 | 68 | 69 | 70 | 77 | 93 | 94 | 211..=213
    )
}

/// The slot, the pickup and both grip views use this centered copy of
/// the placed model. Unconnected tracks show the straight rail.
pub fn portable(b: Block) -> &'static [Vertex] {
    use glam::Vec3;
    use std::sync::OnceLock;
    static MODELS: [OnceLock<Vec<Vertex>>; Block::ALL.len()] =
        [const { OnceLock::new() }; Block::ALL.len()];
    // Wet states and world rotations share the centered portable model.
    let b = if let Some(mut sign) = b.sign() {
        sign.wet = false;
        sign.rotation = 0;
        sign.block().unwrap()
    } else {
        b
    };
    MODELS[b as usize].get_or_init(|| {
        let mut mesh = Vec::new();
        if let Some(sign) = b.sign() {
            crate::field_art::sign_board(&mut mesh, Vec3::ZERO, 0., sign);
        } else if b.launch_id() == 55 {
            dust::portable(&mut mesh, b.wire_lit());
        } else {
            device(&mut mesh, [0.; 3], b, |_| Block::Air);
        }
        debug_assert!(!mesh.is_empty());
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = -low;
        for v in &mesh {
            low = low.min(Vec3::from(v.pos));
            high = high.max(Vec3::from(v.pos));
        }
        let center = (low + high) * 0.5;
        for v in &mut mesh {
            v.pos = (Vec3::from(v.pos) - center).to_array();
            if v.tile != u32::MAX {
                v.tile |= crate::terrain::MINIATURE | crate::terrain::BRIGHT;
            }
        }
        mesh
    })
}

// Slightly vary the timber between ties. The running surface keeps
// the same steel through straight sections and curves.
const SLEEPERS: [[f32; 3]; 3] = [
    [0.54, 0.38, 0.215],
    [0.49, 0.325, 0.18],
    [0.56, 0.395, 0.23],
];
const STEEL: [f32; 3] = [0.70, 0.72, 0.71];

// Polish the running surface but keep a dark web visible in profile.
// This shares the runner's own vertices across a straight or a bend.
fn runner(faces: &mut [Vertex], brass: bool) {
    for (side, face) in faces.as_chunks_mut::<6>().0.iter_mut().enumerate() {
        let tint = match (side, brass) {
            (3, true) => [1., 0.801, 0.286],
            (3, false) => STEEL,
            (_, true) => [0.71, 0.432, 0.10],
            _ => [0.402, 0.421, 0.426],
        };
        for v in face {
            v.color = tint;
        }
    }
}

// Six pin heads sit flush with the sleepers. Emit only the top faces.
fn spikes(mesh: &mut Vec<Vertex>, origin: [f32; 3], along_x: bool) {
    use glam::Vec3;
    for z in [0.16, 0.5, 0.84] {
        for x in [0.098, 0.902] {
            let (x, z) = if along_x { (z, x) } else { (x, z) };
            let p = Vec3::from(origin) + Vec3::new(x - 0.027, 0.0664, z - 0.027);
            dust::patch(
                mesh,
                p,
                Vec3::Z * 0.054,
                Vec3::X * 0.054,
                [0.33, 0.322, 0.31],
            );
        }
    }
}

pub fn device(
    mesh: &mut Vec<Vertex>,
    p: [f32; 3],
    b: Block,
    mut read: impl FnMut([i32; 3]) -> Block,
) {
    let powered = b.rail_powered() || b.control_powered() || b.wire_lit() || b.launch_id() == 94;
    let red = if powered {
        [1., 0.23, 0.09]
    } else {
        [0.46, 0.085, 0.075]
    };
    let ember = if powered {
        [1., 0.72, 0.31]
    } else {
        [0.62, 0.14, 0.105]
    };
    let path = rustcraft_voxel::vehicles::rail(b)
        .then(|| rustcraft_voxel::vehicles::RailPath::model([0; 3], b, &mut read));
    if let Some(bend) = path.and_then(|path| path.bend) {
        use std::f32::consts::FRAC_PI_2;
        let mut beam = |a: [f32; 2], b: [f32; 2], height, half_width, color| {
            let dx = b[0] - a[0];
            let dz = b[1] - a[1];
            let mid = [
                p[0] + (a[0] + b[0]) * 0.5,
                p[1] + height,
                p[2] + (a[1] + b[1]) * 0.5,
            ];
            let start = mesh.len();
            cuboid(
                mesh,
                mid,
                (-dx).atan2(dz),
                [0.; 3],
                [half_width, 0.025, dx.hypot(dz) * 0.5],
                color,
            );
            if color == STEEL {
                runner(&mut mesh[start..], false);
            }
        };
        for (i, sleeper) in SLEEPERS.into_iter().enumerate() {
            let angle = (i as f32 + 0.5) * FRAC_PI_2 / 3.;
            beam(
                bend.point(angle, 0.09),
                bend.point(angle, 0.91),
                0.032,
                0.049,
                sleeper,
            );
        }
        for radius in [0.2, 0.8] {
            for i in 0..6 {
                beam(
                    bend.point(i as f32 * FRAC_PI_2 / 6., radius),
                    bend.point((i + 1) as f32 * FRAC_PI_2 / 6., radius),
                    0.082,
                    0.04,
                    STEEL,
                );
            }
        }
        return;
    }
    let along_x = path.is_some_and(|p| p.along_x());
    let ramp = path.and_then(|p| p.rise());
    let mount = b.control_turn();
    let origin = if ramp.is_some() || mount.is_some() {
        [0.; 3]
    } else {
        p
    };
    let first = mesh.len();
    let mut part = |mut offset: [f32; 3], mut half: [f32; 3], col| {
        if along_x {
            offset.swap(0, 2);
            half.swap(0, 2);
        }
        cuboid(mesh, origin, 0., offset, half, col)
    };
    match b.launch_id() {
        27 | 28 | 66 | 211 => {
            for (z, sleeper) in [0.16, 0.5, 0.84].into_iter().zip(SLEEPERS) {
                part([0.5, 0.03125, z], [0.47, 0.03125, 0.055], sleeper);
            }
            for x in [0.2, 0.8] {
                part([x, 0.082, 0.5], [0.043, 0.025, 0.5], STEEL);
            }
            match b.launch_id() {
                27 => {
                    // A double lead and a brass shunt. Keep the gaps between
                    // the ties open even when the line is live.
                    for x in [0.368, 0.632] {
                        part([x, 0.076, 0.5], [0.03125, 0.014, 0.41], red);
                    }
                    part([0.5, 0.098, 0.5], [0.166, 0.008, 0.034], [0.92, 0.66, 0.19]);
                }
                28 => {
                    // A pale, sprung plate moves into its red housing. The
                    // dark contact underneath stays visible in profile.
                    part([0.5, 0.073, 0.5], [0.031, 0.011, 0.4], red);
                    part([0.5, 0.075, 0.5], [0.202, 0.013, 0.186], red);
                    part(
                        [0.5, 0.088, 0.5],
                        [0.168, 0.005, 0.151],
                        [0.257, 0.247, 0.25],
                    );
                    // Keep the sprung top below 0.12 even after slope quantization.
                    let y = if powered { 0.098 } else { 0.104 };
                    part(
                        [0.5, y, 0.5],
                        [0.165, y - 0.093, 0.148],
                        [0.82, 0.814, 0.775],
                    );
                }
                211 => {
                    // The activator's single dark bus feeds three narrow
                    // crossbars. The outer ends tuck under the steel.
                    part(
                        [0.5, 0.043, 0.5],
                        [0.044, 0.02, 0.461],
                        [0.235, 0.135, 0.112],
                    );
                    for z in [0.16, 0.5, 0.84] {
                        part([0.5, 0.075, z], [0.265, 0.012, 0.033], red);
                        part(
                            [0.5, 0.092, z],
                            [0.049, 0.006, 0.033],
                            if powered { ember } else { [0.62, 0.405, 0.275] },
                        );
                    }
                }
                _ => {}
            }
            for i in [3, 4] {
                runner(
                    &mut mesh[first + 36 * i..first + 36 * (i + 1)],
                    b.launch_id() == 27,
                );
            }
            spikes(mesh, origin, along_x);
        }

        55 => dust::placed(mesh, p, powered, b.is_wire_dot(), read),
        69 => {
            let granite = [0.48, 0.47, 0.45];
            part([0.5, 0.052, 0.5], [0.28, 0.052, 0.22], [0.34, 0.33, 0.32]);
            part([0.5, 0.122, 0.5], [0.265, 0.018, 0.206], granite);
            // Chips above the bevel and a steel pivot through both ears.
            for (x, z, w, tint) in [
                (0.327, 0.38, 0.055, 0.59),
                (0.301, 0.493, 0.029, 0.42),
                (0.619, 0.57, 0.04, 0.425),
                (0.693, 0.634, 0.044, 0.544),
            ] {
                part([x, 0.143, z], [w, 0.004, 0.031], [tint, tint, tint * 0.97]);
            }
            part(
                [0.5, 0.176, 0.5],
                [0.086, 0.036, 0.132],
                [0.238, 0.222, 0.217],
            );
            part(
                [0.5, 0.173, 0.5],
                [0.041, 0.029, 0.158],
                [0.68, 0.685, 0.673],
            );
            let on = b.control_powered();
            let start = mesh.len();
            for (y, radius, length, material) in [
                (0.205, 0.056, 0.173, [0.589, 0.382, 0.206]),
                (0.324, 0.058, 0.014, [0.399, 0.242, 0.127]),
                (
                    0.398,
                    0.06,
                    0.038,
                    if on { red } else { [0.373, 0.34, 0.319] },
                ),
                (0.449, 0.06, 0.013, if on { ember } else { STEEL }),
            ] {
                cuboid(
                    mesh,
                    [0.; 3],
                    0.,
                    [0., y, 0.],
                    [radius, length, radius],
                    material,
                );
            }

            let tilt = glam::Quat::from_rotation_z(if on { -0.57 } else { 0.57 });
            let pivot = glam::Vec3::from(origin) + glam::Vec3::new(0.5, 0.173, 0.5);
            for v in &mut mesh[start..] {
                v.pos = (pivot + tilt * glam::Vec3::from(v.pos)).to_array();
            }
        }
        70 | 77 => {
            let down = b == Block::DownStonePlate || b.control_powered();
            let button = b.launch_id() == 77;
            let [w, d] = if button {
                [0.1875, 0.125]
            } else {
                [0.4375, 0.4375]
            };
            let h = if mount.is_some() {
                if down { 1. / 32. } else { 1. / 16. }
            } else if down {
                0.012
            } else if button {
                0.067
            } else {
                0.037
            };
            // Inset the dark contact beneath the pad. The upper face spans
            // the footprint, even when the switch is down in its socket.
            let (rim, gain) = if down {
                ([0.45, 0.24, 0.18], 0.68)
            } else {
                ([0.33, 0.31, 0.30], 1.)
            };
            let edge = 1. / 64.;
            let joint = 0.20 * h;
            part([0.5, joint, 0.5], [w - edge, joint, d - edge], rim);
            let stone = if button {
                [0.58, 0.57, 0.56]
            } else {
                [0.54, 0.53, 0.52]
            };
            part(
                [0.5, h + joint, 0.5],
                [w, h - joint, d],
                stone.map(|c| c * gain),
            );
            // The upper face is the positive Y quad of the second box.
            // Its local selector follows the mounting transform below.
            let face = crate::terrain::face_tile(b, 1);
            let top = first + 36 + 3 * 6;
            for v in &mut mesh[top..top + 6] {
                v.tile = face | crate::terrain::VARIANT_TINT;
            }
        }

        93 | 94 => {
            part([0.5, 0.036, 0.5], [0.47, 0.036, 0.47], [0.42, 0.399, 0.395]);
            part([0.5, 0.092, 0.5], [0.45, 0.02, 0.45], [0.82, 0.79, 0.70]);
            let output = b.repeater_output_face();
            let [dx, _, dz] = output.unwrap_or([0, 0, 1]);
            let mut on_axis = |along: f32, height, mut half: [f32; 3], color| {
                if dx != 0 {
                    half.swap(0, 2);
                }
                part(
                    [0.5 + dx as f32 * along, height, 0.5 + dz as f32 * along],
                    half,
                    color,
                );
            };
            // The four stops are etched into the board. The delay is
            // stored separately from the block, so do not invent a setting
            // on a remote client. Only the output and power are visible.
            let contact = if powered {
                [1., 0.23, 0.238]
            } else {
                [0.41, 0.065, 0.081]
            };
            let core = if powered {
                [1., 0.693, 0.614]
            } else {
                [0.57, 0.11, 0.128]
            };
            on_axis(0., 0.115, [0.09, 0.003, 0.424], [0.578, 0.542, 0.496]);
            for along in [-0.356, -0.276, -0.196, -0.116] {
                on_axis(along, 0.118, [0.143, 0.004, 0.012], [0.406, 0.375, 0.365]);
            }
            on_axis(0., 0.127, [0.038, 0.005, 0.4375], contact);
            if output.is_some() {
                for (along, width) in [(-0.05, 0.1875), (0.0125, 0.125), (0.075, 0.0625)] {
                    on_axis(
                        along,
                        0.135,
                        [width, 0.005, 0.03125],
                        if powered { [1., 0.34, 0.275] } else { red },
                    );
                }
            }
            for along in [-0.224, 0.248] {
                on_axis(
                    along,
                    0.18,
                    [0.052, 0.067, 0.052],
                    [129., 81., 47.].map(|n| n / 255.),
                );
                on_axis(
                    along,
                    0.251,
                    [0.065, 0.021, 0.065],
                    if powered {
                        [0.845, 0.059, 0.095]
                    } else {
                        [0.26, 0.042, 0.063]
                    },
                );
                on_axis(along, 0.302, [0.065, 0.03, 0.065], contact);
                on_axis(along, 0.343, [0.04, 0.011, 0.04], core);
            }
        }

        _ => {}
    }
    // The visible block carries the mount, so a remote client needs no
    // access to the circuit. Keep the lever throw in the mounting plane.
    if let Some(turn) = mount {
        let vertical = b.support().unwrap()[1];
        for v in &mut mesh[first..] {
            let [mut x, y, mut z] = v.pos;
            if b.launch_id() == 69 {
                (x, z) = (z, 1. - x);
            }
            let mut q = match vertical {
                -1 => [x, y, z],
                1 => [x, 1. - y, 1. - z],
                _ => [x, z, 1. - y],
            };
            for _ in 0..turn {
                q = [1. - q[2], q[1], q[0]];
            }
            v.pos = std::array::from_fn(|axis| p[axis] + q[axis]);
        }
    }
    // Lift every local surface, including sleepers and detector contacts,
    // before translating to world coordinates. The two edge heights are exact.
    if let Some([dx, dz]) = ramp {
        for v in &mut mesh[first..] {
            let [x, y, z] = v.pos;
            let lift = 0.5 + (x - 0.5) * dx as f32 + (z - 0.5) * dz as f32;
            v.pos = [p[0] + x, p[1] + y + lift, p[2] + z];
        }
    }
}
pub fn vehicle(mesh: &mut Vec<Vertex>, p: [f32; 3], yaw: f32, kind: Kind) {
    open_vehicle(mesh, p, yaw, kind, 0.);
}

pub(crate) fn open_vehicle(mesh: &mut Vec<Vertex>, p: [f32; 3], yaw: f32, kind: Kind, angle: f32) {
    moving_vehicle(mesh, p, yaw, kind, angle, None);
}

/// Pitch is positive uphill along the cart's +Z. Center lift lets two
/// rigidly spaced axles straddle the foot or crest of a ramp.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct TrackPose {
    pub pitch: f32,
    pub lift: f32,
}

const AXLE: f32 = 0.288;

impl TrackPose {
    pub fn sample(
        view: rustcraft_voxel::vehicles::VehicleView,
        mut read: impl FnMut([i32; 3]) -> Block,
    ) -> Self {
        use rustcraft_voxel::vehicles::{RailPath, rail};
        if view.kind.boat() || !view.at.into_iter().all(|v| v.abs() < 1.0e9) {
            return Self::default();
        }
        let [x, y, z] = view.at;
        let (dx, dz) = view.yaw.sin_cos();
        // Resolve each piece once. A cart straddles at most one edge
        // on a straight. Use positions relative to the current cell to
        // retain axle spacing far from the origin.
        let origin = view.at.map(f32::floor);
        let base = origin.map(|v| v as i32);
        let mut pieces = [None; 3];
        let mut count = 0;
        let mut height = |distance: f32| {
            let a = x - origin[0] + distance * dx;
            let b = z - origin[2] + distance * dz;
            let i = a.floor() as i32;
            let j = b.floor() as i32;
            let [u, v] = [a - i as f32, b - j as f32];
            for dy in [0, -1, 1] {
                let cell = [base[0] + i, base[1] + dy, base[2] + j];
                let block = read(cell);
                if !rail(block) {
                    continue;
                }
                let path =
                    if let Some((_, path)) = pieces.iter().flatten().find(|(p, _)| *p == cell) {
                        *path
                    } else {
                        let path = RailPath::model(cell, block, &mut read);
                        if count < pieces.len() {
                            pieces[count] = Some((cell, path));
                            count += 1;
                        }
                        path
                    };
                let lift = dy as f32 + 0.14 + path.height(u, v) - (y - origin[1]);
                // Ignore rails below an unrelated Studio prop.
                if lift.abs() <= distance.abs() + 0.025 {
                    return Some(lift);
                }
            }
            None
        };
        if height(0.).is_none() {
            return Self::default();
        }
        let mut pose = Self::default();
        // Pitch shortens the horizontal axle span. A straight run or
        // uniform grade settles in one or two samples.
        for _ in 0..5 {
            let previous = pose.pitch;
            let run = AXLE * previous.cos();
            let (Some(front), Some(rear)) = (height(run), height(-run)) else {
                return Self::default();
            };
            pose.pitch = (front - rear).atan2(2. * run);
            pose.lift = (front + rear) * 0.5;
            if (pose.pitch - previous).abs() < 0.0001 {
                break;
            }
        }
        if pose.lift.abs() < 0.0001 {
            pose.lift = 0.;
        }
        pose
    }

    pub fn seat(self, yaw: f32, height: f32) -> glam::Vec3 {
        let (s, c) = self.pitch.sin_cos();
        glam::Quat::from_rotation_y(yaw) * glam::Vec3::new(0., self.lift + c * height, -s * height)
    }

    pub fn place(self, vertices: &mut [Vertex], at: [f32; 3], yaw: f32) {
        if self.pitch == 0. && self.lift == 0. {
            return;
        }
        use glam::{Quat, Vec3};
        let center = Vec3::from(at);
        let turn = Quat::from_rotation_y(yaw);
        let tilt = turn * Quat::from_rotation_x(-self.pitch) * turn.conjugate();
        for v in vertices {
            v.pos = (center + Vec3::Y * self.lift + tilt * (Vec3::from(v.pos) - center)).to_array();
        }
    }
}

/// Resolve only the occupied anchors. Live crews board front first;
/// Studio can also stage a rear passenger on an empty boat.
pub(crate) fn occupied_seats(
    view: rustcraft_voxel::vehicles::VehicleView,
    seats: rustcraft_voxel::vehicles::Seats,
) -> impl Iterator<Item = (usize, [f32; 3])> {
    (0..view.kind.seat_count())
        .filter(move |&i| if i == 0 { seats.front } else { seats.rear })
        .filter_map(move |index| view.seat(index).map(|feet| (index, feet)))
}

/// Independent left and right phases, shared by the blades, grips and
/// audible catches. Holding one oar still must not rewind the other.
#[derive(Default, Clone, Copy)]
pub(crate) struct Rowing([u8; 2]);

impl Rowing {
    pub fn advance(&mut self, paddles: rustcraft_voxel::vehicles::Paddles, elapsed: u64) -> bool {
        use rustcraft_voxel::vehicles::Paddles;
        let mut catch = false;
        for (phase, side) in self.0.iter_mut().zip([Paddles::Left, Paddles::Right]) {
            if paddles != Paddles::Forward && paddles != side {
                *phase = 0;
                continue;
            }
            let end = *phase + (elapsed % 16) as u8;
            catch |= (*phase < 2 && end >= 2) || end >= 18;
            *phase = end % 16;
        }
        catch
    }

    pub fn angles(self) -> [f32; 2] {
        self.0
            .map(|tick| f32::from(tick) * std::f32::consts::TAU / 16.)
    }
}

/// Palm contact in seated player space, measured from the hip.
pub(crate) fn oar_grip(stroke: f32) -> glam::Vec3 {
    glam::Vec3::new(
        // Just outside the shoulder (10.8/32) so the two sleeve panels
        // meet at an angle. A wider grip pushes the cuff through armor.
        0.35,
        0.302 + 0.055 * stroke.cos(),
        -0.205 - 0.118 * stroke.sin(),
    )
}

fn paddles(mesh: &mut Vec<Vertex>, view: rustcraft_voxel::vehicles::VehicleView, stroke: [f32; 2]) {
    use glam::{Quat, Vec3};
    let mut waist = Vec3::from(view.seat(0).unwrap());
    waist.y = view.at[1] + view.kind.seat_hip(0);
    let turn = Quat::from_rotation_y(view.yaw + std::f32::consts::PI);
    for (side, stroke) in [-1., 1.].into_iter().zip(stroke) {
        let grip = oar_grip(stroke) * Vec3::new(side, 1., 1.);
        let shaft = Vec3::new(
            side * 0.74,
            -0.62 - 0.17 * stroke.cos(),
            0.25 + 0.50 * stroke.sin(),
        )
        .normalize();
        let orient = turn * Quat::from_rotation_arc(Vec3::Z, shaft);
        fleet::oar(mesh, view.kind, waist + turn * grip, orient);
    }
}

pub(crate) fn moving_vehicle(
    mesh: &mut Vec<Vertex>,
    p: [f32; 3],
    yaw: f32,
    kind: Kind,
    angle: f32,

    stroke: Option<[f32; 2]>,
) {
    use std::sync::OnceLock;
    struct Model {
        vertices: Vec<Vertex>,
        lid: Option<(usize, glam::Vec3)>,
    }
    // Both gathering states share the same exterior.
    static MODELS: [OnceLock<Model>; 29] = [const { OnceLock::new() }; 29];
    let index = match kind {
        Kind::Boat => 0,
        Kind::WoodBoat(id) => 16 + usize::from(id.saturating_sub(632).min(9)),
        Kind::ChestBoat(id) => 5 + usize::from(id.saturating_sub(621).min(10)),
        Kind::Cart => 1,
        Kind::ChestCart => 2,
        Kind::FurnaceCart => 3,
        Kind::HopperCart { .. } => 4,
        Kind::TntCart => 26,
        Kind::CommandCart => 27,
        Kind::SpawnerCart { .. } => 28,
    };
    if kind.boat()
        && let Some(stroke) = stroke
    {
        paddles(
            mesh,
            rustcraft_voxel::vehicles::VehicleView {
                kind,
                at: p,
                yaw,
                id: 0,
            },
            stroke,
        );
    }
    if kind.boat() && stroke.is_none() {
        fleet::stow(mesh, kind, p, yaw);
    }
    let model = MODELS[index].get_or_init(|| {
        let mut vertices = Vec::new();
        build_vehicle(&mut vertices, kind);
        let lid = if matches!(kind, Kind::ChestBoat(_) | Kind::ChestCart) {
            Some(chest_cargo(&mut vertices, kind))
        } else {
            load_cargo(&mut vertices, kind);
            None
        };
        Model { vertices, lid }
    });
    // Fleet measures yaw from +Z toward +X with dx.atan2(dz).
    // The hull and cargo fronts already face +Z in model space.
    let turn = glam::Quat::from_rotation_y(yaw);
    let center = glam::Vec3::from(p);
    let swing = glam::Quat::from_rotation_x(-angle);
    mesh.extend(model.vertices.iter().enumerate().map(|(i, v)| {
        let mut point = glam::Vec3::from(v.pos);
        if let Some((start, pivot)) = model.lid
            && i >= start
        {
            point = pivot + swing * (point - pivot);
        }
        Vertex {
            pos: (center + turn * point).to_array(),
            ..*v
        }
    }));
}

pub(crate) fn cart_top(kind: Kind) -> f32 {
    fleet::CART_FLOOR + cargo(kind).map_or(0., |(_, size)| size[1])
}

pub(crate) fn cargo(kind: Kind) -> Option<(Block, [f32; 3])> {
    match kind {
        Kind::ChestBoat(_) => Some((Block::Chest, [0.61, 0.568, 0.576])),
        Kind::ChestCart => Some((Block::Chest, [0.706, 0.72, 0.708])),
        Kind::TntCart => Some((Block::Tnt, [0.72, 0.79, 0.72])),
        Kind::CommandCart => Some((Block::CommandBlock, [0.7, 0.7, 0.7])),
        Kind::SpawnerCart { .. } => Some((Block::Spawner, [0.72; 3])),
        Kind::FurnaceCart => Some((Block::Furnace, [0.69, 0.73, 0.7])),
        Kind::HopperCart { .. } => Some((Block::Hopper, [0.658, 0.52, 0.658])),
        Kind::Boat | Kind::WoodBoat(_) | Kind::Cart => None,
    }
}

// Build both pieces in texel space, then stretch to the cargo box. The
// model-local hinge follows the hull during turns, even on curved rails.
fn chest_cargo(mesh: &mut Vec<Vertex>, kind: Kind) -> (usize, glam::Vec3) {
    use crate::terrain::{MINIATURE, chests};
    use glam::{Vec3, vec3};
    let (_, size) = cargo(kind).unwrap();
    let scale = Vec3::from(size) / 14.;
    let center = if kind.boat() {
        vec3(0., 0.182 + size[1] * 0.5, -0.344)
    } else {
        Vec3::Y * (fleet::CART_FLOOR + size[1] * 0.5)
    };
    let transform = |v| center + (v - vec3(8., 7., 8.)) * scale;
    let mut lid = None;
    chests::panels(Block::Chest, |panel| {
        if panel.lid {
            lid.get_or_insert(mesh.len());
        }
        for i in [0, 1, 2, 0, 2, 3] {
            let mut v = Vertex {
                pos: panel.points[i],
                color: panel
                    .color
                    .map(|c| c * (1. - 0.115 * f32::from(panel.shade))),
                tile: u32::MAX,
            };
            if panel.tile != 511 {
                v.project_face(panel.axis);
                v.tile = panel.tile | MINIATURE | crate::terrain::BRIGHT;
            }
            v.pos = transform(Vec3::from(v.pos)).to_array();
            mesh.push(v);
        }
    });
    (lid.unwrap(), transform(vec3(8., 8., 1.)))
}

fn load_cargo(mesh: &mut Vec<Vertex>, kind: Kind) {
    // Fit the complete block to the inside of the cart, sitting on the floor.
    let Some((block, dimensions)) = cargo(kind) else {
        return;
    };
    let start = mesh.len();
    if kind.hopper() || matches!(kind, Kind::SpawnerCart { .. }) {
        // Model the cage directly, since no spawner item belongs
        // in the inventory. The hopper uses its open funnel here too.
        crate::avatars::miniature_block(mesh, [0.; 3], 0., block, None);
    } else {
        crate::avatars::miniature(
            mesh,
            [0.; 3],
            0.,
            rustcraft_survival::Stack::one(block.launch_id()),
        );
    }
    let load = &mut mesh[start..];
    let extent = load.iter().fold(glam::Vec3::ZERO, |edge, v| {
        edge.max(glam::Vec3::from(v.pos).abs())
    });
    let stretch = glam::Vec3::from(dimensions) * 0.5 / extent;
    let center = glam::Vec3::Y * (fleet::CART_FLOOR + dimensions[1] * 0.5);
    for v in load {
        v.pos = (center + glam::Vec3::from(v.pos) * stretch).to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cart_axles_follow_the_ramp_in_both_directions_through_both_seams() {
        use glam::{Quat, Vec3};
        use rustcraft_voxel::vehicles::VehicleView;
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
        for along_x in [false, true] {
            let read = |[x, y, z]: [i32; 3]| {
                let (lane, i) = if along_x { (z, x) } else { (x, z) };
                if lane != 0 {
                    return Block::Air;
                }
                let floor = 70 + i32::from(i > 0);
                if y == floor {
                    Block::Rail
                } else if y < floor {
                    Block::Stone
                } else {
                    Block::Air
                }
            };
            let height = |z: f32| 70.14 + z.clamp(0., 1.);
            for i in -10..=30 {
                let z = i as f32 / 20.;
                for sign in [1., -1.] {
                    let yaw =
                        if along_x { FRAC_PI_2 } else { 0. } + if sign < 0. { PI } else { 0. };
                    let at = if along_x {
                        [z, height(z), 0.5]
                    } else {
                        [0.5, height(z), z]
                    };
                    let view = VehicleView {
                        id: 1,
                        kind: Kind::Cart,
                        at,
                        yaw,
                    };
                    let pose = TrackPose::sample(view, read);
                    if (0.3..=0.7).contains(&z) {
                        assert!(
                            (pose.pitch - sign * FRAC_PI_4).abs() < 0.001,
                            "{z} {pose:?}"
                        );
                    }
                    let turn = Quat::from_rotation_y(yaw);
                    for end in [-AXLE, AXLE] {
                        let point = Vec3::from(at) + turn * Vec3::Z * end;
                        let mut wheel = [Vertex {
                            pos: point.to_array(),
                            tile: 0,
                            color: [0.; 3],
                        }];
                        pose.place(&mut wheel, at, yaw);
                        let [x, y, w] = wheel[0].pos;
                        let contact = height(if along_x { x } else { w });
                        assert!((y - contact).abs() < 0.005, "{z} {pose:?} {y} {contact}");
                    }
                }
            }
        }
    }

    #[test]
    fn spawner_cart_carries_a_full_cage_without_an_inventory_item() {
        for egg in [None, Some(172)] {
            let kind = Kind::SpawnerCart { egg };
            let mut mesh = Vec::new();
            load_cargo(&mut mesh, kind);
            assert!(!mesh.is_empty());
            assert!(mesh.iter().all(|v| v.pos.into_iter().all(f32::is_finite)));
            let low = mesh.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
            let high = mesh
                .iter()
                .map(|v| v.pos[1])
                .fold(f32::NEG_INFINITY, f32::max);
            assert!((low - fleet::CART_FLOOR).abs() < 0.001 && (high - low - 0.72).abs() < 0.001);
            assert_eq!(kind.item(), Kind::Cart.item());
        }
    }

    #[test]
    fn cargo_and_open_lids_share_the_grade_with_the_axles() {
        use glam::{Quat, Vec3};
        let yaw = -std::f32::consts::FRAC_PI_2;
        let at = [0.5, 70.64, 0.5];
        let turn = Quat::from_rotation_y(yaw);
        for kind in [
            Kind::Cart,
            Kind::ChestCart,
            Kind::HopperCart { enabled: true },
            Kind::FurnaceCart,
            Kind::SpawnerCart { egg: Some(172) },
        ] {
            {
                let mut mesh = Vec::new();
                moving_vehicle(&mut mesh, at, yaw, kind, 1.1, None);
                let pose = TrackPose {
                    pitch: -0.78,
                    lift: 0.,
                };
                let flat = mesh.clone();
                pose.place(&mut mesh, at, yaw);
                for (a, b) in mesh.iter().zip(&flat) {
                    let p = turn.conjugate() * (Vec3::from(a.pos) - Vec3::from(at));
                    let q = turn.conjugate() * (Vec3::from(b.pos) - Vec3::from(at));
                    assert!((Quat::from_rotation_x(pose.pitch) * p).abs_diff_eq(q, 1e-5));
                }
            }
        }
    }

    #[test]
    fn chest_vehicle_hinges_keep_their_bases_fixed_as_the_hull_turns() {
        for kind in (621..=631).map(Kind::ChestBoat).chain([Kind::ChestCart]) {
            for yaw in [0., 0.7, 3.] {
                let (mut closed, mut open) = (Vec::new(), Vec::new());
                vehicle(&mut closed, [0.; 3], yaw, kind);
                open_vehicle(&mut open, [0.; 3], yaw, kind, std::f32::consts::FRAC_PI_2);
                let mut chest = Vec::new();
                let (start, _) = chest_cargo(&mut chest, kind);
                let split = open.len() - (chest.len() - start);
                for (a, b) in open[..split].iter().zip(&closed) {
                    assert_eq!(a.pos, b.pos);
                }
                let hinge = closed[split..]
                    .iter()
                    .zip(&open[split..])
                    .filter(|(a, b)| {
                        glam::Vec3::from(a.pos).abs_diff_eq(glam::Vec3::from(b.pos), 1e-5)
                    })
                    .count();
                assert!(hinge >= 2, "the lid must stay attached to the base");
                assert!(open[split..].iter().any(|v| v.pos[1] > 0.9));
            }
        }
    }

    #[test]
    fn cargo_and_paddles_stay_attached_through_a_turn() {
        use glam::{Quat, Vec3};
        for kind in (621..=631)
            .map(Kind::ChestBoat)
            .chain((632..=641).map(Kind::WoodBoat))
            .chain([
                Kind::Boat,
                Kind::Cart,
                Kind::ChestCart,
                Kind::FurnaceCart,
                Kind::HopperCart { enabled: true },
            ])
        {
            let mesh = |yaw, phase: Option<f32>| {
                let mut out = Vec::new();
                moving_vehicle(
                    &mut out,
                    [0.; 3],
                    yaw,
                    kind,
                    1.,
                    phase.map(|angle| [angle; 2]),
                );
                out
            };

            {
                let start = mesh(0., Some(0.));
                assert!(!start.is_empty());
                let angle = 1.52;
                for stroke in [None, Some(0.)] {
                    let start = mesh(0., stroke);
                    let end = mesh(angle, stroke);
                    assert_eq!(start.len(), end.len());
                    for (a, b) in start.iter().zip(&end) {
                        let v = Quat::from_rotation_y(angle) * Vec3::from(a.pos);
                        assert!(v.abs_diff_eq(b.pos.into(), 1e-5));
                        assert_eq!(a.tile, b.tile);
                    }
                }
                let catch = mesh(0., Some(std::f32::consts::FRAC_PI_2));
                let blades = if !kind.boat() {
                    0
                } else {
                    2 * fleet::OAR_VERTICES
                };
                assert_eq!(start.len(), catch.len());
                for (i, (a, b)) in start.iter().zip(catch).enumerate() {
                    assert_eq!(a.pos != b.pos, i < blades);
                }
            }
        }
    }

    #[test]
    fn turning_moves_only_the_active_blade_and_catches_survive_missed_packets() {
        let mut phases = super::Rowing::default();
        assert!(!phases.advance(rustcraft_voxel::vehicles::Paddles::Left, 1));
        assert!(phases.advance(rustcraft_voxel::vehicles::Paddles::Forward, 1));
        assert!(phases.advance(rustcraft_voxel::vehicles::Paddles::Right, 2));
        assert_eq!(phases.angles(), [0., 3. * std::f32::consts::TAU / 16.]);
        {
            let mesh = |angles| {
                let mut out = Vec::new();
                moving_vehicle(&mut out, [0.; 3], 1.27, Kind::Boat, 0., Some(angles));
                out
            };
            let idle = mesh([0.; 2]);
            let turning = mesh(phases.angles());
            let blade = fleet::OAR_VERTICES;
            for (i, (a, b)) in idle.into_iter().zip(turning).enumerate() {
                assert_eq!(a.pos != b.pos, (blade..2 * blade).contains(&i));
            }
        }
    }

    #[test]
    fn vehicles_keep_their_extents_and_show_one_forward_cargo_face() {
        use glam::Vec3;
        for (kind, height, length, tile) in [
            (Kind::Boat, 0.56, 0.8, None),
            (Kind::ChestBoat(621), 0.75, 0.8, None),
            (Kind::ChestBoat(631), 0.75, 0.8, None),
            (Kind::Cart, 0.562, 0.49, None),
            (
                Kind::ChestCart,
                0.882,
                0.49,
                Some(crate::textures::chests::tile(Block::Chest, 0)),
            ),
            (Kind::FurnaceCart, 0.892, 0.49, Some(61 * 3)),
        ] {
            // Project onto the world heading used by Fleet, including
            // diagonal steering and the midpoints of rail bends.
            for [dx, dz] in [
                [0., 1.],
                [1., 0.],
                [1., 1.],
                [-3., 4.],
                [3., -4.],
                [-1., -1.],
            ] {
                let forward = Vec3::new(dx, 0., dz).normalize();
                let right = Vec3::Y.cross(forward);
                let at = Vec3::new(3., 4., -3.);
                let mut mesh = Vec::new();
                vehicle(&mut mesh, at.to_array(), dx.atan2(dz), kind);
                let mut low = Vec3::splat(f32::INFINITY);
                let mut high = -low;
                let mut front = 0;
                for v in mesh {
                    let offset = Vec3::from(v.pos) - at;
                    let p = Vec3::new(offset.dot(right), offset.y, offset.dot(forward));
                    assert!(p.is_finite());
                    low = low.min(p);
                    high = high.max(p);
                    if tile == Some(crate::terrain::tile_index(v.tile)) {
                        front += 1;
                        assert!(p.z > 0.3, "{kind:?} facing {forward:?}");
                    }
                }
                if kind.boat() {
                    // Stowed blades project out over both gunwales. Keep the
                    // tips above the water and within reach of the seat.
                    assert!((0.95..1.10).contains(&high.x) && (high.x + low.x).abs() < 0.00001);
                    assert!(low.y.abs() < 0.00001 && (low.z + length).abs() < 0.00001);
                    assert!((high.z - length).abs() < 0.00001);
                    assert!((height - high.y).abs() < 0.01);
                } else {
                    assert!(low.abs_diff_eq(Vec3::new(-0.5, 0., -length), 0.00001));
                    assert!(high.abs_diff_eq(Vec3::new(0.5, height, length), 0.00001));
                }
                assert_eq!(front, if tile.is_some() { 6 } else { 0 });
            }
        }
    }

    #[test]
    fn dust_meets_flat_neighbors_at_the_foot_of_each_step() {
        for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            let mut mesh = Vec::new();
            device(&mut mesh, [0.; 3], Block::RedstoneWire, |p| {
                if p == [dx, 0, dz] {
                    Block::LitWire
                } else {
                    Block::Air
                }
            });
            let extent = mesh
                .iter()
                .map(|v| (v.pos[0] - 0.5) * dx as f32 + (v.pos[2] - 0.5) * dz as f32)
                .fold(0.0_f32, f32::max);
            assert!((extent - 0.5).abs() < 1e-5);
        }
    }

    #[test]
    fn both_axles_cover_the_running_surfaces_of_the_track() {
        use glam::Vec3;
        let bounds = |part: &[Vertex; 36]| {
            part.iter().map(|v| Vec3::from(v.pos)).fold(
                (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                |(lo, hi), p| (lo.min(p), hi.max(p)),
            )
        };
        for kind in [Kind::Cart, Kind::ChestCart, Kind::FurnaceCart] {
            let mut cart = Vec::new();
            // Fleet places the bottom of each wheel at this height.
            vehicle(&mut cart, [0., 0.14, 0.], 0., kind);
            let wheels: Vec<_> = cart
                .as_chunks::<36>()
                .0
                .iter()
                .map(bounds)
                .filter(|(lo, _)| (lo.y - 0.14).abs() < 1e-5)
                .collect();
            assert_eq!(wheels.len(), 4);
            for block in [Block::Rail, Block::PoweredRail, Block::DetectorRail] {
                let mut track = Vec::new();
                device(&mut track, [-0.5, 0., -0.5], block, |_| Block::Air);
                // Both steel and brass runners span a full track cell.
                let runners = track
                    .as_chunks::<36>()
                    .0
                    .iter()
                    .map(bounds)
                    .filter(|(lo, hi)| hi.z - lo.z > 0.99);
                assert_eq!(runners.clone().count(), 2);
                for (a, b) in runners {
                    for end in [-1., 1.] {
                        assert!(
                            wheels.iter().any(|(lo, hi)| {
                                lo.x <= a.x
                                    && hi.x >= b.x
                                    && end * lo.z > 0.
                                    && (0. ..0.04).contains(&(lo.y - b.y))
                            }),
                            "{kind:?} on {block:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rail_and_wire_gaps_stay_open_in_the_portable_model() {
        let covered = |b: Block, x: f32, z: f32| {
            // Test each face separately. A row of six exposed pin heads
            // must not count as one solid box across the open ties.
            portable(b).as_chunks::<6>().0.iter().any(|part| {
                [(0, x), (2, z)].into_iter().all(|(axis, p)| {
                    part.iter().any(|v| v.pos[axis] <= p) && part.iter().any(|v| v.pos[axis] >= p)
                })
            })
        };
        for b in [Block::Rail, Block::PoweredRail, Block::DetectorRail] {
            assert!(covered(b, 0.3, 0.15));
            assert!(covered(b, 0.21, 0.));
            assert!(!covered(b, 0.21, 0.15));
        }
        for b in [Block::PoweredRail, Block::ActiveRail] {
            assert!(covered(b, 0.135, 0.225));
            assert!(!covered(b, 0., 0.225));
        }
        for b in [Block::DetectorRail, Block::ActiveDetectorRail] {
            assert!(!covered(b, 0.135, 0.225));
            assert!(covered(b, 0., 0.225));
        }
        assert!(covered(Block::RedstoneWire, 0.23, 0.));
        assert!(!covered(Block::RedstoneWire, 0.23, 0.23));
    }

    #[test]
    fn depressed_surfaces_still_read_from_above() {
        // Looking down the face can hide most of the change in height.
        let brightness = |block| {
            portable(block)
                .iter()
                .map(|v| {
                    let [r, g, b] = v.color;
                    0.3 * r + 0.59 * g + 0.11 * b
                })
                .fold(0., f32::max)
        };
        for (up, down) in [
            (Block::StoneButton, Block::DownButton),
            (Block::StonePlate, Block::DownStonePlate),
        ] {
            assert!(brightness(up) - brightness(down) > 0.1, "{up:?}");
        }
    }

    #[test]
    fn mounted_controls_touch_their_support_and_fit_inside_selection() {
        let mut count = 0;
        for &b in Block::ALL {
            if !matches!(b.launch_id(), 69 | 77) || b.control_turn().is_none() {
                continue;
            }
            let bounds = rustcraft_voxel::shape::at(b, [Block::Air; 4], false).parts()[0];
            let mut mesh = Vec::new();
            device(&mut mesh, [0.; 3], b, |_| Block::Air);
            let mut touches = false;
            for v in mesh {
                for (axis, offset) in b.support().unwrap().into_iter().enumerate() {
                    let x = v.pos[axis] * 16.;
                    assert!(
                        x >= f32::from(bounds.min[axis]) - 1e-4
                            && x <= f32::from(bounds.max[axis]) + 1e-4,
                        "{b:?} {axis} {x}"
                    );
                    touches |=
                        offset == -1 && x.abs() < 1e-4 || offset == 1 && (x - 16.).abs() < 1e-4;
                }
            }
            assert!(touches, "{b:?}");
            count += 1;
        }
        assert_eq!(count, 48);
    }

    #[test]
    fn repeater_posts_follow_the_line_and_the_arrow_points_to_the_output() {
        for face @ [dx, _, dz] in [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]] {
            for powered in [false, true] {
                let b = Block::repeater(face, powered);
                let mut mesh = Vec::new();
                device(&mut mesh, [0.; 3], b, |_| Block::Air);
                let mut posts = [false; 2];
                let mut marker = [0.0_f32; 2];
                for v in mesh {
                    let [x, y, z] = v.pos;
                    let (x, z) = (x - 0.5, z - 0.5);
                    let along = x * dx as f32 + z * dz as f32;
                    let across = (x * dz as f32 - z * dx as f32).abs();
                    let end = usize::from(along > 0.);
                    if y > 0.3 {
                        assert!(across < 0.1 && along.abs() > 0.15, "{b:?}");
                        assert_eq!(v.color[0] > 0.8, powered, "{b:?}");
                        posts[end] = true;
                    } else if y > 0.12 && along.abs() < 0.1 {
                        marker[end] = marker[end].max(across);
                    }
                }
                assert_eq!(posts, [true; 2], "{b:?}");
                assert!(marker[0] > marker[1] && marker[1] > 0., "{b:?} {marker:?}");
            }
        }
    }

    #[test]
    fn switches_read_by_shape_without_relying_on_color() {
        let tip = |b| {
            portable(b)
                .iter()
                .max_by(|a, b| a.pos[1].total_cmp(&b.pos[1]))
                .unwrap()
                .pos
        };
        assert!(tip(Block::Lever)[0] < -0.15);
        assert!(tip(Block::OnLever)[0] > 0.15);
        assert!(tip(Block::StoneButton)[1] > tip(Block::StonePlate)[1]);
        assert!(tip(Block::DownButton)[1] < tip(Block::StoneButton)[1]);
        assert!(tip(Block::StandingSign)[1] > tip(Block::WallSign)[1]);
        for block in [Block::Repeater, Block::PoweredRepeater] {
            for side in [-1., 1.] {
                assert!(
                    portable(block)
                        .iter()
                        .any(|v| v.pos[1] > 0.12 && v.pos[2] * side > 0.2)
                );
            }
        }
    }
}

#[test]
fn command_cart_renders_a_controller_in_the_open_chassis() {
    let mut mesh = Vec::new();
    build_vehicle(&mut mesh, Kind::CommandCart);
    assert!(!mesh.is_empty());
    assert_eq!(
        cargo(Kind::CommandCart),
        Some((Block::CommandBlock, [0.7; 3]))
    );
}
