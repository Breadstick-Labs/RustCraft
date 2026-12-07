use crate::{renderer::TerrainGpu, terrain::mesh_column};
use rustcraft_voxel::{ChunkPos, Column, WIDTH, World};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Scene {
    columns: HashMap<ChunkPos, Column>,
    dirty: HashSet<ChunkPos>,
}

fn offset(p: ChunkPos, x: i32, z: i32) -> ChunkPos {
    ChunkPos {
        x: p.x + x,
        z: p.z + z,
    }
}
fn neighbors(p: ChunkPos) -> [ChunkPos; 4] {
    [
        offset(p, -1, 0),
        offset(p, 1, 0),
        offset(p, 0, -1),
        offset(p, 0, 1),
    ]
}
impl Scene {
    pub fn invalidate(&mut self, x: i32, z: i32) {
        let side = WIDTH as i32;
        let p = ChunkPos {
            x: x.div_euclid(side),
            z: z.div_euclid(side),
        };
        self.columns.remove(&p);
        self.dirty.insert(p);
        for (q, boundary) in neighbors(p).into_iter().zip([
            x.rem_euclid(side) == 0,
            x.rem_euclid(side) == side - 1,
            z.rem_euclid(side) == 0,
            z.rem_euclid(side) == side - 1,
        ]) {
            if boundary && self.columns.contains_key(&q) {
                self.dirty.insert(q);
            }
        }
    }
    pub fn prepare(
        &mut self,
        world: &mut World,
        center: ChunkPos,
        gpu: &mut TerrainGpu,
        device: &wgpu::Device,
    ) {
        const R: i32 = 8;
        let distance = |p: ChunkPos| (p.x - center.x).abs().max((p.z - center.z).abs());
        self.columns.retain(|&p, _| {
            if distance(p) <= R {
                true
            } else {
                world.unload(p);
                gpu.remove(p);
                false
            }
        });
        self.dirty.retain(|&p| distance(p) <= R);
        let mut pending = Vec::new();
        for dx in -R..=R {
            for dz in -R..=R {
                let pos = offset(center, dx, dz);
                if !self.columns.contains_key(&pos) || self.dirty.contains(&pos) {
                    pending.push((dx * dx + dz * dz, pos));
                }
            }
        }
        pending.sort_unstable_by_key(|(d, _)| *d);
        for (_, pos) in pending.into_iter().take(2) {
            if let std::collections::hash_map::Entry::Vacant(slot) = self.columns.entry(pos) {
                slot.insert(world.column(pos).clone());
                for q in neighbors(pos) {
                    if self.columns.contains_key(&q) {
                        self.dirty.insert(q);
                    }
                }
            }
            let adjacent = neighbors(pos).map(|p| self.columns.get(&p));
            let vertices = mesh_column(pos, &self.columns[&pos], adjacent);
            gpu.upload(device, pos, &vertices);
            self.dirty.remove(&pos);
        }
    }
}
