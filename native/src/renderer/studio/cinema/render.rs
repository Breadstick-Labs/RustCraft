//! Offscreen capture uses the player landscape, sky, actors, particles and hand.
use super::*;
use std::sync::Arc;

pub(super) struct Renderer {
    state: RenderState,
    gpu: TerrainGpu,
    film: Film,
    current: Arc<Art>,
    active: Arc<Art>,
    actor_budget: u64,
}

impl Renderer {
    pub fn new(mut state: RenderState, size: [u32; 2], art: &Art) -> Result<Self> {
        state.target_format = wgpu::TextureFormat::Rgba8Unorm;
        let film = Film::new(&state, size)?;
        let mut gpu = TerrainGpu::new(&state, art, None);
        gpu.actors.begin_capture();
        let current = Arc::new(art.clone());
        Ok(Self {
            state,
            gpu,
            film,
            active: current.clone(),
            current,
            actor_budget: 0,
        })
    }

    fn upload(&mut self, world: &World, pos: ChunkPos) {
        let sides = terrain::neighbors(pos).map(|p| world.loaded(p));
        let (mesh, light) = terrain::column_quads(pos, world.loaded(pos).unwrap(), sides);
        self.gpu
            .columns
            .upload(&self.state.device, pos, &mesh, light);
    }

    pub fn stage(&mut self, scene: &Scene, check: &mut dyn FnMut() -> Result<()>) -> Result<()> {
        self.gpu.clear();
        for (i, (_, skin)) in scene.skins.iter().enumerate() {
            self.gpu
                .bindings
                .upload_skin(&self.state.queue, i as u32 + 2, skin);
        }
        for &pos in &scene.order {
            check()?;
            self.upload(&scene.world, pos);
        }
        self.gpu.columns.set_order(scene.order[0], &scene.order);
        Ok(())
    }

    // Skipped PNGs must still advance the gait, entity history and bursts.
    pub fn step(
        &mut self,
        scene: &Scene,
        frame: &Frame,
        expose: bool,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<()> {
        self.gpu.lids = scene.lid_transforms();
        let budget = self.gpu.actors.capture_effects(
            &self.state.device,
            &self.gpu.columns,
            &frame.effects,
            frame.tick,
            capacity::limit()?,
        )?;
        for &pos in &frame.refresh {
            check()?;
            self.upload(&scene.world, pos);
        }
        if expose {
            self.actor_budget = budget;
            self.gpu.actors.capture_pose(&scene.peers);
        } else {
            self.gpu.actors.skip_frame(
                &self.state.device,
                &self.gpu.columns,
                Self::actors(scene, frame),
            );
        }
        Ok(())
    }

    fn actors<'a>(scene: &'a Scene, frame: &Frame) -> ActorFrame<'a> {
        let listener = (Vec3::from(frame.cameras[0].eye) + scene.origin.as_vec3()).to_array();
        ActorFrame {
            cages: scene
                .life
                .studio_cages(
                    &scene.world,
                    (Vec3::from(frame.cameras[0].eye) + scene.origin.as_vec3()).to_array(),
                )
                .into(),
            local_craft: false,
            #[cfg(feature = "item-studio")]
            shot_seats: Some(&scene.seats),
            campfires: &[],
            peers: &scene.peers,
            entities: &scene.entities,
            courting: &scene.courting,
            leads: &[],
            village: None,
            horses: None,
            fish: Some(&scene.fish),
            elixirs: None,
            notes: &[],
            devices: scene
                .life
                .machines
                .audible_devices(frame.tick, listener)
                .collect(),
            listener,
            view_yaw: 0.,
            encounter: &scene.encounter,
            furnishings: &scene.life.furnishings,
            daylight: frame.cameras[0].daylight,
            tick: frame.tick,
            world: &scene.world,
        }
    }

    pub async fn image(
        &mut self,
        scene: &Scene,
        film: &Script,
        shot: &Shot,
        frame: &Frame,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<image::RgbaImage> {
        let blend = shot
            .packs
            .resolve(frame.local, &self.current, &film.palettes)?;
        let mut pixels = self
            .expose(scene, shot, frame, blend.first, true, check)
            .await?;
        if let Some((next, wipe)) = blend.next {
            let rebuild = self.active.look != next.look;
            let target = self
                .expose(scene, shot, frame, next, rebuild, check)
                .await?;
            wipe.apply(&mut pixels, &target);
        }
        Ok(pixels)
    }

    async fn expose(
        &mut self,
        scene: &Scene,
        shot: &Shot,
        frame: &Frame,
        art: Arc<Art>,
        build_cast: bool,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<image::RgbaImage> {
        check()?;
        let (device, queue) = (&self.state.device, &self.state.queue);
        if !Arc::ptr_eq(&self.active, &art) {
            self.gpu.upload_art(queue, &art, None);
            self.active = art;
        }
        if build_cast {
            self.gpu.actors.capture_frame(
                device,
                queue,
                &self.gpu.columns,
                &scene.layers,
                self.actor_budget,
                Self::actors(scene, frame),
            )?;
            queue.submit([]);
        }
        // Each sample contributes at most 4 × 255. Keep the common case
        // small, then widen before the sum (including rounding) can overflow.
        if frame.cameras.len() <= 64 {
            self.resolve::<u16>(scene, shot, frame, check).await
        } else {
            self.resolve::<u64>(scene, shot, frame, check).await
        }
    }

    async fn resolve<T>(
        &mut self,
        scene: &Scene,
        shot: &Shot,
        frame: &Frame,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<image::RgbaImage>
    where
        T: Copy + From<u16> + Into<u64> + std::ops::AddAssign,
    {
        let w = self.film.color.width() / 2;
        let h = self.film.color.height() / 2;
        let mut sum = vec![T::from(0); (w * h * 4) as usize];
        for &camera in &frame.cameras {
            check()?;
            self.draw(scene, shot, camera).await?;
            self.film.expose(&mut sum);
        }
        let samples = frame.cameras.len() as u64;
        let bytes = sum
            .into_iter()
            .map(|n| ((n.into() + 2 * samples) / (4 * samples)) as u8)
            .collect();
        image::RgbaImage::from_raw(w, h, bytes).context("invalid readback size")
    }

    async fn draw(&mut self, take: &Scene, shot: &Shot, camera: Camera) -> Result<()> {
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
            view: Mat4::perspective_rh(
                fov.to_radians(),
                aspect,
                0.045,
                (shot.radius as f32 * 24.).max(200.),
            ) * view
                * Mat4::from_translation(-take.origin.as_vec3()),
            eye: eye + take.origin.as_vec3(),
            clock,
            daylight,
            hand,
            player_offset: None,
            vision: Default::default(),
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
        let (tx, rx) = futures_channel::oneshot::channel();
        film.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        #[cfg(not(target_arch = "wasm32"))]
        device.poll(wgpu::Maintain::Wait);
        rx.await??;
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
    fn expose<T: From<u16> + std::ops::AddAssign>(&self, sum: &mut [T]) {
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
                        out[c] += T::from(
                            u16::from(top[c])
                                + u16::from(top[c + 4])
                                + u16::from(bottom[c])
                                + u16::from(bottom[c + 4]),
                        );
                    }
                }
            }
        }
        self.buffer.unmap();
    }
}
