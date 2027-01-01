mod camera;
pub mod checkpoint;
mod contact;
mod kinematics;
mod wings;
pub use wings::{Glide, PRONE_EYE, PRONE_HEIGHT};
mod landing;
mod pickup;
#[cfg(test)]
mod platform_tests;
pub use camera::third_person_eye;
pub use contact::{
    Contact, Descent, body_contact, contact, powder_support, prone_contact, soul_surface, support,
};
pub use kinematics::Kinematics;
pub(crate) use pickup::RADIUS as PICKUP_RADIUS;

use crate::{Block, World, spawn};
use glam::{IVec3, Mat4, Vec2, Vec3};
pub use pickup::{can_collect, move_pickup, pickup_support};
use serde::{Deserialize, Serialize};

const WALK_SPEED: f32 = 4.317;
// A level-three spear jab contributes 27.48 blocks/s before existing
// motion. Snapshots and reconciliation must accept the same bounded carry.
pub const MAX_HORIZONTAL_LAUNCH: f32 = 35.;
pub(crate) const HALF: f32 = 0.29;
/// Full height when standing. Use [Player::height] for a live body.
pub const HEIGHT: f32 = 1.8;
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

/// The space reserved by one avatar for an edit. A remote view needs
/// the player's own posture, independent of the player making the edit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerBody {
    pub feet: [f32; 3],
    pub height: f32,
}

impl PlayerBody {
    pub fn at(feet: [f32; 3], prone: bool) -> Self {
        Self {
            feet,
            height: if prone { PRONE_HEIGHT } else { HEIGHT },
        }
    }

    pub fn overlaps(self, cell: IVec3) -> bool {
        let (a, b) = body_bounds(self.feet.into(), HALF, self.height);
        cell.cmpge(a).all() && cell.cmple(b).all()
    }

    /// A gateway can touch a shoulder or the edge of a foot without
    /// receiving the player's center or being ready to teleport again.
    pub fn touches_gateway(self, world: &World) -> bool {
        body_cells(self.feet, HALF, self.height)
            .any(|cell| world.loaded_block(cell) == Some(Block::EndGateway))
    }

    pub fn pressure_body(self) -> crate::machines::PressureBody {
        crate::machines::PressureBody::Creature {
            radius: HALF,
            height: self.height,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Player {
    pub feet: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub slot: usize,
    #[serde(default, with = "checkpoint")]
    velocity: f32,
    #[serde(
        default,
        with = "checkpoint",
        skip_serializing_if = "wings::Wings::idle"
    )]
    wings: wings::Wings,
    #[serde(default, with = "checkpoint")]
    grounded: bool,
    #[serde(default, with = "checkpoint")]
    descent: Descent,
    #[serde(default, with = "checkpoint", skip_serializing_if = "Option::is_none")]
    launch: Option<[f32; 2]>,
    // An active Soul Speed route continues through a jump until landing.
    #[serde(
        default,
        with = "checkpoint",
        skip_serializing_if = "std::ops::Not::not"
    )]
    soul_jump: bool,
    // Position-only saves omit sampled displacements. A remote owner
    // receives them separately with the resolved simulation step.
    // Used for projectile release and horizontal momentum on ice.
    #[serde(skip)]
    sweep: ([f32; 3], [f32; 3]),
    // Sampled from living entities for this tick or prediction frame only.
    #[serde(skip)]
    platform: Option<Platform>,
    #[serde(skip)]
    pub sneaking: bool,
}
#[derive(Debug, Clone, Copy)]
struct Platform {
    center: Vec3,
    half: f32,
}

impl Platform {
    fn overlaps(self, p: Vec3) -> bool {
        let edge = self.half + HALF - 0.0001;
        (self.center.x - p.x).abs() < edge && (self.center.z - p.z).abs() < edge
    }

    fn supports(self, p: Vec3) -> bool {
        self.center.y == p.y && self.overlaps(p)
    }
}

/// Motion resolved by one physical step. The sweep excludes pushes and
/// relocations, which can happen between two samples of a player's feet.
#[derive(Clone, Copy, Default)]
pub struct Stride {
    pub ground: f32,
    pub swim: f32,
    pub jumped: bool,
}

pub struct Hit {
    pub cell: IVec3,
    pub previous: IVec3,
}
enum Ray {
    Pick { bucket: bool },
    Light,
    Scaffold,
    Sight,
}
/// Parameters sampled from the authoritative actor at the start of
/// a substep. Passing speed alone retains the original controller.
#[derive(Debug, Clone, Copy)]
pub struct Motion {
    pub speed: f32,
    pub sprint: bool,
    pub jump_speed: f32,
    pub slow_falling: bool,
    pub levitating: bool,
    pub weaving: bool,
    pub leather_boots: bool,
    pub soul_speed: u8,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            speed: 1.,
            sprint: false,
            jump_speed: 8.3,
            slow_falling: false,
            levitating: false,
            weaving: false,
            leather_boots: false,
            soul_speed: 0,
        }
    }
}

impl Player {
    pub fn new(seed: u64) -> Self {
        let [x, y, z] = spawn(seed);
        Self::from_pose([x as f32 + 0.5, y as f32, z as f32 + 0.5], 0.53, 0., 0)
    }

