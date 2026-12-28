//! Binary layout of the WGSL View uniform. Two matrices precede eight vec4s.
use super::Landscape;
use rustcraft_survival::life::DAY;
use rustcraft_voxel::WIDTH;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CameraUniform {
    view_proj: [f32; 16],
    sky_rays: [f32; 16],
    eye: [f32; 4],
    // The W lanes of selection, box_min, box_max are zero for no
    // target, one for an ordinary box, or the X/Y/Z stair edge masks.
    // Signs have (1, normal.x, normal.z) with unit normal.
    selection: [f32; 4],
    light: [f32; 4],
    realm: [f32; 4],
    range_data: [f32; 4],
    box_min: [f32; 4],
    box_max: [f32; 4],
    player_offset: [f32; 4],
    pub(super) lids: super::ChestLids,
    material_frames: [f32; 4],
    pub(super) bells: super::BellSwings,
    obscurity: [f32; 4],
}

// Each axis has two half-length segments at nine grid points. XOR
// cancels the edges shared by coplanar faces. Concave turns have
// three incident octants and keep exactly one visible edge.
fn stair_edges(mask: u8) -> [u32; 3] {
    let mut edges = [0; 3];
    for i in 0..8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let p = [i & 1, i >> 2, (i >> 1) & 1];
        for axis in 0..3 {
            let slot = 9 * p[axis] + p[(axis + 1) % 3] + 3 * p[(axis + 2) % 3];
            edges[axis] ^= 0b11011 << slot;
        }
    }
    edges
}

// Work in whole game ticks before reducing to f32. The 330 second
// prismarine cycle spans midnight, even late in a long-running save.
fn material_frames(clock: u64) -> [f32; 4] {
    [
        (clock % 6600) as f32 / 300.,
        (clock % 80) as f32 / 10.,
        0.,
        gateway_frame(clock),
    ]
}

// The gateway advances by half a loop each day. Keep the fractional
// frame exact even when the world clock no longer fits in an f32.
fn gateway_frame(clock: u64) -> f32 {
    (clock % 128) as f32 / 8.
}

// The rest of View is two independent ranges. Only write active
// furnishings on a frame. The 32 masks are immutable after device setup.
const LIMIT: usize = 256;
const START: u64 = std::mem::size_of::<CameraUniform>() as u64;
pub(super) const MASK_START: u64 = START + (LIMIT * 16) as u64;
pub(super) const VIEW_SIZE: u64 = MASK_START + 512 * 4;

pub(super) fn banners(
    out: &mut Vec<[u32; 4]>,
    view: &super::Furnishings,
    world: &rustcraft_voxel::World,
) {
    out.clear();
    for (&p, &stack) in &view.banners {
        let Some(block) = world.loaded_block(p).or_else(|| world.edited_block(p)) else {
            continue;
        };
        if !block.is_banner()
            || block.launch_id() != stack.id
            || stack.banner_layers().next().is_none()
        {
            continue;
        }
        // Two 26-bit horizontal coordinates and two halves of signed Y.
        // Three layers per remaining word leave four bits for the base dye.
        let [x, y, z] = p.map(|n| n as u32);
        let base = u32::from(stack.id - 4257);
        let layers = crate::textures::pennants::masks::packed(stack);
        out.push([
            (x << 6) | (y & 63),
            (z << 6) | ((y >> 6) & 63),
            (layers as u32 & 0x3fff_ffff) | (base << 30),
            (layers >> 30) as u32 | ((base >> 2) << 30),
        ]);
        if out.len() == LIMIT {
            break;
        }
    }
}

// Recover world directions from clip X, Y and W. Excluding translation
// avoids subtracting two nearly equal world positions in the sky shader.
fn sky_rays(view: glam::Mat4) -> glam::Mat4 {
    use glam::{Mat3, Mat4, Vec4};
    let rows = view.transpose();
    let w = rows.w_axis.truncate();
    if w == glam::Vec3::ZERO {
        // Studio orthographic views have parallel rays along increasing depth.
        return Mat4::from_cols(Vec4::ZERO, Vec4::ZERO, rows.z_axis.with_w(0.), Vec4::W);
    }
    let projection = Mat3::from_cols(rows.x_axis.truncate(), rows.y_axis.truncate(), w).transpose();
    Mat4::from_mat3(projection.inverse())
}

