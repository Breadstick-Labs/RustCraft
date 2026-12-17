//! Clip the source to the same empty quadrants used by collision. Faces
//! against a riser or another part of this source are never emitted.
use super::{Block, ChunkPos, ColumnVertex, WIDTH, color, face_tile, visibility};
use rustcraft_voxel::{lighting::ColumnLight, shape, water};

pub(super) fn water(
    out: &mut Vec<ColumnVertex>,
    pos: ChunkPos,
    p: [i32; 3],
    block: Block,
    read: &impl Fn([i32; 3]) -> Block,
    field: &ColumnLight,
) {
    let origin = [
        pos.x * WIDTH as i32 + p[0],
        p[1],
        pos.z * WIDTH as i32 + p[2],
    ]
    .map(|i| i as f32);
    let water = shape::stair_water(block, shape::horizontal(p, read));
    let heights = water::corners(p, read);
    for part in water.parts() {
        for axis in 0..3 {
            for positive in [false, true] {
                if (positive && part.max[axis] != 16) || (!positive && part.min[axis] != 0) {
                    continue;
                }
                let mut outside = p;
                outside[axis] += if positive { 1 } else { -1 };
                let neighbor = read(outside);
                if visibility::solid(neighbor) || neighbor.water_material().is_water() {
                    continue;
                }
                let light = field.sample(outside);
                let shade = color(Block::Water, axis, positive);
                let tile = face_tile(Block::Water, u32::from(axis == 1));
                let order = if positive { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
                for index in order {
                    let [u, v] =
                        [[false, false], [true, false], [true, true], [false, true]][index];
                    let mut high = [false; 3];
                    high[axis] = positive;
                    high[(axis + 1) % 3] = u;
                    high[(axis + 2) % 3] = v;
                    let [x, mut y, z] = std::array::from_fn(|i| {
                        f32::from(if high[i] { part.max[i] } else { part.min[i] }) / 16.
                    });
                    if high[1] {
                        y = water::height(heights, x, z);
                    }
                    let point = [origin[0] + x, origin[1] + y, origin[2] + z];
                    out.push(ColumnVertex::new(point, shade, tile, light, 0));
                }
            }
        }
    }
}

#[test]
fn wet_stair_surfaces_cover_only_open_quarters_in_all_five_shapes() {
    let mut w = rustcraft_voxel::World::new(230);
    let pos = ChunkPos::at(4, 4);
    let p = [4, 110, 4];
    let field = ColumnLight::build(w.column(pos), [None; 8]);
    let mut seen = 0;
    for &b in Block::ALL {
        let Some(stair) = b.stair() else {
            continue;
        };
        for face in 0..3 {
            let base = if matches!(b.launch_id(), 140 | 141 | 146 | 148) {
                stair.source()
            } else {
                stair.item()
            };
            assert_eq!(face_tile(b, face), face_tile(base, face));
            assert_eq!(super::source_tile(b, face), super::source_tile(base, face));
        }
        for (end, turn) in [(0, 0), (0, 1), (0, 3), (2, 1), (2, 3)] {
            let d = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][(stair.facing ^ end) as usize];
            let q = std::array::from_fn(|i| p[i] + d[i]);
            let read = |at: [i32; 3]| {
                if at == p {
                    b
                } else if at == q && turn != 0 {
                    stair.block((stair.facing + turn) % 4, stair.upper, false)
                } else {
                    Block::Air
                }
            };
            let mask = stair.quadrants(shape::horizontal(p, read));
            let mut out = vec![];
            water(&mut out, pos, p, b, &read, &field);
            let mut covered = 0;
            for quad in out.as_chunks::<4>().0 {
                assert!(quad.iter().all(ColumnVertex::translucent));
                let xyz: Vec<_> = quad
                    .iter()
                    .map(|v| {
                        let at = v.position();
                        let [x, y, z] = std::array::from_fn(|axis| at[axis] - p[axis] as f32);
                        assert!(if stair.upper {
                            (0.0..=0.5).contains(&y)
                        } else {
                            (0.5..=water::SOURCE_HEIGHT).contains(&y)
                        });
                        [x, y, z]
                    })
                    .collect();
                if xyz.iter().all(|v| v[1] == xyz[0][1]) {
                    assert_eq!(
                        xyz[0][1],
                        if stair.upper {
                            0.
                        } else {
                            water::SOURCE_HEIGHT
                        }
                    );
                    for i in 0..4 {
                        let a = 0.25 + 0.5 * (i % 2) as f32;
                        let c = 0.25 + 0.5 * (i / 2) as f32;
                        if xyz.iter().any(|v| v[0] < a && v[2] < c)
                            && xyz.iter().any(|v| v[0] > a && v[2] > c)
                        {
                            assert_eq!(covered & (1 << i), 0);
                            covered |= 1 << i;
                        }
                    }
                }
            }
            assert_eq!(covered, if stair.wet { 15 ^ mask } else { 0 }, "{b:?}");
            seen += 1;
        }
    }
    assert_eq!(seen, 47 * 16 * 5);
}
