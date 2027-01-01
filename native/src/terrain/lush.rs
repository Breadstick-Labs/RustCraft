//! Models whose visible outline differs from the selection box. All vertices
//! use sixteenths of a block so neighboring pieces share a texture grid.
use super::{ColumnVertex, color, face_tile, pack_tile};
use crate::textures::lush::{BRACT, CALYX, FRINGE, PAD, PETALS, RIM, ROOT, SHOOT, SMALL, SPORE};
use rustcraft_voxel::{Block, Tilt};

struct Plant<'a> {
    mesh: &'a mut Vec<ColumnVertex>,
    origin: [f32; 3],
    tint: [f32; 3],
    light: u8,
    submerged: bool,
}

type Point = [i32; 3];

/// Two branching roots pass behind the perforated shell. Inset the
/// ends so they do not repeat the full width of the outer face.
pub(super) fn root_core(mesh: &mut Vec<ColumnVertex>, base: Point, block: Block, light: u8) {
    let mut roots = Plant {
        mesh,
        origin: base.map(|n| n as f32),
        tint: color(block, 1, false),
        light,
        submerged: block.is_waterlogged(),
    };
    let branches = face_tile(block, 0);
    roots.panel(branches, [[2, 0, 3], [14, 0, 12], [14, 16, 14], [2, 16, 5]]);
    roots.panel(branches, [[3, 0, 14], [12, 0, 2], [14, 16, 2], [5, 16, 14]]);
}

impl Plant<'_> {
    fn panel(&mut self, tile: u32, corners: [Point; 4]) {
        for index in [0, 1, 2, 3, 3, 2, 1, 0] {
            // The fluid skin lies exactly on the outer faces. Keep both
            // the blade and its lip slightly inside that translucent shell.
            let q = std::array::from_fn(|axis| {
                let n = corners[index][axis];
                let local = n as f32 / 16.;
                let margin = 1. / 256.;
                self.origin[axis]
                    + if self.submerged && axis != 1 {
                        local.clamp(margin, 1. - margin)
                    } else {
                        local
                    }
            });
            self.mesh
                .push(ColumnVertex::new(q, self.tint, tile, self.light, 0));
        }
    }

    fn floor(&mut self, tile: u32, y: i32, margin: i32) {
        let a = margin;
        let b = 16 - margin;
        self.panel(tile, [[a, y, a], [b, y, a], [b, y, b], [a, y, b]]);
    }

    fn stems(&mut self, tile: u32, [x, z]: [i32; 2], radius: i32, height: i32) {
        for d in [radius, -radius] {
            self.panel(
                tile,
                [
                    [x - radius, 0, z - d],
                    [x + radius, 0, z + d],
                    [x + radius, height, z + d],
                    [x - radius, height, z - d],
                ],
            );
        }
    }

    fn rim(&mut self, tile: u32, y: i32, low: i32) {
        for n in 0..4 {
            self.panel(
                tile,
                [[0, low, 0], [16, low, 0], [16, y, 0], [0, y, 0]].map(|p| rotate(p, n)),
            );
        }
    }

    // A solid shoot keeps its width when a tilted blade moves off the
    // center of the cell. Clip the top edge to the slope at the hinge.
    fn shoot(&mut self, turn: u8, z: i32, heights: [i32; 2]) {
        let ring = [[7, 0, z - 1], [9, 0, z - 1], [9, 0, z + 1], [7, 0, z + 1]];
        for n in 0..4 {
            let m = (n + 1) % 4;
            let mut tip = ring[n];
            let mut next = ring[m];
            tip[1] = heights[n / 2];
            next[1] = heights[m / 2];
            self.panel(
                pack_tile(SHOOT),
                [ring[n], ring[m], next, tip].map(|q| rotate(q, turn)),
            );
        }
    }

    // Small pointed blades grow from alternate sides of the shoot.
    // Keep the inner edge on the stalk and trim the tip to one texel.
    fn bracts(&mut self, turn: u8, z: i32, y: i32) {
        for (side, rise) in [(-1, 0), (1, 2)] {
            let x = 8 + side;
            let h = y + rise;
            let length = if rise == 0 { 4 } else { 3 };
            self.panel(
                pack_tile(BRACT),
                [
                    [x, h, z - 1],
                    [x, h + 1, z + 1],
                    [x + side * length, h + 3, z + 2],
                    [x + side * length, h + 2, z + 1],
                ]
                .map(|p| rotate(p, turn)),
            );
        }
    }

    fn leaf(&mut self, turn: u8, tilt: Tilt) {
        let (top, front, back) = match tilt {
            Tilt::Flat | Tilt::Unstable => ([15, 15], 15, 15),
            Tilt::Partial => ([12, 13], 8, 14),
            Tilt::Full => ([5, 9], 0, 14),
            Tilt::Stem => {
                self.shoot(turn, 12, [16, 16]);
                self.bracts(turn, 12, 2);
                self.bracts(turn, 12, 9);
                // Show the two cut ends when the block is exposed.
                for y in [0, 16] {
                    self.panel(
                        pack_tile(SHOOT),
                        [[7, y, 11], [9, y, 11], [9, y, 13], [7, y, 13]].map(|q| rotate(q, turn)),
                    );
                }
                return;
            }
        };
        self.shoot(turn, 12, top);
        let tip = if tilt == Tilt::Full { 8 } else { 0 };
        self.panel(
            pack_tile(PAD + u32::from(turn)),
            [
                [0, front, tip],
                [16, front, tip],
                [16, back, 16],
                [0, back, 16],
            ]
            .map(|p| rotate(p, turn)),
        );
        self.bracts(turn, 12, 1);
        if tilt == Tilt::Full {
            return;
        }
        if top[0] >= 12 {
            self.bracts(turn, 12, top[0] - 7);
        }
        // Each side maps to the corresponding masked run of the blade.
        // Terrain UVs advance along world +X or +Z regardless of rotation.
        for side in 0..4 {
            let edge = (turn + side) % 4;
            let tile = RIM + 2 * u32::from(side % 2) + u32::from(edge >= 2);
            let end = |d| {
                let [x, _, z] = rotate([d, 0, 0], side);
                let y = if z == 0 { front } else { back };
                let curl = if x == 16 && z == 0 { 3 } else { 2 };
                [rotate([x, y - curl, z], turn), rotate([x, y, z], turn)]
            };
            let [a, b] = end(0);
            let [c, d] = end(16);
            self.panel(pack_tile(tile), [a, c, d, b]);
        }
    }
}

