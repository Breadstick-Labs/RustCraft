use crate::{avatars::cuboid, terrain::Vertex};
use rustcraft_voxel::{Block, vehicles::VehicleKind as Kind};

pub(crate) mod dust;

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
        }
        mesh
    })
}

// Slightly vary the timber between ties. The running surface keeps
// the same steel through straight sections and curves.
const SLEEPERS: [[f32; 3]; 3] = [[0.44, 0.29, 0.17], [0.39, 0.25, 0.15], [0.46, 0.31, 0.18]];
const STEEL: [f32; 3] = [0.59, 0.64, 0.67];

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
            cuboid(
                mesh,
                mid,
                (-dx).atan2(dz),
                [0.; 3],
                [half_width, 0.025, dx.hypot(dz) * 0.5],
                color,
            );
        };
        for (i, sleeper) in SLEEPERS.into_iter().enumerate() {
            let angle = (i as f32 + 0.5) * FRAC_PI_2 / 3.;
            beam(
                bend.point(angle, 0.09),
                bend.point(angle, 0.91),
                0.035,
                0.055,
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
        211 => {
            // Four insulated crossbars around a continuous dark bus make
            // the activator distinct from gold rails and detector plates.
            part(
                [0.5, 0.037, 0.5],
                [0.0625, 0.027, 0.495],
                [0.255, 0.127, 0.085],
            );
            for z in [0.105, 0.37, 0.63, 0.895] {
                part([0.5, 0.033, z], [0.48, 0.033, 0.071], SLEEPERS[1]);
                part([0.5, 0.08, z], [0.31, 0.017, 0.064], red);
                part(
                    [0.5, 0.099, z],
                    [0.105, 0.01, 0.058],
                    if powered { ember } else { [0.64, 0.415, 0.286] },
                );
            }
            for x in [0.18, 0.82] {
                part([x, 0.083, 0.5], [0.069, 0.039, 0.5], STEEL);
                part(
                    [x - 0.029, 0.126, 0.5],
                    [0.027, 0.005, 0.5],
                    [0.77, 0.8, 0.78],
                );
            }
        }
        27 | 28 | 66 => {
            for (z, sleeper) in [0.16, 0.49, 0.82].into_iter().zip(SLEEPERS) {
                part([0.5, 0.035, z], [0.47, 0.035, 0.07], sleeper);
            }
            for x in [0.2, 0.8] {
                part(
                    [x, 0.082, 0.5],
                    [0.04, 0.025, 0.5],
                    if b.launch_id() == 27 {
                        [0.89, 0.68, 0.26]
                    } else {
                        STEEL
                    },
                );
            }
            if b.launch_id() == 27 {
                // Two conductors joined by a brass bridge. Keep the center
                // open between the sleepers even when the rail lights up.
                for x in [0.368, 0.632] {
                    part([x, 0.085, 0.5], [0.052, 0.02, 0.42], red);
                }
                part(
                    [0.5, 0.108, 0.49],
                    [0.192, 0.007, 0.054],
                    [0.96, 0.74, 0.33],
                );
            } else if b.launch_id() == 28 {
                // A separate, square contact makes a detector readable by
                // shape next to a powered rail at the same light level.
                part([0.5, 0.078, 0.5], [0.048, 0.013, 0.38], red);
                part([0.5, 0.085, 0.5], [0.20, 0.015, 0.20], [0.72, 0.76, 0.76]);
                part([0.5, 0.107, 0.5], [0.135, 0.008, 0.135], red);
            }
        }
        55 => dust::placed(mesh, p, powered, b.is_wire_dot(), read),
        69 => {
            part([0.5, 0.052, 0.5], [0.28, 0.052, 0.22], [0.31, 0.34, 0.37]);
            part([0.5, 0.12, 0.5], [0.25, 0.024, 0.19], [0.63, 0.65, 0.64]);
            part([0.5, 0.166, 0.5], [0.095, 0.062, 0.093], [0.23, 0.26, 0.29]);
            let on = b.control_powered();
            let start = mesh.len();
            cuboid(
                mesh,
                [0.; 3],
                0.,
                [0., 0.185, 0.],
                [0.052, 0.185, 0.052],
                [0.73, 0.50, 0.29],
            );
            let grip = if mount.is_some() { 0.07 } else { 0.072 };
            cuboid(
                mesh,
                [0.; 3],
                0.,
                [0., 0.397, 0.],
                [grip, 0.07, grip],
                if on { red } else { [0.41, 0.24, 0.16] },
            );
            let tilt = glam::Quat::from_rotation_z(if on { -0.57 } else { 0.57 });
            let pivot = glam::Vec3::from(origin) + glam::Vec3::new(0.5, 0.173, 0.5);
            for v in &mut mesh[start..] {
                v.pos = (pivot + tilt * glam::Vec3::from(v.pos)).to_array();
            }
        }
        70 | 77 => {
            let down = b == Block::DownStonePlate || b.control_powered();
            let button = b.launch_id() == 77;
            let [w, d] = if mount.is_some() {
                [0.1875, 0.125]
            } else if button {
                [0.1875, 0.157]
            } else {
                [0.45, 0.45]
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
            // At grazing angles a few hundredths of a block are hard to
            // see. Darken the face in its socket and expose a warm rim.
            let rim = if down {
                [0.56, 0.24, 0.16]
            } else {
                [0.31, 0.34, 0.37]
            };
            let shade = if down { 0.74 } else { 1. };
            part([0.5, h * 0.7, 0.5], [w, h * 0.7, d], rim);
            let stone = if button {
                [0.70, 0.72, 0.70]
            } else {
                [0.59, 0.61, 0.60]
            };
            part(
                [0.5, h * 1.7, 0.5],
                [w - 0.02, h * 0.3, d - 0.02],
                stone.map(|v| v * shade),
            );
        }
        93 | 94 => {
            part([0.5, 0.036, 0.5], [0.47, 0.036, 0.47], [0.36, 0.38, 0.41]);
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
            on_axis(0., 0.118, [0.035, 0.006, 0.39], red);
            // A stepped arrow points from the rear post to the output.
            // Legacy states have no visible facing and keep the plain stripe.
            if output.is_some() {
                for (along, width) in [(-0.0625, 0.1875), (0., 0.125), (0.0625, 0.0625)] {
                    on_axis(along, 0.124, [width, 0.012, 0.03125], ember);
                }
            }
            for along in [-0.23, 0.23] {
                on_axis(along, 0.18, [0.049, 0.067, 0.049], [0.49, 0.30, 0.18]);
                on_axis(
                    along,
                    0.286,
                    [0.078, 0.05, 0.078],
                    if powered { [1., 0.38, 0.12] } else { red },
                );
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
        0.337,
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
        let first = mesh.len();
        let mut piece = |along, half, tint| {
            cuboid(mesh, [0.; 3], 0., [0., 0., along], half, tint);
        };
        piece(0.38, [0.024, 0.025, 0.455], [0.78, 0.5, 0.25]);
        piece(0.96, [0.092, 0.026, 0.19], [0.95, 0.68, 0.35]);

        let hand = waist + turn * grip;
        for v in &mut mesh[first..] {
            v.pos = (hand + orient * Vec3::from(v.pos)).to_array();
        }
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
        // Empty craft carry their oars along the rails. Keep them within
        // the item preview bounds; the same pair deploys at the helm.
        let raft = matches!(kind, Kind::WoodBoat(641) | Kind::ChestBoat(631));
        let (x, y) = if raft { (0.432, 0.201) } else { (0.481, 0.27) };
        for side in [-1., 1.] {
            cuboid(
                mesh,
                p,
                -yaw,
                [x * side, y, 0.105],
                [0.018, 0.019, 0.46],
                [0.83, 0.55, 0.29],
            );
            let blade = if raft {
                [0.064, 0.020, 0.155]
            } else {
                [0.018, 0.075, 0.155]
            };
            cuboid(
                mesh,
                p,
                -yaw,
                [x * side, y, -0.393],
                blade,
                [0.97, 0.71, 0.37],
            );
        }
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

pub(crate) fn cargo(kind: Kind) -> Option<(Block, [f32; 3])> {
    match kind {
        Kind::ChestBoat(_) => Some((Block::Chest, [0.52, 0.45, 0.49])),
        Kind::ChestCart => Some((Block::Chest, [0.62, 0.50, 0.66])),
        Kind::TntCart => Some((Block::Tnt, [0.7, 0.7, 0.7])),
        Kind::CommandCart => Some((Block::CommandBlock, [0.7, 0.7, 0.7])),
        Kind::SpawnerCart { .. } => Some((Block::Spawner, [0.72; 3])),
        Kind::FurnaceCart => Some((Block::Furnace, [0.64, 0.52, 0.68])),
        Kind::HopperCart { .. } => Some((Block::Hopper, [0.75, 0.58, 0.75])),
        Kind::Boat | Kind::WoodBoat(_) | Kind::Cart => None,
    }
}

fn build_vehicle(mesh: &mut Vec<Vertex>, kind: Kind) {
    let mut part = |offset, half, color| cuboid(mesh, [0.; 3], 0., offset, half, color);
    if kind.boat() {
        let hull = if let Kind::WoodBoat(id) = kind {
            crate::item_art::chest_wood(id.saturating_sub(10)).map(|v| v as f32 / 255.)
        } else if let Kind::ChestBoat(id) = kind {
            crate::item_art::chest_wood(id).map(|v| v as f32 / 255.)
        } else {
            [0.62, 0.36, 0.18]
        };
        let keel = [0.39, 0.215, 0.13];
        if matches!(kind, Kind::WoodBoat(641) | Kind::ChestBoat(631)) {
            for i in -3..=3 {
                let shade = if i % 2 == 0 { 1.0 } else { 0.86 };
                part(
                    [i as f32 / 7., 0.08, 0.],
                    [0.069, 0.08, 0.8],
                    hull.map(|v| v * shade),
                );
            }
            for z in [-0.55, 0.55] {
                part([0., 0.164, z], [0.5, 0.012, 0.035], keel);
            }

            return;
        }
        let rail = [0.83, 0.57, 0.29];
        // The keel doubles as the lower plank on both ends, inset just
        // below the honey-colored course so the seam catches light.
        part([0., 0.06, 0.], [0.39, 0.06, 0.787], keel);
        for (x, shade) in [(-0.25, 0.93), (0., 1.), (0.25, 0.88)] {
            part([x, 0.13, 0.], [0.12, 0.01, 0.60], hull.map(|v| v * shade));
        }
        for sign in [-1., 1.] {
            // Step in at the bow and stern and leave room for the rider.
            part([0., 0.23, sign * 0.70], [0.396, 0.115, 0.10], hull);
            part([0., 0.37, sign * 0.70], [0.41, 0.03, 0.10], rail);
            part([sign * 0.403, 0.15, 0.], [0.033, 0.09, 0.60], keel);
            part([sign * 0.432, 0.277, 0.], [0.05, 0.068, 0.60], hull);
            part([sign * 0.444, 0.372, 0.], [0.056, 0.028, 0.60], rail);
        }
        let view = rustcraft_voxel::vehicles::VehicleView {
            kind,
            at: [0.; 3],
            yaw: 0.,
            id: 0,
        };
        for index in 0..kind.seat_count() {
            let z = view.seat(index).unwrap()[2];
            part(
                [0., 0.249, z],
                [0.393, 0.026, 0.117],
                hull.map(|c| c * 0.91),
            );
        }
        return;
    }

    let chassis = [0.23, 0.27, 0.30];
    let plate = [0.50, 0.57, 0.61];
    let lip = [0.78, 0.83, 0.82];
    let tire = [0.14, 0.16, 0.19];
    part([0., 0.15, 0.], [0.403, 0.05, 0.426], chassis);
    for side in [-1., 1.] {
        part([side * 0.427, 0.255, 0.], [0.045, 0.091, 0.406], plate);
        part(
            [0., 0.255, side * 0.441],
            [0.472, 0.091, 0.035],
            [0.55, 0.61, 0.64],
        );
        part([side * 0.44, 0.373, 0.], [0.06, 0.027, 0.49], lip);
        part([0., 0.373, side * 0.44], [0.38, 0.027, 0.05], lip);

        for end in [-1., 1.] {
            // The tire spans the runner at ±0.30. Set the hub into its
            // outer face so it remains visible below the chassis.
            part(
                [side * 0.32, 0.096, end * AXLE],
                [0.073, 0.096, 0.099],
                tire,
            );
            part(
                [side * 0.422, 0.079, end * AXLE],
                [0.039, 0.043, 0.044],
                STEEL,
            );
            part(
                [end * 0.295, 0.268, side * 0.481],
                [0.032, 0.03, 0.009],
                lip,
            );
        }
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
        vec3(0., 0.40, -0.39)
    } else {
        Vec3::Y * 0.36
    };
    let transform = |v| center + (v - vec3(8., 7., 8.)) * scale;
    let mut lid = None;
    chests::panels(Block::Chest, |panel| {
        if panel.lid {
            lid.get_or_insert(mesh.len());
        }
        for i in [0, 1, 2, 0, 2, 3] {
            let mut v = Vertex {
                pos: panel.points[i].map(f32::from),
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
    // Fit the real block and its selected texture pack to the old cargo box.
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
    for v in load {
        v.pos = (glam::Vec3::Y * 0.36 + glam::Vec3::from(v.pos) * stretch).to_array();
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
            assert!(low.abs() < 0.001 && (high - 0.72).abs() < 0.001);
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
                let split = open.len() - 36;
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
                let blades = if !kind.boat() { 0 } else { 144 };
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
            let blade = 72;
            for (i, (a, b)) in idle.into_iter().zip(turning).enumerate() {
                assert_eq!(a.pos != b.pos, (blade..2 * blade).contains(&i));
            }
        }
    }

    #[test]
    fn vehicles_keep_their_extents_and_show_one_forward_cargo_face() {
        use glam::Vec3;
        for (kind, height, length, tile) in [
            (Kind::Boat, 0.4, 0.8, None),
            (Kind::ChestBoat(621), 0.625, 0.8, None),
            (Kind::ChestBoat(631), 0.625, 0.8, None),
            (Kind::Cart, 0.4, 0.49, None),
            (
                Kind::ChestCart,
                0.61,
                0.49,
                Some(crate::textures::chests::tile(Block::Chest, 0)),
            ),
            (Kind::FurnaceCart, 0.62, 0.49, Some(61 * 3)),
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
                assert!(low.abs_diff_eq(Vec3::new(-0.5, 0., -length), 0.00001));
                assert!(high.abs_diff_eq(Vec3::new(0.5, height, length), 0.00001));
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
            portable(b).as_chunks::<36>().0.iter().any(|part| {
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
