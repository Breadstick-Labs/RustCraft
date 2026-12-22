//! Presentation shared by the game, Studio inspector and shot renderer.
use glam::Vec3;
use rustcraft_voxel::Block;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(crate) const DURATION: f32 = 0.28;
pub(crate) const SAMPLE_RATE: u32 = 24_000;
const RATE: f32 = SAMPLE_RATE as f32;

pub(crate) fn angle(phase: f32) -> f32 {
    (1. - (1. - phase).powi(3)) * FRAC_PI_2
}

pub(crate) fn center(p: [i32; 3], block: Block) -> Vec3 {
    let delta = block.chest_partner([0; 3]).map_or([0; 3], |(d, _)| d);
    Vec3::from(p.map(|n| n as f32)) + (Vec3::ONE + Vec3::from(delta.map(|n| n as f32))) * 0.5
}

pub(crate) fn transform(block: Block, center: Vec3, angle: f32) -> [[f32; 4]; 2] {
    let [x, _, z] = block.chest_front();
    let (sin, cos) = angle.sin_cos();
    let width = if block.chest_side() == 0 { 0.5 } else { 1. };
    [
        center.extend(width).to_array(),
        [x as f32, z as f32, sin, cos],
    ]
}

/// A latch click, a bowed hinge and the impact of the lid seating.
pub(crate) fn render(block: Block, opening: bool, gain: f32, variant: u32) -> Vec<f32> {
    let pitch = 0.96 + (variant % 9) as f32 * 0.01;
    let mut phase = 0.;
    let mut noise = variant.wrapping_add(1);
    (0..(RATE * 0.55) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            let progress = (t / DURATION).min(1.);
            let lift = if opening { progress } else { 1. - progress };
            let vibrato = (TAU * (14. + 8. * lift) * t).sin();
            phase += TAU * pitch * (158. + 115. * lift + 12. * vibrato) / RATE;
            let creak = (phase.sin() + 0.45 * (phase * 2.03).sin())
                * (0.8 + 0.2 * vibrato)
                * (progress * std::f32::consts::PI).sin();
            let hit = (t - if opening { 0. } else { 0.26 }).max(0.);
            let angle = TAU * pitch * hit;
            noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
            let snap = (noise as i32 as f32 / i32::MAX as f32) * (-140. * hit).exp();
            let body = (angle * if opening { 330. } else { 94. }).sin() * (-30. * hit).exp();
            let ring = match block.launch_id() {
                240 => (angle * 522.).sin() + (angle * 782.).sin(),
                241 => (angle * 896.).sin() + (angle * 1431.).sin(),
                _ => 0.,
            };
            let impact = (hit * 1500.).min(1.)
                * (0.16 * snap + 0.27 * body + 0.07 * ring * (-14. * hit).exp());
            gain * (0.12 * creak + impact) * ((0.55 - t) * 50.).min(1.)
        })
        .collect()
}

#[test]
fn chest_cues_have_distinct_attacks_and_respect_volume() {
    let wood = render(Block::Chest, true, 1., 4);
    for id in [54, 239, 240, 241] {
        let block = Block::from_item(id, 0).unwrap();
        let open = render(block, true, 1., 4);
        let close = render(block, false, 1., 4);
        assert_ne!(open, close);
        if id >= 240 {
            assert_ne!(wood, open);
        }
        for cue in [open, close] {
            assert!(cue.iter().all(|v| v.abs() < 1.));
            assert!(cue.iter().any(|v| v.abs() > 0.1));
        }
        assert!(render(block, true, 0., 4).iter().all(|&v| v == 0.));
    }
}
