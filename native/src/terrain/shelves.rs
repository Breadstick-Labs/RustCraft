//! The rear board occupies three sixteenths. Two deeper lips frame a
//! continuous recess whenever neighboring slots are powered together.
use rustcraft_voxel::{Block, shape::Bounds};

const fn rotate(mut b: Bounds, mut turns: usize) -> Bounds {
    while turns > 0 {
        let [x, y, z] = b.min;
        let [a, c, d] = b.max;
        b.min = [16 - d, y, x];
        b.max = [16 - z, c, a];
        turns -= 1;
    }
    b
}

const fn piece(x: u8, y: u8, z: u8, a: u8, b: u8, c: u8) -> Bounds {
    Bounds {
        min: [x, y, z],
        max: [a, b, c],
    }
}

// Draw the lower lip first, then the lining, the uprights and the
// cornice. The inventory projector paints in this order without depth.
const LENGTHS: [usize; 5] = [7, 5, 4, 3, 4];
const MODELS: [[[Bounds; 7]; 5]; 4] = {
    let mut models = [[[piece(0, 0, 0, 0, 0, 0); 7]; 5]; 4];
    let mut t = 0;
    while t < 4 {
        let mut power = 0;
        while power < 5 {
            let mut parts = [
                piece(0, 0, 11, 16, 4, 16),
                piece(0, 4, 13, 16, 12, 16),
                piece(0, 12, 11, 16, 16, 16),
                piece(15, 4, 12, 16, 12, 13),
                piece(0, 4, 12, 1, 12, 13),
                piece(10, 4, 12, 11, 12, 13),
                piece(5, 4, 12, 6, 12, 13),
            ];
            if power == 4 {
                parts.swap(3, 4);
            }
            parts.swap(2, LENGTHS[power] - 1);
            let mut i = 0;
            while i < parts.len() {
                parts[i] = rotate(parts[i], t);
                i += 1;
            }
            models[t][power] = parts;
            power += 1;
        }
        t += 1;
    }
    models
};

pub(super) fn parts(b: Block) -> &'static [Bounds] {
    let power = usize::from(b.shelf_power());
    &MODELS[usize::from(b.storage_turn())][power][..LENGTHS[power]]
}

pub(super) fn face(b: Block, part: &Bounds, axis: usize, positive: bool) -> u32 {
    let turn = b.storage_turn();
    let depth = if turn.is_multiple_of(2) { 2 } else { 0 };
    if axis == 1 {
        if depth == 2 { 1 } else { 3 }
    } else if axis == depth
        && positive == matches!(turn, 1 | 2)
        && part.max[depth] - part.min[depth] > 1
    {
        if part.min[1] == 0 && b.shelf_power() != 0 {
            crate::textures::shelves::CATCH
        } else {
            0
        }
    } else {
        2
    }
}

pub(super) fn water(b: Block, mut draw: impl FnMut(Bounds)) {
    let turns = usize::from(b.storage_turn());
    draw(rotate(piece(0, 0, 0, 16, 16, 11), turns));
    // Only the open ends of the recess are exposed to the neighboring
    // cells. The uprights close half the depth of each unlinked end.
    let power = b.shelf_power();
    let left = if matches!(power, 3 | 4) { 13 } else { 12 };
    let right = if matches!(power, 2 | 3) { 13 } else { 12 };
    draw(rotate(piece(0, 4, 11, 1, 12, right), turns));
    draw(rotate(piece(15, 4, 11, 16, 12, left), turns));
}

#[test]
fn shelf_parts_follow_every_turn_and_open_only_the_joined_ends() {
    use super::{ColumnVertex, mesh_column, partial_block, tile_index};
    use crate::textures::shelves as art;
    use rustcraft_voxel::{ChunkPos, Column, Generator, World, shape};
    let mut world = World::with_generator(41, Generator::Tall);
    let pos = ChunkPos::at(-1, 0);
    world.install(pos, Column::empty_for(world.generator()));
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_wood_shelf()) {
        count += 1;
        let t = b.storage_turn();
        let power = b.shelf_power();
        assert!(partial_block(b));
        let bounds = shape::at(b, [Block::Air; 4], false).parts()[0];
        let boards = parts(b);
        assert_eq!(boards.len(), [7, 5, 4, 3, 4][power as usize]);
        for piece in boards {
            for i in 0..3 {
                assert!(piece.min[i] >= bounds.min[i] && piece.max[i] <= bounds.max[i]);
            }
        }
        let bar = |x| boards.contains(&rotate(piece(x, 4, 12, x + 1, 12, 13), t as usize));
        assert_eq!(bar(15), matches!(power, 0..=2));
        assert_eq!(bar(0), matches!(power, 0 | 1 | 4));
        assert_eq!(bar(5) && bar(10), power == 0);
        let base = art::FIRST + u32::from(b.launch_id() - 4354) * 4;
        let catch = art::selector(b.launch_id(), art::CATCH).unwrap();
        let front = [(2, false), (0, true), (2, true), (0, false)][t as usize];
        for part in boards {
            for axis in 0..3 {
                for positive in [false, true] {
                    assert_eq!(
                        face(b, part, axis, positive) == art::CATCH,
                        power != 0 && part.min[1] == 0 && (axis, positive) == front,
                        "{b:?} {part:?}"
                    );
                }
            }
        }
        let mut model = Vec::new();
        crate::avatars::miniature_block(&mut model, [0.; 3], 0.4, b, None);
        assert_eq!(model.len(), 36 * boards.len());
        assert_eq!(
            model.iter().filter(|v| tile_index(v.tile) == catch).count(),
            if power == 0 { 0 } else { 6 }
        );
        for face in [0, if t.is_multiple_of(2) { 1 } else { 3 }, 2] {
            assert!(model.iter().any(|v| tile_index(v.tile) == base + face));
        }
        // Exercise the full mesher for all orientations and joins on
        // opposite ends of the atlas, including the second texture bank.
        if !matches!(b.launch_id(), 4354 | 4366) {
            continue;
        }
        world.set(-1, -18, 0, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        assert_eq!(
            mesh.iter().any(ColumnVertex::translucent),
            b.is_waterlogged()
        );
        let mut has_catch = false;
        for v in &mesh {
            let select = u32::from(v.material & 511 | (v.material >> 3) & 3584);
            if !v.translucent() {
                has_catch |= select == catch;
                assert!(
                    select == catch || (base..base + 4).contains(&select),
                    "{b:?} {select}"
                );
            } else {
                let p = v.position();
                let depth = match t {
                    0 => p[2],
                    1 => -p[0],
                    2 => 1. - p[2],
                    _ => 1. + p[0],
                };
                assert!(depth <= 13. / 16.);
            }
        }
        assert_eq!(has_catch, power != 0);
        assert!(
            mesh.iter()
                .any(|v| u32::from(v.material & 511 | (v.material >> 3) & 3584) == base)
        );
    }
    assert_eq!(count, 520);
}
