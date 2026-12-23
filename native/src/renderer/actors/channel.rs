//! Only active structures need geometry in addition to the static block.
//! Terrain still owns the case, shell and surrounding water.
use super::{ActorFrame, Actors, Pipelines, Vertex, avatars};
use crate::{
    terrain::{BRIGHT, MINIATURE, pack_tile},
    textures::channel::EYE,
};
use rustcraft_survival::channel;
use rustcraft_voxel::Block;

impl Actors {
    pub(super) fn channels(
        &mut self,
        vertices: &mut Vec<Vertex>,
        frame: &ActorFrame<'_>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> u64 {
        let mut beams = Vec::new();
        let mut eyes = 0;
        // Bound work and uploads even in a world filled with active devices.
        // A beam is visible above the horizon, beyond the effect radius.
        for (at, block) in frame.world.loaded_channels().take(4096) {
            let center = at.map(|v| v as f32 + 0.5);
            if block.launch_id() == 4380 && beams.len() < 4096 * 6 {
                let spans = channel::beam(frame.world, at);
                beam(&mut beams, center, &spans);
            } else if block == Block::WetConduit
                && eyes < 64
                && glam::Vec3::from(center).distance_squared(frame.listener.into()) < 64. * 64.
            {
                let count = channel::conduit(frame.world, at);
                if count >= 16 {
                    orbit(vertices, center, count, frame.tick, self.ornate);
                    eyes += 1;
                }
            }
        }
        super::super::upload_mesh(&mut self.beam_mesh, &beams, device, queue);
        self.beam_mesh
            .as_ref()
            .map_or(0, |(buffer, _)| buffer.size())
    }

    pub(in crate::renderer) fn draw_beams(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &Pipelines,
    ) {
        if let Some((buffer, count)) = &self.beam_mesh {
            pass.set_pipeline(&pipelines.beam);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
    }
}

fn beam(out: &mut Vec<Vertex>, [x, y, z]: [f32; 3], spans: &[(i32, [u8; 3])]) {
    for (i, &(start, rgb)) in spans.iter().enumerate() {
        let low = (start as f32).max(y + 5. / 16.);
        let high = spans.get(i + 1).map_or(y - 0.5 + 2048., |p| p.0 as f32);
        let color = rgb.map(|v| f32::from(v) / 255.);
        out.extend([low, low, high, low, high, high].map(|h| Vertex {
            pos: [x, h, z],
            color,
            tile: 0,
        }));
    }
}

fn orbit(out: &mut Vec<Vertex>, center: [f32; 3], count: u8, tick: u64, story: bool) {
    let tile = pack_tile(EYE + u32::from(count == 42)) | MINIATURE | BRIGHT;
    out.extend(
        [Vertex {
            pos: center,
            color: [1.; 3],
            tile,
        }; 6],
    );
    let phase = (tick % 160) as f32 * (std::f32::consts::TAU / 160.);
    let sand = if story {
        [1., 0.79, 0.57]
    } else {
        [0.97, 0.87, 0.71]
    };
    let coral = if story {
        [0.95, 0.49, 0.35]
    } else {
        [0.87, 0.58, 0.42]
    };
    // Split the outer shell into rotating corner clasps. Leave room
    // between the two crowns to see the iris through the frame.
    for i in 0..4 {
        let yaw = phase + i as f32 * std::f32::consts::FRAC_PI_2;
        for sign in [-1., 1.] {
            let h = sign * (0.397 + 0.026 * (phase * 3.).sin());
            avatars::cuboid(
                out,
                center,
                yaw,
                [0.22, h, 0.26],
                [0.115, 0.055, 0.065],
                sand,
            );
            avatars::cuboid(
                out,
                center,
                yaw,
                [0.27, h, 0.135],
                [0.065, 0.055, 0.06],
                coral,
            );
            avatars::cuboid(
                out,
                center,
                yaw,
                [0.27, h - sign * 0.077, 0.26],
                [0.055, 0.03, 0.055],
                coral,
            );
        }
        let h = (yaw * 3.).sin() * 0.28;
        avatars::cuboid(
            out,
            center,
            -yaw,
            [0.46, h, 0.],
            [0.028; 3],
            [0.29, 0.98, 0.90],
        );
    }
}

#[test]
fn channel_art_activation_mesh() {
    let mut mesh = Vec::new();
    let p = [2.5, -40.5, 3.5];
    beam(&mut mesh, p, &[]);
    assert!(mesh.is_empty());
    beam(&mut mesh, p, &[(-41, [255; 3]), (-39, [255, 0, 0])]);
    assert_eq!(mesh.len(), 12);
    assert_eq!(mesh[0].pos[1], -40.1875);
    assert_eq!(mesh[5].pos, mesh[6].pos);
    assert_eq!(mesh[6].color, [1., 0., 0.]);
    assert_eq!(mesh[11].pos[1], 2007.);
    for n in [16, 41, 42] {
        mesh.clear();
        orbit(&mut mesh, p, n, 0, false);
        let bit = if n == 42 { 1 } else { 0 };
        assert_eq!(mesh[0].tile, pack_tile(EYE + bit) | MINIATURE | BRIGHT);
        let corner = mesh[6].pos;
        mesh.clear();
        orbit(&mut mesh, p, n, 10, false);
        assert_ne!(corner, mesh[6].pos);
        assert_eq!(mesh[0].pos, p);
    }
}
