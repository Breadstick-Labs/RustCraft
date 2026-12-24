//! Campfire food follows the rack's original slot numbers. The plume and
//! sparks depend only on loaded terrain, so empty fires stay visible too.
use super::{ActorFrame, Vertex, motes::Dust};
use crate::terrain::BRIGHT;
use glam::Vec3;
use rustcraft_survival::Stack;
use rustcraft_voxel::{Block, World};

fn serve(mesh: &mut Vec<Vertex>, center: Vec3, turn: usize, item: Stack) -> Vec3 {
    // Clockwise from the near right corner when looking north. Each sprite
    // lies on the upper log, just clear of its surface to avoid depth ties.
    let arm = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z];
    let right = arm[turn % 4];
    let down = arm[(turn + 1) % 4];
    let at = center + (right + down) * (4.5 / 16.) - Vec3::Y * (15. / 256.);
    let [u, v] = crate::item_art::sprite_origin(item).map(|n| n as f32);
    for (x, y) in [(0., 0.), (0., 1.), (1., 1.), (0., 0.), (1., 1.), (1., 0.)] {
        let offset = right * (x - 0.5) + down * (y - 0.5);
        mesh.push(Vertex {
            pos: (at + offset * (6.5 / 16.)).into(),
            color: [u + 0.01 + x * 15.98, v + 0.01 + y * 15.98, 1.],
            tile: 480 | BRIGHT,
        });
    }
    at
}

// A stepped silhouette stays legible at a distance. Each band spends
// one quad from the same budget as the smaller steam motes.
fn puff(dust: &mut Dust<'_>, at: Vec3, radius: f32, shade: f32, turn: f32) {
    let ray = dust.eye - at;
    if dust.left < 4 || !(0.12..64. * 64.).contains(&ray.length_squared()) {
        return;
    }
    let right = Vec3::Y.cross(ray).try_normalize().unwrap_or(Vec3::X);
    let up = ray.cross(right).normalize_or_zero();
    let step = radius * 0.25;
    for (left, right_edge, bottom, top, tint) in [
        (-2., 2., -4., -2., -20.),
        (-4., 3., -2., 1., 0.),
        (-3., 4., 1., 3., 14.),
        (-1., 2., 3., 4., 30.),
    ] {
        let color = [6., 4., 0.].map(|c| (shade + tint + c) / 255.);
        let [a, b, c, d] = [
            (left, bottom),
            (right_edge, bottom),
            (right_edge, top),
            (left, top),
        ]
        .map(|(x, y)| Vertex {
            pos: (at + (right * (x * turn) + up * y) * step).into(),
            color,
            tile: 510 | BRIGHT,
        });
        if turn > 0. {
            dust.vertices.extend([a, b, c, a, c, d]);
        } else {
            dust.vertices.extend([a, d, c, a, c, b]);
        }
    }
    dust.left -= 4;
}

fn plume(dust: &mut Dust<'_>, world: &World, cell: [i32; 3], block: Block) {
    let [x, y, z] = cell;
    let center = Vec3::from(cell.map(|n| n as f32 + 0.5));
    let seed = world.seed() ^ (x as u64).wrapping_mul(211) ^ (z as u64).wrapping_mul(83) ^ y as u64;
    let tick = dust.tick.wrapping_add(seed);
    let height = if block.campfire_signal() { 24 } else { 10 };
    let mut stop = height as f32;
    for h in 1..=height {
        if world.loaded_block([x, y + h, z]) != Some(Block::Air) {
            stop = h as f32 - 0.5;
            break;
        }
    }
    // Leave gaps between the billows. A travelling wave carries each
    // one upward at two blocks a second before it thins away.
    let mut rise = (tick % 8) as f32 * 0.1 + 0.17;
    let mut phase = ((tick / 8) % 32) as f32;
    while rise < stop && dust.left >= 4 {
        let t = rise / height as f32;
        let angle = phase * std::f32::consts::PI * 0.625 + rise * 0.6;
        let drift = (0.04 + 0.27 * t) * Vec3::new(angle.cos(), 0., angle.sin());
        let at = center + drift + Vec3::Y * rise;
        let radius = (0.10 + 0.23 * (rise * 0.25).min(1.)) * ((stop - rise) * 0.6).min(1.);
        let shade = 130. + 42. * t + 16. * angle.sin();
        puff(dust, at, radius, shade, angle.cos().signum());
        phase -= 1.;
        rise += 0.8;
    }
    // Unlike the two smoke columns, free sparks belong only to normal fire.
    let spark = (tick % 47) as f32 / 16.;
    if block.launch_id() == 4246 && spark < 1. && spark < stop {
        let drift = Vec3::new(0.22 * (spark * 4.).cos(), spark, -0.12);
        dust.mote(center + drift, 0.043 * (1. - spark), [255, 155, 42], 0.75);
    }
}

