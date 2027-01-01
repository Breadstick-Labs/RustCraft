use crate::renderer::TerrainGpu;
use crate::streaming::MeshUpdate;
pub use crate::streaming::TerrainStream as Scene;
use rustcraft_voxel::{ChunkPos, World};

impl Scene {
    pub fn prepare(
        &mut self,
        world: &mut World,
        center: ChunkPos,
        gpu: &mut TerrainGpu,
        device: &wgpu::Device,
    ) {
        gpu.columns.enable_reuse();
        self.advance(world, center, |update| match update {
            MeshUpdate::Remove(pos) => gpu.columns.remove(pos),
            MeshUpdate::Upload(pos, vertices, light) => {
                gpu.columns.upload(device, pos, vertices, light)
            }
        });
        gpu.columns.set_order(center, self.draw_order());
    }
}