    /// Positional checkpoints stored only a pose and a selected slot.
    pub fn from_pose(feet: [f32; 3], yaw: f32, pitch: f32, slot: usize) -> Self {
        Self {
            feet,
            yaw,
            pitch,
            slot,
            velocity: 0.,
            wings: Default::default(),
            grounded: false,
            descent: Descent::default(),
            launch: None,
            soul_jump: false,
            sweep: Default::default(),
            platform: None,
            sneaking: false,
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
        self.platform = None;
        self.wings = Default::default();
        self.sweep = Default::default();
        self.soul_jump = false;
        self.launch = None;
        self.velocity = 0.;
        self.grounded = false;
        self.descent = Descent::default();
    }
    /// Velocity in blocks per game tick, excluding relocations, wall
    /// corrections and step-up height. Discarded on relocation.
    pub fn throw_motion(&self) -> [f32; 3] {
        if self.sweep.0 == self.feet {
            self.sweep.1
        } else {
            [0.; 3]
        }
    }

    fn sample_motion(&mut self, displacement: Vec3, dt: f32) {
        self.sweep = if dt > 0. {
            let motion = displacement / (20. * dt);
            if motion.is_finite() && motion.abs().max_element() <= 3. {
                (self.feet, motion.to_array())
            } else {
                Default::default()
            }
        } else {
            Default::default()
        };
    }

    pub fn take_descent(&mut self) -> Descent {
        self.descent.sneaking = self.sneaking;
        std::mem::take(&mut self.descent)
    }
    /// Resolve a stroke without changing input or inventory. A vertical
    /// push interrupts the current jump or fall.
    pub fn apply_push(&mut self, world: &World) {
        let next = world.pushed_feet(self.body());
        if next[1] != self.feet[1] {
            self.velocity = 0.;
            self.grounded = false;
            // A caught fall starts over at the new height. A completed
            // landing still belongs to its original surface this tick.
            if self.descent.touchdown.is_none() {
                self.descent.peak = Some(next[1]);
                self.descent.interrupted = true;
            }
        }
        if next != self.feet {
            self.reconcile_launch(world.slime_launch_for(next, self.body().pressure_body()));
        }
        self.feet = next;
    }

    /// Sprint jumps, rebounds and levitation carry velocity through corrections.
    pub fn launch_velocity(&self) -> Option<[f32; 3]> {
        self.launch.map(|[x, z]| [x, self.velocity, z])
    }

    /// Blast strength is in blocks per tick. Add it to existing momentum
    /// and keep the resulting launch inside the shared snapshot bounds.
    pub fn blast_impulse(&mut self, origin: [f32; 3], strength: f32) {
        let away = self.eye() - Vec3::from(origin);
        let Some(direction) = away.try_normalize() else {
            return;
        };
        let impulse = direction * (strength * 20.);
        self.add_impulse(impulse, 20.);
    }

    /// Arrows transfer a per-tick impulse, including the small vertical
    /// lift. Preserve momentum from an earlier launch in the same tick.
    pub fn arrow_impulse(&mut self, direction: [f32; 3]) {
        self.add_impulse(Vec3::from(direction) * 20., MAX_HORIZONTAL_LAUNCH);
    }

    fn add_impulse(&mut self, impulse: Vec3, limit: f32) {
        let [x, z] = self.launch.unwrap_or_default();
        self.reconcile_launch(Some([
            (x + impulse.x).clamp(-limit, limit),
            (self.velocity + impulse.y).clamp(-35., 35.),
            (z + impulse.z).clamp(-limit, limit),
        ]));
    }

    pub fn lunge(&mut self, facing: [f32; 3], level: u8, contacts: usize) {
        if !facing.into_iter().all(f32::is_finite) {
            return;
        }
        // Ordinary walking comes from input on the next step. Only a
        // persistent impulse should carry over, never last step's walk.
        if level == 0 && self.launch.is_none() {
            return;
        }
        let [vx, vz] = self.launch.unwrap_or_default();
        let slow = 0.6f32.powi(contacts.min(64) as i32);
        let speed = 0.458 * 20. * f32::from(level.min(3));
        let add = |v: f32, d: f32| {
            (v * slow + d * speed).clamp(-MAX_HORIZONTAL_LAUNCH, MAX_HORIZONTAL_LAUNCH)
        };
        // Preserve pitch attenuation and vertical speed. The ordinary
        // movement sweep handles obstacles and applies ground or air drag.
        self.launch = Some([add(vx, facing[0]), add(vz, facing[2])]);
    }

    pub fn reconcile_launch(&mut self, launch: Option<[f32; 3]>) {
        if let Some([x, y, z]) = launch
            && x.abs() <= MAX_HORIZONTAL_LAUNCH
            && z.abs() <= MAX_HORIZONTAL_LAUNCH
            && y.abs() <= 35.
        {
            self.launch = Some([x, z]);
            self.velocity = y;
            self.grounded = false;
        } else if self.launch.take().is_some() {
            self.velocity = 0.;
        }
    }

    // Some simulations advance the world from a positions-only slice, then
    // move individual players. Recover before testing the first walk step.
    fn resolve_overlap(&mut self, world: &mut World) {
        // A socket can fill between player turns. A checkpoint can also
        // have feet on the old 12/16 rim. Lift just the footprint over
        // the added shape, without forcing a player through a low ceiling.
        let p = Vec3::from(self.feet);
        let ceiling = p.y.floor() + 1.;
        if ceiling - p.y <= 0.25
            && let Some((top, frame)) =
                contact::floor_below(world, Vec3::new(p.x, ceiling, p.z), 0.25)
            && frame.launch_id() == 120
            && top > p.y
            && !self.blocked_at(world, Vec3::new(p.x, top, p.z))
        {
            self.feet[1] = top;
        }
        self.stand_if_clear(world);
        if !world.pushes.is_empty() && self.blocked_at(world, self.feet.into()) {
            self.apply_push(world);
        }
    }

    fn blocked_at(&self, world: &mut World, p: Vec3) -> bool {
        blocked_by(
            |x, y, z| occupied_block(world, x, y, z),
            p,
            p,
            false,
            self.height(),
        )
    }

    /// Test a render correction against loaded terrain using this pose's hull.
    pub fn can_occupy_loaded_at(&self, world: &World, feet: [f32; 3]) -> bool {
        clear_loaded(world, feet, self.height())
    }

    pub fn contact(&self, world: &mut World) -> Contact {
        self.contact_at(world, self.feet)
    }

    fn contact_at(&self, world: &mut World, feet: [f32; 3]) -> Contact {
        if self.prone() {
            prone_contact(world, feet)
        } else {
            contact(world, feet)
        }
    }

    /// Check an old pose against authoritative patches without generating
    /// any of the columns that are still streaming in.
    pub fn obstructed_by_edit(&self, world: &World) -> bool {
        blocked_by(
            |x, y, z| {
                let p = [x, y, z];
                let block = world.edited_block(p).unwrap_or(Block::Air);
                (block, world.filled_frame(p, block))
            },
            self.feet.into(),
            self.feet.into(),
            false,
            self.height(),
        )
    }
    pub fn valid(&self) -> bool {
        self.feet
            .iter()
            .all(|v| v.is_finite() && v.abs() < 16_000_000.)
            && self.wings.valid()
            && self.velocity.is_finite()
            && self.velocity.abs() <= 35.
            && self
                .launch
                .is_none_or(|v| v.iter().all(|x| x.abs() <= MAX_HORIZONTAL_LAUNCH))
            && self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.slot < 9
    }
    /// A one-way support, resolved against the same live objects on host and client.
    pub fn set_platform(&mut self, center: Option<[f32; 3]>, half: f32) {
        self.platform = center.map(|p| Platform {
            center: p.into(),
            half,
        });
    }

    pub fn grounded(&self) -> bool {
        self.grounded
    }
    pub fn eye(&self) -> Vec3 {
        let y = if self.prone() {
            PRONE_EYE
        } else if self.sneaking {
            1.50
        } else {
            1.62
        };
        Vec3::from(self.feet) + Vec3::Y * y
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
    ) -> Stride {
        self.step_with_motion(
            world,
            input,
            jump,
            dt,
            Motion {
                speed,
                ..Default::default()
            },
        )
    }
    pub fn step_with_motion(
        &mut self,
        world: &mut World,
        input: Vec2,
        jump: bool,
        dt: f32,
        control: Motion,
    ) -> Stride {
        self.resolve_overlap(world);
        let p = Vec3::from(self.feet);
        let forward = Vec3::new(self.yaw.sin(), 0., -self.yaw.cos());
        let body = self.contact(world);
        let jump = jump && !self.prone();
        self.descent.observe(p.y, body);
        let wet = body.swimming;
        let ladder = body.climbing;
        let web = body.web || body.sweet_berry_age.is_some();
        let powder = body.powder_snow.is_some();
        let walk_on_powder = control.leather_boots && !self.sneaking;
        let platform = self.platform.filter(|surface| {
            let [x, _, z] = surface.center.floor().as_ivec3().to_array();
            world.loaded(crate::ChunkPos::at(x, z)).is_some()
        });
        let was_grounded = self.grounded;
        // A crawler cannot jump, but may still step onto a thin layer
        // when the low hull fits throughout the rise.
        let can_step = self.grounded && !jump;
        let traction = honey_factor(world, self.feet);
        let soul = control.soul_speed > 0
            && !wet
            && !web
            && !powder
            && !ladder
            && (self.soul_jump && !was_grounded || soul_surface(world, self.feet));
        let motion = (forward * input.y + forward.cross(Vec3::Y) * input.x).clamp_length_max(1.)
            * control.speed
            * if !body.web && body.sweet_berry_age.is_some() {
                WALK_SPEED * 0.34
            } else if web {
                WALK_SPEED * if control.weaving { 0.5 } else { 0.25 }
            } else if powder {
                WALK_SPEED * 0.25
            } else if body.scaffolding {
                WALK_SPEED * 0.6
            } else if wet {
                2.8
            } else if traction < 1. {
                WALK_SPEED * traction
            } else if soul {
                WALK_SPEED * (1.3 + 0.105 * f32::from(control.soul_speed.min(3)))
            } else {
                match world.get(
                    p.x.floor() as i32,
                    (p.y - 0.2).floor() as i32,
                    p.z.floor() as i32,
                ) {
                    Block::SoulSand => WALK_SPEED * 0.5,
                    Block::SlimeBlock if !self.sneaking => WALK_SPEED * 0.4,
                    _ => WALK_SPEED,
                }
            };
        // A fresh spawn or a removed floor can disagree with the last
        // grounded flag. Always check the launch surface on a jump.
        let supported = !jump && was_grounded
            || (jump || input != Vec2::ZERO)
                && (platform.is_some_and(|s| s.supports(p))
                    || support(world, self.feet).is_some()
                    || walk_on_powder && p.y.fract() == 0. && contact::powder_below(world, p, p.y));
        if jump && supported {
            self.velocity = control.jump_speed * traction;
            // Carry the takeoff direction through turns using the same swept,
            // drag-limited velocity as rebounds. Never stack consecutive boosts.
            if control.sprint && !wet && !web && !ladder && traction == 1. {
                let boost = forward * 2.65;
                self.launch = Some([boost.x, boost.z]);
            }
            self.grounded = false;
        }
        let water = world.water_contact(self.feet, 0.5);
        self.velocity = if web {
            (self.velocity - 2. * dt).clamp(-0.8, 0.8)
        } else if powder {
            if jump && walk_on_powder {
                2.35
            } else {
                (self.velocity - 12. * dt).clamp(-1.5, 2.35)
            }
        } else if body.scaffolding {
            if self.sneaking {
                -3.
            } else if jump {
                2.35
            } else {
                (self.velocity - 6. * dt).max(-3.)
            }
        } else if ladder {
            let pushing = motion.length_squared() > 0.
                && self.blocked_at(world, p + motion.normalize() * 0.12);
            if jump || pushing && !self.sneaking {
                2.35
            } else if self.sneaking {
                0.
            } else {
                (self.velocity - 6. * dt).max(-3.)
            }
        } else if let Some(current) = water.filter(|c| c.bubbles) {
            if current.flow[1] > 0. {
                (self.velocity + 32. * dt).min(11.)
            } else {
                (self.velocity - 12. * dt).max(-4.9)
            }
        } else if wet && jump {
            // Push off a bank only at the waterline. The ordinary movement sweep
            // still checks the wall and headroom throughout the jump.
            let surface = !world
                .get(
                    p.x.floor() as i32,
                    (p.y + 1.).floor() as i32,
                    p.z.floor() as i32,
                )
                .is_fluid();
            let against_bank = motion.length_squared() > 0.
                && self.blocked_at(world, p + motion.normalize() * 0.12);
            if surface && against_bank { 9.0 } else { 3.0 }
        } else if wet {
            (self.velocity - 4. * dt).max(-2.)
        } else if control.levitating && !body.water && !body.lava {
            // Reuse the launch snapshot so a midair join or correction
            // preserves vertical speed without adding horizontal momentum.
            self.launch.get_or_insert([0.; 2]);
            // At 20 Hz approach 1 block/s by 20%, then apply 2% drag.
            // Interpolate that recurrence over the controller substeps.
            let carry = 0.8_f32 * 0.98;
            let terminal = 0.2 * 0.98 / (1. - carry);
            terminal + (self.velocity - terminal) * carry.powf(dt * 20.)
        } else if control.slow_falling && self.velocity <= 0. {
            (self.velocity - 3. * dt).max(-9.8)
        } else {
            (self.velocity - 24. * dt).max(-35.)
        };
        if let Some(top) = world.geyser_top(self.feet, 0.3, self.height()) {
            // The plume carries a body toward its top. Reduce lift near the
            // crest so a four-deep column does not launch it twice as high.
            let lift = ((top as f32 - p.y).max(0.) * 48.).sqrt().min(18.);
            self.velocity = self.velocity.max(lift);
        }
        let mut delta = Vec3::new(motion.x, self.velocity, motion.z) * dt;
        if self.sneaking || self.prone() {
            delta.x *= 0.3;
            delta.z *= 0.3;
        }
        if self.sneaking && (self.grounded || platform.is_some_and(|s| s.supports(p))) && !jump {
            let supports = |w: &mut World, q: Vec3| {
                platform.is_some_and(|s| s.supports(q)) || self.blocked_at(w, q - Vec3::Y * 0.49)
            };
            if !supports(world, p + Vec3::X * delta.x) {
                delta.x = 0.;
            }
            if !supports(world, p + Vec3::new(delta.x, 0., delta.z)) {
                delta.z = 0.;
            }
        }
        // Sample just below half a block so a low cover retains the
        // traction of its base. Use resolved travel, never requested speed
        // through a wall. A piston launch already supplies its own carry.
        if self.grounded
            && !wet
            && !web
            && !ladder
            && !self.sneaking
            && self.launch.is_none()
            && let Some(friction) = world
                .get(
                    p.x.floor() as i32,
                    (p.y - 0.5001).floor() as i32,
                    p.z.floor() as i32,
                )
                .ice_friction()
        {
            let carry = (0.91 * friction).powf(dt * 20.);
            let previous = self.throw_motion();
            for axis in [0, 2] {
                delta[axis] += (previous[axis] * (20. * dt) - delta[axis]) * carry;
            }
        }
        let intended = delta;
        if let Some(current) = water.filter(|c| !c.bubbles) {
            delta += Vec3::from(current.flow) * (1.39 * dt);
        }
        if let Some([x, z]) = self.launch {
            if wet || web || ladder {
                self.launch = None;
            } else {
                delta += Vec3::new(x, 0., z) * dt;
            }
        }
        let incoming = self.velocity;
        self.move_by(world, p, delta, can_step, platform);
        // At normal gravity a fall of 2.5 blocks reaches ~11 m/s.
        // Longer falls sink into powder even in leather boots.
        let top = p.y.floor();
        if walk_on_powder
            && (-11.0..=0.).contains(&incoming)
            && self.feet[1] <= top
            && contact::powder_below(world, self.feet.into(), top)
        {
            self.feet[1] = top;
            self.velocity = 0.;
            self.grounded = true;
        }
        self.soul_jump = soul && !self.grounded;
        if let Some(mut carry) = self.launch {
            let drag = (if self.grounded { 0.52f32 } else { 0.91f32 }).powf(dt * 20.);
            for (i, axis) in [0usize, 2].into_iter().enumerate() {
                let moved = self.feet[axis] - p[axis];
                carry[i] = if moved.abs() + 0.001 < delta[axis].abs() {
                    0.
                } else {
                    carry[i] * drag
                };
            }
            self.launch = (!self.grounded || carry.iter().any(|v| v.abs() > 0.05)).then_some(carry);
        }
        if self.grounded && !was_grounded {
            let landed = self.contact(world);
            let (floor, field) = contact::landing_support(world, self.feet);
            let springy = floor.is_some_and(Block::springy_landing);
            let slime = slime_surface(world, self.feet, floor);
            if self.descent.touchdown.is_none() {
                self.descent.observe(self.feet[1], landed);
                if slime {
                    self.descent.interrupted = true;
                    self.descent.peak = Some(self.feet[1]);
                }
                self.descent.honey_landing = floor == Some(Block::HoneyBlock);
                self.descent.hay_landing = floor.is_some_and(Block::is_hay_bale);
                self.descent.touchdown = Some((self.feet[1], springy));
                self.descent.field_landing = field;
            }
            // The impact remains observable for this substep. On the
            // next substep the regular sweep takes care of low ceilings.
            // Settle small bounces so that standing still stays still.
            if !self.sneaking && !landed.breaks_fall() && incoming < -2.4 {
                if slime {
                    self.velocity = -incoming * 0.91;
                    self.launch.get_or_insert([0.; 2]);
                } else if springy {
                    self.velocity = -incoming * 0.75;
                }
            }
        }
        let mut moved = Vec3::from(self.feet) - p;
        self.sample_motion(Vec3::new(moved.x, self.velocity * dt, moved.z), dt);
        if !wet && water.is_some() {
            // Don't turn slow wading or shallow drift into a dry sprint.
            for axis in [0, 2] {
                moved[axis] = (moved[axis] * intended[axis].signum())
                    .max(0.)
                    .min(intended[axis].abs());
            }
        }
        if wet {
            // Water can carry the swimmer in either direction. Measure
            // the actual sweep, including a current, without billing a
            // passive sink in still water or a slide off a ladder.
            if !jump || ladder || web {
                let current = water.map_or(0., |c| {
                    if c.bubbles {
                        moved.y
                    } else {
                        c.flow[1] * (1.39 * dt)
                    }
                });
                moved.y = (moved.y * current.signum()).clamp(0., current.abs());
            }
            return Stride {
                swim: moved.length(),
                ..Stride::default()
            };
        }
        Stride {
            ground: if supported && self.grounded && !ladder && !web {
                moved.x.hypot(moved.z)
            } else {
                0.
            },
            jumped: jump && supported && !ladder && !web && moved.y > 0.,
            swim: 0.,
        }
    }

    /// Finish a descent after starting to rest. Movement inputs can wake
    /// an explorer without carrying a mattress bounce into the next tick.
    pub fn settle(&mut self, world: &mut World, dt: f32) {
        if self.grounded {
            self.velocity = 0.;
        }
        self.step(world, Vec2::ZERO, false, dt);
        if self.grounded {
            self.velocity = 0.;
        }
    }
    pub fn fly(&mut self, world: &mut World, input: Vec2, vertical: f32, dt: f32) {
        self.fly_with_sprint(world, input, vertical, false, dt);
    }

    pub fn fly_with_sprint(
        &mut self,
        world: &mut World,
        input: Vec2,
        vertical: f32,
        sprint: bool,
        dt: f32,
    ) {
        let speed = if sprint { 21.6 } else { 10.9 };
        self.resolve_overlap(world);
        self.soul_jump = false;
        self.launch = None;
        let forward = Vec3::new(self.yaw.sin(), 0., -self.yaw.cos());
        let motion = (forward * input.y + forward.cross(Vec3::Y) * input.x).clamp_length_max(1.);
        self.velocity = 0.;
        let start = self.feet.into();
        self.move_by(
            world,
            start,
            (motion * speed + Vec3::Y * vertical.clamp(-1., 1.) * 7.5) * dt,
            false,
            None,
        );
        self.sample_motion(Vec3::from(self.feet) - start, dt);
    }
    pub fn knockback(&mut self, world: &mut World, direction: Vec3) {
        self.move_by(
            world,
            self.feet.into(),
            Vec3::new(direction.x, 0., direction.z),
            false,
            None,
        );
    }
    fn move_by(
        &mut self,
        world: &mut World,
        mut p: Vec3,
        delta: Vec3,
        can_step: bool,
        platform: Option<Platform>,
    ) {
        let steps = (delta.abs().max_element() / 0.15).ceil().max(1.) as usize;
        let started_grounded = self.grounded;
        self.grounded = false;
        let descending = delta.y < 0. && !self.sneaking && self.velocity < 0.;
        let mut stride = delta / steps as f32;
        let in_end = world.generator().is_end();
        for _ in 0..steps {
            // Capture contacts that start and end between simulation ticks.
            // Survival also samples the final position, including at rest.
            if in_end && !self.descent.gateway {
                self.descent.gateway =
                    PlayerBody::at(p.to_array(), self.prone()).touches_gateway(world);
            }
            // A fast fall can enter and leave a single rung between two
            // input samples. Slow it within the same sweep.
            if stride.y < 0. && self.velocity < -0.8 && (!started_grounded || p.y != self.feet[1]) {
                let body = self.contact_at(world, p.to_array());
                if body.honey_side && !body.breaks_fall() {
                    if self.descent.touchdown.is_none() {
                        self.descent.interrupted = true;
                        self.descent.peak = Some(p.y);
                    }
                    if self.velocity < -1. {
                        self.descent.honey_slide = true;
                        stride.y *= -1. / self.velocity;
                        self.velocity = -1.;
                    }
                } else if p.y != self.feet[1] && body.breaks_fall() {
                    self.descent.observe(p.y, body);
                    let floor = if body.web || body.sweet_berry_age.is_some() {
                        -0.8
                    } else if body.climbing {
                        if self.sneaking && !body.scaffolding {
                            0.
                        } else {
                            -3.
                        }
                    } else if world.get(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
                        == Block::BubbleColumnDown
                    {
                        -4.9
                    } else {
                        -2.
                    };
                    if floor > self.velocity {
                        stride.y *= floor / self.velocity;
                        self.velocity = floor;
                    }
                }
            }
            for axis in [0, 2, 1] {
                let mut next = p;
                next[axis] += stride[axis];
                if axis == 1
                    && let Some(s) = platform
                    && p.y >= s.center.y
                    && next.y < s.center.y
                    && s.overlaps(p)
                {
                    next.y = s.center.y;
                }
                if blocked_by(
                    |x, y, z| occupied_block(world, x, y, z),
                    p,
                    next,
                    descending && axis == 1,
                    self.height(),
                ) {
                    if axis != 1 && can_step && delta[axis] != 0. {
                        for rise in [0.125, 0.25, 0.375, 0.5] {
                            let raised = next + Vec3::Y * rise;
                            if !self.blocked_at(world, p + Vec3::Y * rise)
                                && !self.blocked_at(world, raised)
                            {
                                p = raised;
                                if let Some((top, _)) = contact::floor_below(world, p, 0.125) {
                                    p.y = top;
                                }
                                break;
                            }
                        }
                    }
                    if axis == 1 {
                        if stride.y < 0.
                            && let Some((top, _)) = contact::floor_below(world, p, -stride.y)
                        {
                            p.y = top;
                        }
                        self.velocity = 0.;
                    }
                } else {
                    p = next;
                }
            }
        }
        if delta.y <= 0.
            && let Some((top, _)) = contact::floor_below(world, p, 0.)
        {
            p.y = top;
            self.grounded = true;
            self.velocity = 0.;
        } else if delta.y <= 0. && platform.is_some_and(|s| s.supports(p)) {
            self.grounded = true;
            self.velocity = 0.;
        }
        self.feet = p.to_array();
        self.stand_if_clear(world);
        if in_end {
            self.feet[1] = self.feet[1].max(-70.);
        } else if p.y < world.min_y() as f32 - 20. {
            *self = Self::in_world(world);
        }
    }
    pub fn occupied_cells(&self) -> impl Iterator<Item = [i32; 3]> + use<> {
        body_cells(self.feet, HALF, self.height())
    }

    pub fn body(&self) -> PlayerBody {
        PlayerBody::at(self.feet, self.prone())
    }

    pub fn overlaps(&self, cell: IVec3) -> bool {
        self.body().overlaps(cell)
    }
    /// A held frame extends from the entire face, including the open
    /// center. Start in the eye cell so builders can work from inside.
    pub fn target_scaffold(&self, world: &mut World) -> Option<Hit> {
        self.trace(world, self.forward(), 5., Ray::Scaffold)
            .map(|(hit, _)| hit)
    }

    /// A light has a selection box only while another light is held.
    pub fn target_light(&self, world: &mut World) -> Option<Hit> {
        self.trace(world, self.forward(), 5., Ray::Light)
            .map(|(hit, _)| hit)
    }

    pub fn target(&self, world: &mut World) -> Option<Hit> {
        self.target_with_bucket(world, false)
    }
    /// Return the actual side-hit height, including inset faces and the
    /// reduced eye height while sneaking. Exactly halfway counts as lower.
    pub fn target_height(&self, world: &mut World) -> Option<(Hit, f32)> {
        self.target_local(world).map(|(hit, p)| (hit, p[1]))
    }

    /// Point on the selected face in cell coordinates. Both hinge and
    /// half selection use the same authoritative trace as block picking.
    pub fn target_local(&self, world: &mut World) -> Option<(Hit, [f32; 3])> {
        let dir = self.forward();
        let (hit, distance) = self.trace(world, dir, 5., Ray::Pick { bucket: false })?;
        let local = self.eye() - hit.cell.as_vec3() + dir * distance;
        Some((hit, local.to_array()))
    }

    pub fn target_with_bucket(&self, world: &mut World, bucket: bool) -> Option<Hit> {
        self.trace(world, self.forward(), 5., Ray::Pick { bucket })
            .map(|(hit, _)| hit)
    }

    /// The first visible surface, including moving water. The caller
    /// decides whether the particular surface can support a craft or item.
    pub fn target_surface(&self, world: &mut World) -> Option<Hit> {
        self.trace(world, self.forward(), 5., Ray::Sight)
            .map(|(hit, _)| hit)
    }

    /// First visible surface along a unit vector, including fluids and the
    /// eye cell. Uses the same partial-block shapes as picking and rendering.
    pub fn sight(&self, world: &mut World, direction: Vec3, range: f32) -> Option<(IVec3, f32)> {
        if !direction.is_normalized() || !(0.0..=128.).contains(&range) {
            return None;
        }
        self.trace(world, direction, range, Ray::Sight)
            .map(|(hit, distance)| (hit.cell, distance))
    }

    fn trace(
        &self,
        world: &mut World,
        direction: Vec3,
        range: f32,
        ray: Ray,
    ) -> Option<(Hit, f32)> {
        let origin = self.eye();
        let mut cell = origin.floor().as_ivec3();
        let step = direction.signum().as_ivec3();
        let delta = direction.abs().recip();
        let mut edge = Vec3::splat(f32::INFINITY);
        for i in 0..3 {
            if direction[i].abs() > 1e-7 {
                edge[i] = (cell[i] as f32 + f32::from(step[i] > 0) - origin[i]) / direction[i];
            }
        }
        let mut check_eye = matches!(ray, Ray::Sight | Ray::Scaffold);
        loop {
            let axis = if edge.x <= edge.y && edge.x <= edge.z {
                0
            } else if edge.y <= edge.z {
                1
            } else {
                2
            };
            if !check_eye {
                if edge[axis] > range {
                    return None;
                }
                cell[axis] += step[axis];
                edge[axis] += delta[axis];
            }
            check_eye = false;
            let b = world.get(cell.x, cell.y, cell.z);
            let targetable = match ray {
                Ray::Sight => true,
                Ray::Light if b.launch_id() == 4390 => {
                    let mut previous = cell;
                    previous[axis] -= step[axis];
                    return Some((Hit { cell, previous }, edge[axis] - delta[axis]));
                }
                Ray::Light => !b.is_fluid(),
                Ray::Scaffold => {
                    if b.scaffolding().is_some() {
                        let mut previous = cell;
                        previous[axis] -= step[axis];
                        let distance = (edge[axis] - delta[axis]).max(0.);
                        return Some((Hit { cell, previous }, distance));
                    }
                    !b.is_fluid() && cell != origin.floor().as_ivec3()
                }
                Ray::Pick { bucket } => {
                    !b.is_fluid() || bucket && (b.is_water_source() || b == Block::Lava)
                }
            };
            if !targetable || b == Block::Air {
                continue;
            }
            let local = origin - cell.as_vec3();
            let hit = ray_hit(
                world,
                cell,
                b,
                local,
                direction,
                range,
                matches!(ray, Ray::Pick { bucket: true } | Ray::Sight),
            );
            // A shallow ray can enter the gap above mud or soul sand
            // without ever crossing the cell that owns the dust.
            if crate::shape::wire_recess(b) != 0
                && let Some(wire) = world.loaded_block((cell + IVec3::Y).to_array())
                && wire.launch_id() == 55
                && let Some((distance, axis)) =
                    wire_bed_hit(wire, b, local - Vec3::Y, direction, range)
                && hit.is_none_or(|(floor, _)| distance < floor)
            {
                let cell = cell + IVec3::Y;
                let mut previous = cell;
                previous[axis] -= step[axis];
                return Some((Hit { cell, previous }, distance));
            }
            if let Some((distance, face)) = hit {
                let previous = cell + face;
                return Some((Hit { cell, previous }, distance));
            }
        }
    }
}
pub(crate) fn bounds(p: Vec3) -> (IVec3, IVec3) {
    body_bounds(p, HALF, HEIGHT)
}

fn body_bounds(p: Vec3, radius: f32, height: f32) -> (IVec3, IVec3) {
    (
        (p - Vec3::new(radius, 0., radius) + Vec3::splat(0.0001))
            .floor()
            .as_ivec3(),
        (p + Vec3::new(radius, height, radius) - Vec3::splat(0.0001))
            .floor()
            .as_ivec3(),
    )
}
/// Cells touched by the player's body, with the same face tolerance as placement.
pub fn occupied_cells(feet: [f32; 3]) -> impl Iterator<Item = [i32; 3]> {
    body_cells(feet, HALF, HEIGHT)
}

/// Cells intersecting an upright body, including the edges used by [`body_contact`].
pub fn body_cells(feet: [f32; 3], radius: f32, height: f32) -> impl Iterator<Item = [i32; 3]> {
    let (lo, hi) = body_bounds(feet.into(), radius, height);
    (lo.x..=hi.x)
        .flat_map(move |x| (lo.z..=hi.z).flat_map(move |z| (lo.y..=hi.y).map(move |y| [x, y, z])))
}
/// Check a standing avatar against the current collision shapes. Missing
/// terrain cannot supply a clear destination while columns stream in.
pub fn can_occupy_loaded(world: &World, feet: [f32; 3]) -> bool {
    clear_loaded(world, feet, HEIGHT)
}

fn clear_loaded(world: &World, feet: [f32; 3], height: f32) -> bool {
    let p = feet.into();
    !blocked_by(
        |x, y, z| {
            let p = [x, y, z];
            let block = world.loaded_block(p).unwrap_or(Block::Stone);
            (block, world.filled_frame(p, block))
        },
        p,
        p,
        false,
        height,
    )
}

pub(crate) fn blocked(world: &mut World, p: Vec3) -> bool {
    blocked_by(
        |x, y, z| occupied_block(world, x, y, z),
        p,
        p,
        false,
        HEIGHT,
    )
}
// A door can swing through a standing player. During a single-axis sweep
// allow a step back out on the player's own side of that panel. Static
// queries pass the same position twice and still see the obstruction.
fn leaving_door(panel: crate::shape::Bounds, from: Vec3, to: Vec3) -> bool {
    let axis = if panel.min[0] == 0 && panel.max[0] == 16 {
        2
    } else {
        0
    };
    let mid = (panel.min[axis] + panel.max[axis]) as f32 / 32.;
    let step = to[axis] - from[axis];
    // Resolve an exact tie toward the inside of the door's own cell.
    let side = if from[axis] == mid {
        0.5 - mid
    } else {
        from[axis] - mid
    };
    side * step > 0.
}

fn occupied_block(world: &mut World, x: i32, y: i32, z: i32) -> (Block, bool) {
    let block = world.get(x, y, z);
    (block, world.filled_frame([x, y, z], block))
}

fn blocked_by(
    mut get: impl FnMut(i32, i32, i32) -> (Block, bool),
    from: Vec3,
    p: Vec3,
    descending: bool,
    height: f32,
) -> bool {
    let (lo, hi) = body_bounds(p, HALF, height);
    let a = p - Vec3::new(HALF, 0., HALF) + Vec3::splat(0.0001);
    let b = p + Vec3::new(HALF, height, HALF) - Vec3::splat(0.0001);
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            for y in lo.y - 1..=hi.y {
                let (block, filled) = get(x, y, z);
                if block == Block::Air || (y < lo.y && !block.tall_barrier()) {
                    continue;
                }
                // One-way platforms catch a descending footprint, without
                // trapping a body approaching from the side or below.
                if descending && let Some((_, bottom, _)) = block.scaffolding() {
                    let crossed = |h: f32| a.y < h && from.y + 0.0001 >= h;
                    if crossed(y as f32 + 1.) || bottom && crossed(y as f32 + 0.125) {
                        return true;
                    }
                }
                let cell = IVec3::new(x, y, z);
                let base = cell.as_vec3();
                let shape = if filled {
                    crate::shape::filled_frame()
                } else {
                    shape_from(|x, y, z| get(x, y, z).0, cell, block, true)
                };
                if shape.parts().iter().any(|s| {
                    s.overlaps(a - base, b - base)
                        && !(matches!(block.launch_id(), 64 | 71 | 228)
                            && leaving_door(*s, from - base, p - base))
                }) {
                    return true;
                }
            }
        }
    }
    false
}
/// A landing position for a standing player on this surface. Use actual
/// collision boxes, including fractional steps and connected shapes. A safe
/// arrival also needs breathable space, even where there is no collision.
pub fn standing_on(world: &mut World, floor: [i32; 3]) -> Option<[f32; 3]> {
    let [x, y, z] = floor;
    if !world.contains_y(y) || x.unsigned_abs() >= 16_000_000 || z.unsigned_abs() >= 16_000_000 {
        return None;
    }
    let block = world.get(x, y, z);
    if block.is_fluid()
        || block.is_fire()
        || matches!(
            block,
            Block::MagmaBlock
                | Block::Cactus
                | Block::NetherPortal
                | Block::EndPortal
                | Block::EndGateway
        )
    {
        return None;
    }
    let shape = block_shape(world, IVec3::from_array(floor), block, true);
    let top = shape
        .parts()
        .iter()
        .filter(|b| {
            [0, 2]
                .into_iter()
                .all(|axis| b.min[axis] <= 8 && b.max[axis] >= 8)
        })
        .map(|p| p.max[1])
        .max()?;
    let feet = Vec3::new(
        x as f32 + 0.5,
        y as f32 + f32::from(top) / 16.,
        z as f32 + 0.5,
    );
    if blocked(world, feet) {
        return None;
    }
    for level in feet.y.floor() as i32..=(feet.y + HEIGHT - 0.0001).floor() as i32 {
        let hit = world.get(x, level, z);
        if hit.is_fluid()
            || hit.is_fire()
            || matches!(
                hit,
                Block::MagmaBlock
                    | Block::Cactus
                    | Block::NetherPortal
                    | Block::EndPortal
                    | Block::EndGateway
            )
        {
            return None;
        }
    }
    Some(feet.to_array())
}

