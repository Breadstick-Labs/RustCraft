//! Shell panels use the same side seam, mottled cap and dark lining as the
//! corresponding storage box. Each cuboid stays in its own local texture space.
use super::rig::{Vertex, cuboid};
use crate::textures::shulker::{FIRST, LINING};
use glam::{Mat3, Vec3};
use rustcraft_survival::life::ShulkerShell;

pub(super) fn draw(out: &mut Vec<Vertex>, at: [f32; 3], state: u8) {
    let start = out.len();
    let shell = ShulkerShell::decode(state);
    let open = f32::from(shell.open);
    let side = shell.dye.map_or(0, |dye| (u32::from(dye) + 1) * 3);
    // Project the shared 16-pixel shell across the full cell. A ring of
    // narrow walls leaves the underside of the raised lid visibly hollow.
    let mut piece = |lid: bool, center: [f32; 3], size: [f32; 3]| {
        let first = out.len();
        let lift = if lid { open } else { 0. };
        let [x, y, z] = center.map(|v| v / 16.);
        cuboid(
            out,
            [0.; 3],
            0.,
            [x, y + lift, z],
            size.map(|v| v / 32.),
            [1.; 3],
        );
        for (face, panel) in out[first..].as_chunks_mut::<6>().0.iter_mut().enumerate() {
            for vertex in panel {
                let [x, h, z] = vertex.pos;
                let (slot, u, v) = match face {
                    2 if lid => (LINING - FIRST, x + 0.5, 0.5 - z),
                    3 if !lid => (side + 2, x + 0.5, z + 0.5),
                    2 => (side + 2, x + 0.5, 0.5 - z),
                    3 => (side + 1, x + 0.5, z + 0.5),
                    _ => (
                        side,
                        0.5 + if face < 2 { z } else { x },
                        if lid { 1. - h + lift } else { 1. - h * 8. / 9. },
                    ),
                };
                let fixed = |n: f32| 1 + (254. * n) as u32;
                vertex.tile = 62 + u32::from(lid);
                vertex.shell = [
                    (slot % 16 * 256 + fixed(u)) as u16,
                    (slot / 16 * 256 + fixed(v)) as u16,
                ];
            }
        }
    };
    piece(false, [0., 2., 0.], [16., 4., 16.]);
    piece(false, [0., 6.5, 0.], [14., 5., 14.]);
    piece(true, [0., 14., 0.], [16., 4., 16.]);
    for s in [-7., 7.] {
        piece(true, [0., 10.5, s], [16., 3., 2.]);
        piece(true, [s, 10.5, 0.], [2., 3., 12.]);
        for z in [-7_f32, 7.] {
            piece(
                true,
                [s.signum() * 7.5, 8.5, z.signum() * 7.5],
                [1., 1., 1.],
            );
        }
    }

    let head = out.len();
    let core = [0., 0.5 + open * 0.5, 0.];
    let mut part = |offset, half, color| cuboid(out, core, 0., offset, half, color);
    let gold = [0.98, 0.91, 0.53];
    part([0.; 3], [0.25; 3], gold);
    for side in [-1., 1.] {
        let x = side * 0.113;
        part([x, 0., -0.255], [0.034, 0.064, 0.008], [0.13, 0.06, 0.19]);
    }
    for vertex in &mut out[head..] {
        vertex.tile = 64;
    }

    // Rotate about the center of the closed cell. Wall faces keep the
    // eyes upright relative to the viewer underneath the sentry.
    let up = match shell.face {
        1 => -Vec3::Y,
        2 => Vec3::Z,
        3 => -Vec3::Z,
        4 => Vec3::X,
        5 => -Vec3::X,
        _ => Vec3::Y,
    };
    let back = if up.y == 0. { Vec3::Y } else { Vec3::Z };
    let basis = Mat3::from_cols(up.cross(back), up, back);
    let pivot = Vec3::Y * 0.5;
    for v in &mut out[start..] {
        v.pos = (Vec3::from(at) + pivot + basis * (Vec3::from(v.pos) - pivot)).to_array();
    }
}

#[test]
fn shulker_shell_tracks_support_and_reuses_the_undyed_box_panels() {
    use super::CreatureModel;
    use rustcraft_survival::life::{Body, Creature};
    let mut life = crate::avatars::Cast::default();
    let at = Vec3::new(-4.5, 10., 15.5);
    life.entity(at.into(), Body::Creature(Creature::Shulker), 30);
    let e = &mut life.entities[0];
    for (face, up) in [Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z, Vec3::X, -Vec3::X]
        .into_iter()
        .enumerate()
    {
        for open in [0, 8] {
            e.form =
                rustcraft_survival::life::Form::Shulker(rustcraft_survival::life::ShulkerShell {
                    face: face as u8,
                    open: open != 0,
                    dye: None,
                });
            let model = CreatureModel::of(e).unwrap();
            assert!(model == CreatureModel::Adult(Creature::Shulker, face as u8 | open));
            {
                let mut mesh = Vec::new();
                model.build(&mut mesh, e.at);
                let delta = if open != 0 { up } else { Vec3::ZERO };
                let mut low = Vec3::splat(f32::INFINITY);
                let mut high = -low;
                let mut slots = std::collections::BTreeSet::new();
                for v in &mesh {
                    let p = Vec3::from(v.pos) - at;
                    low = low.min(p);
                    high = high.max(p);
                    match v.tile & 255 {
                        joint @ (62 | 63) => {
                            let [u, t] = v.shell.map(u32::from);
                            let slot = (u >> 8) + (t >> 8) * 16;
                            slots.insert(slot);
                            if slot == 0 {
                                let y = (t >> 4) & 15;
                                assert!(if joint == 62 { y >= 8 } else { y <= 8 });
                            }
                        }
                        64 => {
                            let rel = p - Vec3::Y * 0.5 - delta * 0.5;
                            assert!(rel.abs().max_element() < 0.3);
                        }
                        _ => panic!("unexpected joint"),
                    }
                }
                assert_eq!(slots, [0, 1, 2, LINING - FIRST].into());
                assert_eq!(low, Vec3::new(-0.5, 0., -0.5) + delta.min(Vec3::ZERO));
                assert_eq!(high, Vec3::new(0.5, 1., 0.5) + delta.max(Vec3::ZERO));
                assert_eq!(mesh.len(), 14 * 36);
                // The lowest course of the lid is only four corner teeth.
                let on_lip = mesh
                    .as_chunks::<36>()
                    .0
                    .iter()
                    .filter(|part| {
                        part[0].tile == 63
                            && part.iter().any(|v| {
                                let p = Vec3::from(v.pos) - at - delta - Vec3::Y * 0.5;
                                p.dot(up).abs() < 0.001
                            })
                    })
                    .count();
                assert_eq!(on_lip, 4);
            }
        }
    }
}
