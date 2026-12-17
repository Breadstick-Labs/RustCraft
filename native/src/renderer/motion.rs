//! Interpolate consecutive creature and item snapshots. Creatures share
//! geometry across instances. Loose items only need the previous position.
use glam::{Vec2, Vec3};
use rustcraft_survival::life::{Body, Entity};
use std::collections::HashMap;

/// Keep arrows separate from the short-distance walk and pickup filters.
/// A full draw travels three blocks per tick. The final step can stop
/// anywhere along that segment when the point strikes a face.
struct Arrow {
    at: Vec3,
    velocity: Vec3,
    tick: u64,
    age: u32,
    skeleton: bool,
}

#[derive(Default)]
pub(super) struct Arrows {
    current: HashMap<u64, Arrow>,
    previous: HashMap<u64, Arrow>,
}

impl Arrows {
    pub fn advance(&mut self) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
    }

    pub fn offset(
        &mut self,
        e: &Entity,
        velocity: Vec3,
        age: u32,
        tick: u64,
        listener: [f32; 3],
    ) -> Option<[f32; 4]> {
        let at = Vec3::from(e.at);
        let skeleton = matches!(e.body, Body::Missile { .. });
        self.current.insert(
            e.id,
            Arrow {
                at,
                velocity,
                tick,
                age,
                skeleton,
            },
        );
        let prior = self.previous.get(&e.id)?;
        if prior.skeleton != skeleton
            || prior.tick.checked_add(1) != Some(tick)
            || prior.age.checked_add(1) != Some(age)
        {
            return None;
        }
        let step = at - prior.at;
        // Never sweep the shaft through the camera at release. Reject
        // stale IDs and impulses inconsistent with the previous vector.
        let eye = Vec3::from(listener) + Vec3::Y * 1.62;
        if prior.at.distance_squared(eye) < 1.
            || step.dot(velocity) <= 0.
            || step.dot(prior.velocity) <= 0.
        {
            return None;
        }
        let fraction = (step.dot(prior.velocity) / prior.velocity.length_squared()).min(1.);
        step.abs_diff_eq(prior.velocity * fraction, 0.01)
            .then(|| (-step).extend(0.).to_array())
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    at: [f32; 3],
    pub lighting: u32,
    pub previous: [f32; 3],
    stride: f32,
    facing: [f32; 2],
}

impl Instance {
    /// A condition changes the displayed pose, never the movement heading
    /// saved for the following tick.
    pub fn turn(&mut self, radians: f32) {
        self.facing = Vec2::from_angle(radians)
            .rotate(Vec2::from(self.facing))
            .to_array();
    }

    /// A cage has no motion history or gait. Its instance uses those
    /// attributes for the local pivot and scale in voxel.wgsl::creature.
    pub fn preview(at: Vec3, pivot: Vec3, scale: f32, yaw: f32, light: u8) -> Self {
        let (s, c) = yaw.sin_cos();
        Self {
            at: at.into(),
            lighting: u32::from(light) | (1 << 11),
            previous: pivot.into(),
            stride: scale,
            facing: [-s, c],
        }
    }

