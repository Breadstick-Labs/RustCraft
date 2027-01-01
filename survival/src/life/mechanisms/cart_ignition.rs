//! Resolve the projectile once, using the same cart hull as the crosshair.
use super::*;
use rustcraft_voxel::vehicles::VehicleView;

/// Visit each cell up to impact. A fire or water cell beyond the hull must
/// not change the result, even on a shot crossing several cells per tick.
pub(in crate::life) fn heat_arrow(
    w: &mut World,
    weather: crate::environment::Weather,
    projectile: &mut Entity,
    dest: Point,
) {
    let start = projectile.at;
    let delta: [f64; 3] = std::array::from_fn(|i| f64::from(dest[i]) - f64::from(start[i]));
    if delta.iter().any(|v| !v.is_finite() || v.abs() > 8.) {
        return;
    }
    let mut fire_ticks = projectile.form.fire_ticks();
    if fire_ticks != u8::MAX {
        fire_ticks = fire_ticks.saturating_sub(1);
    }
    let mut p = cell(start);
    // Check the shaft's exposure before tracing. Unlike a player, an arrow
    // can shelter directly under the block above it. Never load a column
    // just to check for rainfall at an inactive chunk boundary.
    let [x, y, z] = p;
    if fire_ticks > 0
        && weather != crate::environment::Weather::Clear
        && w.loaded(rustcraft_voxel::ChunkPos::at(x, z)).is_some()
        && weather.precipitation_from(w, [x, y.saturating_add(1), z])
            == Some(crate::environment::Precipitation::Rain)
    {
        fire_ticks = 0;
    }
    let end = cell(dest);
    loop {
        match w.loaded_block(p) {
            Some(Block::Fire | Block::SoulFire | Block::Lava | Block::FlowingLava) => {
                fire_ticks = fire_ticks.max(100)
            }
            Some(b) if b.is_water() || b.is_waterlogged() => fire_ticks = 0,
            _ => {}
        }
        if p == end {
            break;
        }
        // At most eight crossings per axis. Step tied axes together so
        // touching only a corner does not ignite or quench an arrow.
        let crossing: [f64; 3] = std::array::from_fn(|i| {
            if p[i] == end[i] {
                return f64::INFINITY;
            }
            let face = p[i] + i32::from(p[i] < end[i]);
            (f64::from(face) - f64::from(start[i])) / delta[i]
        });
        let next = crossing[0].min(crossing[1]).min(crossing[2]);
        for i in 0..3 {
            if crossing[i] == next {
                p[i] += if p[i] < end[i] { 1 } else { -1 };
            }
        }
    }
    projectile.form = Form::Arrow { fire_ticks };
}

// Resolve after tracing the shots, since both cargo drops and explosions
// can change the entity list being traversed.
pub(in crate::life) enum Hit {
    Ignite(u64, Option<f32>),
    Damage(u64, u8),
}

impl Hit {
    pub(in crate::life) fn arrow(
        cart: VehicleView,
        velocity: Point,
        hot: bool,
        damage: u8,
    ) -> Self {
        if hot && cart.kind == VehicleKind::TntCart {
            let speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
            Self::Ignite(cart.id, Some(speed))
        } else {
            Self::Damage(cart.id, damage)
        }
    }

    pub(in crate::life) fn apply(self, life: &mut Life, w: &mut World) {
        match self {
            Self::Ignite(id, speed) => {
                if let Some(burst) = life.fleet.ignite_cart(id, w, life.time, speed) {
                    let blast = life.machines.detonate_cart(w, burst, life.time);
                    life.apply_blast(w, blast);
                }
            }
            Self::Damage(id, damage) => {
                life.damage_cart(id, damage, false);
            }
        }
    }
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
                // Four damage does not break a cold cart.
                velocity: [1.9, 0., 0.],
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
            cart.is_some_and(|(_, ride)| ride.flashes() != 0),
            lit,
            "{item} {source:?} {barrier:?}"
        );
    }
}

#[cfg(test)]
mod tests;
