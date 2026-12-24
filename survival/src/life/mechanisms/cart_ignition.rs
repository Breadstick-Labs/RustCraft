//! Resolve the projectile once, using the same cart hull as the crosshair.
use super::*;
use rustcraft_voxel::vehicles::{CartBurst, Fleet};

pub(super) fn strike(
    fleet: &mut Fleet,
    w: &mut World,
    projectile: &mut Entity,
    dest: Point,
    time: u64,
    bursts: &mut Vec<CartBurst>,
) -> bool {
    let Body::Thrown { item, velocity } = projectile.body else {
        return false;
    };
    let arrow = item == 262;
    let start = projectile.at;
    let delta: Point = std::array::from_fn(|k| dest[k] - start[k]);
    let span = delta.iter().map(|v| v.abs()).fold(0., f32::max);
    if !(0.00001..=8.).contains(&span) {
        return false;
    }
    // Arrow flight already clipped the segment against solid blocks and
    // creatures. The other missiles normally test only their destination.
    let limit = if arrow {
        1.
    } else {
        arrows::contact(w, start, delta).map_or(1., |h| h.fraction)
    };
    let hit = fleet.tnt_intercept(start, delta, limit);
    if arrow {
        // Body-specific metadata is saved with the arrow between ticks.
        // Only sample up to contact, so fire behind the cart cannot light it.
        projectile.fleece = projectile.fleece.saturating_sub(1);
        let stop = hit.map_or(1., |(_, t)| t);
        let steps = (span * stop * 4.).ceil().max(1.) as u32;
        for i in 0..=steps {
            let t = stop * i as f32 / steps as f32;
            let p = cell(std::array::from_fn(|k| start[k] + t * delta[k]));
            match w.loaded_block(p) {
                Some(Block::Fire | Block::SoulFire | Block::Lava | Block::FlowingLava) => {
                    projectile.fleece = 100
                }
                Some(b) if b.is_water() || b.is_waterlogged() => projectile.fleece = 0,
                _ => {}
            }
        }
        if projectile.fleece == 0 {
            return false;
        }
    }
    let Some((id, _)) = hit else { return false };
    let speed = arrow.then(|| velocity.iter().map(|v| v * v).sum::<f32>().sqrt());
    if let Some(burst) = fleet.ignite_cart(id, w, time, speed) {
        bursts.push(burst);
    }
    true
}

#[test]
fn tnt_cart_stops_fire_shots_and_respects_walls_water_and_cold_arrows() {
    for (item, source, barrier, instant, lit) in [
        (262, Block::Fire, Block::Air, true, false),
        (262, Block::Lava, Block::Air, true, false),
        (262, Block::Air, Block::Air, false, false),
        (262, Block::Fire, Block::Water, false, false),
        (262, Block::Fire, Block::Stone, false, false),
        (51, Block::Air, Block::Stone, false, false),
        (377, Block::Air, Block::Air, false, true),
        (51, Block::Air, Block::Air, false, true),
        (332, Block::Fire, Block::Air, false, false),
    ] {
        let mut life = Life::default();
        let mut w = World::new(11);
        w.set(0, 115, 0, source);
        w.set(1, 115, 0, barrier);
        w.set(2, 114, 0, Block::Stone);
        w.set(2, 115, 0, Block::Rail);
        life.fleet
            .launch(&mut w, VehicleKind::TntCart, [2, 115, 0], [1., 0., 0.])
            .unwrap();
        life.entity(
            [0.5, 115.5, 0.5],
            Body::Thrown {
                item,
                velocity: [2.2, 0., 0.],
            },
            1,
        );
        life.dispenser_flight(&mut w, &[[5., 115., 0.5]], &[]);
        assert_eq!(
            life.blasts.len(),
            usize::from(instant),
            "{item} {source:?} {barrier:?}"
        );
        let cart = life.fleet.occupied_views().next();
        assert_eq!(cart.is_none(), instant);
        assert_eq!(
            cart.is_some_and(|(_, flags)| flags != 0),
            lit,
            "{item} {source:?} {barrier:?}"
        );
    }
}
