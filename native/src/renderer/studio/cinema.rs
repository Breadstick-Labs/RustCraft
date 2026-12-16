//! Offline, HUD-free capture for the site. See site/HERO.md.
mod direction;
mod sets;
use super::*;
use glam::vec3;
use rustcraft_survival::life::Creature;
use rustcraft_voxel::Generator;
use std::{env, fs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shot {
    Dawn,
    Timber,
    Rise,
    Porch,
    Crossing,
    Charge,
    Flock,
    Supper,
    Rest,
    Portal,
    Field,
}
use Shot::*;

const HERO: &[(Shot, i32)] = &[
    (Dawn, 108),
    (Timber, 75),
    (Rise, 180),
    (Porch, 87),
    (Crossing, 114),
    (Charge, 156),
];
const GALLERY: &[(Shot, i32)] = &[
    (Flock, 120),
    (Supper, 96),
    (Rest, 1),
    (Portal, 1),
    (Field, 1),
];

struct Camera {
    eye: Vec3,
    aim: Vec3,
    fov: f32,
    clock: u64,
}

struct Shoot {
    state: RenderState,
    gpu: TerrainGpu,
    world: World,
    origin: glam::IVec3,
    peers: [Peer; 2],
    life: Life,
    courting: Vec<u64>,
}

impl Shoot {
    fn upload(&mut self, pos: ChunkPos) {
        let sides = crate::streaming::neighbors(pos).map(|p| self.world.loaded(p));
        let (mesh, light) = terrain::mesh_column(pos, self.world.loaded(pos).unwrap(), sides);
        self.gpu
            .columns
            .upload(&self.state.device, pos, &mesh, light);
    }

    fn set(&mut self, x: i32, y: i32, z: i32, material: Block) {
        let p = self.origin + glam::ivec3(x, y, z);
        self.world.set(p.x, p.y, p.z, material);
    }

    fn stage(&mut self, shot: Shot) {
        self.gpu.clear();
        let (seed, at) = match shot {
            Dawn => (21333, [385, 68, 485]),
            Crossing => (37338, [-460, 84, 405]),
            _ => (16427, [805, 69, -660]),
        };
        self.origin = at.into();
        self.world = World::with_generator(seed, Generator::WILDERNESS);
        let center = ChunkPos::at(at[0], at[2]);
        let mut order = Vec::new();
        for x in center.x - 7..=center.x + 7 {
            for z in center.z - 7..=center.z + 7 {
                let pos = ChunkPos { x, z };
                self.world.column(pos);
                if x.abs_diff(center.x) <= 6 && z.abs_diff(center.z) <= 6 {
                    order.push(pos);
                }
            }
        }
        order.sort_by_key(|p| (p.x - center.x).pow(2) + (p.z - center.z).pow(2));
        self.build(shot);
        for &pos in &order {
            self.upload(pos);
        }
        self.gpu.columns.set_order(center, &order);
    }

    fn refresh(&mut self) {
        // The moving construction and timber edits are confined to this lot.
        for x in -1..=1 {
            for z in -1..=1 {
                self.upload(ChunkPos::at(self.origin.x + x * 16, self.origin.z + z * 16));
            }
        }
    }

    fn draw(&mut self, film: &Film, camera: Camera, tick: u64, update: bool) {
        let Camera {
            eye,
            aim,
            fov,
            clock,
        } = camera;
        let view = Mat4::look_at_rh(eye, aim, Vec3::Y);
        let scene = Landscape {
            view: Mat4::perspective_rh(fov.to_radians(), film.target.aspect, 0.045, 200.)
                * view
                * Mat4::from_translation(-self.origin.as_vec3()),
            eye: eye + self.origin.as_vec3(),
            clock,
            daylight: rustcraft_survival::environment::Weather::Clear.daylight(clock),
            hand: None,
            player_offset: None,
            clouds: true,
            medium: Block::Air,
            resolution: 100,
            benchmark_drawn: None,
            dimension: Default::default(),
            radius: 6,
            damage: 0.,
            target: None,
            light: None,
        };
        let (device, queue) = (&self.state.device, &self.state.queue);
        if update {
            self.gpu.update_actors(
                device,
                queue,
                ActorFrame {
                    peers: &self.peers,
                    entities: &self.life.entities,
                    courting: &self.courting,
                    notes: &[],
                    listener: scene.eye.to_array(),
                    view_yaw: 0.,
                    encounter: &Default::default(),
                    furnishings: &self.life.furnishings,
                    tick,
                    world: &self.world,
                },
            );
        }
        scene.upload_view(&mut self.gpu, device, queue, 1.);
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.draw(&self.gpu, &mut film.target.begin(&mut encoder));
        let w = film.color.width();
        encoder.copy_texture_to_buffer(
            film.color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &film.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: None,
                },
            },
            film.color.size(),
        );
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        film.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
        device.poll(wgpu::Maintain::Wait);
        rx.recv().unwrap().unwrap();
    }
}

