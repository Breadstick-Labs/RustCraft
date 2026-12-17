//! Offscreen capture uses the player landscape, sky, actors, particles and hand.
use super::*;

pub(super) struct Renderer {
    state: RenderState,
    gpu: TerrainGpu,
    film: Film,
}

impl Renderer {
    pub fn new(mut state: RenderState, size: [u32; 2], art: &Art) -> Result<Self> {
        state.target_format = wgpu::TextureFormat::Rgba8Unorm;
        let film = Film::new(&state, size)?;
        let mut gpu = TerrainGpu::new(&state, art);
        gpu.actors.begin_capture();
        Ok(Self { state, gpu, film })
    }

    fn upload(&mut self, world: &World, pos: ChunkPos) {
        let sides = terrain::neighbors(pos).map(|p| world.loaded(p));
        let (mesh, light) = terrain::mesh_column(pos, world.loaded(pos).unwrap(), sides);
        self.gpu
            .columns
            .upload(&self.state.device, pos, &mesh, light);
    }

    pub fn stage(&mut self, scene: &Scene) {
        self.gpu.clear();
        for &pos in &scene.order {
            self.upload(&scene.world, pos);
        }
        self.gpu.columns.set_order(scene.order[0], &scene.order);
    }

    // Skipped PNGs must still advance the gait, entity history and bursts.
    pub fn step(&mut self, scene: &Scene, frame: &Frame) {
        for &(p, b) in &frame.effects {
            self.gpu.block_effect(p, b, frame.tick, None);
        }
        for &pos in &frame.refresh {
            self.upload(&scene.world, pos);
        }
        let (device, queue) = (&self.state.device, &self.state.queue);
        self.gpu.update_actors(
            device,
            queue,
            ActorFrame {
                peers: &scene.peers,
                entities: &scene.life.entities,
                courting: &scene.courting,
                leads: &[],
                notes: &[],
                listener: (Vec3::from(frame.cameras[0].eye) + scene.origin.as_vec3()).to_array(),
                view_yaw: 0.,
                encounter: &scene.encounter,
                furnishings: &scene.life.furnishings,
                tick: frame.tick,
                world: &scene.world,
            },
        );
        queue.submit([]);
    }

    pub fn image(&mut self, scene: &Scene, shot: &Shot, frame: &Frame) -> Result<image::RgbaImage> {
        let w = self.film.color.width() / 2;
        let h = self.film.color.height() / 2;
        let mut sum = vec![0_u16; (w * h * 4) as usize];
        for &camera in &frame.cameras {
            self.draw(scene, shot, camera)?;
            self.film.expose(&mut sum);
        }
        let samples = frame.cameras.len() as u16;
        let bytes = sum
            .into_iter()
            .map(|n| ((n + 2 * samples) / (4 * samples)) as u8)
            .collect();
        image::RgbaImage::from_raw(w, h, bytes).context("invalid readback size")
    }

    fn draw(&mut self, take: &Scene, shot: &Shot, camera: Camera) -> Result<()> {
        let film = &self.film;
        let Camera {
            eye,
            aim,
            fov,
            clock,
            daylight,
        } = camera;
        let eye = Vec3::from(eye);
        let aim = Vec3::from(aim);
        // A bird's-eye shot has no horizontal heading. Face north at the top
        // of the image so a perfectly vertical camera still has a stable roll.
        let up = if (aim - eye).cross(Vec3::Y).length_squared() <= 1e-10 {
            Vec3::NEG_Z
        } else {
            Vec3::Y
        };
        let view = Mat4::look_at_rh(eye, aim, up);
        let aspect = film.target.aspect;
        let hand = take.viewer.as_ref().map(|player| {
            // Always use a fresh grip, so there is no wall-clock equip smoothing.
            let hand = held::Equip::default().view(
                player.held,
                None,
                if player.swing == 0 {
                    0.
                } else {
                    1. - f32::from(player.swing) / 6.
                },
                Vec2::ZERO,
                aspect,
                None,
            );
            if let (Some(stack), Some(t)) = (player.held, player.gesture.meal_tick) {
                hand.eating(stack.id, f32::from(t) / MEAL_TICKS as f32)
            } else {
                hand
            }
        });
        let scene = Landscape {
            view: Mat4::perspective_rh(fov.to_radians(), aspect, 0.045, 200.)
                * view
                * Mat4::from_translation(-take.origin.as_vec3()),
            eye: eye + take.origin.as_vec3(),
            clock,
            daylight,
            hand,
            player_offset: None,
            clouds: true,
            medium: take
                .world
                .loaded_block((eye.floor().as_ivec3() + take.origin).to_array())
                .unwrap_or(Block::Air),
            resolution: 100,
            benchmark_drawn: None,
            dimension: Default::default(),
            radius: shot.radius,
            damage: 0.,
            target: None,
            light: None,
        };
        let (device, queue) = (&self.state.device, &self.state.queue);
        scene.upload_view(&mut self.gpu, device, queue, 1.);
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.draw(&self.gpu, &mut film.target.begin(&mut encoder));

        encoder.copy_texture_to_buffer(
            film.color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &film.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(film.pitch),
                    rows_per_image: None,
                },
            },
            film.color.size(),
        );
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        film.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        device.poll(wgpu::Maintain::Wait);
        rx.recv()??;
        Ok(())
    }
}

struct Film {
    pitch: u32,
    target: Target,
    color: wgpu::Texture,
    buffer: wgpu::Buffer,
}
impl Film {
    fn new(state: &RenderState, [width, height]: [u32; 2]) -> Result<Self> {
        let device = &state.device;
        let size = [width * 2, height * 2];
        ensure!(
            size[0].max(size[1]) <= device.limits().max_texture_dimension_2d,
            "resolution exceeds GPU texture limit"
        );
        let pitch = (size[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let bytes = u64::from(pitch) * u64::from(size[1]);
        ensure!(
            bytes <= device.limits().max_buffer_size,
            "resolution exceeds GPU readback limit"
        );
        let color = texture(
            device,
            size,
            state.target_format,
            wgpu::TextureUsages::COPY_SRC,
        );
        let depth = texture(
            device,
            size,
            wgpu::TextureFormat::Depth24Plus,
            wgpu::TextureUsages::empty(),
        );
        let target = Target {
            color: color.create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
            aspect: width as f32 / height as f32,
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Film"),
            size: bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Self {
            pitch,
            target,
            color,
            buffer,
        })
    }

    // Four spatial samples per exposure. Sum before rounding so all
    // shutter times contribute equally to the resolved pixel.
    fn expose(&self, sum: &mut [u16]) {
        let pitch = self.pitch as usize;
        let width = self.color.width() as usize * 4;
        {
            let data = self.buffer.slice(..).get_mapped_range();
            for (rows, dst) in data
                .chunks_exact(pitch * 2)
                .zip(sum.chunks_exact_mut(width / 2))
            {
                for (pair, (top, out)) in rows[..width]
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<4>().0)
                    .enumerate()
                {
                    let bottom = &rows[pitch + pair * 8..];
                    for c in 0..4 {
                        out[c] += u16::from(top[c])
                            + u16::from(top[c + 4])
                            + u16::from(bottom[c])
                            + u16::from(bottom[c + 4]);
                    }
                }
            }
        }
        self.buffer.unmap();
    }
}
