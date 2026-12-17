//! A cage preview shares the creature model but has no simulated actor,
//! shadow or network identity. Bound geometry in dense Creative play.
//! Studio streams in-range models through its own mesh batches.
use super::{ActorFrame, Columns, Creature, CreatureModel, Vertex};
use glam::{Quat, Vec3};

pub(super) fn append(
    vertices: &mut Vec<Vertex>,
    columns: &Columns,
    frame: &ActorFrame<'_>,
    ornate: bool,
) {
    for (center, kind) in nearby(frame).take(24) {
        model(vertices, columns, kind, center, frame.tick, ornate);
    }
}

pub(super) fn nearby(frame: &ActorFrame<'_>) -> impl Iterator<Item = (Vec3, Creature)> {
    let mut cages = frame
        .world
        .spawners_near(frame.listener)
        .filter_map(|(p, block)| {
            let center = Vec3::from(p.map(|n| n as f32 + 0.5));
            let d = center.distance_squared(frame.listener.into());
            if d >= 16. * 16. {
                return None;
            }
            Some((d, center, rustcraft_survival::eggs::configured(block)?.kind))
        })
        .collect::<Vec<_>>();
    cages.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    cages.into_iter().map(|(_, center, kind)| (center, kind))
}

pub(super) fn model(
    vertices: &mut Vec<Vertex>,
    columns: &Columns,
    kind: Creature,
    center: Vec3,
    tick: u64,
    ornate: bool,
) {
    let start = vertices.len();
    miniature(vertices, kind, center, tick, ornate);
    // The little model glows in the dark without emitting actual
    // block light, which would inhibit the very mobs in this cage.
    let light = display_light(columns.sample(center.into()).unwrap_or(0));
    for v in &mut vertices[start..] {
        v.light(light);
    }
}

fn display_light(light: u8) -> u8 {
    (light & 0xf0) | (light & 15).max(10)
}

#[test]
fn the_preview_keeps_skylight_and_a_visible_nighttime_silhouette() {
    assert_eq!(display_light(0xe0), 0xea);
    assert_eq!(display_light(0), 10);
    assert_eq!(display_light(0x4e), 0x4e);
}

fn miniature(vertices: &mut Vec<Vertex>, kind: Creature, center: Vec3, tick: u64, ornate: bool) {
    let start = vertices.len();
    CreatureModel::Adult(kind, 0).append_with_style(vertices, [0.; 3], ornate);
    let model = &mut vertices[start..];
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for v in model.iter() {
        lo = lo.min(v.pos.into());
        hi = hi.max(v.pos.into());
    }
    let span = hi - lo;
    let scale = 0.79 / span.y.max(span.x.hypot(span.z));
    // Models face -Z. Start with the face towards Studio's default camera.
    let angle = std::f32::consts::TAU * (tick % 80) as f32 / 80.;
    let yaw = Quat::from_rotation_y(std::f32::consts::PI + 0.25 + angle);
    for v in model {
        v.pos = (center + yaw * (Vec3::from(v.pos) - (lo + hi) * 0.5) * scale).into();
    }
}

#[test]
fn every_configured_model_spins_inside_the_cage_in_both_looks() {
    let mut v = Vec::new();
    let center = Vec3::new(8.5, 109.5, 8.5);
    for egg in rustcraft_survival::eggs::EGGS {
        for ornate in [true, false] {
            let mut first = None;
            for tick in [0, 10, 20, 30, 40] {
                v.clear();
                miniature(&mut v, egg.kind, center, tick, ornate);
                assert!(!v.is_empty());
                assert!(
                    v.iter()
                        .all(|v| (Vec3::from(v.pos) - center).abs().max_element() < 0.4),
                    "{}",
                    egg.name
                );
                if let Some(p) = first {
                    assert_ne!(p, v[0].pos);
                }
                first = Some(v[0].pos);
            }
        }
    }
}
