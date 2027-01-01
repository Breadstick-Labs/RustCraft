//! Guide marks and pending placements live outside the chunk cache.
//! Both can disappear on the next frame without remeshing.
use super::{RenderState, TerrainGpu, Vec3, World};
use crate::terrain::{BRIGHT, MINIATURE, Vertex, color, face_index, face_tile};
use rustcraft_survival::{Stack, progress::Mode};
use rustcraft_voxel::Block;

pub(crate) fn held(mode: Mode, stack: Option<Stack>) -> Option<u16> {
    stack
        .filter(|s| mode == Mode::Creative && matches!(s.id, 4389..=4391) && s.valid())
        .map(|s| s.id)
}

// A granted Light also exposes its selection box outside Creative. The
// floating marks and HUD identification still require the Creative tool.
pub(crate) fn light_outline(block: rustcraft_voxel::Block, hand: Option<Stack>) -> bool {
    block.light_level().is_some() && hand.is_some_and(|s| s.id == 4390 && s.valid())
}

#[test]
fn guide_marks_follow_the_targeting_hand_and_reject_invalid_light_levels() {
    use rustcraft_survival::life::Explorer;

    let mut actor = Explorer::default();
    let light = Block::light(7, false);
    for id in 4389..=4391 {
        actor.gear.offhand = Some(Stack::one(id));
        for main in [None, Some(Stack::one(278))] {
            actor.pack.items.belt[2] = main;
            let aiming = actor.targeting_stack(2);
            assert_eq!(held(Mode::Creative, aiming), Some(id));
            assert_eq!(held(Mode::Survival, aiming), None);
            assert_eq!(light_outline(light, aiming), id == 4390);
            assert_eq!(actor.pack.items.belt[2], main);
        }
        actor.pack.items.belt[2] = Some(Stack::one(4));
        let aiming = actor.targeting_stack(2);
        assert_eq!(held(Mode::Creative, aiming), None);
        assert!(!light_outline(light, aiming));
    }
    actor.pack.items.belt[2] = Some(Stack {
        meta: 17,
        ..Stack::one(4390)
    });
    assert_eq!(held(Mode::Creative, actor.targeting_stack(2)), None);
}

#[test]
fn a_held_light_exposes_its_bounds_without_creative_markers() {
    use rustcraft_voxel::{Block, player::selection_bounds, shape::Bounds};
    let mut w = World::new(73);
    let gift = Some(Stack::one(4390));
    for level in 0..=15 {
        for wet in [false, true] {
            let block = Block::light(level, wet);
            w.set(0, 110, 0, block);
            assert_eq!(
                selection_bounds(&mut w, [0, 110, 0]),
                Some(Bounds {
                    min: [0; 3],
                    max: [16; 3]
                })
            );
            let tagged = Some(Stack {
                meta: u64::from(level) + 1,
                ..Stack::one(4390)
            });
            for stack in [gift, tagged] {
                assert!(light_outline(block, stack));
                assert_eq!(held(Mode::Survival, stack), None);
                assert_eq!(held(Mode::Hardcore, stack), None);
                assert_eq!(held(Mode::Creative, stack), Some(4390));
            }
            for other in [
                None,
                Some(Stack::one(4389)),
                Some(Stack::one(4391)),
                Some(Stack {
                    meta: 17,
                    ..Stack::one(4390)
                }),
            ] {
                assert!(!light_outline(block, other));
            }
        }
    }
    for other in [
        Block::Barrier,
        Block::WetBarrier,
        Block::StructureVoid,
        Block::Air,
    ] {
        assert!(!light_outline(other, gift));
    }
}

// Visit the closest cells first and cap the dynamic draw even inside a
// densely filled build. Never load terrain on behalf of the renderer.
fn marks(vertices: &mut Vec<Vertex>, world: &World, eye: Vec3, id: u16) {
    static OFFSETS: std::sync::LazyLock<Vec<glam::IVec3>> = std::sync::LazyLock::new(|| {
        let mut cells = Vec::new();
        for z in -8..=8 {
            for x in -8..=8 {
                for y in -8..=8 {
                    let offset = glam::ivec3(x, y, z);
                    if offset.length_squared() <= 64 {
                        cells.push(offset);
                    }
                }
            }
        }
        cells.sort_by_key(|p| p.length_squared());
        cells
    });
    let origin = eye.floor().as_ivec3();
    for &offset in OFFSETS.iter() {
        let p = origin + offset;
        let Some(block) = world
            .loaded_block(p.to_array())
            .filter(|b| b.operator_indicator(id))
        else {
            continue;
        };
        let center = p.as_vec3() + Vec3::splat(0.5);
        let normal = (eye - center).normalize_or(Vec3::Z);
        let right = Vec3::Y.cross(normal).normalize_or(Vec3::X);
        let up = normal.cross(right);
        let tile = face_tile(block, 0) | BRIGHT | MINIATURE;
        for [x, y] in [
            [-1., -1.],
            [1., -1.],
            [1., 1.],
            [-1., -1.],
            [1., 1.],
            [-1., 1.],
        ] {
            vertices.push(Vertex {
                pos: (center + (x * right + y * up) * 0.29).to_array(),
                color: [1.; 3],
                tile,
            });
        }
        if vertices.len() >= 512 * 6 {
            break;
        }
    }
}

