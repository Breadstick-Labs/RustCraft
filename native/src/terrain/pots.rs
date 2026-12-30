//! Only the clay vessel collides. The plant is part of the same mesh,
//! with its stem anchored one sixteenth below the rolled rim.
use super::{ColumnVertex, color, face_tile, pack_tile};
use crate::textures::{joinery, pots};
use rustcraft_voxel::Block;

type Point = [u8; 3];
struct Model<'a> {
    mesh: &'a mut Vec<ColumnVertex>,
    base: [f32; 3],
    tint: [f32; 3],
    light: u8,
}

impl Model<'_> {
    fn face(&mut self, tile: u32, points: [Point; 4]) {
        for p in points {
            // The six-pixel rim narrows to a five-pixel foot. Only the
            // clay reaches the ground, so the plant stays on the UV grid.
            let mut point = p.map(f32::from);
            if p[1] == 0 {
                for a in [0, 2] {
                    point[a] += if p[a] < 8 { 0.5 } else { -0.5 };
                }
            }
            let pos = std::array::from_fn(|a| self.base[a] + point[a] / 16.);
            self.mesh
                .push(ColumnVertex::new(pos, self.tint, tile, self.light, 0));
        }
    }

    fn walls(&mut self, tile: u32, inset: u8, bottom: u8, top: u8, inside: bool) {
        let (a, b) = (inset, 16 - inset);
        let mut face = [[a, bottom, a], [a, top, a], [b, top, a], [b, bottom, a]];
        if inside {
            face.reverse();
        }
        for _ in 0..4 {
            self.face(tile, face);
            face = face.map(|[x, y, z]| [16 - z, y, x]);
        }
    }

    fn cap(&mut self, tile: u32, level: u8, x: [u8; 2], z: [u8; 2], bottom: bool) {
        let [a, b] = x;
        let [c, d] = z;
        let mut face = [[a, level, c], [a, level, d], [b, level, d], [b, level, c]];
        if bottom {
            face.reverse();
        }
        self.face(tile, face);
    }

    fn vessel(&mut self, plant: Option<Block>) {
        let soil = if plant.is_some() { 5 } else { 3 };
        let top = pack_tile(pots::selector(1));
        self.walls(pack_tile(pots::selector(0)), 5, 0, 6, false);
        // The cactus fills the entire opening. Avoid four coplanar faces.
        if plant != Some(Block::Cactus) {
            self.walls(pack_tile(pots::INSIDE), 6, soil, 6, true);
        }
        self.cap(pack_tile(pots::selector(2)), 0, [5, 11], [5, 11], true);
        self.cap(top, soil, [6, 10], [6, 10], false);
        for band in [[5, 6], [10, 11]] {
            self.cap(top, 6, band, [5, 11], false);
            self.cap(top, 6, [6, 10], band, false);
        }
    }

    fn plant(&mut self, plant: Block) {
        self.tint = color(plant, 1, true);
        match plant {
            Block::Cactus => {
                self.walls(face_tile(plant, 0), 6, 5, 16, false);
                self.cap(face_tile(plant, 1), 16, [6, 10], [6, 10], false);
            }
            Block::Azalea | Block::FloweringAzalea => {
                self.walls(face_tile(plant, 2), 7, 5, 10, false);
                self.walls(face_tile(plant, 0), 4, 10, 16, false);
                // The tips overhang the flat base at different lengths.
                for (a, b, y) in [(4, 6, 9), (7, 9, 8), (10, 11, 9)] {
                    let mut spray = [[a, y, 4], [b, y, 4], [b, 10, 4], [a, 10, 4]];
                    for _ in 0..4 {
                        self.panel(face_tile(plant, 0), spray);
                        spray = spray.map(|[x, y, z]| [16 - z, y, x]);
                    }
                }

                self.cap(face_tile(plant, 1), 16, [4, 12], [4, 12], false);
                self.cap(face_tile(plant, 1), 10, [4, 12], [4, 12], true);
            }
            Block::Bamboo => {
                self.walls(face_tile(plant, 0), 7, 5, 14, false);
                self.cap(face_tile(plant, 1), 14, [7, 9], [7, 9], false);
                let spray = pack_tile(joinery::leaves(1, 8));
                for axis in [0, 2] {
                    let mut face = [[2, 5, 8], [14, 5, 8], [14, 16, 8], [2, 16, 8]];
                    if axis == 2 {
                        for p in &mut face {
                            p.swap(0, 2);
                        }
                    }
                    self.panel(spray, face);
                }
            }
            _ => {
                let tile = pack_tile(pots::plant_tile(plant));
                for [a, b] in [[3, 13], [13, 3]] {
                    self.panel(tile, [[3, 5, a], [13, 5, b], [13, 15, b], [3, 15, a]]);
                }
            }
        }
    }

    fn panel(&mut self, tile: u32, mut points: [Point; 4]) {
        self.face(tile, points);
        points.reverse();
        self.face(tile, points);
    }
}

