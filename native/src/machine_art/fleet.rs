//! Static pieces of the cached craft models, with the same grain and
//! species pigments as the placed planks. +Z is forward on the tracks.
use super::{AXLE, Kind, cuboid};
use crate::{
    item_art::{chest_wood, panels::Panel},
    terrain::{BRIGHT, MINIATURE, Vertex, face_tile},
};
use glam::{Quat, Vec3};

fn chest_id(kind: Kind) -> u16 {
    match kind {
        Kind::WoodBoat(id) => id.saturating_sub(10),
        Kind::ChestBoat(id) => id,
        _ => 621,
    }
}
fn wood(kind: Kind, gain: f32) -> [f32; 3] {
    chest_wood(chest_id(kind)).map(|channel| f32::from(channel) * (gain / 255.))
}

fn piece(mesh: &mut Vec<Vertex>, at: [f32; 3], half: [f32; 3], tint: [f32; 3]) -> &mut [Vertex] {
    let start = mesh.len();
    cuboid(mesh, [0.; 3], 0., at, half, tint);
    &mut mesh[start..]
}

// Follow the long axis of each timber, including the floor. Crop short
// sides to their height in texels instead of squeezing 16 rows into a rail.
fn plank(mesh: &mut Vec<Vertex>, at: [f32; 3], half: [f32; 3], kind: Kind, gain: f32) {
    let tint = wood(kind, gain);
    // Only the first ten species have hulls. The raft uses lashed stems.
    let species = usize::from(chest_id(kind).saturating_sub(621).min(9));
    let tile = face_tile(rustcraft_voxel::wood::ALL[species].planks, 0);
    let end_to_end = half[2] > half[0];
    for (face, quad) in piece(mesh, at, half, tint)
        .as_chunks_mut::<6>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (u, v) = match face / 2 {
            0 => (2, 1),
            1 if end_to_end => (2, 0),
            1 => (0, 2),
            _ => (0, 1),
        };
        for vert in quad {
            let from_min = |i: usize| (vert.pos[i] - at[i] + half[i]) / (2. * half[i]);
            let length = (32. * half[u]).round().clamp(1., 16.);
            let rows = (32. * half[v]).round().clamp(1., 16.);
            let uv = [from_min(u) * length, rows * (1. - from_min(v))];
            vert.tile = tile | MINIATURE | BRIGHT;
            vert.set_uv([uv[0] / 16., 1. - uv[1] / 16.]);
        }
    }
}

// One pattern for the active and stowed paddle. The handle is at z = 0
// and the blade widens in two steps, with an iron-banded heel.
pub(super) const OAR_VERTICES: usize = 5 * 36;
pub(super) fn oar(mesh: &mut Vec<Vertex>, kind: Kind, hand: Vec3, orient: Quat) {
    let start = mesh.len();
    for (along, half, gain) in [
        (0.32, [0.027, 0.027, 0.39], 0.95),
        (0.41, [0.032, 0.032, 0.045], 0.57),
        (0.747, [0.062, 0.027, 0.037], 0.91),
        (0.941, [0.101, 0.027, 0.157], 1.15),
        (1.125, [0.101, 0.027, 0.027], 0.51),
    ] {
        piece(mesh, [0., 0., along], half, wood(kind, gain));
    }
    debug_assert_eq!(mesh.len() - start, OAR_VERTICES);
    for vertex in &mut mesh[start..] {
        vertex.pos = (hand + orient * Vec3::from(vertex.pos)).to_array();
    }
}

pub(super) fn stow(mesh: &mut Vec<Vertex>, kind: Kind, at: [f32; 3], yaw: f32) {
    let turn = Quat::from_rotation_y(yaw);
    let (height, slope) = if raft(kind) {
        (0.235, -0.159)
    } else {
        (0.512, -0.337)
    };
    for side in [-1., 1.] {
        let hand = Vec3::new(0.336 * side, height, -0.22);
        let shaft = Vec3::new(side * 0.54, slope, 0.774).normalize();
        let pose = Quat::from_rotation_y(shaft.x.atan2(shaft.z))
            * Quat::from_rotation_x((-shaft.y).asin());
        let mut stop = hand + shaft * 0.214;
        stop.y = if raft(kind) { 0.178 } else { 0.429 };
        cuboid(
            mesh,
            at,
            -yaw,
            stop.to_array(),
            [0.041, 0.023, 0.047],
            wood(kind, 0.59),
        );
        oar(mesh, kind, Vec3::from(at) + turn * hand, turn * pose);
    }
}

fn raft(kind: Kind) -> bool {
    matches!(kind, Kind::WoodBoat(641) | Kind::ChestBoat(631))
}

pub(super) fn build_vehicle(mesh: &mut Vec<Vertex>, kind: Kind) {
    if !kind.boat() {
        cart(mesh);
        return;
    }
    if raft(kind) {
        bamboo(mesh);
    } else {
        hull(mesh, kind);
    }
    if matches!(kind, Kind::ChestBoat(_)) {
        // A pad under the box bridges the floorboards and the lashings.
        piece(
            mesh,
            [0., 0.161, -0.344],
            [0.327, 0.021, 0.292],
            wood(kind, 0.52),
        );
    }
}

