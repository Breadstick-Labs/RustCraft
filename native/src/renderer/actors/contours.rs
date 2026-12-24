//! Replay only the marked models, reusing each bone, pose and interpolation.
//! A transparent depth mask keeps the projected centers clear and leaves
//! the four light offsets visible around their union, even behind terrain.
use super::{CreatureModel, Herd, Instance, Pipelines, Vertex};
use crate::renderer::upload_mesh;
use rustcraft_survival::life::Status;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Contours {
    bodies: Vec<CreatureModel>,
    poses: Vec<Instance>,
    players: Vec<Vertex>,
    body_buffer: Option<(wgpu::Buffer, u32)>,
    player_buffer: Option<(wgpu::Buffer, u32)>,
}

const COPIES: usize = 5;
impl Contours {
    pub fn active(&self) -> bool {
        self.body_buffer.is_some() || self.player_buffer.is_some()
    }
    pub fn begin(&mut self) {
        self.bodies.clear();
        self.poses.clear();
        self.players.clear();
    }
    pub fn needs(&self, key: &CreatureModel) -> bool {
        self.bodies.contains(key)
    }

    pub fn player(&mut self, mesh: &mut Vec<Vertex>, start: usize, status: Status) {
        if status.glowing {
            self.players.extend_from_slice(&mesh[start..]);
        }
        if status.invisible {
            // Arm and skin disappear. Equipment, including separate worn
            // panels and armor trim, keeps the regular animated pose.
            let mut kept = start;
            for i in start..mesh.len() {
                if !(400..434).contains(&crate::terrain::tile_index(mesh[i].tile)) {
                    mesh[kept] = mesh[i];
                    kept += 1;
                }
            }
            mesh.truncate(kept);
        }
    }
    pub fn creature(&mut self, key: CreatureModel, pose: Instance) {
        self.bodies.push(key);
        self.poses.extend_from_slice(&[pose; COPIES]);
    }
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !self.players.is_empty() || self.player_buffer.is_some() {
            upload_mesh(&mut self.player_buffer, &self.players, device, queue);
        }
        if !self.poses.is_empty() || self.body_buffer.is_some() {
            upload_mesh(&mut self.body_buffer, &self.poses, device, queue);
        }
    }
    pub fn draw(
        &self,
        models: &HashMap<CreatureModel, Herd>,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &Pipelines,
    ) {
        if !self.active() {
            return;
        }
        let glow = pipelines.glow();
        for copies in [0..1, 1..COPIES as u32] {
            if let Some((buffer, _)) = &self.body_buffer {
                pass.set_pipeline(&glow.creature);
                let stride = std::mem::size_of::<Instance>() * COPIES;
                for (n, model) in self.bodies.iter().enumerate() {
                    let Some(body) = models.get(model) else {
                        continue;
                    };
                    pass.set_vertex_buffer(0, body.model.slice(..));
                    pass.set_vertex_buffer(
                        1,
                        buffer.slice((n * stride) as u64..((n + 1) * stride) as u64),
                    );
                    pass.draw(0..body.count, copies.clone());
                }
            }
            if let Some((buffer, count)) = &self.player_buffer {
                pass.set_pipeline(&glow.actor);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, copies.clone());
            }
        }
    }
}

#[test]
fn glowing_body_uses_the_complete_pose_while_stealth_retains_only_gear() {
    use crate::terrain::{pack_tile, tile_index};
    let pose = |tile| Vertex {
        pos: [0.; 3],
        color: [1.; 3],
        tile: pack_tile(tile) | (255 << 9) | (7 << 20),
    };
    let mut mesh: Vec<_> = [400, 401, 480, 433, 511, 868].map(pose).into();
    let mut contours = Contours::default();
    contours.player(
        &mut mesh,
        1,
        Status {
            invisible: true,
            glowing: true,
            effect: None,
        },
    );
    let tiles = |v: &[Vertex]| v.iter().map(|p| tile_index(p.tile)).collect::<Vec<_>>();
    assert_eq!(tiles(&mesh), [400, 480, 511, 868]);
    assert_eq!(tiles(&contours.players), [401, 480, 433, 511, 868]);
    contours.begin();
    contours.player(&mut mesh, 0, Status::default());
    assert!(contours.players.is_empty());
    assert_eq!(tiles(&mesh), [400, 480, 511, 868]);
}
