//! Both sides of a banner share a continuous bolt and a single pivot.
//! The world shader turns the cloth about the rail. Portable copies keep
//! the same local UVs while rotating with the wrist or the dropped stack.
use super::{BRIGHT, MINIATURE, Vertex, pack_tile};
use crate::{avatars::cuboid, textures::pennants as art};
use glam::Vec3;
use rustcraft_voxel::Banner;

pub(super) fn placed(out: &mut Vec<Vertex>, origin: [f32; 3], banner: Banner) {
    let normal = Vec3::from(banner.normal());
    let center = Vec3::from(origin) + Vec3::new(0.5, 0., 0.5);
    let base = if banner.wall {
        center - normal * (7. / 16.)
    } else {
        center
    };
    model(out, base, (-normal.x).atan2(normal.z), banner, None);
}

pub(crate) fn miniature(
    out: &mut Vec<Vertex>,
    at: [f32; 3],
    yaw: f32,
    banner: Banner,
    stack: rustcraft_survival::Stack,
) {
    let start = out.len();
    model(
        out,
        Vec3::ZERO,
        yaw,
        banner,
        Some(art::masks::packed(stack)),
    );
    for v in &mut out[start..] {
        v.pos = (Vec3::from(at) + (Vec3::from(v.pos) - Vec3::Y) * 0.17).to_array();
    }
}

fn model(out: &mut Vec<Vertex>, base: Vec3, yaw: f32, banner: Banner, portable: Option<u64>) {
    let mut timber = |offset: Vec3, half: Vec3, color| {
        cuboid(
            out,
            base.to_array(),
            yaw,
            (offset / 16.).to_array(),
            (half / 16.).to_array(),
            color,
        );
    };
    let rail = if banner.wall { 12. } else { 31. };
    if !banner.wall {
        timber(
            Vec3::Y * 15.25,
            Vec3::new(0.86, 15.25, 0.86),
            [0.48, 0.31, 0.16],
        );
        timber(
            Vec3::Y * 0.67,
            Vec3::new(0.96, 0.67, 0.96),
            [0.28, 0.18, 0.13],
        );
    }
    timber(
        Vec3::Y * rail,
        Vec3::new(7.25, 0.81, 0.93),
        [0.50, 0.32, 0.17],
    );
    // A thin chamfer catches the sun between the darker end caps.
    timber(
        Vec3::Y * (rail + 0.865),
        Vec3::new(7.10, 0.13, 0.73),
        [0.67, 0.48, 0.27],
    );
    for x in [-7.5, 7.5] {
        timber(
            Vec3::new(x, rail, 0.),
            Vec3::new(0.45, 1., 1.),
            [0.31, 0.20, 0.13],
        );
    }

    let (s, c) = yaw.sin_cos();
    let normal = Vec3::new(-s, 0., c);
    let across = Vec3::new(c, 0., s) * (7. / 16.);
    let pivot = base + Vec3::Y * ((rail + 0.5) / 16.) + normal * (17. / 256.);
    for lower in [false, true] {
        let top = pivot - Vec3::Y * if lower { 0.875 } else { 0. };
        let tile = pack_tile(art::fabric(banner.color, lower));
        for side in [1., -1.] {
            for [u, v] in [[0., 0.], [1., 0.], [1., 1.], [0., 0.], [1., 1.], [0., 1.]] {
                let point = top + across * ((2. * u - 1.) * side) - Vec3::Y * ((1. - v) * 0.875);
                let mut vertex = Vertex {
                    pos: point.to_array(),
                    tile,
                    // Column vertices share RGB. Pass the direction to
                    // the vertex shader even for the reverse face.
                    color: [0.5 + s * 0.5, 0.5 + c * 0.5, f32::from(banner.wall)],
                };
                if let Some(bits) = portable {
                    vertex.tile |= MINIATURE | BRIGHT;
                    if bits == 0 {
                        vertex.color =
                            super::FLEECE[usize::from(banner.color)].map(|v| f32::from(v) / 255.);
                        vertex.set_uv([u, v]);
                    } else {
                        // Each channel carries two ten-bit layers. Tag the
                        // last channel and keep UVs in bit 20 of R and G.
                        vertex.color = [
                            (bits & 0xfffff) as f32 + u * 1048576.,
                            ((bits >> 20) & 0xfffff) as f32 + v * 1048576.,
                            (bits >> 40) as f32 + 1048576.,
                        ];
                    }
                }
                out.push(vertex);
            }
        }
    }
}

#[test]
fn banner_pivots_keep_the_front_the_seam_and_the_mount_on_every_turn() {
    use rustcraft_voxel::Block;
    let mut counts = [0; 16];
    for &block in Block::ALL.iter().filter(|b| b.is_banner()) {
        let banner = block.banner().unwrap();
        counts[usize::from(banner.color)] += 1;
        let mut mesh = Vec::new();
        placed(&mut mesh, [0.; 3], banner);
        let (mount, cloth) = mesh.split_at(mesh.len() - 24);
        assert_eq!(mount.len(), if banner.wall { 4 * 36 } else { 6 * 36 });
        let normal = Vec3::from(banner.normal());
        for (i, face) in cloth.as_chunks::<6>().0.iter().enumerate() {
            let tile = art::fabric(banner.color, i >= 2);
            assert!(face.iter().all(|v| super::tile_index(v.tile) == tile));
            let [a, b, c, ..] = face.map(|v| Vec3::from(v.pos));
            let facing = (b - a).cross(c - a).normalize();
            assert!(facing.dot(normal) * if i % 2 == 0 { 1. } else { -1. } > 0.999);
            assert!(((c - b).length() - 0.875).abs() < 1e-5);
            let offset = (a - Vec3::new(0.5, 0., 0.5)).dot(normal);
            assert!((offset - if banner.wall { -95. / 256. } else { 17. / 256. }).abs() < 1e-5);
        }
        for side in [0, 6] {
            assert_eq!(cloth[side].pos, cloth[side + 17].pos);
            assert_eq!(cloth[side + 1].pos, cloth[side + 14].pos);
        }
    }
    assert_eq!(counts, [20; 16]);
}
