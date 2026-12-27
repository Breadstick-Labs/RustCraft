use super::{Blast, Block, Cell, World};
use crate::machines::PressureBody;
use glam::Vec3;

impl Blast {
    /// Sample the standing player's hitbox. Use two intervals per block
    /// plus one extra interval, with an inset on the two horizontal axes.
    pub fn player_impact(&self, world: &mut World, feet: [f32; 3]) -> (u8, f32) {
        let center = Vec3::from(self.origin());
        let feet = Vec3::from(feet);
        let radius = self.power * 2.;
        let distance = feet.distance(center);
        if !distance.is_finite() || distance > radius || radius <= 0. {
            return (0, 0.);
        }

        let exposure = exposure(center, feet, 0.6, crate::player::HEIGHT, |p| {
            self.original(world, p)
        });

        // Even perfect cover leaves the minimum hit, without any impulse.
        let impact = (1. - distance / radius) * exposure;
        let damage = (impact * impact + impact) * 0.5 * 7. * radius + 1.;
        (damage as u8, impact)
    }

    /// A wind burst samples intact cover and may not generate terrain.
    pub fn wind_exposure(
        world: &World,
        center: [f32; 3],
        feet: [f32; 3],
        body: PressureBody,
    ) -> f32 {
        let center = Vec3::from(center);
        let feet = Vec3::from(feet);
        let (width, height) = match body {
            PressureBody::Player => (0.6, crate::player::HEIGHT),
            PressureBody::Creature { radius, height } => (2. * radius, height),
            _ => return 0.,
        };
        if !(0.0..=36.).contains(&center.distance_squared(feet))
            || !(0.0..=16.).contains(&width)
            || !(0.0..=16.).contains(&height)
            || world
                .loaded_block(feet.floor().as_ivec3().to_array())
                .is_none()
        {
            return 0.;
        }
        exposure(center, feet, width, height, |p| {
            world.loaded_block(p).unwrap_or(Block::Stone)
        })
    }
}

fn exposure(
    center: Vec3,
    feet: Vec3,
    width: f32,
    height: f32,
    mut original: impl FnMut(Cell) -> Block,
) -> f32 {
    // A standing player has 3 x 5 x 3 samples. Cap oversized creatures
    // to keep one shockwave bounded even in a dense crowd.
    let x_steps = (2. * width + 1.).min(7.);
    let y_steps = (2. * height + 1.).min(7.);
    let step = 1. / x_steps;
    let inset = (1. - x_steps.floor() * step - width) / 2.;
    let horizontal = |i: u16| inset + f32::from(i) * width * step;
    let vertical = height / y_steps;
    let mut exposed = 0u16;
    let mut samples = 0u16;
    for x in 0..=x_steps as u16 {
        for y in 0..=y_steps as u16 {
            for z in 0..=x_steps as u16 {
                let point = feet + Vec3::new(horizontal(x), f32::from(y) * vertical, horizontal(z));
                exposed += u16::from(uncovered(point, center, &mut original));
                samples += 1;
            }
        }
    }
    f32::from(exposed) / f32::from(samples)
}

/// Traverse cells from the sample toward the burst. A destroyed
/// neighbor can still determine a pane or fence's original shape.
fn uncovered(from: Vec3, to: Vec3, mut original: impl FnMut(Cell) -> Block) -> bool {
    let dir = to - from;
    let mut cell = from.floor().as_ivec3();
    let end = to.floor().as_ivec3();
    let step = dir.signum().as_ivec3();
    let mut next = Vec3::splat(f32::INFINITY);
    let delta = dir.abs().recip();
    for i in 0..3 {
        if cell[i] != end[i] {
            let edge = cell[i] + i32::from(dir[i] > 0.);
            next[i] = (edge as f32 - from[i]) / dir[i];
        }
    }
    loop {
        let p = cell.to_array();
        let block = original(p);
        if !block.is_air()
            && crate::shape::resolve(block, p, true, &mut original)
                .parts()
                .iter()
                .any(|part| shields(*part, from - cell.as_vec3(), dir))
        {
            return false;
        }
        if cell == end {
            return true;
        }
        let axis = if next.x < next.y && next.x < next.z {
            0
        } else if next.y < next.z {
            1
        } else {
            2
        };
        cell[axis] += step[axis];
        next[axis] = if cell[axis] == end[axis] {
            f32::INFINITY
        } else {
            next[axis] + delta[axis]
        };
    }
}