// Only full opaque cubes are eligible. Keep the world texture projection
// and crack shader, and sample light outside each face as terrain does.
fn placement(
    vertices: &mut Vec<Vertex>,
    cell: [i32; 3],
    block: Block,
    sample: impl Fn([f32; 3]) -> Option<u8>,
) {
    let start = vertices.len();
    let at = cell.map(|n| n as f32);
    crate::avatars::cuboid(vertices, at, 0., [0.5; 3], [0.5; 3], [1.; 3]);
    for (i, face) in vertices[start..]
        .as_chunks_mut::<6>()
        .0
        .iter_mut()
        .enumerate()
    {
        let axis = i / 2;
        let positive = i % 2 == 1;
        let tile = face_tile(block, face_index(block, axis, positive));
        let tint = color(block, axis, positive);
        let mut outside = at;
        outside[axis] += if positive { 1. } else { -1. };
        // A neighboring column may still be loading at a seam.
        let light = sample(outside)
            .or_else(|| sample(at))
            .map(|level| (level & 0xf0) | (level & 15).max(block.emission()));
        for v in face {
            v.color = tint;
            v.tile = tile | BRIGHT;
            if let Some(level) = light {
                v.light(level);
            }
        }
    }
}

impl TerrainGpu {
    pub(crate) fn indicators(
        &mut self,
        state: &RenderState,
        world: &World,
        eye: Vec3,
        tool: Option<u16>,
        previews: &[([i32; 3], Block)],
    ) {
        self.marks.clear();
        if let Some(id) = tool {
            marks(&mut self.marks, world, eye, id);
        }
        for &(cell, block) in previews {
            placement(&mut self.marks, cell, block, |p| self.columns.sample(p));
        }
        super::upload_mesh(
            &mut self.indicators,
            &self.marks,
            &state.device,
            &state.queue,
        );
    }
}

#[test]
fn placements_have_world_textures_full_cell_bounds_and_outward_lit_faces() {
    let mut vertices = Vec::new();
    for (cell, block) in [([8, 120, 5], Block::Dirt), ([-1, -12, 16], Block::Grass)] {
        let at = Vec3::from(cell.map(|n| n as f32));
        let start = vertices.len();
        placement(&mut vertices, cell, block, |p| {
            Some(if p[1] > at.y { 0xf0 } else { 0x53 })
        });
        assert_eq!(vertices.len() - start, 36);
        for (i, triangle) in vertices[start..].as_chunks::<3>().0.iter().enumerate() {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(triangle[i].pos) - at);
            let axis = i / 4;
            let positive = i % 4 >= 2;
            let mut normal = Vec3::ZERO;
            normal[axis] = if positive { 1. } else { -1. };
            assert_eq!((b - a).cross(c - a), normal);
            let tile = face_tile(block, face_index(block, axis, positive));
            let light: u32 = if normal == Vec3::Y { 0xf0 } else { 0x53 };
            for v in triangle {
                let corner = Vec3::from(v.pos) - at;
                assert!(corner.to_array().iter().all(|&n| n == 0. || n == 1.));
                assert_eq!(corner[axis], if positive { 1. } else { 0. });
                assert_eq!(v.color, color(block, axis, positive));
                assert_eq!(v.tile, tile | (light << 9));
            }
        }
    }
}

#[test]
fn indicators_require_the_matching_creative_hand_and_follow_edits_across_a_border() {
    use rustcraft_voxel::Block;
    let mut world = World::new(73);
    let eye = Vec3::new(15.5, 110.5, 0.5);
    for (i, b) in [
        Block::WetBarrier,
        Block::WetLight0,
        Block::StructureVoid,
        Block::CaveAir,
        Block::VoidAir,
    ]
    .into_iter()
    .enumerate()
    {
        world.set(15 + i as i32, 109, 0, b);
    }
    let loaded = world.loaded_count();
    let mut vertices = vec![];
    for (id, b) in [
        (4389, Block::Barrier),
        (4390, Block::Light0),
        (4391, Block::StructureVoid),
    ] {
        let stack = Some(Stack::one(id));
        assert_eq!(held(Mode::Survival, stack), None);
        assert_eq!(held(Mode::Creative, stack), Some(id));
        vertices.clear();
        marks(&mut vertices, &world, eye, id);
        assert_eq!(vertices.len(), 6);
        assert!(vertices.iter().all(
            |v| v.tile == face_tile(b, 0) | BRIGHT | MINIATURE && Vec3::from(v.pos).is_finite()
        ));
    }
    assert_eq!(held(Mode::Creative, Some(Stack::one(1))), None);
    assert_eq!(held(Mode::Creative, None), None);
    world.set(16, 109, 0, Block::Air);
    vertices.clear();
    marks(&mut vertices, &world, eye, 4390);
    assert!(vertices.is_empty());
    assert_eq!(world.loaded_count(), loaded);
}
