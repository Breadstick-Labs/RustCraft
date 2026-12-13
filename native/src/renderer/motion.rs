//! Interpolate consecutive creature and item snapshots. Creatures share
//! geometry across instances. Loose items only need the previous position.
use glam::{Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    at: [f32; 3],
    pub lighting: u32,
    pub previous: [f32; 3],
    stride: f32,
    facing: [f32; 2],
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
