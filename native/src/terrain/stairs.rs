//! Clip sources to the same open stair quadrants and wall strips. Faces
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
    walls: &mut super::models::WallCache,
) {
    let origin = [
        pos.x * WIDTH as i32 + p[0],
        p[1],
        pos.z * WIDTH as i32 + p[2],
    ]
    .map(|i| i as f32);
    let heights = water::corners(p, read);
    let mut draw = |part: shape::Bounds| {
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
                    let surface = water::height(heights, x, z);
                    if high[1] && part.max[1] == 16 {
                        y = surface;
                    } else {
                        y = y.min(surface);
                    }
                    let point = [origin[0] + x, origin[1] + y, origin[2] + z];
                    out.push(ColumnVertex::new(point, shade, tile, light, 0));
                }
            }
        }
    };
    if block.is_wood_shelf() {
        super::shelves::water(block, draw);
    } else if matches!(block.launch_id(), 4329 | 4332 | 4333) {
        draw(shape::Bounds {
            min: [0, 8, 0],
            max: [16; 3],
        });
    } else if matches!(block.launch_id(), 85 | 96 | 229 | 4275) {
        let assembly = shape::resolve(block, p, false, read);
        shape::fixture_water(block, &assembly).for_each(draw);
    } else if block.is_wall() {
        walls.form(p, read).water().for_each(draw);
    } else {
        shape::stair_water(block, shape::horizontal(p, read))
            .parts()
            .iter()
            .copied()
            .for_each(draw);
    }
}

#[test]
fn wet_walls_fill_exact_openings_around_the_post_and_above_low_sides() {
    let mut w = rustcraft_voxel::World::new(23);
    let pos = ChunkPos::at(4, 4);
    let p = [4, 110, 4];
    let field = ColumnLight::build(w.column(pos), [None; 8]);
    for i in 0..9 {
        let source = Block::from_item(150, i).unwrap().with_waterlogged(true);
        for mask in 0..16 {
            let read = |q| {
                if q == p {
                    return source;
                }
                for (bit, n) in [[3, 110, 4], [5, 110, 4], [4, 110, 3], [4, 110, 5]]
                    .into_iter()
                    .enumerate()
                {
                    if q == n && mask & (1 << bit) != 0 {
                        return Block::CobblestoneWall;
                    }
                }
                Block::Air
            };
            let mut out = vec![];
            let mut cache = super::models::WallCache::default();
            water(&mut out, pos, p, source, &read, &field, &mut cache);
            let solid = cache.form(p, &read).geometry(false);
            let mut seen = [[0u8; 16]; 16];
            for q in out.as_chunks::<4>().0 {
                if !q
                    .iter()
                    .all(|v| v.position()[1] == 110. + water::SOURCE_HEIGHT)
                {
                    continue;
                }
                let [x, _, z] = q[0].position();
                let [u, _, v] = q[2].position();
                for row in &mut seen[((x - 4.) * 16.) as usize..((u - 4.) * 16.) as usize] {
                    for n in &mut row[((z - 4.) * 16.) as usize..((v - 4.) * 16.) as usize] {
                        *n += 1;
                    }
                }
            }
            for x in 0..16 {
                for z in 0..16 {
                    let open = !solid.parts().iter().any(|b| {
                        b.max[1] == 16
                            && (b.min[0]..b.max[0]).contains(&x)
                            && (b.min[2]..b.max[2]).contains(&z)
                    });
                    assert_eq!(
                        seen[x as usize][z as usize],
                        u8::from(open),
                        "{source:?} {mask} {x},{z}"
                    );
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
            let base = if matches!(b.launch_id(), 140 | 141 | 146 | 148 | 165 | 170 | 176 | 225) {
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
            water(&mut out, pos, p, b, &read, &field, &mut Default::default());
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
    assert_eq!(seen, 103 * 16 * 5);
}
