use crate::{avatars::cuboid, terrain::Vertex};
use rustcraft_voxel::{Block, vehicles::VehicleKind as Kind};

pub const fn special(b: Block) -> bool {
    matches!(
        b.launch_id(),
        27 | 28 | 55 | 63 | 66 | 68 | 69 | 70 | 72 | 75..=77 | 93 | 94
    )
}

/// The slot, the pickup and both grip views use this centered copy of
/// the placed model. Unconnected tracks show the straight rail.
pub fn portable(b: Block) -> &'static [Vertex] {
    use glam::Vec3;
    use std::sync::OnceLock;
    static MODELS: [OnceLock<Vec<Vertex>>; Block::ALL.len()] =
        [const { OnceLock::new() }; Block::ALL.len()];
    MODELS[b as usize].get_or_init(|| {
        let mut mesh = Vec::new();
        if matches!(b, Block::StandingSign | Block::WallSign) {
            crate::field_art::sign_board(&mut mesh, Vec3::ZERO, 0., b == Block::WallSign);
        } else {
            device(&mut mesh, [0.; 3], b, None, [false; 4]);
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
            part([0.5, 0.052, 0.5], [0.28, 0.052, 0.22], [0.34, 0.36, 0.38]);
            part([0.5, 0.12, 0.5], [0.25, 0.024, 0.19], [0.66, 0.67, 0.63]);
            part([0.5, 0.166, 0.5], [0.095, 0.062, 0.093], [0.27, 0.29, 0.30]);
            let on = b == Block::OnLever;
            let start = mesh.len();
            cuboid(
                mesh,
                [0.; 3],
                0.,
                [0., 0.185, 0.],
                [0.052, 0.185, 0.052],
                [0.73, 0.48, 0.23],
            );
            cuboid(
                mesh,
                [0.; 3],
                0.,
                [0., 0.397, 0.],
                [0.072, 0.07, 0.072],
                if on { red } else { [0.40, 0.22, 0.14] },
            );
            let tilt = glam::Quat::from_rotation_z(if on { -0.57 } else { 0.57 });
            let pivot = glam::Vec3::from(p) + glam::Vec3::new(0.5, 0.173, 0.5);
            for v in &mut mesh[start..] {
                v.pos = (pivot + tilt * glam::Vec3::from(v.pos)).to_array();
            }
        }
        70 | 72 | 77 => {
            let down = matches!(
                b,
                Block::DownStonePlate | Block::DownWoodPlate | Block::DownButton
            );
            let wood = b.launch_id() == 72;
            let button = b.launch_id() == 77;
            let [w, d] = if button {
                [0.1875, 0.157]
            } else {
                [0.45, 0.45]
            };
            let h = if down {
                0.012
            } else if button {
                0.067
            } else {
                0.037
            };
            part(
                [0.5, h * 0.7, 0.5],
                [w, h * 0.7, d],
                if wood {
                    [0.39, 0.23, 0.12]
                } else {
                    [0.34, 0.37, 0.39]
                },
            );
            if wood {
                for (i, light) in [0.96, 1.0, 0.92].into_iter().enumerate() {
                    part(
                        [0.5, h * 1.7, 0.21 + i as f32 * 0.29],
                        [0.43, h * 0.3, 0.137],
                        [0.74, 0.51, 0.28].map(|v| v * light),
                    );
                }
            } else {
                part(
                    [0.5, h * 1.7, 0.5],
                    [w - 0.02, h * 0.3, d - 0.02],
                    if button {
                        [0.72, 0.74, 0.72]
                    } else {
                        [0.61, 0.64, 0.64]
                    },
                );
            }
        }
        75 | 76 => {
            part([0.5, 0.27, 0.5], [0.064, 0.27, 0.064], [0.56, 0.35, 0.18]);
            part([0.5, 0.515, 0.5], [0.083, 0.035, 0.083], [0.28, 0.19, 0.15]);
            part([0.5, 0.61, 0.5], [0.108, 0.06, 0.108], red);
            part(
                [0.5, 0.703, 0.5],
                [0.065, 0.033, 0.065],
                if b == Block::RedstoneTorch {
                    [1., 0.65, 0.27]
                } else {
                    [0.69, 0.19, 0.15]
                },
            );
        }
        93 | 94 => {
            part([0.5, 0.036, 0.5], [0.47, 0.036, 0.47], [0.41, 0.42, 0.44]);
            part([0.5, 0.092, 0.5], [0.45, 0.02, 0.45], [0.81, 0.8, 0.73]);
            part([0.5, 0.118, 0.5], [0.035, 0.006, 0.39], red);
            for z in [0.27, 0.73] {
                part([0.5, 0.18, z], [0.049, 0.067, 0.049], [0.49, 0.30, 0.18]);
                part([0.5, 0.286, z], [0.078, 0.05, 0.078], red);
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(covered(Block::RedstoneWire, 0.23, 0.));
        assert!(!covered(Block::RedstoneWire, 0.23, 0.23));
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
