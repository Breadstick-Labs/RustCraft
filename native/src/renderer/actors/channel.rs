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
            } else if beams.len() < 4096 * 6
                && let Some(rgb) = test_signal(block)
            {
                beam(&mut beams, center, &[(at[1] + 1, rgb)]);
            } else if block == Block::WetConduit
                && eyes < 64
                && glam::Vec3::from(center).distance_squared(frame.listener.into()) < 64. * 64.
            {
                let count = channel::conduit(frame.world, at);
                if count >= 16 {
                    orbit(vertices, center, count, frame.tick);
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

// A test result is independent of beacon tiers, glass and sky exposure.
fn test_signal(block: Block) -> Option<[u8; 3]> {
    match block {
        Block::TestRunning => Some([128; 3]),
        Block::TestPassed => Some([0, 255, 0]),
        Block::TestFailed => Some([255, 0, 0]),
        Block::TestOptionalFailed => Some([255, 128, 0]),
        _ => None,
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

fn orbit(out: &mut Vec<Vertex>, center: [f32; 3], count: u8, tick: u64) {
    let tile = pack_tile(EYE + u32::from(count == 42)) | MINIATURE | BRIGHT;
    out.extend(
        [Vertex {
            pos: center,
            color: [1.; 3],
            tile,
        }; 6],
    );
    let phase = (tick % 160) as f32 * (std::f32::consts::TAU / 160.);
    let sand = [0.86, 0.74, 0.58];
    let coral = [0.64, 0.43, 0.26];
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
        // Each mote circulates against the shell and catches the
        // light on its way up. The full frame warms its core.
        let h = (yaw * 3.).sin() * 0.28;
        let glint = 0.026 + 0.009 * (phase * 4. + yaw).sin();
        avatars::cuboid(
            out,
            center,
            -yaw,
            [0.46, h, 0.],
            [glint, glint * 1.7, glint],
            if count == 42 {
                [1., 0.83, 0.39]
            } else {
                [0.29, 0.98, 0.90]
            },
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
        orbit(&mut mesh, p, n, 0);
        let bit = if n == 42 { 1 } else { 0 };
        assert_eq!(mesh[0].tile, pack_tile(EYE + bit) | MINIATURE | BRIGHT);
        let corner = mesh[6].pos;
        mesh.clear();
        orbit(&mut mesh, p, n, 10);
        assert_ne!(corner, mesh[6].pos);
        assert_eq!(mesh[0].pos, p);
    }
}

#[test]
fn test_blocks_emit_only_live_results_after_edits_and_reload() {
    use rustcraft_voxel::World;
    let mut world = World::new(73);
    let at = [8, 104, 8];
    for (block, expected) in [
        (Block::TestBlock, None),
        (Block::TestRunning, Some([128; 3])),
        (Block::TestPassed, Some([0, 255, 0])),
        (Block::TestFailed, Some([255, 0, 0])),
        (Block::TestOptionalFailed, Some([255, 128, 0])),
        (Block::TestInstanceBlock, None),
        (Block::TestRunning, Some([128; 3])),
        (Block::Air, None),
    ] {
        world.set(8, 104, 8, block);
        let check = |w: &World| {
            let signals = w
                .loaded_channels()
                .map(|(p, b)| (p, test_signal(b)))
                .collect::<Vec<_>>();
            assert_eq!(
                signals,
                expected
                    .map(|_| (at, expected))
                    .into_iter()
                    .collect::<Vec<_>>()
            );
            assert!(w.channels_near([8., 104., 8.]).next().is_none());
        };
        check(&world);
        if block == Block::TestOptionalFailed {
            let mut bytes = Vec::new();
            world.snapshot().write_to(&mut bytes).unwrap();
            world = World::from_bytes(&bytes).unwrap();
            assert!(world.loaded_channels().next().is_none());
            assert_eq!(world.get(8, 104, 8), block);
            check(&world);
        }
    }
}
