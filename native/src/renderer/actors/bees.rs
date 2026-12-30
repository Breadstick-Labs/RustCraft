//! Nectar and harvest cues use the common billboard count. The position
//! of each falling honey drop also identifies its authoritative impact.
use super::{ActorFrame, motes::Dust};
use crate::item_art::particles::Particle;
use glam::Vec3;
use rustcraft_voxel::World;

pub(super) fn append(dust: &mut Dust<'_>, frame: &ActorFrame<'_>) {
    if dust.left == 0 {
        return;
    }
    for e in frame.entities.iter().take(super::MAX_ACTORS) {
        if dust.left == 0 {
            return;
        }
        if !e.bee()
            || !e.form.bee().nectar
            || frame.elixirs.is_some_and(|v| v.creature(e.id).invisible)
        {
            continue;
        }
        let age = (dust.tick.wrapping_add(e.id.rotate_left(5)) % 15) as f32;
        let at = Vec3::from(e.at);
        if age <= 8. && (dust.eye - at).length_squared() < 16. * 16. {
            let y = at.y - 0.016 * age * (age + 1.);
            let p = [at.x.floor() as i32, y.floor() as i32, at.z.floor() as i32];
            if frame.world.loaded_block(p) == Some(rustcraft_voxel::Block::Air) {
                dust.mote(
                    Particle::Pollen,
                    age as u64 / 2,
                    Vec3::new(at.x, y, at.z),
                    0.04,
                    [254, 190, 32],
                    0.12,
                );
            }
        }
    }
    honey(dust, frame.world, frame.listener);
}
fn honey(dust: &mut Dust<'_>, w: &World, feet: [f32; 3]) {
    if dust.left == 0 {
        return;
    }
    for drop in w.honey_drops(feet, dust.tick) {
        let mut at = Vec3::from(drop.at);
        if drop.impact.is_some() {
            at.y += 0.036;
        }
        let (kind, size) = if drop.impact.is_some() {
            (Particle::Impact, 0.066)
        } else {
            (Particle::Honey, 0.055)
        };
        dust.mote(kind, dust.tick / 2, at, size, [246, 153, 14], 0.4);
        if dust.left == 0 {
            break;
        }
        dust.mote(
            Particle::Pollen,
            dust.tick / 3,
            at + Vec3::new(0., 0.024, 0.),
            0.02,
            [255, 210, 63],
            0.15,
        );
        if dust.left == 0 {
            break;
        }
    }
}

#[test]
fn apiary_drop_vertices_obey_the_shared_budget_and_join_at_the_impact() {
    use rustcraft_voxel::Block;
    let mut w = World::new(109);
    w.set(-1, 110, 0, Block::Stone);
    w.set(-1, 113, 0, Block::Beehive5);
    let at = [-0.5, 111.5, 0.5];
    let tick = (0..150)
        .find(|&tick| w.honey_drops(at, tick).any(|d| d.impact.is_some()))
        .unwrap();
    let sample = |w: &World, left, feet: [f32; 3]| {
        let mut vertices = Vec::new();
        let before = left;
        let mut dust = Dust {
            vertices: &mut vertices,
            eye: Vec3::from(feet) + Vec3::Y * 1.62,
            tick,
            left,
        };
        honey(&mut dust, w, feet);
        assert_eq!(dust.vertices.len(), (before - dust.left) * 6);
        vertices
    };
    for n in 0..=4 {
        assert_eq!(sample(&w, n, at).len(), n.min(2) * 6);
    }
    let v = sample(&w, 4096, at);
    let center = v[..6].iter().map(|p| Vec3::from(p.pos)).sum::<Vec3>() / 6.;
    assert!((center - Vec3::new(-0.5, 111.036, 0.5)).length() < 0.001);
    assert_eq!(sample(&w, 4096, [7.49, 111.5, 0.5]).len(), 12);
    assert!(sample(&w, 4096, [7.5, 111.5, 0.5]).is_empty());
    w.set(-1, 112, 0, Block::Stone);
    assert!(sample(&w, 4096, at).is_empty());
}