    #[cfg(test)]
    pub fn preview_point(self, point: [f32; 3]) -> Vec3 {
        let [s, c] = self.facing;
        let v = (Vec3::from(point) - Vec3::from(self.previous)) * self.stride;
        Vec3::from(self.at) + Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Motion {
    at: [f32; 3],
    health: u8,
    flash_until: u64,
    heading: Vec2,
    phase: f32,
}

impl Motion {
    fn new(at: [f32; 3], health: u8) -> Self {
        Self {
            at,
            health,
            flash_until: 0,
            heading: Vec2::Y,
            phase: 0.,
        }
    }

    pub fn pickup(previous: Option<Self>, at: [f32; 3]) -> (Self, [f32; 3]) {
        let last = previous
            .filter(|p| Vec3::from(at).distance_squared(Vec3::from(p.at)) <= 4.)
            .map_or(at, |p| p.at);
        (Self::new(at, 1), last)
    }

    pub fn sample(
        previous: Option<Self>,
        at: [f32; 3],
        health: u8,
        time: u64,
        light: u32,
    ) -> (Self, Instance) {
        let last = previous.unwrap_or_else(|| Self::new(at, health));
        let delta = Vec3::from(at) - Vec3::from(last.at);
        let warp = delta.length_squared() > 4.;
        let travel = Vec2::new(delta.x, -delta.z);
        let distance = travel.length();
        let mut heading = last.heading;
        let mut phase = last.phase;
        if !warp && distance > 0.0001 {
            let goal = travel / distance;
            let angle = heading.angle_to(goal).clamp(-0.45, 0.45);
            heading = Vec2::from_angle(angle).rotate(heading).normalize_or_zero();
            phase = (phase + distance * 6.) % std::f32::consts::TAU;
        }
        let flash_until = if health < last.health {
            time.saturating_add(4)
        } else {
            last.flash_until
        };
        let hurt = health == 0 || time < flash_until;
        let motion = Self {
            at,
            health,
            flash_until,
            heading,
            phase,
        };
        let instance = Instance {
            at,
            lighting: light | ((hurt as u32) << 9),
            previous: if warp { at } else { last.at },
            stride: if warp {
                0.
            } else {
                phase.sin() * (distance * 20.).min(1.) * 0.45
            },
            facing: heading.to_array(),
        };
        (motion, instance)
    }
}

#[test]
fn pickups_interpolate_tosses_without_flying_in_from_stale_positions() {
    let hand = [0.5, 70.25, 0.5];
    let toss = [0.5, 70.31, 0.25];
    let (item, prior) = Motion::pickup(None, hand);
    assert_eq!(prior, hand);
    let (item, prior) = Motion::pickup(Some(item), toss);
    assert_eq!(prior, hand);
    let elsewhere = [0.5, 63., 1.5];
    assert_eq!(Motion::pickup(Some(item), elsewhere).1, elsewhere);
}

#[test]
fn motion_interpolates_walks_but_snaps_teleports_and_expires_damage() {
    let (a, _) = Motion::sample(None, [0.; 3], 8, 1, 0);
    let (b, walk) = Motion::sample(Some(a), [0.1, 0., 0.], 6, 2, 42);
    assert_eq!(walk.previous, a.at);
    assert!(walk.facing[0] > 0. && walk.stride > 0.);
    assert_eq!(walk.lighting, 512 | 42);
    let (_, warp) = Motion::sample(Some(b), [80., 0., 80.], 6, 6, 42);
    assert_eq!(warp.previous, warp.at);
    assert_eq!(warp.lighting, 42);
    assert_eq!(warp.stride, 0.);
}

#[test]
fn arrow_interpolation_only_follows_a_continuous_visible_flight() {
    let mut shots = Arrows::default();
    let mut life = rustcraft_survival::life::Life::default();
    life.entity(
        [0., 1.62, 0.],
        Body::Thrown {
            velocity: [3., 0., 0.],
            item: 262,
        },
        1,
    );
    let mut e = life.entities.pop().unwrap();
    let mut age = 0;
    let forward = Vec3::X * 3.;
    let camera = [4., 0., 8.];
    assert_eq!(shots.offset(&e, forward, age, 1, camera), None);
    shots.advance();
    age = 1;
    e.at[0] = 3.;
    assert_eq!(shots.offset(&e, forward, age, 2, [0.; 3]), None);
    assert_eq!(
        shots.offset(&e, forward, age, 2, camera),
        Some([-3., 0., 0., 0.])
    );
    shots.advance();
    age = 2;
    e.at[0] = 3.25;
    assert_eq!(
        shots.offset(&e, forward, age, 3, camera),
        Some([-0.25, 0., 0., 0.])
    );
    assert_eq!(shots.offset(&e, forward, age, 4, camera), None);
    assert_eq!(shots.offset(&e, forward, age, 2, camera), None);
    assert_eq!(shots.offset(&e, -forward, age, 3, camera), None);
    e.at[2] = 1.;
    assert_eq!(shots.offset(&e, forward, age, 3, camera), None);
    e.at[2] = 0.;
    age = 0;
    assert_eq!(shots.offset(&e, forward, age, 3, camera), None);
    age = 2;
    e.body = Body::Missile {
        arrow: true,
        velocity: forward.to_array(),
    };
    assert_eq!(shots.offset(&e, forward, age, 3, camera), None);
    shots.advance();
    assert_eq!(shots.offset(&e, forward, age, 4, camera), None);
    age = 3;
    assert_eq!(shots.offset(&e, forward, age, 4, camera), None);
    age = 4;
    e.at[0] = 4.;
    shots.advance();
    assert_eq!(
        shots.offset(&e, forward, age, 5, camera),
        Some([-0.75, 0., 0., 0.])
    );
    shots.advance();
    shots.advance(); // absent from a snapshot
    age = 5;
    e.at[0] = 5.;
    assert_eq!(shots.offset(&e, forward, age, 6, camera), None);
    shots = Arrows::default(); // reconnect
    shots.advance();
    age = 6;
    e.at[0] = 6.;
    assert_eq!(shots.offset(&e, forward, age, 7, camera), None);
}