fn rotate([mut x, y, mut z]: Point, turn: u8) -> Point {
    for _ in 0..turn {
        (x, z) = (16 - z, x);
    }
    [x, y, z]
}

// A short, sloping spine on each of two ribs. The top texture's
// unused border supplies its pale tip. Keep the sides inset so the
// contact and damage volumes of the cactus are unchanged.
pub(super) fn spines(
    mesh: &mut Vec<ColumnVertex>,
    base: Point,
    axis: usize,
    positive: bool,
    light: u8,
) {
    let mut plant = Plant {
        mesh,
        origin: base.map(|n| n as f32),
        tint: color(Block::Cactus, axis, positive),
        light,
        submerged: false,
    };
    let depth = if positive { 15 } else { 1 };
    let outer = if positive { 16 } else { 0 };
    for (x, h) in if positive {
        [(2, 12), (13, 4)]
    } else {
        [(6, 4), (9, 12)]
    } {
        let mut points = [
            [x, h, depth],
            [x + 1, h, depth],
            [x + 1, h + 1, outer],
            [x, h + 1, outer],
        ];
        if axis == 0 {
            for p in &mut points {
                p.swap(0, 2);
            }
        }
        plant.panel(face_tile(Block::Cactus, 1), points);
    }
}

pub(super) fn append(
    mesh: &mut Vec<ColumnVertex>,
    base: Point,
    block: Block,
    light: u8,
    p: Point,
    read: &impl Fn(Point) -> Block,
) -> bool {
    let mut plant = Plant {
        mesh,
        origin: base.map(|n| n as f32),
        tint: color(block, 1, true),
        light,
        submerged: block.is_waterlogged(),
    };
    match block.launch_id() {
        189 => {
            // The carpet top is part of the greedy flat pass. Extend the
            // fringes only onto adjacent faces that can carry them.
            if block == Block::PaleMossCarpet {
                plant.rim(face_tile(block, 0), 1, 0);
                plant.floor(face_tile(block, 2), 0, 0);
            }
            let edges = rustcraft_voxel::shape::moss_edges(block, p, read);
            for (turn, height) in [3, 1, 0, 2].into_iter().zip(edges) {
                if height == 0 {
                    continue;
                }
                let h = i32::from(height);
                plant.panel(
                    pack_tile(FRINGE + u32::from(height < 16)),
                    [[0, 0, 1], [16, 0, 1], [16, h, 1], [0, h, 1]].map(|q| rotate(q, turn)),
                );
            }
        }
        191 | 192 => {
            plant.stems(pack_tile(ROOT), [8, 8], 2, 9);
            plant.floor(face_tile(block, 1), 16, 0);
            plant.floor(face_tile(block, 1), 8, 0);
            plant.rim(face_tile(block, 0), 16, 4);
        }
        196 => {
            for n in 0..4 {
                plant.panel(
                    pack_tile(SHOOT),
                    [[5, 15, 5], [11, 15, 5], [11, 16, 5], [5, 16, 5]].map(|q| rotate(q, n)),
                );
            }
            plant.floor(pack_tile(CALYX), 15, 0);
            for n in 0..4 {
                // Spread from the calyx, then bend the lobes down.
                // Match the shared vein at the turn in the petal.
                for panel in [
                    [[3, 11, 3], [13, 11, 3], [11, 15, 7], [5, 15, 7]],
                    [[4, 5, 0], [12, 5, 0], [13, 11, 3], [3, 11, 3]],
                ] {
                    plant.panel(pack_tile(PETALS), panel.map(|q| rotate(q, n)));
                }
            }
            if p[1] > 0 && read([p[0], p[1] - 1, p[2]]) == Block::Air {
                for n in 0..2 {
                    plant.panel(
                        pack_tile(SPORE),
                        [[0, -16, 8], [16, -16, 8], [16, 0, 8], [0, 0, 8]].map(|q| rotate(q, n)),
                    );
                }
            }
        }
        198 => plant.floor(face_tile(block, 1), 1, 0),
        200 => {
            let turn = block.plant_turn().unwrap();
            plant.shoot(turn, 8, [if block.small_upper() { 12 } else { 16 }; 2]);
            if !block.small_upper() {
                plant.bracts(turn, 8, 2);
                plant.bracts(turn, 8, 9);
            } else {
                for (x, y, z) in [(4, 5, 12), (12, 10, 12), (8, 14, 4)] {
                    // The runner starts under the blade and meets the
                    // central shoot two texels below the leaf.
                    let (dx, dz) = if x == 8 { (1, 0) } else { (0, 1) };
                    plant.panel(
                        pack_tile(SHOOT),
                        [
                            [8 - dx, y - 2, 8 - dz],
                            [8 + dx, y - 2, 8 + dz],
                            [x + dx, y, z + dz],
                            [x - dx, y, z - dz],
                        ]
                        .map(|q| rotate(q, turn)),
                    );
                    plant.panel(
                        pack_tile(SMALL + u32::from(turn)),
                        [
                            [x - 4, y, z - 4],
                            [x + 4, y, z - 4],
                            [x + 4, y, z + 4],
                            [x - 4, y, z + 4],
                        ]
                        .map(|q| rotate(q, turn)),
                    );
                    // Leave the clipped corner at either end of each lip.
                    for side in 0..4 {
                        let edge = |step, h| {
                            let [dx, _, dz] = rotate([step, 0, 4], side);
                            rotate([x + dx - 8, h, z + dz - 8], turn)
                        };
                        plant.panel(
                            pack_tile(BRACT),
                            [
                                edge(5, y - 1),
                                edge(11, y - if side == 0 { 2 } else { 1 }),
                                edge(11, y),
                                edge(5, y),
                            ],
                        );
                    }
                }
            }
        }
        201 => plant.leaf(block.plant_turn().unwrap(), block.tilt().unwrap()),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::mesh_column;
    use crate::textures::lush::index;
    use rustcraft_voxel::{ChunkPos, Generator, World};
    #[test]
    fn root_bundle_has_two_inner_panels_inside_both_shells() {
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-517, 516);
        for wet in [false, true] {
            let b = Block::MangroveRoots.with_waterlogged(wet);
            world.set(-517, 110, 516, b);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let mut inner = 0;
            let mut wet_faces = 0;
            for quad in mesh.as_chunks::<4>().0 {
                if quad[0].position()[1] < 110. {
                    continue;
                }
                if quad[0].translucent() {
                    wet_faces += 1;
                    continue;
                }
                if quad.iter().all(|v| {
                    let [x, _, z] = v.position();
                    (-516.95..-516.05).contains(&x) && (516.05..516.95).contains(&z)
                }) {
                    inner += 1;
                }
            }
            assert_eq!(inner, 4, "{b:?}");
            assert_eq!(wet_faces, if wet { 6 } else { 0 });
        }
    }

    #[test]
    fn dripleaf_side_blades_grow_from_the_shoot_and_rims_follow_the_turn() {
        for turn in 0..4 {
            for b in [
                Block::small_leaf(turn, false, false),
                Block::big_leaf(turn, Tilt::Stem, false),
                Block::big_leaf(turn, Tilt::Flat, false),
                Block::big_leaf(turn, Tilt::Partial, false),
                Block::big_leaf(turn, Tilt::Full, false),
            ] {
                let mut mesh = Vec::new();
                assert!(append(&mut mesh, [0; 3], b, 15, [0; 3], &|_| Block::Air));
                let mut sides = 0;
                let mut edges = 0;
                let [x, _, z] = rotate([8, 0, if b.launch_id() == 200 { 8 } else { 12 }], turn);
                for panel in mesh.as_chunks::<8>().0 {
                    let m = panel[0].material;
                    let selector = u32::from((m & 511) | ((m >> 3) & 1536));
                    if selector == BRACT {
                        for vertex in &panel[..2] {
                            let [a, h, c] = vertex.position().map(|v| v * 16.);
                            assert!((a - x as f32).abs() <= 1. && (c - z as f32).abs() <= 1.);
                            assert!((1. ..16.).contains(&h));
                        }
                        sides += 1;
                    } else if (RIM..RIM + 4).contains(&selector) {
                        let edge = (turn + edges) % 4;
                        let reversed = u32::from(edge >= 2);
                        assert_eq!(selector, RIM + 2 * u32::from(edges % 2) + reversed);
                        edges += 1;
                    }
                }
                assert_eq!(sides, if b.tilt() == Some(Tilt::Full) { 2 } else { 4 });
                assert_eq!(
                    edges,
                    if matches!(b.tilt(), Some(Tilt::Partial | Tilt::Flat)) {
                        4
                    } else {
                        0
                    }
                );
            }
        }
    }

    #[test]
    fn waterlogged_dripleaf_rims_never_share_a_plane_with_the_water() {
        for turn in 0..4 {
            for b in [
                Block::small_leaf(turn, true, true),
                Block::big_leaf(turn, Tilt::Flat, true),
                Block::big_leaf(turn, Tilt::Unstable, true),
                Block::big_leaf(turn, Tilt::Partial, true),
                Block::big_leaf(turn, Tilt::Full, true),
            ] {
                let mut mesh = Vec::new();
                assert!(append(&mut mesh, [-16, 64, 15], b, 15, [0; 3], &|_| {
                    Block::Air
                }));
                for v in mesh {
                    let [x, _, z] = v.position();
                    assert!(x > -16. && x < -15. && z > 15. && z < 16., "{b:?} {x} {z}");
                }
            }
        }
    }

    #[test]
    fn shoot_meets_the_leaf_during_every_tilt() {
        for turn in 0..4 {
            for (tilt, height) in [
                (Tilt::Flat, 15.),
                (Tilt::Unstable, 15.),
                (Tilt::Partial, 12.5),
                (Tilt::Full, 7.),
                (Tilt::Stem, 16.),
            ] {
                let mut mesh = Vec::new();
                let b = Block::big_leaf(turn, tilt, false);
                assert!(append(&mut mesh, [0; 3], b, 15, [0; 3], &|_| Block::Air));
                let [x, _, z] = rotate([8, 0, 12], turn);
                let mut tips = vec![];
                for vertex in &mesh[..32] {
                    let [a, h, c] = vertex.position().map(|v| v * 16.);
                    assert_eq!((a - x as f32).abs(), 1.);
                    assert_eq!((c - z as f32).abs(), 1.);
                    if h > 0. {
                        tips.push(h);
                    }
                }
                assert_eq!(tips.len(), 16);
                assert_eq!(tips.iter().sum::<f32>() / 16., height);
                if tilt != Tilt::Stem {
                    let [_, front, first] = mesh[32].position().map(|v| v * 16.);
                    let [_, back, _] = mesh[34].position().map(|v| v * 16.);
                    let depth = if tilt == Tilt::Full { 8. } else { 16. };
                    let hinge = back - (back - front) * 4. / depth;
                    assert_eq!(height, hinge, "{tilt:?} {turn} at {first}");
                }
            }
        }
    }

    #[test]
    fn pale_carpet_panels_meet_the_selected_upper_edges() {
        for mask in 0..16 {
            let top = Block::moss_fringe(mask).unwrap_or(Block::Air);
            let read = |[x, y, z]: Point| {
                if x != 0 || z != 0 {
                    Block::Stone
                } else if y == 0 {
                    Block::PaleMossCarpet
                } else {
                    top
                }
            };
            let mut mesh = Vec::new();
            assert!(append(
                &mut mesh,
                [0; 3],
                Block::PaleMossCarpet,
                15,
                [0; 3],
                &read
            ));
            let panels = &mesh[40..];
            assert_eq!(panels.len(), 32);
            for (i, panel) in panels.as_chunks::<8>().0.iter().enumerate() {
                let height = panel
                    .iter()
                    .map(|v| v.position()[1] * 16.)
                    .fold(0., f32::max);
                assert_eq!(height, if mask & (1 << i) == 0 { 10. } else { 16. });
                let [x, _, z] = Block::MOSS_SIDES[i];
                let axis = if x != 0 { 0 } else { 2 };
                let expected = if x + z < 0 { 1. } else { 15. };
                assert!(panel.iter().all(|v| v.position()[axis] * 16. == expected));
            }
            if mask != 0 {
                mesh.clear();
                assert!(append(&mut mesh, [0, 1, 0], top, 15, [0, 1, 0], &read));
                assert_eq!(mesh.len(), mask.count_ones() as usize * 8);
            }
        }
    }

    #[test]
    fn every_lush_state_survives_world_meshing_and_keeps_its_water_and_glow() {
        let mut w = World::with_generator(43, Generator::End);
        let pos = ChunkPos::at(-511, 516);
        let mut tested = 0;
        for &b in Block::ALL.iter().filter(|b| b.is_garden()) {
            w.set(-511, 110, 516, b);
            for (i, [dx, _, dz]) in Block::MOSS_SIDES.into_iter().enumerate() {
                let wall = if b.moss_fringe_mask() & (1 << i) != 0 {
                    Block::Stone
                } else {
                    Block::Air
                };
                w.set(-511 + dx, 110, 516 + dz, wall);
            }
            let (vertices, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let mut has_face = false;
            let mut water = false;
            for v in vertices {
                let tile = u32::from((v.material & 511) | ((v.material >> 3) & 1536));
                if index(tile).is_some() {
                    has_face = true;
                    assert!(!v.translucent());
                    let [x, y, z] = v.position();
                    assert!((-511.0..=-510.0).contains(&x) && (516.0..=517.0).contains(&z));
                    assert!((109.0..=111.0).contains(&y));
                    if b.is_leaves() && b.is_waterlogged() {
                        for coord in [x, y, z] {
                            let fraction = coord - coord.floor();
                            assert!(
                                (1. / 256. ..=255. / 256.).contains(&fraction),
                                "{b:?} {coord}"
                            );
                        }
                    }
                    if b.berries() {
                        assert!((v.color_light[3] & 15) >= 14);
                    }
                }
                water |= v.translucent();
            }
            assert!(has_face, "{b:?}");
            assert_eq!(water, b.is_waterlogged(), "{b:?}");
            tested += 1;
        }
        assert_eq!(tested, 165);
    }
}
