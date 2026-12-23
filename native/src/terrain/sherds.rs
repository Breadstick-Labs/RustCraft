//! A single cutout per decorated face. The pot body stays in the column,
//! even as the nearby furnishing changes or the stack leaves the scene.
use super::{BRIGHT, MINIATURE, Vertex, pack_tile};
use crate::textures::earthen;
use glam::Vec3;
use rustcraft_survival::Stack;
use rustcraft_voxel::Block;

pub(crate) fn placed(out: &mut Vec<Vertex>, center: [f32; 3], block: Block, stack: Stack) {
    if block.launch_id() == 4328
        && let Some(faces) = stack.pot_faces(block.storage_turn())
    {
        panels(out, faces, |p| {
            Vec3::from(center) + (p - Vec3::splat(8.)) / 16.
        });
    }
}

pub(crate) fn panels(out: &mut Vec<Vertex>, faces: [u16; 4], transform: impl Fn(Vec3) -> Vec3) {
    for (item, normal) in faces
        .into_iter()
        .zip([-Vec3::Z, Vec3::X, Vec3::Z, -Vec3::X])
    {
        let Some(tile) = earthen::mark(item) else {
            continue;
        };
        // Keep the asymmetric fish and sniffer facing the same way as
        // their fragments when seen from outside, even on north and east.
        let right = Vec3::Y.cross(normal);
        let middle = Vec3::splat(8.) + normal * (7. + 1. / 16.);
        for [x, y] in [
            [3., 4.],
            [13., 4.],
            [13., 13.],
            [3., 4.],
            [13., 13.],
            [3., 13.],
        ] {
            let p = middle + right * (x - 8.) + Vec3::Y * (y - 8.);
            let mut vertex = Vertex {
                pos: transform(p).to_array(),
                color: [0.21, 0.1, 0.09],
                tile: pack_tile(tile) | MINIATURE | BRIGHT,
            };
            vertex.set_uv([x / 16., y / 16.]);
            out.push(vertex);
        }
    }
}

#[test]
fn sherds_follow_the_pot_without_mirroring_or_decorating_replacements() {
    use super::tile_index;
    // Back: arms, left: brewer, right: angler, front: snort.
    let stack = Stack {
        meta: 4096 | 1 | 2 << 3 | 3 << 6 | 5 << 9,
        ..Stack::one(4328)
    };
    let center = [-512.5, -21.5, 48.5];
    let mut out = vec![];
    for turn in 0..4 {
        for (wet, cracked) in [(false, false), (false, true), (true, false), (true, true)] {
            out.clear();
            placed(
                &mut out,
                center,
                Block::decorated_pot(turn, wet, cracked),
                stack,
            );
            assert_eq!(out.len(), 24);
            let mut materials = [680, 693, 695, 681];
            materials.rotate_right(turn.into());
            for ((face, item), normal) in out.as_chunks::<6>().0.iter().zip(materials).zip([
                -Vec3::Z,
                Vec3::X,
                Vec3::Z,
                -Vec3::X,
            ]) {
                let [a, b, c, ..] = face.map(|v| Vec3::from(v.pos));
                assert_eq!((b - a).cross(c - a).normalize(), normal);
                for v in face {
                    let p = (Vec3::from(v.pos) - Vec3::from(center)) * 16.;
                    assert_eq!(p.dot(normal), 7.0625);
                    assert_eq!(p.dot(Vec3::Y.cross(normal)), v.color[0] * 16. - 8.);
                    assert_eq!(p.y, v.color[1] * 16. - 8.);
                    assert_eq!(Some(tile_index(v.tile)), earthen::mark(item));
                    assert!(v.color[2] < 0.);
                }
            }
        }
    }
    out.clear();
    placed(&mut out, center, Block::Stone, stack);
    placed(&mut out, center, Block::DecoratedPot, Stack::one(4328));
    placed(&mut out, center, Block::DecoratedPot, Stack::one(695));
    assert!(out.is_empty());
    placed(
        &mut out,
        center,
        Block::DecoratedPot,
        Stack {
            meta: 4097,
            ..stack
        },
    );
    assert_eq!(out.len(), 6);
}

#[test]
fn sherds_keep_their_uvs_as_the_dropped_pot_turns() {
    use crate::avatars::miniature;
    let stack = Stack {
        meta: 4096 | 4 << 9,
        ..Stack::one(4328)
    };
    let mut first = vec![];
    let mut second = vec![];
    miniature(&mut first, [0.; 3], 0., stack);
    miniature(&mut second, [3., -1., 2.], 1.2, stack);
    let tile = earthen::mark(694).unwrap();
    assert_eq!(
        first
            .iter()
            .filter(|v| super::tile_index(v.tile) == tile)
            .count(),
        6
    );
    for (a, b) in first.iter().zip(&second) {
        assert_eq!((a.tile, a.color), (b.tile, b.color));
        let p = Vec3::new(3., -1., 2.) + glam::Quat::from_rotation_y(-1.2) * Vec3::from(a.pos);
        assert!(p.distance(Vec3::from(b.pos)) < 1e-5);
    }
}