struct Film {
    target: Target,
    color: wgpu::Texture,
    buffer: wgpu::Buffer,
}
impl Film {
    fn new(state: &RenderState, width: u32) -> Self {
        let device = &state.device;
        let size = [width, width * 9 / 16];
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
            aspect: 16. / 9.,
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Film"),
            size: u64::from(size[0] * size[1] * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            target,
            color,
            buffer,
        }
    }

    // Four spatial samples per exposure. Sum before rounding so all
    // three shutter times contribute equally to the resolved pixel.
    fn expose(&self, sum: &mut [u16]) {
        let pitch = self.color.width() as usize * 4;
        {
            let data = self.buffer.slice(..).get_mapped_range();
            for (rows, dst) in data
                .chunks_exact(pitch * 2)
                .zip(sum.chunks_exact_mut(pitch / 2))
            {
                for (pair, (top, out)) in rows[..pitch]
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

#[test]
#[ignore = "requires a GPU and writes the website shoot to RUSTCRAFT_FILM"]
fn capture() {
    let dir = PathBuf::from(env::var_os("RUSTCRAFT_FILM").expect("choose an output directory"));
    fs::create_dir_all(&dir).unwrap();
    assert!(
        dir.read_dir().unwrap().next().is_none(),
        "Choose an empty output directory"
    );
    let preview = env::var_os("RUSTCRAFT_PROOF").is_some();
    let gallery = env::var_os("RUSTCRAFT_GALLERY").is_some();
    let width = if preview {
        640
    } else if gallery {
        1280
    } else {
        1920
    };
    let mut state = export::headless(&WgpuConfiguration::default()).unwrap();
    state.target_format = wgpu::TextureFormat::Rgba8Unorm;
    let gpu = TerrainGpu::new(&state, &textures::original());
    let peers = ["coast", ""].map(|style| Peer {
        skin: Some(skin::load(Path::new(""), style).unwrap().into_raw()),
        name: format!("Explorer-{style}"),
        yaw: 0.,
        pitch: 0.,
        feet: [0.; 3],
        armor: [0; 4],
        swing: 0,
        weapon_pose: None,
        sneak: false,
        gesture: Default::default(),
        held: None,
    });
    let film = Film::new(&state, width * 2);
    let mut shoot = Shoot {
        state,
        gpu,
        world: World::new(0),
        origin: glam::IVec3::ZERO,
        peers,
        life: Life::default(),
        courting: vec![],
    };
    let mut total = 0;
    for &(shot, length) in if gallery { GALLERY } else { HERO } {
        println!("Recording {shot:?} ({length} frames)");
        shoot.stage(shot);
        for frame in 0..length {
            let tick = (frame * 2 / 3) as u64;
            shoot.edits(shot, frame, tick);
            // Keep frame 719 and frame zero on the same moving camera path.
            let number = if gallery {
                total + frame
            } else {
                (total + frame + 720 - 15) % 720
            };
            if preview
                && frame % 15 != 0
                && frame != length - 1
                && frame != 1
                && frame != length / 2
            {
                continue;
            }
            let mut sum = vec![0_u16; (width * width * 9 / 4) as usize];
            let samples = if preview { 1 } else { 3 };
            for sample in 0..samples {
                let t = frame as f32 + (sample as f32 + 0.5) * 0.55 / samples as f32;
                let camera = shoot.direct(shot, t, length as f32);
                let eye = camera.eye.floor().as_ivec3() + shoot.origin;
                assert!(
                    !shoot.world.loaded_block(eye.to_array()).unwrap().is_solid(),
                    "Camera obstructed at {shot:?} {frame} {eye:?}"
                );
                // Advance gait and actor motion once per output frame.
                shoot.draw(&film, camera, tick, sample == 0);
                film.expose(&mut sum);
            }
            let bytes = sum
                .into_iter()
                .map(|n| ((n + 2 * samples) / (4 * samples)) as u8)
                .collect::<Vec<_>>();
            image::save_buffer(
                dir.join(format!("{number:04}.png")),
                &bytes,
                width,
                width * 9 / 16,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        total += length;
    }
    assert_eq!(total, if gallery { 219 } else { 720 });
}
