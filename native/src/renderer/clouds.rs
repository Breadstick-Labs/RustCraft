//! Depth-tested cloud banks. Cache a neighborhood of exposed faces,
//! translating it west in the vertex shader between grid crossings.
use super::{Landscape, upload_mesh};
use rustcraft_survival::{
    environment::{CLOUD_BASE as BASE, CLOUD_HEIGHT as HEIGHT},
    life::DAY,
    travel::Dimension,
};

const WIDTH: f32 = 16.;
const DEPTH: f32 = 12.;
const PERIOD: i32 = 256;

// Coherent patches, with a broken edge at cell resolution. Wrap exactly
// at the camera's eight-day cycle, including across negative coordinates.
fn present(x: i32, z: i32) -> bool {
    fn noise(x: i32, z: i32) -> u32 {
        let n = (x as u32).wrapping_mul(0x9e37_79b9) ^ (z as u32).wrapping_mul(0x85eb_ca6b);
        let n = (n ^ (n >> 16)).wrapping_mul(0x7feb_352d);
        (n ^ (n >> 15)) & 255
    }
    let x = x.rem_euclid(PERIOD);
    noise(x, z) + noise(x / 2, z.div_euclid(2)) + 2 * noise(x / 4, z.div_euclid(4)) > 570
}

fn center(x: f32, z: f32, clock: u64) -> [i32; 2] {
    let drift = (clock % (8 * DAY)) as f32 * (512. / DAY as f32);
    [
        ((x + drift) / WIDTH).floor() as i32,
        (z / DEPTH).floor() as i32,
    ]
}

// XYZ origin and orientation. Horizontal faces are 16 by 12.
// The two vertical orientations use either the X or the Z extent.
fn faces([cx, cz]: [i32; 2], out: &mut Vec<[f32; 4]>) {
    out.clear();
    for j in cz - 16..=cz + 16 {
        for i in cx - 12..=cx + 12 {
            if !present(i, j) {
                continue;
            }
            let x = i as f32 * WIDTH;
            let z = j as f32 * DEPTH;
            out.push([x, BASE, z, 0.]);
            out.push([x, BASE + HEIGHT, z, 1.]);
            for side in [-1, 1] {
                if !present(i + side, j) {
                    out.push([if side > 0 { x + WIDTH } else { x }, BASE, z, 2.]);
                }
                if !present(i, j + side) {
                    out.push([x, BASE, if side > 0 { z + DEPTH } else { z }, 3.]);
                }
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Clouds {
    cell: Option<[i32; 2]>,
    faces: Vec<[f32; 4]>,
    pub mesh: Option<(wgpu::Buffer, u32)>,
}

impl Clouds {
    pub fn prepare(&mut self, scene: &Landscape, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !scene.clouds || scene.dimension != Dimension::Overworld || scene.medium.is_fluid() {
            self.cell = None;
            self.mesh = None;
            return;
        }
        let cell = center(scene.eye.x, scene.eye.z, scene.clock);
        if self.cell != Some(cell) {
            self.cell = Some(cell);
            faces(cell, &mut self.faces);
            upload_mesh(&mut self.mesh, &self.faces, device, queue);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_layer_has_exposed_walls_and_wraps_without_a_jump() {
        let mut quads = Vec::new();
        let start = center(-30., 19., 0);
        faces(start, &mut quads);
        assert!(quads.len() > 150);
        for &[x, y, z, face] in &quads {
            let i = (x / WIDTH) as i32;
            let j = (z / DEPTH) as i32;
            match face as u8 {
                0 => assert_eq!(y, BASE),
                1 => assert_eq!(y, BASE + HEIGHT),
                2 => assert_ne!(present(i - 1, j), present(i, j)),
                3 => assert_ne!(present(i, j - 1), present(i, j)),
                _ => unreachable!(),
            }
            assert_eq!(present(i, j), present(i + PERIOD, j));
        }
        assert_eq!(center(-30., 19., DAY)[0], start[0] + 32);
        assert_eq!(center(-30., 19., 8 * DAY), start);
    }
}