/// Distance to the selected surface, including partial and connected blocks.
/// Using the cell center here would let a hit pass through a thin wall.
pub fn surface_distance(
    w: &mut World,
    cell: [i32; 3],
    origin: [f32; 3],
    dir: [f32; 3],
) -> Option<f32> {
    let p = IVec3::from_array(cell);
    let b = w.get(p.x, p.y, p.z);
    ray_hit(
        w,
        p,
        b,
        Vec3::from(origin) - p.as_vec3(),
        Vec3::from(dir),
        5.,
        false,
    )
    .map(|(distance, _)| distance)
}

// Shift only the flat deposit. Climbing strands have their own bounds.
fn wire_bed_hit(
    wire: Block,
    base: Block,
    local: Vec3,
    dir: Vec3,
    range: f32,
) -> Option<(f32, usize)> {
    let recess = f32::from(crate::shape::wire_recess(base)) / 16.;
    crate::shape::at(wire, [Block::Air; 4], false).parts()[0].intersection(
        local + Vec3::Y * recess,
        dir,
        range,
    )
}

// The surface of a partial block can be behind the boundary crossed on
// entering its cell. The distance query and the primary ray must agree.
fn ray_hit(
    w: &mut World,
    cell: IVec3,
    b: Block,
    local: Vec3,
    dir: Vec3,
    range: f32,
    include_fluid: bool,
) -> Option<(f32, IVec3)> {
    // Shear the ray into the rail's local plane. The ray parameter is
    // unchanged, so reach, mining and placement agree on the hit distance.
    let (local, dir) = if crate::vehicles::rail(b)
        && let Some(path) = crate::vehicles::RailPath::in_world(w, cell.to_array())
        && let Some([dx, dz]) = path.rise()
    {
        (
            local - Vec3::Y * path.height(local.x, local.z),
            dir - Vec3::Y * (dir.x * dx as f32 + dir.z * dz as f32),
        )
    } else {
        (local, dir)
    };
    // Buckets can reach the exposed water beside a pane. Building
    // and mining only intersect the pane itself.
    let water = if b.is_fluid() || (include_fluid && b.is_waterlogged()) {
        let corners = crate::water::corners(cell.to_array(), |[x, y, z]| w.get(x, y, z));
        crate::water::intersection(corners, local, dir, range)
    } else {
        None
    };
    let (distance, axis) = if b.is_fluid() {
        water
    } else if b.launch_id() == 55 {
        let base = w.get(cell.x, cell.y - 1, cell.z);
        let bed = wire_bed_hit(b, base, local, dir, range);
        let strands = crate::shape::wire_faces(cell.to_array(), |[x, y, z]| w.get(x, y, z))
            .filter_map(|part| part.intersection(local, dir, range));
        bed.into_iter()
            .chain(strands)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    } else {
        let shape = block_shape(w, cell, b, false);
        shape
            .parts()
            .iter()
            .copied()
            .chain(crate::shape::cauldron_contents(b))
            .filter_map(|part| part.intersection(local, dir, range))
            .chain(water)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }?;
    // Placement uses the entry face in this same local frame. Looking
    // slightly uphill can still enter the top of a steeper slope.
    let mut face = IVec3::ZERO;
    face[axis] = -dir[axis].signum() as i32;
    Some((distance, face))
}

