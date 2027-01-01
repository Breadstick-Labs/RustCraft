//! Two courses of timber, an inset bed of fuel, and a cutout which
//! terminates at the top of the cell. Collision stays seven texels high.
use super::{BRIGHT, ColumnVertex, MINIATURE, Vertex, pack_tile};
use crate::textures::hearth as art;
use glam::{Quat, Vec3};
use rustcraft_voxel::{Block, shape::Bounds};

const fn frame() -> [Bounds; 5] {
    [
        Bounds {
            min: [0, 0, 1],
            max: [16, 3, 5],
        },
        Bounds {
            min: [0, 0, 11],
            max: [16, 3, 15],
        },
        Bounds {
            min: [5, 0, 5],
            max: [11, 3, 11],
        },
        Bounds {
            min: [1, 3, 0],
            max: [5, 7, 16],
        },
        Bounds {
            min: [11, 3, 0],
            max: [15, 7, 16],
        },
    ]
}

pub(super) fn parts(block: Block) -> &'static [Bounds] {
    const NORTH: [Bounds; 5] = frame();
    const EAST: [Bounds; 5] = {
        let mut parts = frame();
        let mut i = 0;
        while i < parts.len() {
            parts[i].min.swap(0, 2);
            parts[i].max.swap(0, 2);
            i += 1;
        }
        parts
    };
    if block.campfire_turn().is_multiple_of(2) {
        &NORTH
    } else {
        &EAST
    }
}

pub(super) fn face(part: &Bounds, axis: usize, positive: bool) -> u32 {
    if axis == 1 {
        1
    } else if part.max[axis] == 16 {
        2
    } else if (part.min[axis] == 1) == positive {
        3
    } else {
        0
    }
}

pub(super) fn tile(block: Block, part: &Bounds, face: u32) -> u32 {
    let soul = block.launch_id() == 4247;
    pack_tile(if part.min == [5, 0, 5] {
        match (block.campfire_lit(), soul) {
            (false, _) => art::CHAR,
            (true, false) => art::COALS,
            (true, true) => art::SOUL_COALS,
        }
    } else {
        match face {
            1 if part.max[0] == 16 => art::ALONG_X,
            1 => art::ALONG_Z,
            2 => art::END,
            3 if !block.campfire_lit() => art::INNER,
            3 if soul => art::SOUL_HOT,
            3 => art::HOT,
            _ => art::BARK,
        }
    })
}

fn tongues(block: Block) -> (u32, [f32; 3]) {
    if block.launch_id() == 4247 {
        (pack_tile(art::SOUL_FLAME), [0.15, 0.89, 0.94])
    } else {
        (pack_tile(art::FLAME), [1., 0.65, 0.12])
    }
}

fn planes() -> impl Iterator<Item = [Vec3; 4]> {
    // Two outer tongues lean apart. A third crosses the center of the
    // rack, leaving enough room to see the embers and cooking slots.
    [(false, 6., 3.), (false, 10., 13.), (true, 6., 10.)]
        .into_iter()
        .flat_map(|(swap, a, b)| {
            let p = |x, y, z| {
                if swap {
                    Vec3::new(z, y, x)
                } else {
                    Vec3::new(x, y, z)
                }
            };
            let points = [p(0., 3., a), p(16., 3., a), p(16., 16., b), p(0., 16., b)];
            [points, [points[1], points[0], points[3], points[2]]]
        })
}

pub(super) fn flame(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    let (tile, color) = tongues(block);
    let base = Vec3::from(base.map(|n| n as f32));
    mesh.extend(
        planes()
            .flatten()
            .map(|p| ColumnVertex::new((base + p / 16.).into(), color, tile, light, 0)),
    );
}

pub(crate) fn miniature(out: &mut Vec<Vertex>, block: Block, at: [f32; 3], turn: Quat, scale: f32) {
    let (tile, color) = tongues(block);
    for points in planes() {
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(Vertex {
                pos: (Vec3::from(at) + turn * (points[i] - Vec3::splat(8.)) * scale).into(),
                color,
                tile: tile | MINIATURE | BRIGHT,
            });
        }
    }
}

#[test]
fn hearth_world_and_held_models_keep_wood_when_cold_and_water_when_wet() {
    use super::{mesh_column, tile_index};
    use rustcraft_voxel::{ChunkPos, Column, Generator, World};
    let mut world = World::with_generator(64, Generator::Tall);
    let pos = ChunkPos::at(-1, 0);
    world.install(pos, Column::empty_for(world.generator()));
    let mut observed = [0; 2];
    for &block in Block::ALL.iter().filter(|b| b.is_campfire()) {
        let soul = block.launch_id() == 4247;
        observed[usize::from(soul)] += 1;
        world.set(-1, -18, 0, block);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let select = |v: &ColumnVertex| u32::from(v.material & 511 | (v.material >> 3) & 3584);
        let count = |tile| mesh.iter().filter(|v| select(v) == tile).count();
        for tile in [art::END, art::BARK, art::ALONG_X, art::ALONG_Z] {
            assert!(count(tile) > 0, "{block:?} {tile}");
        }
        let fire = if soul { art::SOUL_FLAME } else { art::FLAME };
        let hot = if soul { art::SOUL_COALS } else { art::COALS };
        assert_eq!(count(fire), if block.campfire_lit() { 24 } else { 0 });
        assert_eq!(count(hot) > 0, block.campfire_lit());
        assert_eq!(count(art::CHAR) > 0, !block.campfire_lit());
        assert_eq!(
            mesh.iter().any(ColumnVertex::translucent),
            block.is_waterlogged()
        );
        assert_eq!(
            world.lit_campfires_near([-0.5, 6., 0.5]).count(),
            usize::from(block.campfire_lit())
        );
        let top = if block.campfire_turn().is_multiple_of(2) {
            art::ALONG_Z
        } else {
            art::ALONG_X
        };
        assert!(
            mesh.iter()
                .any(|v| select(v) == top && v.position()[1] == -18. + 7. / 16.)
        );
        let mut held = Vec::new();
        crate::avatars::miniature_block(&mut held, [0.; 3], 0.4, block, None);
        assert_eq!(
            held.iter().filter(|v| tile_index(v.tile) == fire).count(),
            if block.campfire_lit() { 36 } else { 0 }
        );
        assert!(held.iter().any(|v| tile_index(v.tile) == art::END));
    }
    assert_eq!(observed, [24, 24]);
}
