//! A trial marks its fixed release point with a spinning item. Tightening
//! sparks give a second warning before the shot, even with audio muted.
use super::{Vertex, cuboid, miniature};
use glam::Vec3;
use rustcraft_survival::life::{OminousLoad, Point};

pub(super) fn preview(
    vertices: &mut Vec<Vertex>,
    at: Point,
    load: OminousLoad,
    age: u8,
    delay: u8,
) {
    let tick = f32::from(age);
    let angle = tick * 40_f32.to_radians();
    let scale = ((tick + 1.) / 50.).min(1.);
    let start = vertices.len();
    miniature(vertices, [0.; 3], angle, load.item());
    for vertex in &mut vertices[start..] {
        vertex.pos = (Vec3::from(at) + Vec3::from(vertex.pos) * scale).to_array();
    }
    let closing = 1. - (f32::from(delay.saturating_sub(age)) / 36.).min(1.);
    let radius = 0.34 - closing * 0.19;
    for i in 0..5 {
        let phase = tick * 0.17 + i as f32 * std::f32::consts::TAU / 5.;
        let (s, c) = phase.sin_cos();
        let y = (phase * 2.).sin() * 0.08 - 0.16 * closing;
        let glow = 0.017 + 0.018 * closing;
        cuboid(
            vertices,
            at,
            phase,
            [radius * s, y, radius * c],
            [glow, glow * 1.4, glow],
            [0.2 + closing * 0.6, 0.9, 1.],
        );
    }
}

#[test]
fn suspended_bottles_and_ammunition_grow_and_close_in_at_the_cue() {
    use OminousLoad::*;
    for load in [
        WindCharged,
        Oozing,
        Weaving,
        Infested,
        Strength,
        Swiftness,
        SlowFalling,
        Arrow,
        Poison,
        StrongSlowness,
        FireCharge,
        WindCharge,
    ] {
        let frame = |tick| {
            let mut vertices = Vec::new();
            preview(&mut vertices, [0.; 3], load, tick, 100);
            assert!(vertices.len() > 5 * 36);
            let (item, sparks) = vertices.split_at(vertices.len() - 5 * 36);
            let radius = |v: &[Vertex]| {
                v.iter()
                    .map(|p| {
                        let position = Vec3::from(p.pos);
                        assert!(position.is_finite());
                        position.length()
                    })
                    .fold(0., f32::max)
            };
            (radius(item), radius(sparks))
        };
        let (small, wide) = frame(0);
        let (large, tight) = frame(99);
        assert!(large > small * 10.);
        assert!(wide > tight);
    }
}