/// Use the same connected neighbors as the picking ray for the focus box.
pub fn selection_bounds(w: &mut World, cell: [i32; 3]) -> Option<crate::shape::Bounds> {
    let [x, y, z] = cell;
    let block = w.get(x, y, z);
    if block.launch_id() == 4390 {
        return Some(crate::shape::Bounds::FULL);
    }
    let mut bounds = block_shape(w, cell.into(), block, false).bounds()?;
    if crate::vehicles::rail(block)
        && crate::vehicles::RailPath::in_world(w, cell)?
            .rise()
            .is_some()
    {
        bounds.max[1] += 16;
    } else if block.launch_id() == 55
        && crate::shape::wire_faces(cell, |[x, y, z]| w.get(x, y, z))
            .next()
            .is_some()
    {
        bounds.max[1] = 16;
    }
    Some(bounds)
}

pub(crate) fn block_shape(
    w: &mut World,
    p: IVec3,
    block: Block,
    collision: bool,
) -> crate::shape::Shape {
    if w.filled_frame(p.to_array(), block) {
        return crate::shape::filled_frame();
    }
    shape_from(|x, y, z| w.get(x, y, z), p, block, collision)
}
fn shape_from(
    mut get: impl FnMut(i32, i32, i32) -> Block,
    p: IVec3,
    block: Block,
    collision: bool,
) -> crate::shape::Shape {
    let [x, y, z] = p.to_array();
    crate::shape::resolve(block, [x, y, z], collision, |[x, y, z]| get(x, y, z))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frost_sliding_tracks_the_last_sweep_and_a_low_cover() {
        let mut w = World::new(32);
        let mut coast = |floor, low| {
            for x in 0..=15 {
                w.set(x, 115, 0, floor);
                w.set(x, 116, 0, if low { Block::BrickSlab } else { Block::Air });
            }
            let mut p = Player::new(w.seed());
            p.relocate([1.5, if low { 116.5 } else { 116. }, 0.5]);
            p.yaw = 0.;
            for _ in 0..90 {
                p.step(&mut w, Vec2::X, false, 1. / 60.);
            }
            let start = p.feet[0];
            for _ in 0..45 {
                p.step(&mut w, Vec2::ZERO, false, 1. / 60.);
            }
            assert!(p.grounded());
            p.feet[0] - start
        };
        let packed = coast(Block::PackedIce, false);
        assert!(packed > 1.);
        assert_eq!(packed, coast(Block::PackedIce, true));
        assert!(coast(Block::BlueIce, false) > packed);
        for b in [
            Block::ChiseledPackedIce,
            Block::PackedIceBricks,
            Block::SnowBricks,
        ] {
            assert_eq!(coast(b, false), 0.);
        }
    }

    #[test]
    fn analog_motion_is_proportional_and_diagonals_are_capped() {
        let mut world = World::new(32);
        let mut distance = |input| {
            let mut player = Player::new(world.seed());
            player.relocate([4.5, 120., 4.5]);
            let start = Vec3::from(player.feet);
            player.fly(&mut world, input, 0., 0.05);
            (Vec3::from(player.feet) - start).length()
        };
        let full = distance(Vec2::X);
        assert!(full > 0.);
        assert!((distance(Vec2::X * 0.5) - full * 0.5).abs() < 1e-5);
        assert!((distance(Vec2::ONE) - full).abs() < 1e-5);
    }

    #[test]
    fn standing_space_checks_both_body_height_and_fractional_support() {
        let mut w = World::new(32);
        for (block, y) in [
            (Block::Stone, 116.),
            (Block::Slab, 115.5),
            (Block::Bed, 115.5625),
            (Block::SoulSand, 115.875),
        ] {
            let p = [4, 115, 4];
            w.set(4, 115, 4, block);
            w.set(4, 116, 4, Block::Torch);
            assert_eq!(standing_on(&mut w, p), Some([4.5, y, 4.5]));
            for hazard in [
                Block::Stone,
                Block::Fire,
                Block::Water,
                Block::Lava,
                Block::EndPortal,
            ] {
                w.set(4, 117, 4, hazard);
                assert_eq!(standing_on(&mut w, p), None, "{block:?} {hazard:?}");
            }
            w.set(4, 117, 4, Block::Air);
        }
        for floor in [Block::Air, Block::Lava, Block::Cactus] {
            w.set(4, 115, 4, floor);
            assert_eq!(standing_on(&mut w, [4, 115, 4]), None);
        }
    }

    #[test]
    fn a_sneaking_player_stays_on_a_single_block_ledge() {
        let mut w = World::new(145);
        for x in -2..=6 {
            for z in -1..=1 {
                for y in 115..=123 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
        w.set(0, 117, 0, Block::Stone);
        let mut p = Player::new(w.seed());
        p.relocate([0.5, 118., 0.5]);
        p.yaw = std::f32::consts::FRAC_PI_2;
        p.sneaking = true;
        for _ in 0..180 {
            p.step(&mut w, Vec2::Y, false, 1. / 60.);
        }
        assert!(p.feet[0] > 1.0 && p.feet[0] < 1.3 && p.feet[1] > 117.9);
        p.sneaking = false;
        for _ in 0..40 {
            p.step(&mut w, Vec2::Y, false, 1. / 60.);
        }
        assert!(p.feet[0] > 2. && p.feet[1] < 117.);
    }
    #[test]
    fn climb_a_slab_and_stop_against_a_full_block() {
        let mut w = World::new(143);
        for x in -1..=5 {
            for z in -1..=1 {
                for y in 118..124 {
                    w.set(x, y, z, Block::Air);
                }
                w.set(x, 117, z, Block::Stone);
            }
        }
        w.set(1, 118, 0, Block::Slab);
        w.set(2, 118, 0, Block::Stone);
        w.set(3, 118, 0, Block::Stone);
        w.set(3, 119, 0, Block::Stone);
        let mut p = Player::new(w.seed());
        p.feet = [0.5, 118., 0.5];
        p.yaw = std::f32::consts::FRAC_PI_2;
        let mut stood_on_slab = false;
        for _ in 0..100 {
            p.step(&mut w, Vec2::Y, false, 1. / 60.);
            if p.feet[0] > 1.25 && p.feet[0] < 1.6 && (p.feet[1] - 118.5).abs() < 0.06 {
                stood_on_slab = true;
            }
        }
        assert!(stood_on_slab);
        assert!((2.6..2.73).contains(&p.feet[0]));
        assert!((p.feet[1] - 119.).abs() < 0.06);
    }
    #[test]
    fn walk_and_reverse_each_stair_across_a_seam_without_jumping() {
        use Block::*;
        for (facing, [dx, dz]) in [[0, -1], [1, 0], [0, 1], [-1, 0]].into_iter().enumerate() {
            let mut w = World::new(143);
            for along in -4..=4 {
                let (x, z) = (16 + dx * along, 16 + dz * along);
                w.set(x, 117, z, Stone);
                w.set(
                    x,
                    118,
                    z,
                    if along < 0 {
                        Air
                    } else if along == 0 {
                        RedNetherBrickStairs
                            .stair()
                            .unwrap()
                            .block(facing as u8, false, false)
                    } else {
                        Stone
                    },
                );
                if along.abs() == 3 {
                    w.set(x, 119, z, Stone);
                }
            }
            for ceiling in [UpperOakSlab, Air] {
                w.set(16, 120, 16, ceiling);
                let mut p = Player::new(w.seed());
                p.relocate([16.5 - 2. * dx as f32, 118., 16.5 - 2. * dz as f32]);
                p.yaw = facing as f32 * std::f32::consts::FRAC_PI_2;
                let along =
                    |p: &Player| (p.feet[0] - 16.5) * dx as f32 + (p.feet[2] - 16.5) * dz as f32;
                let mut half = false;
                for _ in 0..100 {
                    p.step(&mut w, Vec2::Y, false, 1. / 60.);
                    half |= (p.feet[1] - 118.5).abs() < 0.01;
                }
                assert!(half);
                let (at, y) = if ceiling == Air {
                    (2.2, 119.)
                } else {
                    (-0.3, 118.5)
                };
                assert!(
                    (along(&p) - at).abs() < 0.09,
                    "{facing} {ceiling:?} {:?}",
                    p.feet
                );
                assert!((p.feet[1] - y).abs() < 0.01);
                for _ in 0..100 {
                    p.step(&mut w, -Vec2::Y, false, 1. / 60.);
                }
                assert!((along(&p) + 2.2).abs() < 0.09);
                assert!((p.feet[1] - 118.).abs() < 0.01);
            }
        }
    }

    #[test]
    fn slab_steps_cross_chunk_edges_only_with_head_clearance() {
        use Block::*;
        let mut w = World::new(143);
        for x in 13..=20 {
            for z in -1..=1 {
                for y in 118..124 {
                    w.set(x, y, z, Air);
                }
                w.set(x, 117, z, Stone);
            }
        }
        w.set(15, 118, 0, BirchSlab);
        w.set(16, 118, 0, UpperSmoothStoneSlab);
        w.set(17, 118, 0, DoubleEndStoneBrickSlab);
        w.set(18, 118, 0, Stone);
        w.set(18, 119, 0, Stone);
        for ceiling in [UpperOakSlab, Air] {
            w.set(16, 120, 0, ceiling);
            let mut p = Player::new(w.seed());
            p.feet = [14.5, 118., 0.5];
            p.yaw = std::f32::consts::FRAC_PI_2;
            let mut on_lower = false;
            for _ in 0..100 {
                p.step(&mut w, Vec2::Y, false, 1. / 60.);
                on_lower |= (p.feet[1] - 118.5).abs() < 0.06;
            }
            assert!(on_lower);
            let (x, y) = if ceiling == Air {
                (18., 119.)
            } else {
                (16., 118.5)
            };
            assert!((x - 0.4..x - 0.27).contains(&p.feet[0]), "{:?}", p.feet);
            assert!((p.feet[1] - y).abs() < 0.06);
        }
    }

    #[test]
    fn low_ceiling_blocks_step_up_and_flowing_water_supports_swimming() {
        let mut w = World::new(11);
        for x in -1..=4 {
            for z in -1..=1 {
                for y in 115..125 {
                    w.set(
                        x,
                        y,
                        z,
                        if y == 115 || y == 118 {
                            Block::Stone
                        } else {
                            Block::Air
                        },
                    );
                }
            }
        }
        w.set(1, 116, 0, Block::Slab);
        let mut p = Player::new(w.seed());
        p.feet = [0.5, 116., 0.5];
        p.yaw = std::f32::consts::FRAC_PI_2;
        for _ in 0..50 {
            p.step(&mut w, Vec2::Y, false, 1. / 60.);
        }
        assert!(p.feet[0] < 0.72 && (p.feet[1] - 116.).abs() < 0.01);
        for y in 116..121 {
            w.set(0, y, 0, Block::FlowingWater);
        }
        p.feet = [0.5, 116., 0.5];
        for _ in 0..40 {
            p.step(&mut w, Vec2::ZERO, true, 1. / 60.);
        }
        assert!(p.feet[1] > 117.8);
    }
    #[test]
    fn swimmers_exit_at_a_bank_only_with_clearance() {
        for (top, ceiling, exits) in [(119, false, true), (120, false, false), (119, true, false)] {
            let mut world = World::new(42);
            for x in -1..=4 {
                for y in 115..125 {
                    let block = if y == 115 || (x >= 1 && y <= top) || (ceiling && y == 121) {
                        Block::Stone
                    } else if x < 1 && y <= 118 {
                        Block::Water
                    } else {
                        Block::Air
                    };
                    world.set(x, y, 0, block);
                }
            }
            let mut p = Player::new(42);
            p.feet = [0.65, 117., 0.5];
            p.yaw = std::f32::consts::FRAC_PI_2;
            for _ in 0..80 {
                p.step(&mut world, Vec2::Y, true, 1. / 60.);
            }
            assert_eq!(p.feet[0] > 1., exits, "{:?}", p.feet);
        }
    }
    #[test]
    fn dust_picking_tracks_the_support_height_and_leaves_the_floor_accessible() {
        use Block::*;
        let mut w = World::with_generator(42, crate::Generator::Void);
        let cell = IVec3::new(4, 101, 0);
        for (base, floor) in [(Stone, 101.), (SoulSand, 100.875), (Mud, 100.875)] {
            w.set(4, 100, 0, base);
            for wire in [RedstoneDot, LitRedstoneDot, RedstoneWire, LitWire] {
                w.set(4, 101, 0, wire);
                let mut p = Player::from_pose([4.5, 100., 3.5], 0., 0., 0);
                p.pitch = ((floor + 2. / 256. - p.eye().y) / 3.).atan();
                let (hit, local) = p.target_local(&mut w).unwrap();
                assert_eq!(hit.cell, cell);
                assert_eq!(hit.previous, cell + IVec3::Y);
                let top = floor + 1. / 16.;
                assert!((local[1] + 101. - top).abs() < 0.0001);
                let d = surface_distance(
                    &mut w,
                    cell.to_array(),
                    p.eye().to_array(),
                    p.forward().to_array(),
                )
                .unwrap();
                assert!((p.eye().y + d * p.forward().y - top).abs() < 0.0001);
                if wire.is_wire_dot() {
                    p.relocate([4.1, 100., 3.5]);
                    assert_eq!(p.target(&mut w).unwrap().cell, cell - IVec3::Y);
                }
            }
        }
    }

    #[test]
    fn recessed_dust_is_pickable_from_the_side_without_hiding_its_support() {
        let mut w = World::with_generator(42, crate::Generator::Void);
        let cell = IVec3::new(4, 101, 0);
        w.set(4, 101, 0, Block::RedstoneDot);
        w.set(4, 101, -1, Block::Stone);
        for base in [Block::SoulSand, Block::Mud] {
            w.set(4, 100, 0, base);
            let mut p = Player::from_pose([4.5, 99.29, 3.5], 0., 0., 0);
            let hit = p.target(&mut w).unwrap();
            assert_eq!(hit.cell, cell);
            assert_eq!(hit.previous, cell + IVec3::Z);
            assert_eq!(p.sight(&mut w, -Vec3::Z, 5.), Some((cell, 2.6875)));
            p.relocate([4.5, 99.2, 3.5]);
            assert_eq!(p.target(&mut w).unwrap().cell, cell - IVec3::Y);
            p.relocate([4.5, 99.41, 3.5]);
            assert_eq!(p.target(&mut w).unwrap().cell, cell - IVec3::Z);
        }
    }

    #[test]
    fn clinging_fire_only_intercepts_rays_along_its_fuel_faces() {
        use crate::shape::Bounds;
        let mut world = World::with_generator(42, crate::Generator::Void);
        let fire = IVec3::new(15, 101, 2);
        let center = [15.5, 100., 4.5];
        let mut p = Player::from_pose(center, 0., 0., 0);
        world.set(15, 101, 1, Block::Stone);
        for (fuel, min, near) in [
            (fire + IVec3::X, [15, 0, 0], [15.98, 100., 4.5]),
            (fire + IVec3::Y, [0, 15, 0], [15.5, 100.36, 4.5]),
        ] {
            world.set(fuel.x, fuel.y, fuel.z, Block::Planks);
            for age in [0, 8, 15] {
                let flame = Block::fire(age).unwrap();
                world.set(15, 101, 2, flame);
                assert!(
                    block_shape(&mut world, fire, flame, true)
                        .parts()
                        .is_empty()
                );
                assert_eq!(
                    selection_bounds(&mut world, fire.to_array()),
                    Some(Bounds { min, max: [16; 3] })
                );
                p.relocate(center);
                assert_eq!(p.target(&mut world).unwrap().cell, fire - IVec3::Z);
                p.relocate(near);
                assert_eq!(p.target(&mut world).unwrap().cell, fire);
            }
            p.relocate(center);
            world.set(15, 100, 2, Block::Stone);
            assert_eq!(p.target(&mut world).unwrap().cell, fire);
            world.set(15, 100, 2, Block::Air);
            world.set(15, 101, 2, Block::SoulFire);
            assert_eq!(p.target(&mut world).unwrap().cell, fire);
            world.set(fuel.x, fuel.y, fuel.z, Block::Air);
        }
    }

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

#[test]
fn lower_slab_top_wins_over_entry_through_empty_side() {
    let mut w = World::new(42);
    let mut p = Player::new(42);
    p.relocate([0.5, 116.98, 0.5]);
    p.pitch = -0.15;
    p.yaw = 0.;
    w.set(0, 118, -1, Block::Slab);
    let hit = p.target(&mut w).unwrap();
    assert_eq!(hit.cell, IVec3::new(0, 118, -1));
    assert_eq!(hit.previous, IVec3::new(0, 119, -1));
}

impl World {
    /// Apply a short wind impulse to an observer through the normal body
    /// sweep. Compose with earlier piston displacements from the same step.
    pub fn wind_push(&mut self, start: [f32; 3], impulse: [f32; 3]) {
        self.wind_push_body(PlayerBody::at(start, false), impulse);
    }

    pub fn wind_push_body(&mut self, start: PlayerBody, impulse: [f32; 3]) {
        if !impulse.iter().all(|v| v.abs() <= 4.) {
            return;
        }
        let mut probe = Player::new(self.seed());
        probe.relocate(self.pushed_feet(start));
        probe.wings = wings::Wings::folded(start.height == PRONE_HEIGHT);
        let from = probe.feet.into();
        probe.move_by(self, from, impulse.into(), false, None);
        self.record_push(start, probe.feet);
    }
}

/// The sticky walking surface reaches through a lower slab or thinner cover.
pub fn honey_factor(world: &mut World, [x, y, z]: [f32; 3]) -> f32 {
    if world.get(
        x.floor() as i32,
        (y - 0.5001).floor() as i32,
        z.floor() as i32,
    ) == Block::HoneyBlock
    {
        0.4
    } else {
        1.
    }
}

/// Thin covers leave the elastic base active, unlike slabs and cakes.
pub fn slime_surface(world: &mut World, feet: [f32; 3], floor: Option<Block>) -> bool {
    if floor == Some(Block::SlimeBlock) {
        return true;
    }
    if !floor.is_some_and(|b| {
        matches!(
            b.launch_id(),
            27 | 28 | 66 | 70 | 72 | 93 | 94 | 96 | 171 | 211 | 229 | 4275
        )
    }) {
        return false;
    }
    world.get(
        feet[0].floor() as i32,
        (feet[1] - 0.001).floor() as i32 - 1,
        feet[2].floor() as i32,
    ) == Block::SlimeBlock
}