// Curses alter only the affected viewer's fog. Keep the streaming and
// simulation ranges intact even while the player cannot see the horizon.
fn obscurity(vision: super::Vision, far: f32) -> [f32; 4] {
    let blind = f32::from(vision.blindness.min(20)) / 20.;
    let dark = f32::from(vision.darkness.min(22)) / 22.;
    if blind == 0. && dark == 0. {
        return [0.; 4];
    }
    // Fading one effect cannot reveal terrain concealed by the other.
    let fog = |limit: f32, amount| far + (limit.min(far) - far) * amount;
    let blind_end = fog(5., blind);
    let dark_end = fog(15., dark);
    let near = if blind > 0. { blind_end * 0.25 } else { far };
    let near = if dark > 0. {
        near.min(dark_end * 0.75)
    } else {
        near
    };
    [near, blind_end.min(dark_end), blind.max(dark), 0.]
}

impl CameraUniform {
    pub(super) fn upload(
        mut self,
        queue: &wgpu::Queue,
        uniform: &wgpu::Buffer,
        banners: &[[u32; 4]],
    ) {
        self.material_frames[2] = banners.len() as f32;
        queue.write_buffer(uniform, 0, bytemuck::bytes_of(&self));
        if !banners.is_empty() {
            queue.write_buffer(uniform, START, bytemuck::cast_slice(banners));
        }
    }

    #[cfg(feature = "item-studio")]
    pub(super) fn gateway_clock(&mut self, clock: u64) {
        self.material_frames[3] = gateway_frame(clock);
    }

    pub(super) fn tall_overworld(&mut self) {
        self.range_data[3] += 4.;
    }

    // The integer part holds the three world flags. The fractional part
    // gives marked bodies a rim at least one render pixel wide on small
    // displays, with a four-pixel limit on a high-resolution canvas.
    pub fn rim(&mut self, height: u32) {
        let height = height.max(8) as f32;
        self.range_data[3] += (0.004 * height).clamp(2.2, 8.) / height;
    }

