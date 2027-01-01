//! Grip-relative models shared by the first-person camera, articulated
//! explorers and the inventory preview. Dimensions are in source texels.
mod carved;
pub(crate) mod crumbs;
mod model;
mod spear;
use rustcraft_survival::life::Offhand;

#[cfg(test)]
mod stonecutter;
#[cfg(feature = "item-studio")]
pub(crate) use model::append as inspect_model;

use crate::terrain::Vertex;
use glam::{Quat, Vec2, Vec3};
use rustcraft_survival::Stack;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Arm,
    Tool,
    Bow,
    Crossbow,
    Trident,
    Spear,
    Shield,
    Block,
    Torch,
    Panel,
    Item,
}

fn is_axe(stack: Stack) -> bool {
    matches!(stack.id, 258 | 271 | 275 | 279 | 286 | 666 | 764)
}

// The upright axe sprite carries its blade on -X. Both grips swing +X
// toward the target, so turn the axe around its shaft in the hand.
fn grip_rotation(stack: Option<Stack>, rotation: Quat) -> Quat {
    if stack.is_some_and(is_axe) {
        rotation * Quat::from_rotation_y(PI)
    } else {
        rotation
    }
}

fn grip(stack: Option<Stack>) -> Grip {
    match stack {
        None => Grip::Arm,
        Some(s) if s.id == 261 => Grip::Bow,
        Some(s) if s.id == 532 => Grip::Crossbow,
        Some(s) if s.id == 531 => Grip::Trident,
        Some(s) if (533..=539).contains(&s.id) => Grip::Spear,
        Some(s) if s.id == rustcraft_survival::life::combat::SHIELD => Grip::Shield,
        Some(s) if crate::item_art::sprite_block(s.id) => Grip::Item,
        Some(s) if matches!(s.id, 256..=258 | 262 | 267..=280 | 283..=286 | 290..=294 | 346 | 643 | 663..=667 | 707 | 722 | 761..=764 | 678 | 352 | 369 | 581 | 582 | 591 | 679) => {
            Grip::Tool
        }
        Some(s) => match crate::item_art::model_block(s) {
            Some(b) if matches!(b.launch_id(), 50 | 75 | 76 | 221 | 223 | 4176 | 4177) => {
                Grip::Torch
            }
            Some(b)
                if crate::avatars::portable_cutout(b)
                    || matches!(b.launch_id(), 65 | 101 | 102 | 160 | 226) =>
            {
                Grip::Panel
            }
            Some(_) => Grip::Block,
            None => Grip::Item,
        },
    }
}

/// Lower the old grip before switching models. Taking a unit from a stack
/// and ordinary tool wear must not repeatedly interrupt the swing.
#[derive(Default)]
pub struct Equip {
    main: GripHeight,
    off: GripHeight,
    last: Option<Instant>,
    look: Option<Vec2>,
}

#[derive(Default)]
struct GripHeight {
    visible: Option<Stack>,
    lift: f32,
}

impl GripHeight {
    /// The two wrists move independently at 0.4 per simulation tick. Keep
    /// the old model until the wrist reaches the bottom of its travel.
    fn advance(&mut self, next: Option<Stack>, dt: f32) -> bool {
        let key = |s: Stack| {
            let wears = rustcraft_survival::item(s.id).is_some_and(|d| d.wear > 0);
            (s.id, if wears { 0 } else { s.meta })
        };
        let same = self.visible.map(key) == next.map(key);
        if dt > 0.4 {
            self.lift = 1.;
        } else {
            let step = dt * 8.;
            self.lift = if same {
                (self.lift + step).min(1.)
            } else {
                (self.lift - step).max(0.)
            };
            if !same && self.lift >= 0.1 {
                return false;
            }
        }
        // Refresh the charge, count and durability even without a model change.
        self.visible = next;
        true
    }
}

impl Equip {
    // The wrist follows turns a little later than the view. Never smooth
    // the camera or the ray used to select blocks. Forget the old direction
    // on a pause, world change or when view bobbing is turned off.
    fn follow(&mut self, look: Option<Vec2>, dt: f32) -> Vec2 {
        let previous = self.look;
        self.look = look;
        let (Some(last), Some(current)) = (previous, look) else {
            return Vec2::ZERO;
        };
        if dt > 0.4 {
            return Vec2::ZERO;
        }
        let mut delta = last - current;
        delta.x = (delta.x + PI).rem_euclid(TAU) - PI;
        let lag = delta.clamp_length_max(0.22) * (-14. * dt).exp();
        self.look = Some(current + lag);
        lag * Vec2::new(10., 13.)
    }

    #[cfg(any(test, feature = "item-studio"))]
    pub fn view(
        &mut self,
        stack: Option<Stack>,
        pose: Option<u8>,
        swing: f32,
        sway: Vec2,
        aspect: f32,
        look: Option<Vec2>,
    ) -> Hand {
        self.view_hands((stack, pose), None, swing, sway, aspect, look)
    }