fn hull(mesh: &mut Vec<Vertex>, kind: Kind) {
    piece(mesh, [0., 0.04, 0.], [0.449, 0.04, 0.769], wood(kind, 0.62));
    plank(mesh, [0., 0.113, 0.], [0.405, 0.033, 0.688], kind, 0.87);
    for side in [-1., 1.] {
        for (offset, half) in [
            ([0., 0.22, side * 0.739], [0.396, 0.166, 0.061]),
            ([side * 0.448, 0.22, 0.], [0.052, 0.166, 0.79]),
        ] {
            plank(mesh, offset, half, kind, 1.);
            piece(
                mesh,
                [offset[0], 0.403, offset[2]],
                [half[0], 0.017, half[2]],
                wood(kind, 1.09),
            );
        }
        // End grain at the exposed butt joints, mirrored at the stern.
        for end in [-1., 1.] {
            let joint = [side * 0.446, 0.22, end * 0.795];
            piece(mesh, joint, [0.044, 0.166, 0.004], wood(kind, 0.79));
            piece(
                mesh,
                [joint[0], 0.35, joint[2]],
                [0.024, 0.024, 0.005],
                wood(kind, 0.58),
            );
        }
    }
    let view = rustcraft_voxel::vehicles::VehicleView {
        kind,
        at: [0.; 3],
        yaw: 0.,
        id: 0,
    };
    for index in 0..kind.seat_count() {
        let z = view.seat(index).unwrap()[2];
        plank(mesh, [0., 0.249, z], [0.399, 0.026, 0.119], kind, 1.07);
    }
}

fn bamboo(mesh: &mut Vec<Vertex>) {
    let radius = 1. / 14.;
    for i in -3..=3 {
        let x0 = i as f32 / 7.;
        for (face, quad) in piece(mesh, [x0, 0.078, 0.], [radius, 0.078, 0.8], [1.; 3])
            .as_chunks_mut::<6>()
            .0
            .iter_mut()
            .enumerate()
        {
            for v in quad {
                let [x, y, z] = v.pos;
                let along = 0.5 + z / 1.6;
                let across = 0.5 + (x - x0) * 7.;
                let up = y / 0.156;
                if face / 2 == 2 {
                    Panel::Cut.map(v, [across * 6., (1. - up) * 6.]);
                } else {
                    let stripe = if face / 2 == 0 { 1. - up } else { across };
                    let u = if i % 2 == 0 { along } else { 1. - along };
                    Panel::Bamboo.map(v, [u * 16., stripe * 4.]);
                }
            }
        }
    }
    for z in [-0.56, 0.56] {
        piece(
            mesh,
            [0., 0.079, z],
            [0.506, 0.079, 0.041],
            [0.26, 0.29, 0.11],
        );
        piece(
            mesh,
            [0., 0.163, z],
            [0.506, 0.006, 0.023],
            [0.43, 0.45, 0.17],
        );
    }
}

pub(super) const CART_FLOOR: f32 = 0.162;
fn cart(mesh: &mut Vec<Vertex>) {
    piece(
        mesh,
        [0., 0.117, 0.],
        [0.475, 0.045, 0.464],
        [0.19, 0.21, 0.25],
    );
    for side in [-1., 1.] {
        for (wall, at, half) in [
            (0, [side * 0.448, 0.302, 0.], [0.049, 0.23, 0.396]),
            (2, [0., 0.302, side * 0.443], [0.497, 0.23, 0.047]),
        ] {
            for (face, q) in piece(mesh, at, half, [0.42, 0.45, 0.48])
                .as_chunks_mut::<6>()
                .0
                .iter_mut()
                .enumerate()
            {
                if face / 2 == 1 {
                    continue;
                }
                let inside = face / 2 == wall && (face % 2 == 1) != (side > 0.);
                let panel = if inside { Panel::Lining } else { Panel::Cart };
                let axis = 2 - face / 2;
                for v in q {
                    let u = 0.5 + (v.pos[axis] - at[axis]) / (2. * half[axis]);
                    panel.map(v, [u * 16., (0.532 - v.pos[1]) * (8. / 0.46)]);
                }
            }
        }
        // A narrow folded rim runs around the opening without covering the load.
        piece(
            mesh,
            [side * 0.453, 0.547, 0.],
            [0.047, 0.015, 0.49],
            [0.69, 0.70, 0.72],
        );
        piece(
            mesh,
            [0., 0.547, side * 0.448],
            [0.406, 0.015, 0.042],
            [0.72, 0.73, 0.75],
        );
        for end in [-1., 1.] {
            // Inset wheels keep the same running surface and rigid axle spacing.
            piece(
                mesh,
                [side * 0.32, 0.065, end * AXLE],
                [0.073, 0.065, 0.099],
                [0.12, 0.13, 0.15],
            );
            piece(
                mesh,
                [side * 0.408, 0.049, end * AXLE],
                [0.021, 0.031, 0.042],
                [0.33, 0.35, 0.38],
            );
        }
    }
}

#[test]
fn plain_and_chest_hulls_draw_the_same_boards_as_the_block() {
    for species in 0..10 {
        let plank = rustcraft_voxel::wood::ALL[species].planks;
        let tile = face_tile(plank, 0) | MINIATURE | BRIGHT;
        let plain = if species == 0 {
            Kind::Boat
        } else {
            Kind::WoodBoat(631 + species as u16)
        };
        for kind in [plain, Kind::ChestBoat(621 + species as u16)] {
            let mut hull = Vec::new();
            build_vehicle(&mut hull, kind);
            assert_eq!(
                hull.iter().filter(|v| v.tile == tile).count(),
                (5 + kind.seat_count()) * 36
            );
        }
    }
}