pub(super) fn append(dust: &mut Dust<'_>, frame: &ActorFrame<'_>) {
    for &(cell, slots) in frame.campfires.iter().take(256) {
        let Some(block) = frame.world.loaded_block(cell).filter(|b| b.is_campfire()) else {
            continue;
        };
        let center = Vec3::from(cell.map(|n| n as f32 + 0.5));
        for (slot, item) in slots.into_iter().enumerate() {
            let Some(item) = item else { continue };
            let at = serve(dust.vertices, center, slot + block.campfire_turn(), item);
            if block.campfire_lit() {
                let step = (dust.tick.wrapping_add(slot as u64 * 9) % 28) as f32;
                if step < 12. {
                    dust.mote(
                        at + Vec3::Y * ((step + 1.) * 0.029),
                        0.021,
                        [202, 198, 194],
                        0.4,
                    );
                }
            }
        }
    }
    let reserved = dust.left.saturating_sub(512);
    dust.left -= reserved;
    for p in frame.world.lit_campfires_near(frame.listener).take(512) {
        if dust.left == 0 {
            break;
        }
        if let Some(block) = frame.world.loaded_block(p) {
            plume(dust, frame.world, p, block);
        }
    }
    dust.left += reserved;
}

#[test]
fn hearth_food_stays_above_each_log_and_signal_smoke_rises_until_obstructed() {
    use rustcraft_voxel::{ChunkPos, Column, Generator};
    let mut world = World::with_generator(9, Generator::Tall);
    world.install(ChunkPos::at(-1, 0), Column::empty_for(world.generator()));
    let cell = [-1, -22, 0];
    let center = Vec3::from(cell.map(|n| n as f32 + 0.5));
    let mut mesh = vec![];
    for (turn, (x, z)) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)]
        .into_iter()
        .enumerate()
    {
        let at = serve(&mut mesh, center, turn, Stack::one(319));
        assert_eq!(at.x, center.x + x * 4.5 / 16.);
        assert_eq!(at.z, center.z + z * 4.5 / 16.);
        assert_eq!(at.y, -22. + 7. / 16. + 1. / 256.);
    }
    assert_eq!(mesh.len(), 24);
    for fire in [Block::Campfire, Block::SoulCampfire] {
        for (signal, blocked, height) in [(false, false, 10.), (true, false, 24.), (true, true, 4.)]
        {
            world.set(-1, -18, 0, if blocked { Block::Stone } else { Block::Air });
            let block = fire.campfire_pose(0, true, signal, false);
            world.set(-1, -22, 0, block);
            mesh.clear();
            let mut dust = Dust {
                vertices: &mut mesh,
                eye: center + Vec3::Z * 6.,
                tick: 5,
                left: 512,
            };
            plume(&mut dust, &world, cell, block);
            let top = mesh.iter().map(|v| v.pos[1] - center.y).fold(0., f32::max);
            assert!(top > height - 1.5 && top <= height, "{top} for {height}");
        }
    }
}