    pub fn view_hands(
        &mut self,
        (stack, pose): (Option<Stack>, Option<u8>),
        off: Option<Offhand>,
        swing: f32,
        sway: Vec2,
        aspect: f32,
        look: Option<Vec2>,
    ) -> Hand {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(1., |t| now.duration_since(t).as_secs_f32());
        let equipped = self.main.advance(stack, dt);
        let off_equipped = self.off.advance(off.map(|s| s.stack), dt);
        let left = self.off.visible.map(|stack| Offhand {
            stack,
            pose: off.filter(|_| off_equipped).and_then(|s| s.pose),
            active: off_equipped && off.is_some_and(|s| s.active),
        });
        Hand {
            left,
            left_lower: 1. - self.off.lift,
            stack: self.main.visible,
            equipped,
            meal: None,
            burst: None,
            pose: pose.filter(|_| equipped),
            swing,
            sway: sway + self.follow(look, dt),
            aspect,
            lower: 1. - self.main.lift,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Hand {
    left: Option<Offhand>,
    left_lower: f32,
    stack: Option<Stack>,
    equipped: bool,
    meal: Option<f32>,
    burst: Option<crumbs::Burst>,
    pose: Option<u8>,
    swing: f32,
    sway: Vec2,
    aspect: f32,
    lower: f32,
}

fn arc(swing: f32) -> f32 {
    (PI * swing.clamp(0., 1.).sqrt()).sin().max(0.)
}

/// The mesh origin is the wrist. Keep the grip in camera space so the shaft
/// foreshortens as the hand reaches out, including on very wide monitors.
#[derive(Clone, Copy)]
struct Pose {
    wrist: Vec3,
    rotation: Quat,
    size: f32,
}

impl Pose {
    fn new(at: [f32; 3], [roll, yaw, pitch]: [f32; 3], size: f32) -> Self {
        Self {
            wrist: Vec3::from(at),
            rotation: Quat::from_rotation_z(roll)
                * Quat::from_rotation_y(yaw)
                * Quat::from_rotation_x(pitch),
            size,
        }
    }

    fn rest(grip: Grip, pose: Option<u8>) -> Self {
        match (grip, pose) {
            // The near edge of the sleeve runs off the bottom. The palm is
            // farther away than the elbow, even when the hand is at rest.
            (Grip::Arm, _) => Self::new([14.85, -8.05, -24.], [0.92, -0.91, -1.16], 1.30),
            (Grip::Tool, Some(0)) => Self::new([11., -11., -24.], [1.14, -0.32, 0.15], 1.12),
            (Grip::Tool, _) => Self::new([19.2, -15.65, -24.], [-0.53, 0.12, -0.14], 1.23),
            (Grip::Block, _) => Self::new([17.1, -15.75, -24.], [0.01, -0.76, -0.03], 0.79),
            (Grip::Torch, _) => Self::new([21., -13.5, -24.], [0.37, -0.38, 0.04], 1.07),
            (Grip::Panel, _) => Self::new([21.8, -14.6, -24.], [0.31, 0.02, -0.11], 1.32),
            (Grip::Item, _) => Self::new([21.9, -11.4, -24.], [0.24, 0.18, -0.06], 1.22),
            (Grip::Shield, pose) => {
                let lift = rustcraft_survival::life::combat::guard_lift(pose);
                Self::new(
                    // Leave the center lane clear while tracking a strafing archer.
                    [17. - 5.8 * lift, -13. + 4.25 * lift, -25.],
                    [-0.18 + 0.21 * lift, -0.83 + 0.54 * lift, -0.06],
                    1.16 - 0.08 * lift,
                )
            }
            (Grip::Bow, None) => Self::new([17., -13., -24.], [0.22, -0.38, 0.], 1.18),
            (Grip::Crossbow, None) => Self::new([15., -11.5, -24.], [-0.26, 0.22, 0.12], 0.94),
            (Grip::Crossbow, Some(ticks)) => {
                let draw = windup(Some(ticks));
                Self::new(
                    [9. - 9. * draw, -10. + 3. * draw, -24.],
                    [-0.22 * (1. - draw), 0.12 * (1. - draw), 0.10],
                    0.94,
                )
            }
            (Grip::Spear, pose) => spear::rest(pose),
            (Grip::Trident, pose) => {
                // Lift the fork into an overhand throw. Its long axis runs
                // through the wrist along -Z, just as it does in flight.
                let draw = windup(pose);
                Self::new(
                    [17. - 3. * draw, -13. + 8. * draw, -24.],
                    [-0.08 - 0.24 * draw, 0.19 + 0.08 * draw, 1.07 - 0.97 * draw],
                    0.75,
                )
            }
            (Grip::Bow, Some(ticks)) => {
                let draw = f32::from(ticks.saturating_sub(1).min(20)) / 20.;
                Self::new(
                    [4., -4. + draw * 2., -24. - draw * 3.],
                    [0.07, -1.08, 0.],
                    1.,
                )
            }
        }
    }

    fn eat(&mut self, progress: f32) -> f32 {
        let (weight, bite) = bite_motion(progress);
        // Tilt the painted face toward the camera during the lift.
        let mouth = Self::new(
            [4.5, -9.12 + 0.58 * bite, -20.7 + 0.55 * bite],
            [0.42 - 0.10 * bite, -0.08, 0.24],
            self.size,
        );
        self.wrist = self.wrist.lerp(mouth.wrist, weight);
        self.rotation = self.rotation.slerp(mouth.rotation, weight);
        weight
    }

    // A shallow sweep across the face. The bristles reach the target
    // mid-stroke, then lift clear on the way back to the resting grip.
    fn brush(&mut self, progress: f32) -> f32 {
        let t = progress.clamp(0., 1.);
        let reach = (PI * t).sin().max(0.);
        let sweep = (TAU * t).sin();
        let contact = Self::new(
            [9. + 3. * sweep, -13., -30.],
            [0.55 - 0.28 * sweep, 0.34, -0.43],
            self.size,
        );
        self.wrist = self.wrist.lerp(contact.wrist, reach);
        self.rotation = self.rotation.slerp(contact.rotation, reach);
        reach
    }

    fn swing(&mut self, grip: Grip, progress: f32) -> f32 {
        let t = progress.clamp(0., 1.);
        if t == 0. || t == 1. {
            return 0.;
        }
        // Lift first, turn the narrow edge toward the viewer at contact,
        // then dip below the resting line on the way back. Keep one physical
        // model size throughout. Only perspective changes the apparent size.
        let phase = t + 0.85 * t * (1. - t);
        let reach = (PI * phase).sin();
        let lift = (TAU * phase).sin();
        let (center, turn, height) = match grip {
            Grip::Arm => ([4.7, -3.1, -32.], [1.48, -0.95, -1.14], 3.4),
            Grip::Tool => ([7., -12.6, -36.], [0.58, 1.40, 0.08], 4.25),
            Grip::Trident | Grip::Spear => ([5., -3., -39.], [-0.25, 0.24, 0.1], 2.8),
            Grip::Block => ([7.2, -13.2, -37.], [0.22, 0.18, -0.66], 4.2),
            Grip::Item | Grip::Panel | Grip::Torch | Grip::Shield => {
                ([7.6, -10.1, -38.], [0.78, 1.16, -0.91], 4.1)
            }
            Grip::Bow | Grip::Crossbow => ([7., -9.4, -34.], [0.74, -0.16, -0.7], 3.5),
        };
        let contact = Self::new(center, turn, self.size);
        self.wrist = self.wrist.lerp(contact.wrist, reach);
        self.rotation = self.rotation.slerp(contact.rotation, reach);
        self.wrist.y += height * lift;
        reach
    }
}

impl Hand {
    pub(crate) fn finished(
        mut self,
        serving: Option<crumbs::Serving>,
        elapsed: impl FnOnce(u64, u64) -> f32,
    ) -> Self {
        self.burst = serving.map(|s| s.burst(elapsed));
        self
    }

    pub fn eating(mut self, item: u16, progress: f32) -> Self {
        // The previous bottle can still be lowering when a new drink starts.
        if self.left.is_some_and(|s| s.active && s.stack.id == item)
            || self.equipped
                && self
                    .stack
                    .is_some_and(|s| s.id == item && rustcraft_survival::life::consumable_stack(s))
        {
            self.meal = Some(progress);
        }
        self
    }

    fn transform(self) -> Pose {
        let grip = grip(self.stack);
        let ready = self.stack.and_then(Stack::loaded_arrow).is_some();
        let mut pose = Pose::rest(grip, if ready { Some(21) } else { self.pose });
        let tack = self
            .stack
            .is_some_and(|s| matches!(s.id,417..=419|512..=514) || (s.id == 383 && s.meta == 100));
        // Grip the base of the produce, leaving the cluster and the split
        // baked skin readable above the lower edge on narrow screens.
        let produce = self.stack.is_some_and(|s| {
            matches!(s.id, 86 | 103 | 373 | 658 | 4256)
                || rustcraft_survival::life::consumable(s.id)
        });
        if let Some(stack) = self.stack.filter(|_| produce) {
            if matches!(stack.id, 86 | 103 | 4256) {
                pose = Pose::new([15.4, -6.25, -24.], [0.01, -0.48, -0.03], 0.665);
            } else {
                pose.wrist.x = 17.65;
                (pose.wrist.y, pose.size) = match stack.id {
                    658 => (-6.5, 0.96),
                    659..=661 => (-8.8, 0.84),
                    _ => (-9.65, 0.84),
                };
            }
        }
        if tack {
            // Keep the egg's blaze and the full width of the breastplate visible.
            // Anchor the lower edge in the palm, even on portrait screens.
            pose.wrist.x = 17.;
            pose.wrist.y = -8.45;
            pose.size = 0.95;
        }
        if self.stack.is_some_and(|s| matches!(s.id, 26 | 4173)) {
            // The paired exhibit fits two mattresses across a single grip.
            // Raise the thinner silhouette enough to show the quilt.
            pose.wrist.y += 2.5 * pose.size;
        }
        let candle = self.stack.is_some_and(|s| matches!(s.id, 4200..=4216));
        if candle {
            // The single stick is only two texels wide and seven tall.
            // Grip the base so the colored wax clears the edge with the wick.
            pose.wrist.x = 16.5;
            pose.wrist.y = -11.7;
            pose.size = 1.18;
        }
        // Turn the south face toward the player and rest the lower lip,
        // glass or shell on the palm. The loose conduit is already enlarged.
        let raised_fixture = match self.stack.map(|s| s.id) {
            Some(4354..=4366) => Some((16., -7.5, 0.68)),
            Some(4380) => Some((15.5, -6.5, 0.64)),
            Some(4381) => Some((16., -8.75, 0.79)),
            _ => None,
        };
        if let Some((x, y, size)) = raised_fixture {
            pose = Pose::new([x, y, -24.], [0.01, -0.94, -0.03], size);
        }
        if self.stack.is_some_and(|s| matches!(s.id, 4389..=4391)) {
            // Keep the narrow socket of the light in the hand. A steeper
            // roll lands on the transparent corner of the badge instead.
            pose = Pose::new([16.1, -8.75, -24.], [0.045, 0., 0.], 0.88);
        }
        if self.stack.is_some_and(|s| matches!(s.id, 4377 | 4378)) {
            // Hold the machine by its base so the outlet clears the wrist.
            pose.wrist.y += 6. * pose.size;
        }
        if self
            .stack
            .is_some_and(|s| rustcraft_voxel::Block::is_logic_item(s.id))
        {
            // Keep both the terminal and its direction visible above the grip.
            pose = Pose::new([15., -8.7, -24.], [0.01, -1.04, -0.03], 0.74);
        }
        if self.stack.is_some_and(|s| matches!(s.id, 4327 | 4328)) {
            // Tip the shelves toward the player and show the painted
            // shoulder below the overhanging lip.
            pose.wrist.y += 5.5 * pose.size;
            pose.rotation *= Quat::from_rotation_y(0.24);
        }
        let trophy = self.stack.is_some_and(|s| matches!(s.id, 4320..=4326));
        if trophy {
            // Lift the face above the wrist. The horns and ears reach
            // well beyond the common eight-unit selection box.
            pose = Pose::new([14.2, -10.1, -24.], [0.01, -0.35, -0.08], 0.83);
        }
        if self.stack.is_some_and(|s| matches!(s.id, 4309..=4316)) {
            // Lift the head and the moving arms clear of the screen edge.
            // A shallower yaw exposes both eyes and the projecting nose.
            pose.wrist.y += 5. * pose.size;
            pose.rotation *= Quat::from_rotation_y(0.35);
        }
        let ominous = self.stack.is_some_and(Stack::is_ominous_banner);
        if self.stack.is_some_and(|s| matches!(s.id, 4257..=4272)) {
            // Hold by the post with the dyed face open to the viewer.
            // Lift the outpost design so its low-set eyes clear the crop.
            pose.wrist.y += if ominous { 8. } else { 4.5 } * pose.size;
            pose.rotation *= Quat::from_rotation_y(0.27);
        }
        // Keep the short adjustment lamp, full cell grid and observer
        // eyes above the lower edge while leaving the base in the grip.
        if let Some(stack) = self.stack {
            pose.wrist.y += pose.size
                * match stack.id {
                    4284 | 4286 => 4.5,
                    4285 => 2.,
                    4288..=4293 => 3.5,
                    4302 | 4304 => 4.,
                    _ => 0.,
                };
        }
        if self.stack.is_some_and(|s| s.id == 149) {
            // Keep the wood frame and the moving teeth visible together.
            pose.wrist.y += 4.5 * pose.size;
            pose.rotation *= Quat::from_rotation_y(0.2);
        }
        if self.stack.is_some_and(|s| s.id == 4379) {
            // Show the open bays below the mat while the cane feet meet the grip.
            pose.wrist.x -= pose.size;
            pose.wrist.y += 5. * pose.size;
        }
        if self.stack.is_some_and(is_axe) {
            // Leave room for the outward bevel at rest. The swing still
            // converges on the usual point of contact.
            pose.wrist.x = 13.5;
            pose.wrist.y = -14.75;
        }
        if self
            .stack
            .and_then(crate::item_art::model_block)
            .is_some_and(|block| block.stair().is_some())
        {
            // Show the near tread above the bottom edge and turn its
            // left corner into view, even on wide screens.
            pose.wrist.y += 5. * pose.size;
            pose.rotation *= Quat::from_rotation_y(-0.17);
        }
        let reach = if let Some(t) = self.meal {
            pose.eat(t)
        } else if self.stack.is_some_and(|s| s.id == 679) {
            pose.brush(self.swing)
        } else {
            pose.swing(grip, self.swing)
        };
        // Keep the outside edge anchored to the viewport at rest. During a
        // strike the target stays at the center at every aspect ratio.
        let wide = self.aspect.max(0.1) / (16. / 9.);
        let compact = wide.min(1.);
        let depth = -pose.wrist.z;
        let anchor = if grip == Grip::Bow && self.pose.is_some() {
            0.
        } else {
            1. - reach
        };
        // The shells and folded arms sit low in their placement boxes.
        // Lift the smaller forms to the palm while preserving the strike.
        if let Some(stack) = self.stack {
            match stack.id {
                // The new inset tips leave only ten pixels of dust across
                // the palm. Keep the nearest arm in contact in portrait.
                55 => pose.wrist.y -= 1.25 * anchor,
                4373 | 4374 => {
                    let lift = if stack.id == 4373 { 5.1 } else { 4.2 };
                    pose.wrist += Vec3::new(-2.4, lift, 0.) * anchor;
                    pose.rotation *= Quat::from_rotation_y(0.32);
                }
                4376 => {
                    pose.wrist += Vec3::new(-2.4, 4., 0.) * anchor;
                    pose.size += 0.40 * anchor;
                }
                _ => {}
            }
        }
        // Raise the two short rails into view below the flame at rest.
        if self.stack.is_some_and(|s| matches!(s.id, 4246 | 4247)) {
            pose.wrist += Vec3::new(-2.4, 4.6, 0.) * anchor;
        }
        // Roll about the wrist as the arm swings instead of sliding the
        // whole silhouette sideways. Ease out as the tip meets the target.
        pose.rotation = Quat::from_rotation_z(self.sway.x * 0.035 * anchor) * pose.rotation;
        pose.wrist.x += self.sway.x * 0.62 * anchor;
        pose.wrist.y += self.sway.y * 0.49 * anchor;
        pose.wrist.x = pose.wrist.x * compact + depth * (wide - 1.).max(0.) / 1.8 * anchor;
        // Keep the trophy centered horizontally, but leave more room
        // for the face in portrait. The ears set the widest silhouette.
        let compact = if trophy {
            compact * (1. + 0.3 * (1. - compact))
        } else {
            compact
        };
        // Short fixtures can float clear of the hand on compact screens.
        // Shrink them toward the bottom of the hand projection (1.6*y/depth).
        // Taller models already run offscreen and need their full height.
        let fixture = self.stack.is_some_and(|s| {
            matches!(
                s.id,
                50 | 72 | 75 | 76 | 96 | 111 | 178 | 179 | 206..=208 | 221 | 223 | 229 | 4174..=4177 | 4179..=4186 | 4275 | 4284 | 4285 | 4373 | 4374 | 4376 | 4389..=4391
            ) || rustcraft_voxel::Block::is_logic_item(s.id) || crate::item_art::model_block(s)
                .is_some_and(crate::machine_art::special)
        });
        // A stowed crossbow and the short, raised models have little
        // handle below the wrist. Keep that base at the bottom of the
        // smaller frame. Vines and flowers keep their full stem height.
        let short = (grip == Grip::Crossbow && !ready && self.pose.is_none())
            || self.stack.is_some_and(|s| matches!(s.id, 844 | 4304));
        let edge = if fixture || raised_fixture.is_some() || candle || tack || produce || ominous || short {
            1. / 1.6
        } else if trophy {
            0.59
        } else if self.stack.is_some_and(|s| {
            matches!(s.id, 39 | 40 | 119 | 171 | 188 | 189 | 4173 | 4257..=4272 | 4302 | 4309..=4317)
                // Short blossoms and sprouts have clear margins under
                // the petals. Lower the palm as the viewport narrows.
                || matches!((s.id, s.meta), (158, 0 | 1 | 4) | (250, 1))
        }) {
            // Leave more of the cap, cloth and figure above the hand.
            0.55
        } else {
            0.5
        };
        // A bite slides inward but keeps contact with the lower edge. If
        // its Y anchor also slides to zero, the food floats in portrait.
        let bottom = if self.meal.is_some() { 1. } else { anchor };
        pose.wrist.y = pose.wrist.y * compact - depth * edge * (1. - compact) * bottom;
        pose.size *= compact;
        pose.wrist.y -= self.lower * depth;
        pose.rotation = grip_rotation(self.stack, pose.rotation);
        pose
    }

    /// Drawing a ranged weapon takes both hands. A loaded crossbow in
    /// the main hand stays aimed until the offhand begins another action.
    fn hands_to_render(&self) -> [bool; 2] {
        let ranged = |stack: Stack| matches!(stack.id, 261 | 532);
        let loaded = |stack: Stack| stack.loaded_arrow().is_some();
        let using_left = self
            .left
            .is_some_and(|s| s.pose.is_some() || s.active && self.meal.is_some());
        if self.pose.is_some() && self.stack.is_some_and(ranged) {
            return [true, false];
        }
        if self
            .left
            .is_some_and(|s| s.pose.is_some() && ranged(s.stack))
        {
            return [false, true];
        }
        if using_left {
            return [true, true];
        }
        if self.pose.is_some() || self.meal.is_some() {
            return [true, !self.left.is_some_and(|s| loaded(s.stack))];
        }
        [true, !self.stack.is_some_and(loaded)]
    }

    pub fn vertices(mut self, out: &mut Vec<Vertex>) {
        let [show_main, show_off] = self.hands_to_render();
        if let Some(left) = self.left.filter(|_| show_off) {
            let mut other = Hand {
                stack: Some(left.stack),
                left: None,
                meal: None,
                pose: left.pose,
                swing: 0.,
                lower: self.left_lower,
                sway: Vec2::new(-self.sway.x, self.sway.y),
                ..self
            };
            if left.active {
                other.meal = self.meal.take();
                other.swing = std::mem::take(&mut self.swing);
            }
            other.append(out, true);
        }
        if show_main {
            self.append(out, false);
        }
        if let Some(burst) = self.burst {
            burst.camera(out, self.aspect);
        }
    }

    fn append(self, out: &mut Vec<Vertex>, left: bool) {
        let mut pose = self.transform();
        if left {
            pose.wrist.x *= -1.;
            pose.rotation = mirrored(pose.rotation);
        }
        model::append(
            out,
            self.stack,
            self.pose,
            self.meal.is_some_and(|t| bite_motion(t).0 >= 0.5),
            pose.wrist,
            pose.rotation,
            pose.size,
        );
        if let (Some(stack), Some(t)) = (self.stack, self.meal) {
            // Lift the fragments just in front of the top edge of the food.
            let origin = pose.wrist + Vec3::new(-3.6, 5.6, 3.1) * pose.size;
            crumbs::append(out, stack, t, origin, Quat::IDENTITY, pose.size);
        }
    }
}

// Reflect the grip about the camera while preserving mesh winding.
fn mirrored(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

fn bite_motion(progress: f32) -> (f32, f32) {
    let t = progress.clamp(0., 1.);
    let lift = (t * 5.).min((1. - t) * 6.).clamp(0., 1.);
    (lift * lift * (3. - 2. * lift), (TAU * 4. * t).cos())
}

fn meal_motion(p: &rustcraft_net::Peer) -> (f32, f32) {
    let tick = p.gesture.meal_tick.unwrap_or(0);
    bite_motion(f32::from(tick) / rustcraft_survival::life::MEAL_TICKS as f32)
}

/// During a bite the forearm pivots toward the mouth. Use this same
/// rotation for the sleeve and grip so they stay together through a turn.
pub(super) fn forearm(p: &rustcraft_net::Peer, upper: f32) -> Quat {
    let (lift, bite) = meal_motion(p);
    Quat::from_rotation_y(0.46 * lift) * Quat::from_rotation_x(upper + (1.74 + 0.08 * bite) * lift)
}

fn windup(pose: Option<u8>) -> f32 {
    f32::from(pose.unwrap_or_default().min(21)) / 21.
}

pub fn arm_angles(p: &rustcraft_net::Peer, stride: f32) -> (f32, f32) {
    let left_active = p.offhand.is_some_and(|s| s.active);
    let (right, free) = hand_angles(p, p.held, p.weapon_pose, stride, !left_active);
    let left = p.offhand.map_or(free, |s| {
        hand_angles(p, Some(s.stack), s.pose, -stride, left_active).0
    });
    (right, left)
}

fn hand_angles(
    p: &rustcraft_net::Peer,
    stack: Option<Stack>,
    pose: Option<u8>,
    stride: f32,
    active: bool,
) -> (f32, f32) {
    let swing = if active {
        1. - f32::from(p.swing.min(6)) / 6.
    } else {
        0.
    };
    let resting = if stack.is_some() {
        0.30 + 0.5 * stride
    } else {
        stride
    };
    if active && p.gesture.meal_tick.is_some() {
        let (lift, bite) = meal_motion(p);
        let angle = 0.57 + p.pitch.clamp(-0.8, 0.8) * 0.12 + 0.043 * bite;
        return (resting + (angle - resting) * lift, -stride);
    }
    let right = resting + arc(swing) * (1.6 + p.pitch * 0.7) - 0.36 * (swing * PI).sin();
    if grip(stack) == Grip::Spear {
        return (spear::arm(pose, right, p.pitch), -stride);
    }
    if grip(stack) == Grip::Trident {
        let draw = windup(pose);
        return (right + (2.42 + 0.28 * p.pitch - right) * draw, -stride);
    }
    if stack.and_then(Stack::loaded_arrow).is_some() {
        return (FRAC_PI_2 + p.pitch, 1.34 + p.pitch);
    }
    match pose {
        Some(0 | 22..) => {
            let lift = rustcraft_survival::life::combat::guard_lift(pose);
            (
                right + (1.2 + p.pitch * 0.45 - right) * lift,
                -stride * (1. - 0.6 * lift),
            )
        }
        Some(_) => (FRAC_PI_2 + p.pitch, 1.34 + p.pitch),
        None => (right, -stride),
    }
}

/// The wrist and the object use the same shoulder rotation, including when
/// the player is crouching. The model origin lies on the handle.
pub fn attach(out: &mut Vec<Vertex>, p: &rustcraft_net::Peer, body: Quat, arm: f32, crouch: f32) {
    attach_hand(out, p, body, arm, crouch, None);
}

pub(crate) fn attach_left(
    out: &mut Vec<Vertex>,
    p: &rustcraft_net::Peer,
    body: Quat,
    arm: f32,
    crouch: f32,
) {
    if let Some(left) = p.offhand {
        attach_hand(out, p, body, arm, crouch, Some(left));
    }
}

fn attach_hand(
    out: &mut Vec<Vertex>,
    p: &rustcraft_net::Peer,
    body: Quat,
    arm: f32,
    crouch: f32,
    left: Option<Offhand>,
) {
    let (stack, pose) = match left {
        Some(s) => (s.stack, s.pose),
        None => {
            let Some(stack) = p.held else { return };
            (stack, p.weapon_pose)
        }
    };
    let active = left.is_some() == p.offhand.is_some_and(|s| s.active);
    let meal = p.gesture.meal_tick.filter(|_| active);
    let bend = Quat::from_rotation_x(arm);
    // Distance is from the arm's center to the grip. Lift is along the
    // model's own axis, so a stem or torch handle stays inside the fist.
    let (offset, lift, tilt, yaw, size) = match grip(Some(stack)) {
        Grip::Tool => (0.85, 0., -1.39, 1.42, 0.84),
        Grip::Spear => return spear::attach(out, p, body, arm, crouch, left),
        Grip::Trident => {
            let draw = windup(pose);
            let tilt = (1.38 - arm).min(1.) - 0.85 * arc(1. - f32::from(p.swing.min(6)) / 6.);
            (0.45, 0., tilt + (p.pitch - arm - tilt) * draw, 0., 0.69)
        }
        Grip::Bow => (1.7, 0., -1.44, -1.30, 0.86),
        Grip::Crossbow => (0.3, 0., p.pitch - arm, 0.18, 0.82),
        Grip::Shield => (
            2.7,
            0.,
            -arm,
            -1.19 + rustcraft_survival::life::combat::guard_lift(pose),
            0.96,
        ),
        Grip::Block if matches!(stack.id, 4257..=4272) => (2.0, 4.1, -0.18, -0.42, 0.47),
        // The small shelf projects out of the wrist. Its flat rear face
        // meets the front of the four-texel arm throughout the swing.
        Grip::Block if stack.id == 4304 => (3.6, 0., 0., PI, 0.42),
        Grip::Block if stack.id == 4302 => (3.45, 0., -0.30, 0.60, 0.42),
        // Face the ghast away from the wearer and tip the thin raft
        // toward the viewer so it doesn't vanish edge-on.
        Grip::Block if stack.id == 4373 => (4.3, 0., -0.30, 3.5, 0.40),
        Grip::Block if stack.id == 4374 => (4.3, 0., -1.02, 0.60, 0.36),
        Grip::Block => (4.3, 0., -0.30, 0.60, 0.36),
        Grip::Torch => (2.05, 2.4, -0.64, -0.36, 0.64),
        Grip::Panel => (2.6, 1.85, -0.78, 0.43, 0.43),
        Grip::Item => (2.6, 0.75, -0.91, 0.42, 0.4),
        Grip::Arm => return,
    };
    let mut wrist = Vec3::new(6., 23. - crouch, 0.) + bend * Vec3::new(0., -9.3, -offset);
    let guard = if grip(Some(stack)) == Grip::Shield {
        0.05
    } else if pose == Some(0) {
        0.89
    } else {
        0.06
    };
    let mut orientation = bend
        * Quat::from_rotation_z(guard)
        * Quat::from_rotation_x(tilt)
        * Quat::from_rotation_y(yaw);
    let mut raised = false;
    if meal.is_some() {
        let (weight, bite) = meal_motion(p);
        raised = weight >= 0.5;
        let lower = forearm(p, arm);
        let elbow = Vec3::new(6., 23. - crouch, 0.) - bend * Vec3::Y * 5.;
        let contact = elbow - lower * Vec3::Y * 4.3;
        wrist = contact
            + (-lower * Vec3::Z * offset).lerp(Vec3::new(-2.65, 0.90 - 0.16 * bite, -1.58), weight);
        let face = if matches!(stack.id, 335 | 373 | 620 | 677) {
            Quat::from_rotation_y(0.28)
                * Quat::from_rotation_x(0.37 + 0.22 * bite)
                * Quat::from_rotation_z(0.18)
        } else {
            Quat::from_rotation_y(0.24) * Quat::from_rotation_z(0.25 + 0.10 * bite)
        };
        orientation = orientation.slerp(face, weight);
    }
    let scale = 1.8 / 32.;
    if left.is_some() {
        wrist.x *= -1.;
        orientation = mirrored(orientation);
    }
    let center = Vec3::from(p.feet) + body * wrist * scale;
    let orientation = body * grip_rotation(Some(stack), orientation);
    model::append(
        out,
        Some(stack),
        pose,
        raised,
        center + orientation * Vec3::Y * lift * scale,
        orientation,
        scale * size,
    );
    if let Some(tick) = meal {
        let t = f32::from(tick) / rustcraft_survival::life::MEAL_TICKS as f32;
        let mouth = Vec3::new(0.7, 24.8 - crouch, -8.);
        let origin = Vec3::from(p.feet) + body * mouth * scale;
        crumbs::append(out, stack, t, origin, body, 0.72 * scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_slabs_rest_on_the_same_palm_in_first_and_third_person_and_copper_hatches_match_oak() {
        let positions =
            |vertices: Vec<Vertex>| vertices.into_iter().map(|v| v.pos).collect::<Vec<_>>();
        let attached = |held, crouch| {
            let peer = rustcraft_net::Peer {
                session: 0,
                epoch: 0,
                gesture: Default::default(),
                held,
                feet: [0.; 3],
                armor: [0; 4],
                yaw: 0.,
                pitch: 0.,
                swing: 0,
                offhand: None,
                weapon_pose: None,
                sneak: crouch != 0.,
                name: String::new(),
                skin: None,
            };
            let mut mesh = vec![];
            let arm = arm_angles(&peer, 0.).0;
            attach(&mut mesh, &peer, Quat::IDENTITY, arm, crouch);
            positions(mesh)
        };
        for (id, count) in [
            (137, 8),
            (138, 12),
            (145, 16),
            (147, 16),
            (224, 8),
            (229, 8),
            (244, 1),
        ] {
            for meta in 0..count {
                let stack = Some(Stack {
                    meta,
                    ..Stack::one(id)
                });
                let original = Some(Stack::one(if id == 229 { 96 } else { 44 }));
                for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                    for swing in [0., 0.5, 1.] {
                        assert_eq!(
                            positions(model(stack, swing, aspect)),
                            positions(model(original, swing, aspect)),
                            "{stack:?} {aspect} {swing}"
                        );
                    }
                }
                for crouch in [0., 2.] {
                    assert_eq!(attached(stack, crouch), attached(original, crouch));
                }
            }
        }
    }

    #[test]
    fn chicken_egg_slots_hands_and_pickups_keep_their_shell_color() {
        use crate::item_art::{sprite_item, sprite_origin, sprite_sheet};
        for (meta, tile, shell) in [
            (0, 88, [231, 206, 162, 255]),
            (1, 963, [127, 190, 204, 255]),
            (2, 989, [181, 106, 64, 255]),
        ] {
            let egg = Stack {
                meta,
                ..Stack::one(344)
            };
            let [x, y] = sprite_origin(egg);
            assert_eq!(x / 16 + y, tile);
            assert_eq!(sprite_sheet()[(x + 8, y + 8)].0, shell);
            for &(id, variant) in rustcraft_survival::creative::PALETTE {
                if id != 344 && sprite_item(id) {
                    let other = Stack {
                        id,
                        meta: variant.into(),
                        count: 1,
                    };
                    assert_ne!(sprite_origin(other), [x, y], "{other:?}");
                }
            }
            let color = [shell[0], shell[1], shell[2]].map(|c| f32::from(c) / 255.);
            let hand = model(Some(egg), 0.5, 1.);
            assert!(hand.iter().any(|v| v.color == color));
            let mut dropped = Vec::new();
            crate::avatars::miniature(&mut dropped, [1., 2., 3.], 0.5, egg);
            assert_eq!(dropped.len(), 12);
            assert!(dropped.iter().all(|v| v.tile & 511 == 480
                && (x..x + 16).contains(&(v.color[0] as u32))
                && (y..y + 16).contains(&(v.color[1] as u32))));
        }
    }

    #[test]
    fn banner_grips_and_pickups_keep_two_sided_cloth_and_local_uvs() {
        use crate::terrain::{MINIATURE, tile_index};
        for color in 0..16 {
            let stack = Stack::one(4257 + u16::from(color));
            for swing in [0., 0.5, 1.] {
                let mut dropped = Vec::new();
                crate::avatars::miniature(&mut dropped, [1., 2., 3.], swing, stack);
                let hand = model(Some(stack), swing, 16. / 9.);
                for mesh in [&hand, &dropped] {
                    for lower in [false, true] {
                        let tile = crate::textures::pennants::fabric(color, lower);
                        let mut corners = [0; 4];
                        for vertex in mesh.iter().filter(|v| tile_index(v.tile) == tile) {
                            assert_ne!(vertex.tile & MINIATURE, 0);
                            let [u, v, rgb] = vertex.color;
                            assert!(rgb < 0.);
                            corners[(u + 2. * v) as usize] += 1;
                        }
                        assert_eq!(corners, [4, 2, 2, 4]);
                    }
                }
            }
        }
    }

    #[test]
    fn copper_pickups_and_both_grips_keep_their_original_uv_and_face_identity() {
        use crate::{
            terrain::{MINIATURE, tile_index},
            textures::copper,
        };
        use std::collections::BTreeSet;
        let mut count = 0;
        for &(id, meta) in rustcraft_survival::creative::PALETTE {
            let s = Stack {
                id,
                meta: meta.into(),
                count: 1,
            };
            if !s.copper_item() {
                continue;
            }
            count += 1;
            let block = rustcraft_voxel::Block::from_item(id, s.meta);
            if id == 228 {
                assert!(block.is_some() && crate::item_art::sprite_block(id));
                assert_eq!(grip(Some(s)), Grip::Item);
                let tile = 788 + u32::from(meta % 4);
                assert_eq!(
                    crate::item_art::sprite_origin(s),
                    [tile % 16 * 16, tile / 16 * 16]
                );
            }
            let block = block.filter(|_| id != 228);
            for aspect in [9. / 16., 16. / 9., 21. / 9.] {
                let hand = model(Some(s), 0., aspect);
                let (lo, hi) = projected_extents(&hand, aspect);
                assert!(
                    lo.x > 0.5 && lo.x < 1. && lo.y < 1. && hi.max_element() >= 1.,
                    "{s:?} {aspect}: {lo:?} {hi:?}"
                );
                for swing in [0., 0.5, 1.] {
                    let mut dropped = Vec::new();
                    crate::avatars::miniature(&mut dropped, [1., 2., 3.], swing, s);
                    let hand = model(Some(s), swing, aspect);
                    if let Some(b) = block {
                        let expected: BTreeSet<_> =
                            (0..3).map(|face| copper::selector(b, face)).collect();
                        for mesh in [&hand, &dropped] {
                            let actual = mesh
                                .iter()
                                .map(|v| tile_index(v.tile))
                                .filter(|&tile| copper::index(tile).is_some())
                                .collect::<BTreeSet<_>>();
                            assert_eq!(actual, expected, "{s:?}");
                        }
                        assert!(dropped.iter().all(|v| v.tile & MINIATURE != 0));
                        if matches!(id, 221 | 223 | 224 | 225 | 226 | 229) {
                            // Partial models project object-space coordinates into the unrotated tile.
                            assert!(dropped.iter().all(|v| v.color[2] < 0.
                                && (0.0..=1.).contains(&v.color[0])
                                && (0.0..=1.).contains(&v.color[1])));
                        }
                    } else {
                        let [x, y] = crate::item_art::sprite_origin(s).map(|v| v as f32);
                        assert_eq!(dropped.len(), 12);
                        assert!(dropped.iter().all(|v| tile_index(v.tile) == 480
                            && (x..x + 16.).contains(&v.color[0])
                            && (y..y + 16.).contains(&v.color[1])));
                        assert!(
                            hand.len() > 12 && hand.iter().all(|v| Vec3::from(v.pos).is_finite())
                        );
                    }
                }
            }
        }
        assert_eq!(count, 73 + 16);
    }

    #[test]
    fn sculk_vein_is_an_upright_two_sided_terrain_cutout_when_carried() {
        let stack = Stack::one(4334);
        let tile = crate::textures::sculk::FIRST + 4;
        assert_eq!(grip(Some(stack)), Grip::Panel);
        for swing in [0., 0.5, 1.] {
            let mut drop = Vec::new();
            crate::avatars::miniature(&mut drop, [0.; 3], swing, stack);
            assert!(drop.iter().all(|v| v.pos[1].abs() > 0.2));
            for mesh in [drop, model(Some(stack), swing, 1.)] {
                assert_eq!(
                    mesh.iter()
                        .filter(|v| crate::terrain::tile_index(v.tile) == tile)
                        .count(),
                    12
                );
            }
        }
    }

    #[test]
    fn held_and_dropped_meadow_plants_show_the_whole_inventory_silhouette() {
        for id in 4187..=4199 {
            let stack = Stack::one(id);
            let icon = crate::textures::meadow::icon(id).unwrap();
            for swing in [0., 0.5, 1.] {
                let mut drop = Vec::new();
                crate::avatars::miniature(&mut drop, [1., 2., 3.], swing, stack);
                assert_eq!(drop.len(), 12, "{id}");
                for mesh in [drop, model(Some(stack), swing, 1.)] {
                    let tiles: Vec<_> = mesh
                        .iter()
                        .map(|v| crate::terrain::tile_index(v.tile))
                        .filter(|&tile| crate::textures::meadow::index(tile).is_some())
                        .collect();
                    assert_eq!(tiles, [icon; 12], "{id}");
                }
            }
        }
    }

    #[test]
    fn passage_models_preserve_both_portable_blocks_and_their_face_order() {
        for id in [4383, 4384] {
            let stack = Stack::one(id);
            let b = rustcraft_voxel::Block::from_item(id, 0).unwrap();
            let expected = [0, 1, 2].map(|face| crate::textures::passage::selector(b, face));
            for swing in [0., 0.5, 1.] {
                let mut drop = Vec::new();
                crate::avatars::miniature(&mut drop, [1., 2., 3.], swing, stack);
                for mesh in [drop, model(Some(stack), swing, 1.)] {
                    let tiles = mesh
                        .iter()
                        .map(|v| crate::terrain::tile_index(v.tile))
                        .collect::<Vec<_>>();
                    assert!(expected.iter().all(|t| tiles.contains(t)), "{id}");
                }
            }
        }
    }

    #[test]
    fn incubation_models_keep_their_fresh_stack_faces_in_hand_and_on_the_ground() {
        for id in 4373..=4376 {
            let stack = Stack::one(id);
            let b = rustcraft_voxel::Block::from_item(id, 0).unwrap();
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let (lo, hi) = projected_extents(&model(Some(stack), 0., aspect), aspect);
                assert!(
                    lo.x > 0.55 && lo.y < 0.95 && hi.y > 0.98,
                    "{id} at {aspect}: {lo:?}..{hi:?}"
                );
            }
            let expected = [0, 1, 2].map(|face| crate::textures::incubation::selector(b, face));
            for swing in [0., 0.5, 1.] {
                let mut drop = Vec::new();
                crate::avatars::miniature(&mut drop, [1., 2., 3.], swing, stack);
                for mesh in [drop, model(Some(stack), swing, 1.)] {
                    let tiles = mesh
                        .iter()
                        .map(|v| crate::terrain::tile_index(v.tile))
                        .collect::<Vec<_>>();
                    assert!(expected.iter().all(|t| tiles.contains(t)), "{id}");
                }
            }
        }
    }

    #[test]
    fn ancient_flowers_and_seeds_share_their_slot_art_with_hands_and_drops() {
        use crate::{terrain::tile_index, textures::ancient};
        for id in [684, 685, 686, 687, 688, 4369, 4370] {
            let stack = Stack::one(id);
            let mut drop = Vec::new();
            crate::avatars::miniature(&mut drop, [1., 2., 3.], 0.5, stack);
            let hand = model(Some(stack), 0.5, 1.);
            assert_eq!(drop.len(), 12);
            if let Some(icon) = ancient::icon(id) {
                for mesh in [&drop, &hand] {
                    assert_eq!(
                        mesh.iter().filter(|v| tile_index(v.tile) == icon).count(),
                        12
                    );
                }
            } else {
                let [x, y] = crate::item_art::sprite_origin(stack).map(|v| v as f32);
                assert!(drop.iter().all(|v| tile_index(v.tile) == 480
                    && (x..x + 16.).contains(&v.color[0])
                    && (y..y + 16.).contains(&v.color[1])));
                assert!(hand.len() > 12 && hand.iter().all(|v| Vec3::from(v.pos).is_finite()));
            }
        }
    }

    #[test]
    fn pale_hands_and_drops_keep_plant_portraits_heart_grain_and_resin_sprite() {
        use crate::{terrain::tile_index, textures::pale};
        for id in [4305, 4306, 4307, 653] {
            let stack = Stack::one(id);
            for swing in [0., 0.5, 1.] {
                let mut drop = Vec::new();
                crate::avatars::miniature(&mut drop, [1., 2., 3.], swing, stack);
                let hand = model(Some(stack), swing, 1.);
                if id == 653 {
                    // A drop is a sprite quad. The hand extrudes the painted texels.
                    let [x, y] = crate::item_art::sprite_origin(stack).map(|v| v as f32);
                    assert_eq!(drop.len(), 12);
                    assert!(drop.iter().all(|v| tile_index(v.tile) == 480
                        && (x..x + 16.).contains(&v.color[0])
                        && (y..y + 16.).contains(&v.color[1])));
                    assert!(
                        hand.len() > 12
                            && hand
                                .iter()
                                .all(|v| v.tile == u32::MAX && Vec3::from(v.pos).is_finite())
                    );
                    assert!(hand.iter().any(|v| v.color[0] > 0.9 && v.color[2] < 0.3));
                    continue;
                }
                for mesh in [drop, hand] {
                    let tiles: Vec<_> = mesh
                        .iter()
                        .map(|v| tile_index(v.tile))
                        .filter(|&t| pale::index(t).is_some())
                        .collect();
                    match id {
                        4307 => {
                            assert_eq!(tiles.len(), 36);
                            assert_eq!(tiles.iter().filter(|&&t| t == pale::FIRST + 6).count(), 12);
                        }
                        _ => assert_eq!(tiles, [pale::icon(id).unwrap(); 12]),
                    }
                }
            }
        }
    }

    #[test]
    fn held_and_dropped_masonry_keep_the_high_tile_bits() {
        for (stack, tile) in [
            (Stack::one(136), 512),
            (Stack::one(142), 514),
            (Stack::one(143), 515),
            (Stack::one(144), 516),
            (
                Stack {
                    meta: 6,
                    ..Stack::one(137)
                },
                513,
            ),
        ] {
            for swing in [0., 0.5, 1.] {
                let hand = model(Some(stack), swing, 1.);
                let mut drop = Vec::new();
                crate::avatars::miniature(&mut drop, [1., 2., 3.], swing, stack);
                for mesh in [hand, drop] {
                    assert!(
                        mesh.iter()
                            .any(|v| crate::terrain::tile_index(v.tile) == tile)
                    );
                }
            }
        }
    }

    fn model(stack: Option<Stack>, swing: f32, aspect: f32) -> Vec<Vertex> {
        let mut vertices = Vec::new();
        Equip::default()
            .view(stack, None, swing, Vec2::ZERO, aspect, None)
            .vertices(&mut vertices);
        vertices
    }

    #[test]
    fn axe_cutting_edge_leads_in_both_grips() {
        for id in [271, 275, 258, 286, 279, 666, 764] {
            let held = Some(Stack::one(id));
            // Track two points at equal height on the authored axe. The
            // bright bevel and the short poll are on opposite sides of the shaft.
            let mut raw = Vec::new();
            model::append(&mut raw, held, None, false, Vec3::ZERO, Quat::IDENTITY, 1.);
            let corner = |x: f32, y: f32| {
                let point = Quat::from_rotation_z(PI / 4.) * Vec3::new(x - 4.5, 11.5 - y, 0.32);
                raw.iter()
                    .position(|v| Vec3::from(v.pos).abs_diff_eq(point, 1e-4))
                    .unwrap()
            };
            let (blade, poll) = (corner(7., 1.), corner(12., 6.));
            let edge = |vertices: &[Vertex]| {
                (Vec3::from(vertices[blade].pos) - Vec3::from(vertices[poll].pos)).normalize()
            };
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let rest = model(held, 0., aspect);
                let (lo, hi) = projected_extents(&rest, aspect);
                assert!(edge(&rest).z < 0., "{id} at rest");
                assert!(
                    lo.x > 0.6 && hi.x < 1. && hi.y > 1.,
                    "{id} {aspect}: {lo:?}..{hi:?}"
                );
                assert!(edge(&model(held, 0.27, aspect)).z < -0.9, "{id} at contact");
            }

            for swing in [0, 4] {
                let peer = rustcraft_net::Peer {
                    session: 0,
                    epoch: 0,
                    gesture: Default::default(),
                    held,
                    feet: [0.; 3],
                    armor: [0; 4],
                    yaw: 0.8,
                    pitch: 0.,
                    swing,
                    offhand: None,
                    weapon_pose: None,
                    sneak: false,
                    name: String::new(),
                    skin: None,
                };
                let body = Quat::from_rotation_y(-peer.yaw);
                let arm = arm_angles(&peer, 0.).0;
                let mut vertices = vec![];
                attach(&mut vertices, &peer, body, arm, 0.);
                // Down and forward at rest, forward at the top of the arc.
                let direction = body.inverse() * edge(&vertices);
                assert!(direction.z < -0.35, "{id} swing={swing}: {direction:?}");
            }
        }
    }

    #[test]
    fn pickaxe_rises_at_the_right_edge_then_crosses_toward_impact() {
        let stack = Some(Stack::one(278));
        let aspect = 16. / 9.;
        let projected = |v: &Vertex| {
            let [x, y, z] = v.pos;
            Vec2::new(-x / aspect, -y) * (1.6 / z)
        };
        let rest = model(stack, 0., aspect);
        let strike = model(stack, 0.27, aspect);
        assert!(rest.len() > 36);
        assert_eq!(rest.len(), strike.len());
        assert!(rest.iter().all(|v| projected(v).x > 0.2));
        assert!(rest.iter().any(|v| projected(v).y > -0.25));
        assert!(strike.iter().any(|v| projected(v).length() < 0.23));
        for (begin, end) in rest.iter().zip(model(stack, 1., aspect)) {
            assert!((Vec3::from(begin.pos) - Vec3::from(end.pos)).length() < 0.001);
        }
    }

    #[test]
    fn held_models_keep_volume_and_stay_in_front_of_the_camera() {
        for id in [
            0, 1, 29, 33, 34, 36, 35, 44, 53, 261, 267, 270, 278, 279, 260, 264, 346, 359, 373,
        ] {
            for swing in [0., 0.25, 0.5, 0.75, 1.] {
                let mesh = model((id != 0).then_some(Stack::one(id)), swing, 1.);
                assert!(!mesh.is_empty() && mesh.len().is_multiple_of(6));
                assert!(
                    mesh.iter()
                        .all(|v| v.pos[2] < -3. && Vec3::from(v.pos).is_finite())
                );
            }
        }
    }

    pub(super) fn projected_extents(vertices: &[Vertex], aspect: f32) -> (Vec2, Vec2) {
        let mut low = Vec2::splat(f32::INFINITY);
        let mut high = -low;
        for v in vertices {
            let [x, y, z] = v.pos;
            assert!(z < -3. && Vec3::from(v.pos).is_finite());
            let screen = Vec2::splat(0.5) + Vec2::new(x / aspect, -y) * (0.8 / -z);
            low = low.min(screen);
            high = high.max(screen);
        }
        (low, high)
    }

    #[test]
    fn crossbow_stock_stays_in_view_and_the_loaded_bolt_rises_to_center() {
        for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
            for pose in [None, Some(1), Some(11), Some(21)] {
                let ready = pose == Some(21);
                let stack = if ready {
                    Stack::charged_crossbow()
                } else {
                    Stack::one(532)
                };
                let mut mesh = Vec::new();
                Equip::default()
                    .view(
                        Some(stack),
                        if ready { None } else { pose },
                        0.,
                        Vec2::ZERO,
                        aspect,
                        None,
                    )
                    .vertices(&mut mesh);
                assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x < 0.96 && hi.x > 0.48 && lo.y < 0.97 && hi.y > 0.48,
                    "{aspect} {pose:?} {lo:?} {hi:?}"
                );
                if ready {
                    assert!(
                        lo.x < 0.5 && hi.x > 0.5 && lo.y > 0.50,
                        "{aspect} {lo:?} {hi:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn spear_phases_remain_visible_in_each_hand_and_show_fatigue() {
        use rustcraft_survival::life::combat::spear::{
            DISENGAGED, EXPIRED, FIRST_TIRED, LAST_TIRED,
        };
        let heights = |p| spear::rest(Some(p)).wrist.y;
        assert!(heights(21) > heights(DISENGAGED));
        assert!(heights(DISENGAGED) > heights(EXPIRED));
        let direction = |p| spear::rest(Some(p)).rotation * -Vec3::Z;
        assert!(direction(FIRST_TIRED + 2).y > direction(FIRST_TIRED + 6).y + 0.06);
        assert!(direction(DISENGAGED).y < direction(21).y - 0.18);
        for item in 533..=539 {
            for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
                let phases = [None, Some(1), Some(21), Some(DISENGAGED), Some(EXPIRED)];
                for pose in phases
                    .into_iter()
                    .chain((FIRST_TIRED..=LAST_TIRED).map(Some))
                {
                    let hand = Equip::default().view(
                        Some(Stack::one(item)),
                        pose,
                        0.,
                        Vec2::ZERO,
                        aspect,
                        None,
                    );
                    let mut right = Vec::new();
                    hand.vertices(&mut right);
                    let mut both = Vec::new();
                    let offhand = Offhand {
                        stack: Stack::one(item),
                        pose,
                        active: true,
                    };
                    Equip::default()
                        .view_hands(
                            (hand.stack, pose),
                            Some(offhand),
                            0.,
                            Vec2::ZERO,
                            aspect,
                            None,
                        )
                        .vertices(&mut both);
                    assert_eq!(both.len(), 2 * right.len());
                    let (lo, hi) = projected_extents(&right, aspect);
                    let (l, h) = projected_extents(&both[..right.len()], aspect);
                    assert!(
                        lo.x > 0.5 && lo.x < 0.95 && lo.y < 0.94 && hi.y > 0.45,
                        "{item}, {aspect}, {pose:?}: {lo:?} - {hi:?}"
                    );
                    assert!((lo.x + h.x - 1.).abs() < 0.001 && (l.x + hi.x - 1.).abs() < 0.001);
                    assert!((lo.y - l.y).abs() < 0.001 && (hi.y - h.y).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn spear_remains_visible_as_the_player_lowers_its_point() {
        for id in 533..=539 {
            let held = Some(Stack::one(id));
            for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
                for pose in [None, Some(1), Some(11), Some(21)] {
                    let mut hand = Vec::new();
                    Equip::default()
                        .view(held, pose, 0., Vec2::ZERO, aspect, None)
                        .vertices(&mut hand);
                    let (lo, hi) = projected_extents(&hand, aspect);
                    assert!(
                        lo.x > 0.5 && lo.x < 0.94 && lo.y < 0.9 && hi.y > 0.45,
                        "{id} {aspect} {pose:?} {lo:?} {hi:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn trident_winds_up_on_one_arm_and_tracks_the_throw() {
        let held = Some(Stack::one(531));
        for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
            for pose in [None, Some(1), Some(11), Some(21)] {
                let mut hand = Vec::new();
                Equip::default()
                    .view(held, pose, 0., Vec2::ZERO, aspect, None)
                    .vertices(&mut hand);
                let (lo, hi) = projected_extents(&hand, aspect);
                assert!(
                    lo.x > 0.52 && lo.x < 0.94 && lo.y < 0.9 && hi.y > 0.45,
                    "{aspect} {pose:?} {lo:?} {hi:?}"
                );
            }
        }
        for pitch in [-0.9, 0., 0.9] {
            let mut peer = rustcraft_net::Peer {
                session: 0,
                epoch: 0,
                gesture: Default::default(),
                held,
                feet: [0.; 3],
                armor: [0; 4],
                yaw: 0.3,
                pitch,
                swing: 0,
                offhand: None,
                weapon_pose: None,
                sneak: false,
                name: String::new(),
                skin: None,
            };
            let mut previous = arm_angles(&peer, 0.25).0;
            for pose in [1, 11, 21] {
                peer.weapon_pose = Some(pose);
                let (arm, free) = arm_angles(&peer, 0.25);
                assert!(arm > previous);
                assert_eq!(free, -0.25);
                previous = arm;
            }
            let mut shaft = Vec::new();
            let body = Quat::from_rotation_y(-peer.yaw);
            attach(&mut shaft, &peer, body, previous, 0.);
            let direction = body * Quat::from_rotation_x(pitch) * -Vec3::Z;
            let (lo, hi) = shaft
                .iter()
                .map(|v| Vec3::from(v.pos).dot(direction))
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), d| {
                    (lo.min(d), hi.max(d))
                });
            assert!((1.78..1.86).contains(&(hi - lo)), "{pitch} {lo} {hi}");
        }
    }

    #[test]
    fn raising_a_shield_leaves_the_approaching_attacker_in_view() {
        let stack = Stack::one(rustcraft_survival::life::combat::SHIELD);
        for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
            let mut top = 1.;
            for pose in [22, 23, 24, 25, 26, 0] {
                let mut mesh = Vec::new();
                Equip::default()
                    .view(Some(stack), Some(pose), 0., Vec2::ZERO, aspect, None)
                    .vertices(&mut mesh);
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x > 0.55 && lo.x < 0.92 && lo.y <= top && hi.y > 0.9,
                    "{pose} at {aspect}: {lo:?}..{hi:?}, previous top {top}"
                );
                top = lo.y;
            }
        }
    }

    #[test]
    fn creative_palette_stays_in_the_frame_without_covering_the_sight() {
        for (_, stack, name) in rustcraft_survival::creative::search("") {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(stack), 0., aspect);
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x > 0.55 && lo.x < 0.99 && lo.y < 0.99 && hi.y > 0.1,
                    "{name} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn indicator_grips_clear_the_sight_and_the_right_edge() {
        for id in 4389..=4391 {
            for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(Stack::one(id)), 0., aspect);
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x > 0.6 && hi.x < 0.99 && lo.y < 0.88 && (1.0..1.04).contains(&hi.y),
                    "{id} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn candle_grips_show_the_wick_and_most_of_the_wax() {
        for id in 4200..=4216 {
            for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
                for swing in [0., 1.] {
                    let mesh = model(Some(Stack::one(id)), swing, aspect);
                    let [wax, wick] = mesh.as_chunks::<36>().0 else {
                        panic!("expected one candle and wick for {id}");
                    };
                    let (rim, base) = projected_extents(wax, aspect);
                    let (tip, thread) = projected_extents(wick, aspect);
                    assert!(
                        rim.x > 0.6 && base.x < 0.99 && tip.y < rim.y && thread.y < 1.,
                        "{id} at {aspect}: {rim:?}..{base:?}, wick {tip:?}..{thread:?}"
                    );
                    let visible = (1. - rim.y) / (base.y - rim.y);
                    assert!(
                        base.y >= 1. && visible > 0.7,
                        "{id} at {aspect}: {rim:?}..{base:?}, visible {visible}"
                    );
                }
            }
        }
    }

    #[test]
    fn held_shelves_beacons_and_conduits_show_their_front_above_the_palm() {
        use crate::terrain::{face_tile, tile_index};
        for id in (4354..=4366).chain([4380, 4381]) {
            let stack = Stack::one(id);
            let block = crate::item_art::item_pose(crate::item_art::model_block(stack).unwrap());
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                for swing in [0., 1.] {
                    let mesh = model(Some(stack), swing, aspect);
                    let (lo, hi) = projected_extents(&mesh, aspect);
                    assert!(
                        lo.x > 0.6 && hi.x < 0.99 && hi.y >= 1.,
                        "{id} at {aspect}: {lo:?}..{hi:?}"
                    );
                    // Positive Z of the first cuboid is the lip, plinth or shell.
                    let front = &mesh[30..36];
                    let face = if id == 4380 { 2 } else { 0 };
                    assert_eq!(
                        tile_index(front[0].tile),
                        tile_index(face_tile(block, face))
                    );
                    let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(front[i].pos));
                    assert!((b - a).cross(c - a).dot(-a) > 0., "{id} faces away");
                    let (left, right) = match id {
                        // Both ends of the top edge of the lower lip.
                        4354..=4366 => projected_extents(&[front[2], front[5]], aspect),
                        // Entire plinth and luminous core, inside the glass.
                        4380 => {
                            assert_eq!(tile_index(mesh[36].tile), tile_index(face_tile(block, 1)));
                            projected_extents(&mesh[..72], aspect)
                        }
                        _ => {
                            // The aperture occupies the central two of six texels.
                            let center = (a + c) * 0.5;
                            let aperture = [0, 1, 2, 5].map(|i| Vertex {
                                pos: center.lerp(Vec3::from(front[i].pos), 1. / 3.).to_array(),
                                ..front[i]
                            });
                            projected_extents(&aperture, aspect)
                        }
                    };
                    assert!(
                        right.y < 1. && right.x - left.x > 0.035,
                        "{id} at {aspect}: {left:?}..{right:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn raised_fixtures_clear_the_sight_through_a_swing() {
        for id in [4354, 4380, 4381] {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                for step in 0..=20 {
                    let swing = step as f32 / 20.;
                    for sway in [Vec2::ZERO, Vec2::Y, Vec2::new(-1., -1.)] {
                        let mut mesh = Vec::new();
                        Equip::default()
                            .view(Some(Stack::one(id)), None, swing, sway, aspect, None)
                            .vertices(&mut mesh);
                        let (lo, _) = projected_extents(&mesh, aspect);
                        assert!(
                            (lo.x - 0.5) * aspect > 0.02 || lo.y > 0.52,
                            "{id} at {aspect}, swing {swing}, sway {sway:?}: {lo:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn trophy_grips_show_the_face_in_portrait_and_landscape() {
        for id in 4320..=4326 {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(Stack::one(id)), 0., aspect);
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x > 0.55 && lo.y < 0.85 && hi.x < 1.0,
                    "{id} {aspect} {lo:?} {hi:?}"
                );
                assert!(mesh.iter().all(|v| {
                    crate::textures::heads::index(crate::terrain::tile_index(v.tile)).is_some()
                }));
            }
        }
    }

    #[test]
    fn orchard_harvests_stay_in_the_palm_across_screen_sizes() {
        for id in [86, 103, 657, 658, 659, 660, 661, 4256] {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(Stack::one(id)), 0., aspect);
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x > 0.6 && hi.x < 0.99 && lo.y < 0.88 && (1.0..1.09).contains(&hi.y),
                    "{id} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn horse_egg_and_armor_show_their_whole_width_and_keep_contact_at_the_base() {
        for id in [383, 512, 513, 417, 418, 419, 514] {
            let stack = Stack {
                meta: if id == 383 { 100 } else { 0 },
                ..Stack::one(id)
            };
            for aspect in [9. / 16., 4. / 3., 512. / 320., 16. / 9., 21. / 9.] {
                let mesh = model(Some(stack), 0., aspect);
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x > 0.6 && hi.x < 0.99 && lo.y < 0.88 && (1.0..1.09).contains(&hi.y),
                    "{id} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn the_slab_shows_its_top_and_front_above_the_hand() {
        let mut count = 0;
        let mut copper = [0; 8];
        for (_, stack, name) in rustcraft_survival::creative::search("") {
            let lower = rustcraft_voxel::Block::from_item(stack.id, stack.meta)
                .is_some_and(|b| b.is_lower_slab());
            if stack.id == 224 {
                assert!(lower && stack.meta < 8, "{stack:?}");
                copper[stack.meta as usize] += 1;
            } else if lower {
                count += 1;
            } else {
                continue;
            }
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(stack), 0., aspect);
                let (top, bottom) = projected_extents(&mesh, aspect);
                assert!(bottom.y >= 1., "{name} at {aspect} floats at {bottom:?}");
                assert!(top.y < 0.865, "{name} at {aspect} too low at {top:?}");
            }
        }
        assert_eq!(count, 98); // Includes the resin brick slab.
        assert_eq!(copper, [1; 8]);
    }

    #[test]
    fn automation_outlets_clear_the_wrist_without_floating_on_return() {
        for id in [4377, 4378, 4394, 4395, 4396, 4397, 4398, 4399, 4400] {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                for swing in [0., 1.] {
                    let mesh = model(Some(Stack::one(id)), swing, aspect);
                    let (top, bottom) = projected_extents(&mesh, aspect);
                    assert!(
                        bottom.y >= 1. && top.y < 0.9 && top.x > 0.55,
                        "{id} {aspect} {swing} {top:?}..{bottom:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn sherds_keep_their_strokes_on_the_front_of_the_held_pot() {
        use crate::textures::earthen;
        for item in earthen::SHERDS {
            let pot = crate::terrain::sherds::crafted_pot([336, 336, 336, item]);
            for swing in [0., 0.5, 1.] {
                let mesh = model(Some(pot), swing, 16. / 9.);
                let marks = mesh
                    .iter()
                    .filter(|v| Some(crate::terrain::tile_index(v.tile)) == earthen::mark(item))
                    .collect::<Vec<_>>();
                assert_eq!(marks.len(), 6);
                assert!(marks.iter().all(|v| v.color[2] < 0.));
                assert_eq!(marks[0].color[0], 3. / 16.);
                assert_eq!(marks[2].color[1], 13. / 16.);
            }
        }
    }

    #[test]
    fn earthen_models_show_the_front_while_the_base_meets_the_hand() {
        for id in [4327, 4328] {
            let block =
                crate::item_art::item_pose(rustcraft_voxel::Block::from_item(id, 0).unwrap());
            let front = crate::terrain::face_tile(block, 0);
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(Stack::one(id)), 0., aspect);
                let (_, base) = projected_extents(&mesh, aspect);
                let (top, _) = projected_extents(&mesh[30..36], aspect);
                assert_eq!(
                    crate::terrain::tile_index(mesh[30].tile),
                    crate::terrain::tile_index(front)
                );
                assert!(
                    base.y >= 1. && top.y < 0.93 && top.x < 1.,
                    "{id} at {aspect} {top:?}..{base:?}"
                );
            }
        }
    }

    #[test]
    fn craft_station_tops_stay_visible_as_the_grip_returns() {
        for id in 4291..=4293 {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                for swing in [0., 1.] {
                    let mesh = model(Some(Stack::one(id)), swing, aspect);
                    let (top, bottom) = projected_extents(&mesh, aspect);
                    assert!(
                        bottom.y >= 1. && top.y < 0.9,
                        "{id} {aspect} {swing} {top:?}..{bottom:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_saw_rises_above_a_visible_deck_while_the_frame_meets_the_hand() {
        for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
            let mesh = model(Some(Stack::one(149)), 0., aspect);
            let (deck, base) = projected_extents(&mesh[..36], aspect);
            let (blade, _) = projected_extents(&mesh[36..], aspect);
            assert!(base.y >= 1. && deck.y < 0.9, "{aspect}: {deck:?}..{base:?}");
            // The entire grip scales with width in a portrait viewport.
            let compact = (aspect / (16. / 9.)).min(1.);
            assert!(
                blade.y + 0.04 * compact < deck.y,
                "{aspect}: {blade:?}..{deck:?}"
            );
        }
    }

    #[test]
    fn held_walls_keep_both_wings_in_view_and_the_post_in_the_hand() {
        for meta in 0..9 {
            let s = Stack {
                id: 150,
                meta,
                count: 1,
            };
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(s), 0., aspect);
                assert_eq!(mesh.len(), 108);
                let (low, edge) = projected_extents(&mesh, aspect);
                assert!(
                    low.x > 0.55 && low.y < 0.9 && edge.y >= 1.,
                    "{s:?} at {aspect} {low:?}..{edge:?}"
                );
                for part in mesh.as_chunks::<36>().0 {
                    let (lo, _) = projected_extents(part, aspect);
                    assert!(lo.x < 1. && lo.y < 0.99, "{s:?} at {aspect} {lo:?}");
                }
            }
        }
    }

    #[test]
    fn both_stair_treads_are_visible_and_the_base_stays_in_the_hand() {
        for (_, stack, name) in rustcraft_survival::creative::search("") {
            let Some(block) = rustcraft_voxel::Block::from_item(stack.id, stack.meta) else {
                continue;
            };
            if block.stair().is_none() {
                continue;
            }
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let mesh = model(Some(stack), 0., aspect);
                assert_eq!(mesh.len(), 72);
                let (base, edge) = projected_extents(&mesh[..36], aspect);
                let (step, _) = projected_extents(&mesh[36..], aspect);
                assert!(edge.y >= 1., "{name} at {aspect} floats at {edge:?}");
                assert!(
                    base.y < 0.9 && step.y < base.y - 0.04,
                    "{name} at {aspect}: {base:?} {step:?}"
                );
                assert!(
                    base.x > 0.55 && base.x < step.x - 0.025,
                    "{name} at {aspect}: {base:?} {step:?}"
                );
            }
        }
    }

    #[test]
    fn paired_beds_leave_the_pillow_visible_above_the_hand() {
        for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
            for meta in 0..16 {
                let stack = Stack {
                    id: 26,
                    meta,
                    count: 1,
                };
                let mesh = model(Some(stack), 0., aspect);
                let (lo, hi) = projected_extents(&mesh, aspect);
                assert!(
                    lo.x > 0.55 && lo.y < 0.91 && hi.max_element() >= 1.,
                    "{meta} at {aspect}: {lo:?}..{hi:?}"
                );
                let pillow: Vec<_> = mesh
                    .into_iter()
                    .filter(|v| (105..=107).contains(&(v.tile & 511)))
                    .collect();
                assert_eq!(pillow.len(), 36);
                let (lo, _) = projected_extents(&pillow, aspect);
                assert!(lo.y < 0.91 && lo.x < 1., "{meta} at {aspect}: {lo:?}");
            }
        }
    }

    #[test]
    fn raised_models_stay_in_contact_when_the_wrist_scales_down() {
        for (id, meta) in [
            (532, 0),
            (844, 2),
            (4173, 0),
            (4257, 0),
            (4302, 0),
            (4304, 0),
            (4309, 0),
            (4309, 1),
            (4317, 0),
            (4320, 0),
            (4321, 0),
            (4322, 0),
            (4324, 0),
        ] {
            let stack = Stack { id, meta, count: 1 };
            for aspect in [9. / 16., 1., 4. / 3., 16. / 9., 21. / 9.] {
                let (lo, hi) = projected_extents(&model(Some(stack), 0., aspect), aspect);
                assert!(
                    lo.x > 0.55 && lo.y < 0.97 && hi.max_element() >= 1.,
                    "{stack:?} {aspect} {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn compact_devices_remain_attached_to_the_frame() {
        for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
            for id in [
                27, 28, 50, 55, 63, 66, 68, 69, 70, 72, 75, 76, 77, 93, 94, 96, 111, 178, 179, 206,
                207, 208, 221, 223, 4275, 4284, 4285, 4286, 4287, 386, 4288, 4289, 4290,
            ] {
                let vertices = model(Some(Stack::one(id)), 0., aspect);
                let (lo, hi) = projected_extents(&vertices, aspect);
                assert!(
                    lo.x > 0.55 && lo.y < 0.98 && hi.max_element() >= 1.,
                    "{id} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn sign_grips_keep_the_board_and_links_in_view() {
        let stacks = (0..13)
            .flat_map(|meta| [323, 600].map(|id| Stack { id, meta, count: 1 }))
            .chain([Stack::one(214), Stack::one(452), Stack::one(601)]);
        for s in stacks {
            assert!(matches!(grip(Some(s)), Grip::Item));
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let vertices = model(Some(s), 0., aspect);
                let (lo, hi) = projected_extents(&vertices, aspect);
                assert!(
                    lo.x > 0.55 && lo.x < 0.97 && lo.y < 0.98 && hi.max_element() >= 1.,
                    "{s:?} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn arrows_share_a_single_grip_across_all_coatings() {
        use rustcraft_survival::alchemy::{Delivery, Formula, SPECTRAL};
        let ordinary = Some(Stack::one(262));
        assert_eq!(grip(ordinary), Grip::Tool);
        for stack in Formula::all()
            .map(|f| f.stack(Delivery::Tipped))
            .chain([Stack::one(SPECTRAL)])
        {
            assert_eq!(grip(Some(stack)), grip(ordinary), "{stack:?}");
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let (lo, hi) = projected_extents(&model(Some(stack), 0., aspect), aspect);
                assert!(
                    lo.y < 0.9 && lo.x < 1. && hi.max_element() >= 1.,
                    "{stack:?} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn switching_to_water_does_not_tilt_the_outgoing_splash_bottle() {
        let splash = Stack {
            meta: 0x4000,
            ..Stack::one(373)
        };
        let mut equip = Equip::default();
        let visible = equip.view(Some(splash), None, 0., Vec2::ZERO, 1., None);
        assert!(visible.eating(373, 0.5).meal.is_none());
        let water = Some(Stack::one(373));
        let lowering = equip.view(water, None, 0., Vec2::ZERO, 1., None);
        assert_eq!(lowering.stack, Some(splash));
        assert!(lowering.eating(373, 0.5).meal.is_none());
        let raised = Equip::default().view(water, None, 0., Vec2::ZERO, 1., None);
        assert_eq!(raised.eating(373, 0.5).meal, Some(0.5));
    }

    #[test]
    fn servings_show_the_painted_face_above_the_lower_edge_even_mid_bite() {
        for id in meals() {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let hand =
                    Equip::default().view(Some(Stack::one(id)), None, 0., Vec2::ZERO, aspect, None);
                let duration = rustcraft_survival::life::meal_ticks(id);
                for tick in 0..=duration {
                    let progress = tick as f32 / duration as f32;
                    let hand = hand.eating(id, progress);
                    let pose = hand.transform();
                    let mut mesh = vec![];
                    // Crumbs can reach above the serving. Only measure the food.
                    model::append(
                        &mut mesh,
                        hand.stack,
                        None,
                        bite_motion(progress).0 >= 0.5,
                        pose.wrist,
                        pose.rotation,
                        pose.size,
                    );
                    let (lo, hi) = projected_extents(&mesh, aspect);
                    let visible = (1. - lo.y) / (hi.y - lo.y);
                    // Keep the grip on the bottom edge while showing most of
                    // the serving, even when the wrist turns toward the mouth.
                    assert!(
                        hi.x <= 0.995 && visible >= 0.65 && hi.y >= 1.,
                        "{id} at {aspect:.2}, tick {tick}, visible {visible:.3}, {lo:.3?}..{hi:.3?}"
                    );
                }
            }
        }
    }

    fn meals() -> impl Iterator<Item = u16> {
        rustcraft_survival::ITEMS
            .iter()
            .map(|item| item.id)
            .filter(|&id| id == 373 || rustcraft_survival::life::consumable(id))
    }

    #[test]
    fn a_bite_stays_connected_to_the_view_and_leaves_the_sight_clear() {
        for id in meals() {
            for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
                let held = Some(Stack::one(id));
                let mut equip = Equip::default();
                let hand = equip.view(held, None, 0., Vec2::ZERO, aspect, None);
                let duration = rustcraft_survival::life::meal_ticks(id);
                for tick in 0..=duration {
                    let mut mesh = Vec::new();
                    hand.eating(id, tick as f32 / duration as f32)
                        .vertices(&mut mesh);
                    let (lo, hi) = projected_extents(&mesh, aspect);
                    assert!(
                        hi.max_element() >= 1. && lo.x < 1. && lo.y < 1.,
                        "detached {id} {aspect} {tick}: {lo:?}..{hi:?}"
                    );
                    assert!(
                        lo.y > 0.49 || lo.x > 0.53,
                        "obscured center {id} {aspect} {tick}: {lo:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn peers_raise_a_visible_serving_to_the_mouth_below_the_eyes() {
        for id in meals() {
            for pitch in [-0.7, 0., 0.7] {
                for tick in [8, 12, 16, 20, 24] {
                    let peer = rustcraft_net::Peer {
                        session: 0,
                        epoch: 0,
                        gesture: rustcraft_survival::life::Gesture {
                            meal_tick: Some(tick),
                            ..Default::default()
                        },
                        held: Some(Stack::one(id)),
                        feet: [3., 19., -1.],
                        armor: [0; 4],
                        yaw: 0.8,
                        pitch,
                        swing: 0,
                        offhand: None,
                        weapon_pose: None,
                        sneak: true,
                        name: String::new(),
                        skin: None,
                    };
                    let right = arm_angles(&peer, 0.3).0;
                    let mut mesh = vec![];
                    attach(
                        &mut mesh,
                        &peer,
                        Quat::from_rotation_y(-peer.yaw),
                        right,
                        2.,
                    );
                    let mut low = Vec3::splat(f32::INFINITY);
                    let mut high = -low;
                    for v in mesh {
                        let local = Quat::from_rotation_y(peer.yaw)
                            * (Vec3::from(v.pos) - Vec3::from(peer.feet))
                            * (32. / 1.8)
                            + Vec3::Y * 2.;
                        low = low.min(local);
                        high = high.max(local);
                    }
                    let mid = (low + high) * 0.5;
                    assert!(
                        (0.3..3.8).contains(&mid.x) && (22.0..25.6).contains(&mid.y) && mid.z < -5.,
                        "meal displaced {id} {pitch} {tick}: {mid:?}"
                    );
                    assert!(
                        high.y < 28.1 && high.y - low.y > 2.0 && high.x - low.x > 2.0,
                        "meal covers eyes or is edge-on {id} {pitch} {tick}: {low:?}..{high:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn resting_grips_have_distinct_readable_silhouettes() {
        // Fractional viewport coordinates of the first visible edge.
        // Leave room for original item art and skin overlays.
        let aspect = 16. / 9.;
        for (id, x, y) in [
            (0, 0.70, 0.71),
            (1, 0.65, 0.73),
            (17, 0.65, 0.73),
            (44, 0.66, 0.77),
            (50, 0.82, 0.75),
            (38, 0.80, 0.70),
            (260, 0.76, 0.53),
            (278, 0.77, 0.54),
            (256, 0.81, 0.49),
        ] {
            let mut mesh = model((id != 0).then_some(Stack::one(id)), 0., aspect);
            if id == 38 {
                // A flower is a cutout. Project its opaque texels, since
                // the transparent corners of the quad are never drawn.
                let atlas = crate::textures::original();
                let tile = mesh[0].tile & 511;
                let start = Vec3::from(mesh[5].pos);
                let right = (Vec3::from(mesh[2].pos) - start) / 16.;
                let down = (Vec3::from(mesh[0].pos) - start) / 16.;
                let mut pixel = mesh[0];
                mesh.clear();
                for y in 0..16 {
                    for x in 0..16 {
                        if atlas[(tile % 16 * 16 + x, tile / 16 * 16 + y)][3] >= 128 {
                            pixel.pos =
                                (start + right * (x as f32 + 0.5) + down * (y as f32 + 0.5))
                                    .to_array();
                            mesh.push(pixel);
                        }
                    }
                }
            }
            let (min, max) = projected_extents(&mesh, aspect);
            println!(
                "Item {id} at rest, left {:.2}%, top {:.2}%",
                min.x * 100.,
                min.y * 100.
            );
            assert!(
                (min.x - x).abs() < 0.065 && (min.y - y).abs() < 0.085 && max.y > 1.,
                "item {id}: {min:?}..{max:?}"
            );
        }
    }

    #[test]
    fn pick_is_cropped_at_rest_and_foreshortened_on_contact() {
        let aspect = 16. / 9.;
        let pick = Some(Stack::one(278));
        let bounds = |t| projected_extents(&model(pick, t, aspect), aspect);
        let (lo, hi) = bounds(0.);
        assert!((0.70..0.83).contains(&lo.x) && (0.43..0.63).contains(&lo.y));
        assert!(hi.x > 1. && hi.y > 1., "{lo:?}..{hi:?}");
        let (hit_min, hit_max) = bounds(0.30);
        assert!(hit_min.x < 0.51 && hit_max.x > 0.56 && hit_max.x < 0.77);
        assert!(hit_max.x - hit_min.x < (hi.x - lo.x) * 0.8);
        let (block, _) = projected_extents(&model(Some(Stack::one(1)), 0., aspect), aspect);
        assert!((0.68..0.78).contains(&block.y));
    }

    #[test]
    fn action_stays_at_the_sight_on_portrait_and_wide_displays() {
        for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9., 32. / 9.] {
            for (id, action, swing) in [(278, None, 0.3), (261, Some(21), 0.)] {
                let mut vertices = vec![];
                Equip::default()
                    .view(
                        Some(Stack::one(id)),
                        action,
                        swing,
                        Vec2::ZERO,
                        aspect,
                        None,
                    )
                    .vertices(&mut vertices);
                let (lo, hi) = projected_extents(&vertices, aspect);
                assert!(
                    lo.x < 0.56 && hi.x > 0.5 && lo.y < 0.55 && hi.y > 0.5,
                    "{id} at {aspect}: {lo:?}..{hi:?}"
                );
            }
        }
    }

    #[test]
    fn third_person_objects_are_visible_in_front_of_the_fist() {
        for id in [38, 44, 50, 102, 260, 264, 278] {
            let peer = rustcraft_net::Peer {
                session: 0,
                epoch: 0,
                gesture: Default::default(),
                held: Some(Stack::one(id)),
                feet: [0.; 3],
                armor: [0; 4],
                yaw: 0.,
                pitch: 0.,
                swing: 0,
                offhand: None,
                weapon_pose: None,
                sneak: false,
                name: String::new(),
                skin: None,
            };
            let mut mesh = vec![];
            let arm = arm_angles(&peer, 0.).0;
            attach(&mut mesh, &peer, Quat::IDENTITY, arm, 0.);
            let mut low = Vec3::splat(f32::INFINITY);
            let mut high = -low;
            for v in &mesh {
                let p = Vec3::from(v.pos) * (32. / 1.8);
                low = low.min(p);
                high = high.max(p);
            }
            // The front of the sleeve is just under five model units out.
            assert!(
                low.z < -5. && high.y - low.y > 2.5,
                "item {id}: {low:?}..{high:?}"
            );
            let mut crouched = vec![];
            attach(&mut crouched, &peer, Quat::IDENTITY, arm, 2.);
            for (standing, ducking) in mesh.iter().zip(crouched) {
                let delta = Vec3::from(standing.pos) - Vec3::from(ducking.pos);
                assert!(delta.abs_diff_eq(Vec3::Y * (1.8 / 16.), 0.0001));
            }
        }
    }

    #[test]
    fn wrist_lag_wraps_settles_and_resets() {
        let mut equip = Equip::default();
        let start = Some(Vec2::new(PI - 0.02, 0.));
        let turn = Some(Vec2::new(-PI + 0.02, 0.05));
        assert_eq!(equip.follow(start, 1.), Vec2::ZERO);
        let lag = equip.follow(turn, 0.01);
        assert!((-0.4..-0.3).contains(&lag.x) && lag.y < 0.);
        for _ in 0..60 {
            equip.follow(turn, 0.01);
        }
        assert!(equip.follow(turn, 0.01).length() < 0.001);
        assert_eq!(equip.follow(start, 0.5), Vec2::ZERO);
        assert_eq!(equip.follow(None, 0.01), Vec2::ZERO);
        assert_eq!(equip.follow(turn, 0.01), Vec2::ZERO);
    }

    #[test]
    fn wear_does_not_lower_the_equipped_tool() {
        let mut equip = Equip::default();
        let mut pick = Stack::one(274);
        equip.view(Some(pick), None, 0., Vec2::ZERO, 1., None);
        pick.meta = 1;
        let hand = equip.view(Some(pick), None, 0.4, Vec2::ZERO, 1., None);
        assert_eq!(hand.lower, 0.);
    }
}

#[cfg(test)]
mod offhand;