pub(super) fn append(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    let mut model = Model {
        mesh,
        base: base.map(|v| v as f32),
        tint: pots::pigment().map(|c| f32::from(c) / 255.),
        light,
    };
    let plant = block.potted_plant();
    model.vessel(plant);
    if let Some(plant) = plant {
        model.plant(plant);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn selector(v: ColumnVertex) -> u32 {
        u32::from((v.material & 511) | ((v.material >> 3) & 3584))
    }

    #[test]
    fn the_lip_encloses_an_open_well_with_inward_walls_and_a_lower_floor() {
        let mut mesh = Vec::new();
        append(&mut mesh, [0; 3], Block::FlowerPot, 0xa7);
        let mut area = [0.; 5];
        let (quads, rest) = mesh.as_chunks::<4>();
        assert!(rest.is_empty());
        for q in quads {
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| Vec3::from_array(q[i].position()) * 16.);
            let normal = (b - a).cross(c - a);
            let center = (a + c) * 0.5;
            let radial = center - Vec3::new(8., center.y, 8.);
            let surface = match selector(q[0]) - pots::FIRST {
                0 if normal.dot(radial) > 0. => 0,
                1 if normal.y > 0. && center.y == 6. => 1,
                1 if normal.y > 0. && center.y == 3. => 2,
                2 if normal.y < 0. && center.y == 0. => 3,
                3 if normal.dot(radial) < 0. => 4,
                _ => panic!("unexpected surface at {center}"),
            };
            area[surface] += 0.5 * (normal.length() + (c - a).cross(d - a).length());
        }
        // Average perimeter times the slant height of the four sides.
        assert!((area[0] - 22. * 36.25_f32.sqrt()).abs() < 1e-4);
        assert_eq!(area[1..], [20., 16., 25., 48.]);
    }

    #[test]
    fn ancient_torchflower_fits_the_soil_and_keeps_the_clay_vessel() {
        let mut pot = Vec::new();
        append(&mut pot, [0; 3], Block::PottedTorchflower, 0xa7);
        let (vessel, bloom) = pot.split_at(pot.len() - 16);
        assert!(
            vessel
                .iter()
                .all(|&v| (pots::FIRST..=pots::INSIDE).contains(&selector(v)))
        );
        for &v in bloom {
            assert_eq!(selector(v), crate::textures::ancient::POTTED);
            let [x, y, z] = v.position().map(|f| (16. * f) as i32);
            assert!(matches!(x, 3 | 13) && matches!(z, 3 | 13));
            assert!(matches!(y, 5 | 15));
        }
    }

    #[test]
    fn all_filled_meshes_keep_their_stems_on_the_soil_and_their_crowns_in_the_cell() {
        let mut seen = std::collections::HashSet::new();
        for &block in Block::ALL.iter().filter(|b| b.potted_plant().is_some()) {
            let mut mesh = Vec::new();
            append(&mut mesh, [-65, 127, 63], block, 0xa7);
            assert!(
                mesh.iter()
                    .all(|v| v.color_light[3] == 0xa7 && !v.translucent())
            );
            let mut tiles = vec![];
            let mut bottom = f32::INFINITY;
            for v in mesh {
                let [x, y, z] = v.position();
                assert!((-65.0..-64.0).contains(&x) && (63.0..64.0).contains(&z));
                assert!((127.0..=128.0).contains(&y));
                if !(pots::FIRST..=pots::INSIDE).contains(&selector(v)) {
                    tiles.push(selector(v));
                    bottom = bottom.min(y);
                }
            }
            assert_eq!(bottom, 127. + 5. / 16., "{block:?}");
            assert!(seen.insert(tiles), "{block:?}");
        }
        assert_eq!(seen.len(), 23 + 13 + 2 + 1);
    }
}
