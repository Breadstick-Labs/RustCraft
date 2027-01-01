use super::*;
use crate::textures::Look;

#[test]
fn all_planes_keep_the_blade_out_of_the_hitbox_and_share_the_atlas_layout() {
    use rustcraft_voxel::shape;
    for (turn, b) in [
        Block::Stonecutter,
        Block::StonecutterEast,
        Block::StonecutterSouth,
        Block::StonecutterWest,
    ]
    .into_iter()
    .enumerate()
    {
        let pieces = parts(b);
        for collision in [false, true] {
            let shape = shape::at(b, [Block::Air; 4], collision);
            assert_eq!(shape.parts(), &pieces[..1]);
        }
        for pair in pieces.windows(2) {
            assert_eq!(pair[0].max[1], pair[1].min[1]);
            let axis = if turn % 2 == 0 { 2 } else { 0 };
            assert_eq!((pair[1].min[axis], pair[1].max[axis]), (7, 9));
        }
        let selectors = [0, 1, 2].map(|i| selector(b, i));
        assert_eq!(
            selectors.map(index),
            [Some((turn as u32 / 2) * 4), Some(8 + turn as u32), Some(12)]
        );
    }
    for reserved in [0, 516, 524, 2047, u32::MAX] {
        assert_eq!(index(reserved), None);
    }
}

#[test]
fn the_saw_spins_above_a_fixed_base_and_rotated_deck_in_each_pack() {
    for pack in [
        Look::Classic.terrain(),
        crate::textures::repainted(),
        RgbaImage::new(256, 384),
        RgbaImage::from_pixel(256, 384, Rgba([255; 4])),
        RgbaImage::from_pixel(256, 384, Rgba([0, 0, 0, 255])),
    ] {
        let tiles = row(&pack);
        for phase in 0..4 {
            let mut moving = 0;
            for x in 0..16 {
                for y in 0..16 {
                    let pixel = tiles[(phase * 16 + x, y)];
                    assert_eq!(pixel[3], 255);
                    assert_eq!(pixel, tiles[((phase + 4) * 16 + 15 - x, y)]);
                    if pixel != tiles[(((phase + 1) % 4) * 16 + x, y)] {
                        assert!(y < 7);
                        moving += 1;
                    }
                    let top = tiles[(128 + x, y)];
                    assert_eq!(top, tiles[(144 + 15 - y, x)]);
                    assert_eq!(top, tiles[(160 + 15 - x, 15 - y)]);
                    assert_eq!(top, tiles[(176 + y, 15 - x)]);
                    assert_eq!(tiles[(192 + x, y)][3], 255);
                }
            }
            assert!(moving >= 16);
        }
        assert_ne!(tiles[(129, 1)], tiles[(128, 0)]);
        assert_ne!(tiles[(136, 3)], tiles[(136, 12)]);
    }
}

#[test]
fn placed_saw_faces_use_both_sides_of_the_tall_atlas_in_daylight() {
    use rustcraft_voxel::{ChunkPos, Generator, World};
    let mut w = World::with_generator(15, Generator::End);
    let (x, y, z) = (-517, 115, 516);
    let pos = ChunkPos::at(x, z);
    for b in [
        Block::Stonecutter,
        Block::StonecutterEast,
        Block::StonecutterSouth,
        Block::StonecutterWest,
    ] {
        w.set(x, y, z, b);
        let (mesh, _) = crate::terrain::mesh_column(pos, w.column(pos), [None; 8]);
        let mut found = [0; 3];
        let mut top = 0.;
        let mut deck = false;
        for quad in mesh.as_chunks::<4>().0 {
            let word = quad[0].material;
            let tile = u32::from((word & 511) | ((word >> 3) & 1536));
            if index(tile).is_none() {
                continue;
            }
            let face = [0, 1, 2]
                .iter()
                .position(|&face| tile == selector(b, face))
                .unwrap();
            found[face] += 1;
            for v in quad {
                assert!(!v.translucent());
                let height = v.position()[1] - y as f32;
                if face == 1 {
                    assert_ne!(v.color_light[3] >> 4, 0);
                    if height > top {
                        top = height;
                    }
                    deck |= height == 9. / 16.;
                }
            }
        }
        assert_eq!(found, [4 * parts(b).len(), parts(b).len(), 1]);
        assert!(deck);
        assert_eq!(top, 1.);
    }
}
