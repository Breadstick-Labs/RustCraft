use crate::{Block, World, spawn};
use glam::{IVec3, Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};
const HALF: f32 = 0.29;
const HEIGHT: f32 = 1.8;
pub const BUILD: [Block; 7] = [
    Block::Stone,
    Block::Dirt,
    Block::Grass,
    Block::Log,
    Block::Leaves,
    Block::Sand,
    Block::Gravel,
];
pub const NAMES: [&str; 7] = ["Stone", "Dirt", "Grass", "Log", "Leaves", "Sand", "Gravel"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Player {
    pub feet: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub slot: usize,
    #[serde(skip)]
    velocity: f32,
    #[serde(skip)]
    grounded: bool,
}
pub struct Hit {
    pub cell: IVec3,
    pub previous: IVec3,
}
impl Player {
    pub fn new(seed: u64) -> Self {
        let [x, y, z] = spawn(seed);
        Self {
            feet: [x as f32 + 0.5, y as f32, z as f32 + 0.5],
            yaw: 0.53,
            pitch: -0.13,
            slot: 0,
            velocity: 0.,
            grounded: false,
        }
    }
    pub fn in_world(w: &World) -> Self {
        let mut player = Self::new(w.seed());
        let [x, y, z] = w.generator().spawn(w.seed());
        player.feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        player
    }
    pub fn relocate(&mut self, feet: [f32; 3]) {
        self.feet = feet;
        self.velocity = 0.;
        self.grounded = false;
    }
    pub fn valid(&self) -> bool {
        self.feet
            .iter()
            .all(|v| v.is_finite() && v.abs() < 16_000_000.)
            && self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.slot < 9
    }
    pub fn eye(&self) -> Vec3 {
        Vec3::from(self.feet) + Vec3::Y * 1.62
    }
    pub fn forward(&self) -> Vec3 {
        Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
    }
    pub fn camera(&self, aspect: f32) -> Mat4 {
        self.camera_fov(aspect, 70.)
    }
    pub fn camera_fov(&self, aspect: f32, field_of_view: f32) -> Mat4 {
        Mat4::perspective_rh(field_of_view.to_radians(), aspect.max(0.1), 0.05, 260.)
            * Mat4::look_to_rh(self.eye(), self.forward(), Vec3::Y)
    }
    pub fn step(&mut self, world: &mut World, input: Vec2, jump: bool, dt: f32) {
        self.step_with_speed(world, input, jump, dt, 1.);
    }
    pub fn step_with_speed(
        &mut self,
        world: &mut World,
        input: Vec2,
        jump: bool,
        dt: f32,
        speed: f32,
    ) {
        let p = Vec3::from(self.feet);
        let forward = Vec3::new(self.yaw.sin(), 0., -self.yaw.cos());
        let wet = world.get(
            p.x.floor() as i32,
            (p.y + 0.5).floor() as i32,
            p.z.floor() as i32,
        ) == Block::Water;
        let motion = (forward * input.y + forward.cross(Vec3::Y) * input.x).normalize_or_zero()
            * speed
            * if wet { 2.8 } else { 4.4 };
        if jump && self.grounded {
            self.velocity = 8.3;
            self.grounded = false;
        }
        self.velocity = if wet && jump {
            3.0
        } else if wet {
            (self.velocity - 4. * dt).max(-2.)
        } else {
            (self.velocity - 24. * dt).max(-35.)
        };
        let delta = Vec3::new(motion.x, self.velocity, motion.z) * dt;
        self.move_by(world, p, delta);
    }
    pub fn fly(&mut self, world: &mut World, input: Vec2, vertical: f32, dt: f32) {
        let forward = Vec3::new(self.yaw.sin(), 0., -self.yaw.cos());
        let motion = (forward * input.y + forward.cross(Vec3::Y) * input.x).normalize_or_zero();
        self.velocity = 0.;
        self.move_by(
            world,
            self.feet.into(),
            (motion * 10.9 + Vec3::Y * vertical.clamp(-1., 1.) * 7.5) * dt,
        );
    }
    fn move_by(&mut self, world: &mut World, mut p: Vec3, delta: Vec3) {
        let steps = (delta.abs().max_element() / 0.15).ceil().max(1.) as usize;
        self.grounded = false;
        for _ in 0..steps {
            for axis in [0, 2, 1] {
                let mut next = p;
                next[axis] += delta[axis] / steps as f32;
                if blocked(world, next) {
                    if axis == 1 {
                        self.grounded |= delta.y <= 0.;
                        self.velocity = 0.;
                    }
                } else {
                    p = next;
                }
            }
        }
        self.feet = p.to_array();
        if world.generator() == crate::Generator::End {
            self.feet[1] = self.feet[1].max(-70.);
        } else if p.y < -20. {
            *self = Self::new(world.seed());
        }
    }
    pub fn overlaps(&self, cell: IVec3) -> bool {
        let (a, b) = bounds(Vec3::from(self.feet));
        cell.cmpge(a).all() && cell.cmple(b).all()
    }
    pub fn target(&self, world: &mut World) -> Option<Hit> {
        self.target_with_bucket(world, false)
    }
    pub fn target_with_bucket(&self, world: &mut World, bucket: bool) -> Option<Hit> {
        let origin = self.eye();
        let direction = self.forward();
        let mut cell = origin.floor().as_ivec3();
        let step = direction.signum().as_ivec3();
        let delta = direction.abs().recip();
        let mut edge = Vec3::splat(f32::INFINITY);
        for i in 0..3 {
            if direction[i].abs() > 1e-7 {
                edge[i] = (cell[i] as f32 + f32::from(step[i] > 0) - origin[i]) / direction[i];
            }
        }
        loop {
            let axis = if edge.x <= edge.y && edge.x <= edge.z {
                0
            } else if edge.y <= edge.z {
                1
            } else {
                2
            };
            if edge[axis] > 5. {
                return None;
            }
            let previous = cell;
            cell[axis] += step[axis];
            edge[axis] += delta[axis];
            let b = world.get(cell.x, cell.y, cell.z);
            if b != Block::Air
                && (!b.is_fluid() || (bucket && matches!(b, Block::Water | Block::Lava)))
            {
                return Some(Hit { cell, previous });
            }
        }
    }
}
fn bounds(p: Vec3) -> (IVec3, IVec3) {
    (
        (p - Vec3::new(HALF, 0., HALF) + Vec3::splat(0.0001))
            .floor()
            .as_ivec3(),
        (p + Vec3::new(HALF, HEIGHT, HALF) - Vec3::splat(0.0001))
            .floor()
            .as_ivec3(),
    )
}
fn blocked(world: &mut World, p: Vec3) -> bool {
    let (lo, hi) = bounds(p);
    (lo.x..=hi.x)
        .any(|x| (lo.z..=hi.z).any(|z| (lo.y..=hi.y).any(|y| world.get(x, y, z).is_solid())))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_hits_negative_chunk_face_and_floor_holds() {
        let mut world = World::new(42);
        let mut p = Player::new(42);
        p.feet = [-15.5, 100., 0.5];
        p.pitch = 0.;
        p.yaw = -std::f32::consts::FRAC_PI_2;
        world.set(-18, 101, 0, Block::Stone);
        world.set(-16, 99, 0, Block::Stone);
        let hit = p.target(&mut world).unwrap();
        assert_eq!(hit.cell, IVec3::new(-18, 101, 0));
        assert_eq!(hit.previous, IVec3::new(-17, 101, 0));
        for _ in 0..30 {
            p.step(&mut world, Vec2::ZERO, false, 1. / 60.);
        }
        assert!((p.feet[1] - 100.).abs() < 0.01);
    }
}
