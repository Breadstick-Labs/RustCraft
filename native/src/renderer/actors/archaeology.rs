//! A find is a preview, never an entity. Read the first brushed face from
//! the replicated state and use the same roll as the eventual payout.
use super::{ActorFrame, Columns, Vertex};
use glam::Vec3;
use rustcraft_survival::life::brush_loot;
use rustcraft_voxel::{Block, ChunkPos, WIDTH, World};

fn finds(world: &World, listener: [f32; 3]) -> impl Iterator<Item = ([i32; 3], Block)> + '_ {
    let [x, _, z] = listener.map(|v| v.floor() as i32);
    let center = ChunkPos::at(x, z);
    // Dusted states only occur in edited cells. Never generate or reload
    // terrain here. Limit the batch even on a hand-edited Studio set.
    world
        .edits_near(center, 1)
        .filter(|&pos| world.loaded(pos).is_some())
        .flat_map(move |pos| {
            world.column_edits(pos).filter_map(move |(index, block)| {
                block.brush_face()?;
                let i = index as usize;
                let cell = [
                    pos.x * WIDTH as i32 + (i % WIDTH) as i32,
                    world.min_y() + (i / (WIDTH * WIDTH)) as i32,
                    pos.z * WIDTH as i32 + (i / WIDTH % WIDTH) as i32,
                ];
                let at = Vec3::from(cell.map(|v| v as f32 + 0.5));
                (at.distance_squared(listener.into()) <= 16. * 16.).then_some((cell, block))
            })
        })
        .take(24)
}

fn emerge(out: &mut Vec<Vertex>, seed: u64, cell: [i32; 3], block: Block) -> Option<[f32; 3]> {
    let normal = Vec3::from(block.brush_face()?.map(|v| v as f32));
    let stage = f32::from(block.dusted()?);
    let stack = brush_loot(seed, cell, block)?;
    let surface = Vec3::from(cell.map(|v| v as f32 + 0.5)) + normal * 0.5;
    // Tilt the find out of the sediment. Keep its local depth axis too:
    // most finds are two-sided sprites, but a sniffer egg has a shell.
    let up = if normal.y == 0. {
        Vec3::Y
    } else {
        -Vec3::Z * normal.y
    };
    let right = up.cross(normal);
    let along = up * 0.8 + normal * 0.6;
    let depth = right.cross(along);
    let start = out.len();
    crate::avatars::miniature(out, [0.; 3], 0., stack);
    let center = surface + normal * ((stage - 1.) * 0.064 - 0.042);
    for v in &mut out[start..] {
        v.pos = (center + right * v.pos[0] + along * v.pos[1] + depth * v.pos[2]).to_array();
    }
    Some((surface + normal * 0.15).to_array())
}

pub(super) fn append(out: &mut Vec<Vertex>, columns: &Columns, frame: &ActorFrame<'_>) {
    for (cell, block) in finds(frame.world, frame.listener) {
        let start = out.len();
        if let Some(at) = emerge(out, frame.world.seed(), cell, block) {
            columns.illuminate_at(&mut out[start..], at);
        }
    }
}

#[test]
fn archaeology_preview_uses_the_actual_roll_and_only_the_original_face() {
    let mut world = World::new(73);
    let cell = [-19, 104, 16];
    let center = cell.map(|v| v as f32 + 0.5);
    for block in [
        Block::DesertWellSand,
        Block::WarmRuinSand,
        Block::ColdRuinGravel,
        Block::TrailGravel,
        Block::RareTrailGravel,
        Block::DesertPyramidSand,
        Block::SuspiciousSand3,
        Block::SuspiciousGravel3,
        Block::Sand,
    ] {
        world.set(cell[0], cell[1], cell[2], block);
        assert!(finds(&world, center).next().is_none());
        assert!(emerge(&mut vec![], world.seed(), cell, block).is_none());
    }
    for face in [
        [0, 1, 0],
        [0, -1, 0],
        [1, 0, 0],
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
    ] {
        let n = Vec3::from(face.map(|v| v as f32));
        let mut prior = 0.;
        for stage in 1..=3 {
            let block = Block::DesertWellSand.with_dust(stage, face).unwrap();
            world.set(cell[0], cell[1], cell[2], block);
            assert_eq!(finds(&world, center).collect::<Vec<_>>(), [(cell, block)]);
            let mut out = vec![];
            emerge(&mut out, world.seed(), cell, block).unwrap();
            let reach = out
                .iter()
                .map(|v| n.dot(Vec3::from(v.pos) - Vec3::from(center)) - 0.5)
                .fold(0., f32::max);
            assert!(reach > prior && reach < 0.25);
            prior = reach;
            let stack = brush_loot(world.seed(), cell, block).unwrap();
            let [u, v] = crate::item_art::sprite_origin(stack).map(|v| v as f32);
            assert_eq!(out.len(), 12);
            assert!(
                out.iter()
                    .all(|p| (u..u + 16.).contains(&p.color[0])
                        && (v..v + 16.).contains(&p.color[1]))
            );
        }
    }
    world.unload(ChunkPos::at(cell[0], cell[2]));
    assert!(finds(&world, center).next().is_none());
}

#[test]
fn ocean_ruin_previews_keep_the_rolled_sprite_or_egg_model_on_all_six_faces() {
    use rustcraft_survival::Stack;

    let cell = [15, 116, 0];
    let center = Vec3::from(cell.map(|v| v as f32 + 0.5));
    for (seed, id) in [
        (6, 263),
        (2, 388),
        (10, 296),
        (13, 290),
        (17, 371),
        (1, 693),
        (20, 694),
        (9, 4375),
        (21, 695),
        (36, 258),
        (1, 696),
        (20, 697),
        (9, 698),
        (21, 699),
    ] {
        let source = if (696..=699).contains(&id) {
            Block::ColdRuinGravel
        } else {
            Block::WarmRuinSand
        };
        let stack = Stack::one(id);
        let mut model = vec![];
        crate::avatars::miniature(&mut model, [0.; 3], 0., stack);
        assert_eq!(model.len(), if id == 4375 { 36 } else { 12 });
        for face in [
            [0, 1, 0],
            [0, -1, 0],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, 1],
            [0, 0, -1],
        ] {
            let n = Vec3::from(face.map(|v| v as f32));
            let mut prior = 0.;
            for stage in 1..=3 {
                let block = source.with_dust(stage, face).unwrap();
                let mut out = vec![];
                let at = emerge(&mut out, seed, cell, block).unwrap();
                assert!((Vec3::from(at) - center - n * 0.65).length() < 0.00001);
                assert_eq!(out.len(), model.len());
                let mut reach = 0_f32;
                for (v, expected) in out.iter().zip(&model) {
                    assert_eq!(v.tile, expected.tile);
                    assert_eq!(v.color, expected.color);
                    let pos = Vec3::from(v.pos);
                    reach = reach.max(n.dot(pos - center) - 0.5);
                    // A flattened shell loses the distance between opposite corners.
                    let actual = pos.distance(out[0].pos.into());
                    let original = Vec3::from(expected.pos).distance(model[0].pos.into());
                    assert!((actual - original).abs() < 0.00002, "{id} {face:?}");
                }
                assert!(reach > prior && reach < 0.26);
                prior = reach;
            }
        }
    }
}
