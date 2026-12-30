//! Three stone feet, an iron cradle and an east-facing brass spire.
//! Public terrain records only whether each well is occupied.
use super::{ColumnVertex, pack_tile};
use image::{Rgba, RgbaImage};
use rustcraft_voxel::{Block, shape::Bounds};

const fn piece(min: [u8; 3], max: [u8; 3]) -> Bounds {
    Bounds { min, max }
}
const WELLS: [[u8; 2]; 3] = [[8, 13], [13, 8], [8, 3]];
// Leave space between the feet. The bottles hang from
// short hooked arms and sit over the public well positions.
const FRAME: [Bounds; 15] = [
    piece([6, 0, 1], [10, 2, 6]),
    piece([11, 0, 6], [16, 2, 10]),
    piece([6, 0, 10], [10, 2, 15]),
    piece([7, 0, 6], [9, 2, 10]),
    piece([9, 0, 7], [11, 2, 9]),
    piece([7, 2, 7], [9, 15, 9]),
    piece([7, 11, 2], [9, 12, 7]),
    piece([7, 9, 2], [9, 11, 4]),
    piece([7, 12, 2], [9, 13, 4]),
    piece([9, 11, 7], [14, 12, 9]),
    piece([12, 9, 7], [14, 11, 9]),
    piece([12, 12, 7], [14, 13, 9]),
    piece([7, 11, 9], [9, 12, 14]),
    piece([7, 9, 12], [9, 11, 14]),
    piece([7, 12, 12], [9, 13, 14]),
];

const N: usize = FRAME.len() + 3 * 6;
const fn stand(mask: u8) -> (usize, [Bounds; N]) {
    let mut parts = [FRAME[0]; N];
    let mut n = 0;
    while n < FRAME.len() {
        parts[n] = FRAME[n];
        n += 1;
    }
    let mut i = 0;
    while i < 3 {
        if mask & (1 << i) != 0 {
            let [x, z] = WELLS[i];
            parts[n] = piece([x - 1, 2, z - 1], [x + 1, 3, z + 1]);
            // The waist catches a narrow highlight along each bevel.
            parts[n + 1] = piece([x - 1, 3, z - 2], [x + 1, 6, z + 2]);
            parts[n + 2] = piece([x - 2, 3, z - 1], [x - 1, 6, z + 1]);
            parts[n + 3] = piece([x + 1, 3, z - 1], [x + 2, 6, z + 1]);
            parts[n + 4] = piece([x - 1, 6, z - 1], [x + 1, 8, z + 1]);
            parts[n + 5] = piece([x - 1, 8, z - 2], [x + 1, 9, z + 2]);
            n += 6;
        }
        i += 1;
    }
    (n, parts)
}

pub(super) fn parts(block: Block) -> &'static [Bounds] {
    static MODELS: [(usize, [Bounds; N]); 8] = [
        stand(0),
        stand(1),
        stand(2),
        stand(3),
        stand(4),
        stand(5),
        stand(6),
        stand(7),
    ];
    let (count, all) = &MODELS[block.brewing_wells().unwrap_or(0) as usize];
    &all[..*count]
}

pub(super) fn bottle(part: &Bounds) -> bool {
    part.min[1] >= 2 && part.max[1] <= 9
}

const FIRST: u32 = 1344;
const STEAM: u32 = FIRST + 3;
pub(super) const fn selector(face: u32) -> u32 {
    FIRST + face
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..STEAM).contains(&tile).then(|| tile - FIRST)
}

fn glass(face: u32, x: u32, y: u32) -> [u8; 3] {
    if face == 1 {
        return if (x + y).is_multiple_of(3) {
            [223, 192, 136]
        } else {
            [147, 85, 55]
        };
    }
    if face == 2 {
        return [180, 220, 232];
    }
    let glint = matches!(x, 2 | 7 | 12);
    match (y, glint) {
        (7, _) => [139, 75, 55],
        (8..=10, true) => [220, 249, 251],
        (8 | 9, _) => [97, 170, 184],
        (10, _) => [251, 130, 165],
        (11, true) => [219, 246, 255],
        (11, _) => [209, 48, 93],
        (12, true) | (13, _) => [132, 194, 219],
        (12, _) => [138, 36, 72],
        (_, true) => [199, 232, 243],
        _ => [117, 31, 63],
    }
}