fn shields(part: crate::shape::Bounds, start: Vec3, dir: Vec3) -> bool {
    match part.ray(start, dir, 1.) {
        None => false,
        Some(t) if t > 0. => true,
        // Check just inside the segment using half-open bounds. A ray
        // can skim the top of a carpet but still be inside a wall.
        Some(_) => (0..3).all(|i| {
            let at = start[i] + dir[i] * 0.001;
            (f32::from(part.min[i]) / 16. ..f32::from(part.max[i]) / 16.).contains(&at)
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Block, Machines, World};

    #[test]
    fn pressure_reaches_only_the_exposed_fraction_of_a_standing_player() {
        use Block::*;
        for (bottom, top, damage, exposed) in [
            (Air, Air, 10, 45),
            (Water, Water, 10, 45),
            (Obsidian, Obsidian, 1, 0),
            (Glass, Glass, 1, 0),
            (Dirt, Dirt, 1, 0),
            (Obsidian, Air, 1, 0),
            (Air, Obsidian, 9, 42),
            (Slab, Air, 2, 9),
            (Fence, Air, 1, 0),
        ] {
            let mut w = World::new(64);
            for x in 6..=10 {
                w.set(x, 180, 10, bottom);
                w.set(x, 181, 10, top);
            }
            let blast = Machines::default().detonate_at(&mut w, [8.5, 180., 8.5], 3, 30);
            if bottom == Dirt {
                assert!(blast.broken.contains_key(&[8, 180, 10]));
            }
            let (hit, pressure) = blast.player_impact(&mut w, [8.5, 180., 12.5]);
            assert_eq!(hit, damage, "{bottom:?} / {top:?}");
            assert!(
                (pressure * 135. - exposed as f32).abs() < 0.0001,
                "{bottom:?} / {top:?}"
            );
        }
    }

    #[test]
    fn a_sample_inside_the_base_of_a_wall_is_still_shielded() {
        let mut w = World::new(64);
        w.set(8, 180, 10, Block::Obsidian);
        w.set(8, 181, 10, Block::Obsidian);
        let blast = Machines::default().detonate_at(&mut w, [8.5, 180., 8.5], 3, 30);
        assert_eq!(blast.player_impact(&mut w, [8.5, 180., 11.]), (1, 0.));
    }

    #[test]
    fn supporting_faces_only_shield_rays_entering_the_floor() {
        for (support, height) in [(Block::Slab, 0.5), (Block::WhiteCarpet, 0.0625)] {
            let y = 180. + height;
            for (rise, visible) in [(-0.5, 36.), (0., 45.), (0.5, 45.), (1., 45.)] {
                let mut w = World::new(64);
                w.set(8, 180, 12, support);
                let blast = Machines::default().detonate_at(&mut w, [8.5, y + rise, 8.5], 3, 30);
                let (_, pressure) = blast.player_impact(&mut w, [8.5, y, 12.5]);
                let expected = (1. - 4_f32.hypot(rise) / 6.) * visible / 45.;
                assert!(
                    (pressure - expected).abs() < 0.00001,
                    "{support:?} {rise} {pressure}"
                );
            }
        }
    }

    #[test]
    fn pressure_vanishes_at_the_radius_before_damage_does() {
        let mut w = World::new(64);
        for power in [3, 6] {
            let origin = [-0.125, 180., -0.375];
            let blast = Machines::default().detonate_at(&mut w, origin, power, 30);
            for direction in [-1., 1.] {
                let point = |offset| {
                    [
                        origin[0] + direction * (f32::from(power) * 2. + offset),
                        origin[1],
                        origin[2],
                    ]
                };
                assert!(blast.player_impact(&mut w, point(-0.01)).1 > 0.);
                assert_eq!(blast.player_impact(&mut w, point(0.)), (1, 0.));
                assert_eq!(blast.player_impact(&mut w, point(0.01)), (0, 0.));
            }
        }
    }
}
