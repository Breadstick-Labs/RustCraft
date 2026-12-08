use crate::{avatars::cuboid, terrain::Vertex};
use rustcraft_voxel::{Block, vehicles::VehicleKind as Kind};

pub fn special(b: Block) -> bool {
    matches!(b.launch_id(),27|28|55|63|64|66|68|69..=72|75..=77|93|94|96)
}
pub fn device(
    mesh: &mut Vec<Vertex>,
    p: [f32; 3],
    b: Block,
    bend: Option<rustcraft_voxel::vehicles::RailBend>,
    rails: [bool; 4],
) {
    let red = if matches!(
        b,
        Block::LitWire
            | Block::ActiveRail
            | Block::ActiveDetectorRail
            | Block::OnLever
            | Block::DownButton
            | Block::PoweredRepeater
            | Block::RedstoneTorch
    ) {
        [1., 0.16, 0.045]
    } else {
        [0.43, 0.06, 0.045]
    };
    if let Some(bend) = bend {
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
        for i in 0..3 {
            let angle = (i as f32 + 0.5) * FRAC_PI_2 / 3.;
            beam(
                bend.point(angle, 0.09),
                bend.point(angle, 0.91),
                0.035,
                0.055,
                [0.39, 0.27, 0.14],
            );
        }
        for radius in [0.2, 0.8] {
            for i in 0..6 {
                beam(
                    bend.point(i as f32 * FRAC_PI_2 / 6., radius),
                    bend.point((i + 1) as f32 * FRAC_PI_2 / 6., radius),
                    0.082,
                    0.04,
                    [0.52, 0.55, 0.58],
                );
            }
        }
        return;
    }
    let along_x =
        (rails[0] || rails[1]) && !(rails[2] || rails[3]) && matches!(b.launch_id(), 27 | 28 | 66);
    let mut part = |mut offset: [f32; 3], mut half: [f32; 3], col| {
        if along_x {
            offset.swap(0, 2);
            half.swap(0, 2);
        }
        cuboid(mesh, p, 0., offset, half, col)
    };
    match b.launch_id() {
        27 | 28 | 66 => {
            for z in [0.16, 0.49, 0.82] {
                part([0.5, 0.035, z], [0.47, 0.035, 0.07], [0.39, 0.27, 0.14]);
            }
            for x in [0.2, 0.8] {
                part(
                    [x, 0.082, 0.5],
                    [0.04, 0.025, 0.5],
                    if b.launch_id() == 27 {
                        [0.85, 0.65, 0.2]
                    } else {
                        [0.52, 0.55, 0.58]
                    },
                );
            }
            if b.launch_id() != 66 {
                part([0.5, 0.09, 0.5], [0.15, 0.025, 0.38], red);
            }
        }
        55 => {
            part([0.5, 0.022, 0.5], [0.48, 0.018, 0.055], red);
            part([0.5, 0.025, 0.5], [0.055, 0.018, 0.48], red);
        }
        69 => {
            part([0.5, 0.07, 0.5], [0.28, 0.07, 0.22], [0.45; 3]);
            part(
                [if b == Block::OnLever { 0.62 } else { 0.4 }, 0.31, 0.5],
                [0.06, 0.24, 0.06],
                [0.61, 0.42, 0.21],
            );
        }
        70 | 72 | 77 => {
            let down = matches!(
                b,
                Block::DownStonePlate | Block::DownWoodPlate | Block::DownButton
            );
            let size = if b.launch_id() == 77 { 0.18 } else { 0.45 };
            part(
                [0.5, 0.03, 0.5],
                [size, if down { 0.01 } else { 0.055 }, size],
                if b.launch_id() == 72 {
                    [0.61, 0.44, 0.27]
                } else {
                    [0.55; 3]
                },
            );
        }
        75 | 76 => {
            part([0.5, 0.30, 0.5], [0.07, 0.3, 0.07], [0.45, 0.30, 0.17]);
            part([0.5, 0.64, 0.5], [0.11, 0.08, 0.11], red);
        }
        93 | 94 => {
            part([0.5, 0.055, 0.5], [0.47, 0.055, 0.47], [0.63; 3]);
            for z in [0.3, 0.7] {
                part([0.5, 0.20, z], [0.07, 0.10, 0.07], red);
            }
        }
        64 | 71 => {
            let metal = b.launch_id() == 71;
            let color = if metal {
                [0.61, 0.65, 0.66]
            } else {
                [0.55, 0.35, 0.19]
            };
            if b.is_open_door() {
                part([0.09, 0.5, 0.5], [0.09, 0.5, 0.48], color);
            } else {
                part([0.5, 0.5, 0.09], [0.48, 0.5, 0.09], color);
            }
        }
        96 => {
            if b == Block::OpenTrapdoor {
                part([0.5, 0.5, 0.07], [0.48, 0.49, 0.07], [0.57, 0.40, 0.21]);
            } else {
                part([0.5, 0.07, 0.5], [0.48, 0.07, 0.48], [0.57, 0.40, 0.21]);
            }
        }
        _ => {}
    }
}
pub fn vehicle(mesh: &mut Vec<Vertex>, p: [f32; 3], yaw: f32, kind: Kind) {
    let boat = kind == Kind::Boat;
    let shade = if boat {
        [0.50, 0.31, 0.15]
    } else {
        [0.39, 0.42, 0.45]
    };
    let len = if boat { 0.79 } else { 0.48 };
    let mut part = |offset, half, col| cuboid(mesh, p, yaw, offset, half, col);
    part([0., 0.07, 0.], [0.43, 0.07, len], shade);
    for side in [-1., 1.] {
        part([side * 0.44, 0.23, 0.], [0.06, 0.17, len], shade);
        part([0., 0.23, side * (len - 0.04)], [0.42, 0.17, 0.05], shade);
    }
    match kind {
        Kind::ChestCart => part([0., 0.36, 0.], [0.31, 0.25, 0.33], [0.58, 0.35, 0.14]),
        Kind::FurnaceCart => part([0., 0.36, 0.], [0.32, 0.26, 0.34], [0.32; 3]),
        _ => {}
    }
}
