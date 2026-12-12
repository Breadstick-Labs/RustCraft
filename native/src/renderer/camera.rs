//! Binary layout of the WGSL View uniform. Two matrices precede five vec4s.
use super::Landscape;
use rustcraft_survival::life::DAY;
use rustcraft_voxel::WIDTH;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CameraUniform {
    view_proj: [f32; 16],
    inverse_view_proj: [f32; 16],
    eye: [f32; 4],
    selection: [f32; 4],
    light: [f32; 4],
    realm: [f32; 4],
    range_data: [f32; 4],
}

impl CameraUniform {
    pub fn new(scene: &Landscape, interpolation: f32) -> Self {
        let selection = scene
            .target
            .map_or([0.; 4], |[x, y, z]| [x as f32, y as f32, z as f32, 1.]);
        let light = scene.light.map_or([0.; 4], |[x, y, z]| {
            [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5, 1.]
        });
        Self {
            view_proj: scene.view.to_cols_array(),
            inverse_view_proj: scene.view.inverse().to_cols_array(),
            eye: scene.eye.extend(scene.daylight).to_array(),
            selection,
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
                match scene.medium.launch_id() {
                    8 | 9 => 1.,
                    10 | 11 => 2.,
                    _ => 0.,
                },
                f32::from(scene.clouds),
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
    fn view_offsets_follow_the_shader_layout() {
        assert_eq!(size_of::<CameraUniform>(), 208);
        assert_eq!(offset_of!(CameraUniform, view_proj), 0);
        assert_eq!(offset_of!(CameraUniform, inverse_view_proj), 64);
        assert_eq!(offset_of!(CameraUniform, eye), 128);
        assert_eq!(offset_of!(CameraUniform, selection), 144);
        assert_eq!(offset_of!(CameraUniform, light), 160);
        assert_eq!(offset_of!(CameraUniform, realm), 176);
        assert_eq!(offset_of!(CameraUniform, range_data), 192);
    }

    #[test]
    fn view_encodes_light_centers_selection_and_day_cycle() {
        let mut scene = Landscape {
            hand: None,
            clouds: true,
            medium: rustcraft_voxel::Block::Air,
            resolution: 100,
            benchmark_drawn: None,
            dimension: Dimension::Nether,
            daylight: 0.75,
            radius: 8,
            clock: 10 * DAY + DAY / 2,
            light: Some([-2, 4, 8]),
            view: Mat4::from_translation(Vec3::Y),
            eye: Vec3::new(1., 2., 3.),
            damage: 0.25,
            target: Some([1, 2, -1]),
        };
        let camera = CameraUniform::new(&scene, 0.5);
        assert_eq!(camera.eye, [1., 2., 3., 0.75]);
        assert_eq!(camera.selection, [1., 2., -1., 1.]);
        assert_eq!(camera.light, [-1.5, 4.5, 8.5, 1.]);
        assert_eq!(camera.realm, [1., 0.5, 2., 0.25]);
        assert_eq!(camera.range_data, [128., 0.5, 0., 1.]);
        assert_eq!(
            camera.inverse_view_proj,
            Mat4::from_translation(-Vec3::Y).to_cols_array()
        );
        scene.light = None;
        scene.medium = rustcraft_voxel::Block::Water;
        assert_eq!(CameraUniform::new(&scene, 0.).range_data[2], 1.);
        scene.medium = rustcraft_voxel::Block::Lava;
        assert_eq!(CameraUniform::new(&scene, 0.).range_data[2], 2.);
        scene.target = None;
        let camera = CameraUniform::new(&scene, 1.);
        assert_eq!(camera.selection, [0.; 4]);
        assert_eq!(camera.light, [0.; 4]);
    }
}
