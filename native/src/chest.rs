//! Presentation shared by the game, Studio inspector and shot renderer.
use glam::Vec3;
use rustcraft_voxel::Block;
use std::f32::consts::FRAC_PI_2;

pub(crate) const DURATION: f32 = 0.28;

pub(crate) fn angle(phase: f32) -> f32 {
    (1. - (1. - phase).powi(3)) * FRAC_PI_2
}

pub(crate) fn center(p: [i32; 3], block: Block) -> Vec3 {
    let delta = block.chest_partner([0; 3]).map_or([0; 3], |(d, _)| d);
    Vec3::from(p.map(|n| n as f32)) + (Vec3::ONE + Vec3::from(delta.map(|n| n as f32))) * 0.5
}

pub(crate) fn transform(block: Block, center: Vec3, angle: f32) -> [[f32; 4]; 2] {
    if block.is_barrel() {
        // Negative width selects the open end cap without moving a hinge.
        return [center.extend(-1.).to_array(), [0.; 4]];
    }
    let [x, _, z] = block.chest_front();
    let (sin, cos) = angle.sin_cos();
    let width = if block.chest_side() == 0 { 0.5 } else { 1. };
    [
        center.extend(width).to_array(),
        [x as f32, z as f32, sin, cos],
    ]
}