    pub fn new(scene: &Landscape, interpolation: f32) -> Self {
        let [selection, box_min, box_max] = scene.target.map_or([[0.; 4]; 3], |target| {
            let super::Selection {
                cell,
                bounds,
                octants,
                board,
            } = target;
            let origin = glam::Vec3::from(cell.map(|v| v as f32));
            let point = |p: [u8; 3]| {
                (origin + glam::Vec3::from(p.map(f32::from)) / 16.)
                    .extend(1.)
                    .to_array()
            };
            let mut result = [
                origin.extend(1.).to_array(),
                point(bounds.min),
                point(bounds.max),
            ];
            // These three fields are presence flags on ordinary boxes.
            // Each 18-bit edge mask fits exactly in a positive f32.
            if let Some(board) = board {
                // Keep height in world space. Rotate the local horizontal
                // bounds in the outline shader using the writing normal.
                let [x, _, z] = board.normal();
                let [half, depth] = crate::field_art::board_trim(board.mount);
                use rustcraft_voxel::signs::Mount;
                let offset = if board.mount == Mount::Wall {
                    -crate::field_art::WALL_INSET
                } else {
                    0.
                };
                let top = if board.mount == Mount::Bracket {
                    origin.y + 0.875
                } else {
                    result[2][1]
                };
                result[1] = [-half, result[1][1], offset - depth, x];
                result[2] = [half, top, offset + depth, z];
            } else if octants != 0 {
                for (lane, bits) in result.iter_mut().zip(stair_edges(octants)) {
                    debug_assert!(bits > 1);
                    lane[3] = bits as f32;
                }
            }
            result
        });
        let light = scene.light.map_or([0.; 4], |[x, y, z]| {
            [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5, 1.]
        });
        let mut obscurity = obscurity(scene.vision, scene.radius as f32 * WIDTH as f32);
        // The last lane is the distance fog exponent per block. Keep the
        // uniform layout and the ordinary air and lava curves unchanged.
        let medium = scene.medium.water_material();
        obscurity[3] = if medium.is_water() {
            if scene.vision.night {
                0.03
            } else {
                0.10 - 0.06 * scene.vision.adaptation
            }
        } else if medium.is_fluid() {
            if scene.vision.fire_resistant {
                0.65
            } else {
                1.6
            }
        } else {
            0.
        };
        Self {
            view_proj: scene.view.to_cols_array(),
            sky_rays: sky_rays(scene.view).to_cols_array(),
            eye: scene.eye.extend(scene.daylight).to_array(),
            selection,
            box_min,
            box_max,
            lids: [[[0.; 4]; 2]; 32],
            material_frames: material_frames(scene.clock),
            bells: Default::default(),
            obscurity,
            player_offset: scene
                .player_offset
                .map_or([0.; 4], |p| p.extend(1.).to_array()),
            light,
            realm: [
                scene.dimension as u8 as f32,
                (scene.clock % DAY) as f32 / DAY as f32,
                ((scene.clock / DAY) % 8) as f32,
                scene.damage,
            ],
            range_data: [
                scene.radius as f32 * WIDTH as f32,
                interpolation,
                match medium.launch_id() {
                    8 | 9 => 1.,
                    10 | 11 => 2.,
                    _ => 0.,
                },
                // Two independent flags in the existing options field.
                f32::from(scene.clouds) + 2. * f32::from(scene.vision.night),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};
    use rustcraft_survival::travel::Dimension;
    use std::mem::{offset_of, size_of};

    #[test]
    fn gateway_frames_cross_day_boundaries_without_restarting() {
        let frame = |tick| material_frames(tick)[3];
        assert_eq!(frame(DAY - 1), 7.875);
        assert_eq!(frame(DAY), 8.);
        assert_eq!(frame(DAY + 1), 8.125);
        assert_eq!(frame(2 * DAY - 1), 15.875);
        assert_eq!(frame(2 * DAY), 0.);
        assert_eq!(frame(u64::MAX), 15.875);
    }

    #[test]
    fn ocean_tiles_advance_and_wrap_on_independent_clocks() {
        assert_eq!(material_frames(0), [0.; 4]);
        assert_eq!(material_frames(5)[1], 0.5);
        assert_eq!(material_frames(75)[1], 7.5);
        assert_eq!(material_frames(80)[1], 0.);
        assert_eq!(material_frames(150)[0], 0.5);
        assert_eq!(material_frames(6450)[0], 21.5);
        assert_eq!(material_frames(6600)[0], 0.);
        assert_eq!(material_frames(DAY)[0], 14.);
        for tick in [79, 6599, DAY - 1, u64::MAX] {
            let [rock, light, _, _] = material_frames(tick);
            assert!((0.0..22.0).contains(&rock));
            assert!((0.0..8.0).contains(&light));
        }
    }

    #[test]
    fn adaptation_uses_world_ticks_and_decays_between_dives() {
        use crate::renderer::WaterVision;
        use rustcraft_voxel::Block::*;
        let mut dive = WaterVision::default();
        assert_eq!(dive.sample(1000, Water), 0.);
        for _ in 0..180 {
            assert_eq!(dive.sample(1000, FlowingWater), 0.);
        }
        // LocalPlayer water vision samples at both sides of the two ramps.
        assert_eq!(dive.sample(1001, Water), 0.006);
        assert_eq!(dive.sample(1099, Water), 0.594_000_04);
        assert_eq!(dive.sample(1100, BubbleColumn), 0.6);
        assert_eq!(dive.sample(1101, Water), 0.600_800_04);
        assert_eq!(dive.sample(1300, Water), 0.76);
        assert_eq!(dive.sample(1599, Water), 0.9992);
        assert_eq!(dive.sample(1600, Water), 1.);
        assert!((dive.sample(2600, Water) - 1.).abs() < 1e-6);
        assert_eq!(dive.sample(2600, Air), 0.);
        assert!((0.6..1.).contains(&dive.sample(2620, Water)));
        assert_eq!(dive.sample(2620, Lava), 0.);
        assert_eq!(dive.sample(2680, Water), 0.);
        assert!(dive.sample(2690, Water) > 0.);
        assert_eq!(dive.sample(4, Water), 0.);
    }

    #[test]
    fn camera_crosses_a_source_and_a_stream_tip_once_each_way() {
        use rustcraft_voxel::{Block, ChunkPos, Column, World};
        let mut world = World::new(64);
        for x in [-1, 0] {
            world.install(ChunkPos::at(x, 8), Column::empty_for(world.generator()));
        }
        for liquid in [Block::Water, Block::WaterFlow7] {
            world.set(-1, 110, 8, liquid);
            world.set(0, 110, 8, liquid);
            let x = -0.25;
            let surface = world.water_surface([x, 110., 8.5]);
            let mut in_water = false;
            let mut changes = 0;
            for offset in (-8..=8).rev().chain(-8..=8) {
                let eye = [x, surface + offset as f32 / 512., 8.5];
                for _ in 0..3 {
                    let wet = world.loaded_medium(eye).is_water();
                    assert_eq!(wet, offset < 0, "{liquid:?} at {eye:?}");
                    changes += usize::from(in_water != wet);
                    in_water = wet;
                }
            }
            assert_eq!(changes, 2);
            assert_eq!(world.loaded_count(), 2);
        }
    }

    #[test]
    fn stair_outline_has_each_exposed_edge_once_and_no_coplanar_seams() {
        use rustcraft_voxel::Block;
        let mut masks = std::collections::BTreeSet::new();
        for &block in Block::ALL {
            let Some(stair) = block.stair() else {
                continue;
            };
            for end in [stair.facing, stair.facing ^ 2] {
                for quarter in [0, 1, 3] {
                    let mut around = [Block::Air; 4];
                    around[[2, 1, 3, 0][end as usize]] =
                        stair.block((stair.facing + quarter) % 4, stair.upper, !stair.wet);
                    masks.insert(stair.octants(around));
                }
            }
        }
        assert_eq!(masks.len(), 24);
        let mut checked = [false; 5];
        for mask in masks {
            for (axis, bits) in stair_edges(mask).into_iter().enumerate() {
                assert!((2..1 << 18).contains(&bits));
                assert_eq!(bits, bits as f32 as u32);
                // Independently count the four cells meeting a segment.
                // One means a convex turn and three a concave one.
                for slot in 0..18 {
                    let mut incident = 0;
                    for u in [0, 1] {
                        for v in [0, 1] {
                            let mut cell = [0_i32; 3];
                            cell[axis] = slot / 9;
                            cell[(axis + 1) % 3] = slot % 3 - u;
                            cell[(axis + 2) % 3] = (slot / 3) % 3 - v;
                            let [x, y, z] = cell;
                            if cell.into_iter().all(|i| (0..2).contains(&i))
                                && mask & (1 << (x + 2 * z + 4 * y)) != 0
                            {
                                incident += 1;
                            }
                        }
                    }
                    checked[incident] = true;
                    assert_eq!(bits & (1 << slot) != 0, matches!(incident, 1 | 3));
                }
            }
        }
        assert_eq!(checked, [true; 5]);
    }

    #[test]
    fn sky_tracks_offset_and_rolled_views_far_from_spawn() {
        let eye = Vec3::new(1224.5, 84., 888.5);
        for angle in 0..360 {
            let (sin, cos) = (angle as f32).to_radians().sin_cos();
            let look = Vec3::new(cos, -0.4, sin);
            for offset in [-0.55, 0.] {
                let projection = Mat4::from_translation(Vec3::X * offset)
                    * Mat4::perspective_rh(59f32.to_radians(), 16. / 9., 0.05, 128.)
                    * Mat4::from_rotation_z(0.04);
                let view = projection * Mat4::look_to_rh(eye, look, Vec3::Y);
                let rays = super::sky_rays(view);
                assert_eq!(
                    rays,
                    super::sky_rays(projection * Mat4::look_to_rh(Vec3::ZERO, look, Vec3::Y))
                );
                let ndc = glam::Vec2::new(-0.7, 0.85);
                let ray = rays.transform_vector3(ndc.extend(1.)).normalize();
                let clip = view * ray.extend(0.);
                assert!(clip.w > 0.);
                assert!((clip.truncate().truncate() / clip.w - ndc).length() < 1e-5);
            }
        }
    }

    #[test]
    fn view_offsets_follow_the_shader_layout() {
        assert_eq!(offset_of!(CameraUniform, lids), 256);
        assert_eq!(offset_of!(CameraUniform, material_frames), 1280);
        assert_eq!(offset_of!(CameraUniform, bells), 1296);
        assert_eq!(offset_of!(CameraUniform, obscurity), 1552);
        assert_eq!(size_of::<CameraUniform>(), 1568);
        // The shader indexes dynamic banner records after the view effects, then
        // reads its static 16-by-32 array of loom masks from the same binding.
        assert_eq!(super::START, 1568);
        assert_eq!(super::MASK_START, 5664);
        assert_eq!(super::VIEW_SIZE, 7712);
        assert_eq!(offset_of!(CameraUniform, view_proj), 0);
        assert_eq!(offset_of!(CameraUniform, sky_rays), 64);
        assert_eq!(offset_of!(CameraUniform, eye), 128);
        assert_eq!(offset_of!(CameraUniform, selection), 144);
        assert_eq!(offset_of!(CameraUniform, light), 160);
        assert_eq!(offset_of!(CameraUniform, realm), 176);
        assert_eq!(offset_of!(CameraUniform, range_data), 192);
        assert_eq!(offset_of!(CameraUniform, box_min), 208);
        assert_eq!(offset_of!(CameraUniform, box_max), 224);
        assert_eq!(offset_of!(CameraUniform, player_offset), 240);
    }

    #[test]
    fn view_encodes_light_centers_selection_and_day_cycle() {
        let mut scene = Landscape {
            player_offset: Some(Vec3::new(0.1, 0.25, -0.3)),
            hand: None,
            vision: Default::default(),
            clouds: true,
            medium: rustcraft_voxel::Block::Air,
            resolution: 100,
            benchmark_drawn: None,
            dimension: Dimension::Nether,
            daylight: 0.75,
            radius: 8,
            clock: 10 * DAY + DAY / 2,
            light: Some([-2, 4, 8]),
            view: Mat4::orthographic_rh(-4., 4., -3., 3., 0.05, 512.)
                * Mat4::look_to_rh(Vec3::new(1., 2., 3.), Vec3::X, Vec3::Y),
            eye: Vec3::new(1., 2., 3.),
            damage: 0.25,
            target: Some(crate::renderer::Selection::single(
                [1, 2, -1],
                rustcraft_voxel::shape::Bounds {
                    min: [0; 3],
                    max: [16, 8, 16],
                },
            )),
        };
        let camera = CameraUniform::new(&scene, 0.5);
        assert_eq!(camera.eye, [1., 2., 3., 0.75]);
        assert_eq!(camera.player_offset, [0.1, 0.25, -0.3, 1.]);
        scene.player_offset = None;
        assert_eq!(CameraUniform::new(&scene, 0.).player_offset, [0.; 4]);
        assert_eq!(camera.selection, [1., 2., -1., 1.]);
        assert_eq!(camera.box_min, [1., 2., -1., 1.]);
        assert_eq!(camera.box_max, [2., 2.5, 0., 1.]);
        assert_eq!(camera.light, [-1.5, 4.5, 8.5, 1.]);
        assert_eq!(camera.realm, [1., 0.5, 2., 0.25]);
        assert_eq!(camera.range_data, [128., 0.5, 0., 1.]);
        assert_eq!(camera.obscurity, [0.; 4]);
        for (darkness, blindness, expected) in [
            (260, 0, [11.25, 15., 1., 0.]),
            (260, 400, [1.25, 5., 1., 0.]),
            (260, 1, [11.25, 15., 1., 0.]),
            (1, 260, [1.25, 5., 1., 0.]),
            (11, 10, [16.625, 66.5, 0.5, 0.]),
            (0, 10, [16.625, 66.5, 0.5, 0.]),
            (11, 0, [53.625, 71.5, 0.5, 0.]),
            (0, 0, [0.; 4]),
        ] {
            scene.vision.darkness = darkness;
            scene.vision.blindness = blindness;
            let restricted = CameraUniform::new(&scene, 0.5);
            assert_eq!(restricted.range_data, camera.range_data);
            assert_eq!(restricted.obscurity, expected);
        }
        scene.vision.night = true;
        let lit = CameraUniform::new(&scene, 0.5);
        assert_eq!(lit.range_data, [128., 0.5, 0., 3.]);
        assert_eq!(lit.eye, camera.eye);
        scene.clouds = false;
        assert_eq!(CameraUniform::new(&scene, 0.5).range_data[3], 2.);
        for flags in 0..8 {
            for (h, pixels) in [(240, 1.1), (720, 1.44), (1080, 2.16), (2160, 4.)] {
                let mut value = CameraUniform::new(&scene, 0.);
                value.range_data[3] = (flags & 3) as f32;
                if flags & 4 != 0 {
                    value.tall_overworld();
                }
                value.rim(h);
                let field = value.range_data[3];
                assert_eq!(field as u32, flags);
                assert!((field.fract() * h as f32 / 2. - pixels).abs() < 0.001);
            }
        }
        scene.clouds = true;
        scene.vision.night = false;
        let rays = Mat4::from_cols_array(&camera.sky_rays);
        for corner in [Vec3::ONE, Vec3::new(-1., -1., 1.)] {
            assert_eq!(rays.transform_vector3(corner).normalize(), Vec3::X);
        }
        scene.light = None;
        scene.medium = rustcraft_voxel::Block::Water;
        assert_eq!(CameraUniform::new(&scene, 0.).range_data[2], 1.);
        assert_eq!(CameraUniform::new(&scene, 0.).obscurity[3], 0.10);
        scene.vision.adaptation = 1.;
        assert!((CameraUniform::new(&scene, 0.).obscurity[3] - 0.04).abs() < 1e-6);
        scene.vision.night = true;
        assert_eq!(CameraUniform::new(&scene, 0.).obscurity[3], 0.03);
        scene.medium = rustcraft_voxel::Block::BubbleColumnDown;
        assert_eq!(CameraUniform::new(&scene, 0.).range_data[2], 1.);
        scene.medium = rustcraft_voxel::Block::Lava;
        assert_eq!(CameraUniform::new(&scene, 0.).range_data[2], 2.);
        assert_eq!(CameraUniform::new(&scene, 0.).obscurity[3], 1.6);
        scene.vision.fire_resistant = true;
        assert_eq!(CameraUniform::new(&scene, 0.).obscurity[3], 0.65);
        scene.medium = rustcraft_voxel::Block::Air;
        assert_eq!(CameraUniform::new(&scene, 0.).obscurity[3], 0.);
        scene.target = Some(crate::renderer::Selection::stairs([1, 2, -1], 0x7f));
        let stairs = CameraUniform::new(&scene, 0.);
        assert_eq!(
            [stairs.selection[3], stairs.box_min[3], stairs.box_max[3]],
            stair_edges(0x7f).map(|v| v as f32)
        );
        assert_eq!(stairs.realm[3], scene.damage);
        use rustcraft_voxel::signs::Mount;
        let mut checked = 0;
        let mut furnishings = rustcraft_survival::furnishings::Furnishings::default();
        let cell = [5, -2, -1];
        let bounds = rustcraft_voxel::shape::Bounds {
            min: [0; 3],
            max: [16; 3],
        };
        for &block in rustcraft_voxel::Block::ALL {
            let Some(board) = block.sign() else {
                continue;
            };
            let target =
                crate::renderer::Selection::for_block(cell, bounds, furnishings.board(cell, block));
            scene.target = Some(target);
            let view = CameraUniform::new(&scene, 1.);
            assert_eq!(view.selection, [5., -2., -1., 1.]);
            let [x, _, z] = board.normal();
            let [half, depth] = if board.mount.hanging() {
                [0.434, 0.055]
            } else {
                [0.46, 0.043]
            };
            let offset = if board.mount == Mount::Wall {
                -0.44
            } else {
                0.
            };
            let bracket = board.mount == Mount::Bracket;
            let top = if bracket { -1.125 } else { -1. };
            assert!(x < 1. || z < 1.);
            assert_eq!(target.edge_count(), if bracket { 24 } else { 12 });
            assert_eq!(view.box_min, [-half, -2., offset - depth, x]);
            assert_eq!(view.box_max, [half, top, offset + depth, z]);
            checked += 1;
        }
        assert_eq!(checked, rustcraft_voxel::wood::ALL.len() * 56 * 2);

        // Original oak wall signs store their support outside the terrain.
        furnishings.attachments.insert(cell, [4, -2, -1]);
        let east = furnishings.board(cell, rustcraft_voxel::Block::WallSign);
        scene.target = Some(crate::renderer::Selection::for_block(cell, bounds, east));
        let view = CameraUniform::new(&scene, 1.);
        assert_eq!(view.box_min, [-0.46, -2., -0.44 - 0.043, 1.]);
        assert_eq!(view.box_max, [0.46, -1., -0.44 + 0.043, 0.]);
        scene.target = None;
        let camera = CameraUniform::new(&scene, 1.);
        assert_eq!(camera.selection, [0.; 4]);
        assert_eq!(camera.light, [0.; 4]);
    }
}

#[test]
fn banner_uniform_and_miniature_keep_six_layers_and_reject_stale_mounts() {
    use rustcraft_survival::{Stack, stations::preview};
    use rustcraft_voxel::World;
    let mut world = World::new(109);
    let mut visible = super::Furnishings::default();
    let mut data = Vec::new();
    let [x, y, z] = [-3, -42, -11];
    for dye in 0..16 {
        let mut stack = Stack::one(4257 + dye);
        for (n, meta) in [(1, 3), (7, 4), (28, 1), (29, 0), (30, 2), (32, 0)] {
            stack = preview(
                [
                    stack,
                    Stack {
                        meta,
                        ..Stack::one(351)
                    },
                ],
                n,
            )
            .unwrap();
        }
        visible.banners.insert([x, y, z], stack);
        banners(&mut data, &visible, &world);
        assert!(data.is_empty());
        let block = crate::item_art::model_block(stack).unwrap();
        world.set(x, y, z, block);
        banners(&mut data, &visible, &world);
        assert_eq!(data.len(), 1);
        let [a, b, c, d] = data[0];
        assert_eq!([a as i32 >> 6, b as i32 >> 6], [x, z]);
        assert_eq!(a & 63 | (b & 63) << 6, y as u32 & 4095);
        assert_eq!(c >> 30 | (d >> 30) << 2, u32::from(dye));
        assert_eq!(
            u64::from(c & 0x3fff_ffff) | u64::from(d & 0x3fff_ffff) << 30,
            stack.meta
        );
        let mut mesh = vec![];
        crate::avatars::miniature(&mut mesh, [0.; 3], 0., stack);
        let mut vertices = 0;
        for v in mesh.iter().filter(|v| v.color[2] >= 1048576.) {
            let [a, b, c] = v.color.map(|f| f as u64 & 0xfffff);
            assert_eq!(a | b << 20 | c << 40, stack.meta);
            vertices += 1;
        }
        assert_eq!(vertices, 24);
    }
    visible.banners.clear();
    banners(&mut data, &visible, &world);
    assert!(data.is_empty());
}

#[test]
fn ominous_banner_preserves_its_edge_and_roundel_without_recoloring_the_base() {
    use crate::textures::pennants::masks::{colors, packed};
    use rustcraft_survival::Stack;
    use rustcraft_voxel::{Block, World};

    let mut world = World::new(109);
    let at = [-3, -42, -11];
    let mut visible = super::Furnishings::default();
    let mut data = Vec::new();
    let mut stack = Stack::ominous_banner();
    for n in (0..=8).rev() {
        assert_eq!(stack.banner_layers().count(), n);
        let bits = packed(stack);
        assert_eq!(bits >> 60, 0);
        match n {
            7 | 8 => {
                assert_eq!(bits >> 54, if n == 8 { 34 } else { 33 });
                let face = colors(stack);
                assert_eq!(face[0], if n == 8 { 15 } else { 8 });
                assert_eq!(face[17 * 16 + 8], 8);
                assert_eq!(face[20 * 16 + 4], 9);
            }
            _ => assert_eq!(bits, stack.meta & ((1 << 60) - 1)),
        }
        visible.banners.insert(at, stack);
        for block in [Block::WhiteBanner, Block::WhiteWallBannerS] {
            world.set(at[0], at[1], at[2], block);
            banners(&mut data, &visible, &world);
            if n == 0 {
                assert!(data.is_empty());
            } else {
                let [_, _, lo, hi] = data[0];
                assert_eq!((lo >> 30, hi >> 30), (0, 0));
                assert_eq!(u64::from(lo) | (u64::from(hi) << 30), bits);
            }
        }
        let mut mesh = vec![];
        crate::avatars::miniature(&mut mesh, [0.; 3], 0., stack);
        let mut count = 0;
        for v in mesh.iter().filter(|v| v.color[2] >= 1048576.) {
            let [a, b, c] = v.color.map(|f| f as u64 & 0xfffff);
            assert_eq!(a | b << 20 | c << 40, bits);
            count += 1;
        }
        assert_eq!(count, if n == 0 { 0 } else { 24 });
        if n > 0 {
            stack = stack.wash_banner().unwrap();
        }
    }
}