pub(crate) fn row(pixels: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, 16);
    for face in 0..3 {
        let source = 117 * 3 + face;
        for x in 0..16 {
            for y in 0..16 {
                let texel = pixels[(source % 16 * 16 + x, source / 16 * 16 + y)].0;
                let base = glass(face, x, y);
                let mut rgba = [255; 4];
                for i in 0..3 {
                    rgba[i] = ((5 * u16::from(base[i]) + u16::from(texel[i])) / 6) as u8;
                }
                out.put_pixel(face * 16 + x, y, Rgba(rgba));
            }
        }
    }
    // Two drifting curls on a shared transparent tile. Only exposed
    // stands contribute the crossed faces, with no per-frame emitter list.
    for frame in 0..8 {
        for shift in [0, 4] {
            let age = (frame + shift) % 8;
            let x = 48 + frame * 16 + [7, 7, 8, 8, 9, 9, 8, 7][age as usize];
            let y = 15 - age;
            let v = 151 + age as u8 * 8;
            out.put_pixel(x, y, Rgba([v, v + 5, v + 9, 255]));
            if (2..6).contains(&age) {
                out.put_pixel(x - 1, y, Rgba([v - 15, v - 8, v, 255]));
            }
        }
    }
    out
}

pub(super) fn plume(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], light: u8) {
    let base = base.map(|i| i as f32);
    for axis in [0, 2] {
        for winding in [[0, 1, 2, 3], [0, 3, 2, 1]] {
            for i in winding {
                let mut point = base;
                point[axis] += 0.5;
                point[2 - axis] += if i == 1 || i == 2 { 0.6875 } else { 0.3125 };
                point[1] += if i >= 2 { 1.5 } else { 1. };
                mesh.push(ColumnVertex::new(
                    point,
                    [1.; 3],
                    pack_tile(STEAM),
                    light,
                    0,
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_tile, mesh_column, source_tile, tile_index};
    use rustcraft_voxel::{ChunkPos, Generator, World};

    fn selector_of(v: &ColumnVertex) -> u32 {
        u32::from((v.material & 511) | ((v.material >> 3) & 1536))
    }

    #[test]
    fn each_well_keeps_the_source_pack_and_only_uncovered_stands_emit_smoke() {
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-511, 516);
        for mask in 0..8 {
            let block = Block::brewing_stand(mask).unwrap();
            for face in 0..3 {
                assert_eq!(source_tile(block, face), 351 + face);
                assert_eq!(
                    tile_index(face_tile(block, face)),
                    if mask == 0 { 351 + face } else { FIRST + face }
                );
            }
            world.set(-511, 110, 516, block);
            for above in [Block::Stone, Block::Water, Block::Air] {
                world.set(-511, 111, 516, above);
                let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
                let mut steam = 0;
                let mut glass = 0;
                let mut frame = 0;
                for v in &mesh {
                    let tile = selector_of(v);
                    if tile == STEAM {
                        steam += 1;
                        let [x, y, z] = v.position();
                        assert!((-511.0..-510.0).contains(&x));
                        assert!((111.0..=111.5).contains(&y));
                        assert!((516.0..517.0).contains(&z));
                        assert!(!v.translucent());
                    } else if index(tile).is_some() {
                        glass += 1;
                    } else if (351..=353).contains(&tile) {
                        frame += 1;
                    }
                }
                assert_eq!(steam, if above == Block::Air { 16 } else { 0 });
                assert_eq!(glass > 0, mask != 0);
                assert!(frame > 0);
            }
        }
    }

    #[test]
    fn only_the_three_pack_slots_supply_glass_and_steam_is_cut_out() {
        let mut pack = crate::textures::original();
        let initial = row(&pack);
        for face in 0..3 {
            let source = 351 + face;
            let p = &mut pack[(source % 16 * 16, source / 16 * 16)];
            *p = Rgba([255, 0, 255, 255]);
            let altered = row(&pack);
            for previous in 0..3 {
                assert_eq!(
                    initial[(previous * 16, 0)] != altered[(previous * 16, 0)],
                    previous <= face
                );
            }
        }
        let mut frames = Vec::new();
        for i in 0..8 {
            let frame = image::imageops::crop_imm(&initial, 48 + 16 * i, 0, 16, 16).to_image();
            assert!((2..=4).contains(&frame.pixels().filter(|p| p[3] > 0).count()));
            frames.push(frame);
        }
        assert!(frames.windows(2).all(|f| f[0] != f[1]));
    }
}
