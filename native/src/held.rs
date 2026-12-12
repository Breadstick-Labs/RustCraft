//! Grip-relative models shared by the first-person camera, articulated
//! explorers and the inventory preview. Dimensions are in source texels.
mod model;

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
    Block,
    Item,
}

fn grip(stack: Option<Stack>) -> Grip {
    match stack {
        None => Grip::Arm,
        Some(s) if s.id == 261 => Grip::Bow,
        Some(s) if matches!(s.id, 256..=258 | 262 | 267..=280 | 283..=286 | 290..=294 | 346 | 352 | 369) => {
            Grip::Tool
        }
        Some(s) if rustcraft_voxel::Block::from_item(s.id, s.meta).is_some() => Grip::Block,
        _ => Grip::Item,
    }
}

/// Lower the old grip before switching models. Taking a unit from a stack
/// and ordinary tool wear must not repeatedly interrupt the swing.
#[derive(Default)]
pub struct Equip {
    visible: Option<Stack>,
    last: Option<Instant>,
    lift: f32,
}

impl Equip {
    pub fn view(
        &mut self,
        stack: Option<Stack>,
        pose: Option<u8>,
        swing: f32,
        sway: Vec2,
        aspect: f32,
    ) -> Hand {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(1., |t| now.duration_since(t).as_secs_f32());
        let key = |s: Stack| {
            (
                s.id,
                if rustcraft_survival::item(s.id).is_some_and(|d| d.wear > 0) {
                    0
                } else {
                    s.meta
                },
            )
        };
        if dt > 0.4 {
            self.visible = stack;
            self.lift = 1.;
        } else if self.visible.map(key) != stack.map(key) {
            self.lift = (self.lift - dt * 10.).max(0.);
            if self.lift == 0. {
                self.visible = stack;
            }
        } else {
            self.lift = (self.lift + dt * 8.).min(1.);
        }
        Hand {
            stack: self.visible,
            pose: pose.filter(|_| self.visible.map(key) == stack.map(key)),
            swing,
            sway,
            aspect,
            lower: 1. - self.lift,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Hand {
    stack: Option<Stack>,
    pose: Option<u8>,
    swing: f32,
    sway: Vec2,
    aspect: f32,
    lower: f32,
}

fn arc(swing: f32) -> f32 {
    (PI * swing.clamp(0., 1.).sqrt()).sin().max(0.)
}

impl Hand {
    pub fn vertices(self, out: &mut Vec<Vertex>) {
        let grip = grip(self.stack);
        let strike = arc(self.swing);
        let recover = (TAU * self.swing.sqrt()).sin();
        let press = (PI * self.swing).sin();
        // The camera sees 30 texels vertically at the wrist. Keep the grip
        // inside portrait windows without stretching the model.
        let aspect = self.aspect.min(2.25);
        let narrow = aspect.clamp(0.55, 1.);
        let mut center = Vec3::new(8.25 * aspect, -14.6, -24.);
        let mut roll = -0.34;
        let mut yaw = 0.48;
        let mut pitch = -0.08;
        let scale = match grip {
            Grip::Arm => {
                center += Vec3::new(-1., 9., 0.);
                roll = 0.55;
                pitch = 0.08;
                yaw = -0.87;
                1.65
            }
            Grip::Tool => {
                if self.pose == Some(0) {
                    center += Vec3::new(-4., 4., 0.);
                    roll = 1.14;
                    yaw = -0.32;
                    pitch = 0.15;
                }
                1.12
            }
            Grip::Bow => {
                center.y += 4.;
                roll = 0.22;
                yaw = -0.38;
                if let Some(ticks) = self.pose {
                    let draw = f32::from(ticks.saturating_sub(1)) / 20.;
                    center = Vec3::new(4. * narrow, -4. + draw * 2., -24. - draw * 3.);
                    yaw = -1.08;
                    roll = 0.07;
                }
                1.
            }
            Grip::Block => {
                center.y += 3.4;
                yaw = -0.98;
                roll = 0.;
                pitch = 0.05;
                0.64
            }
            Grip::Item => {
                center.y += 3.9;
                roll = -0.18;
                0.69
            }
        };
        center.x += self.sway.x * 0.45 - (5.4 * strike + 2.2 * press) * narrow;
        center.y += self.sway.y * 0.28 + 1.6 * recover + 4.2 * strike - self.lower * 18.;
        center.z -= 3.5 * press;
        let bend =
            Quat::from_rotation_z(roll + strike * if grip == Grip::Arm { -0.4 } else { 1.1 })
                * Quat::from_rotation_y(yaw - strike * 0.65)
                * Quat::from_rotation_x(pitch - press * 0.84);
        model::append(out, self.stack, self.pose, center, bend, scale * narrow);
    }
}

pub fn arm_angles(p: &rustcraft_net::Peer, stride: f32) -> (f32, f32) {
    let swing = 1. - f32::from(p.swing.min(6)) / 6.;
    let resting = if p.held.is_some() {
        0.38 + 0.5 * stride
    } else {
        stride
    };
    let right = resting + arc(swing) * (1.6 + p.pitch * 0.7) - 0.36 * (swing * PI).sin();
    match p.weapon_pose {
        Some(0) => (1.2 + p.pitch * 0.45, -stride * 0.4),
        Some(_) => (FRAC_PI_2 + p.pitch, 1.34 + p.pitch),
        None => (right, -stride),
    }
}

/// The wrist and the object use the same shoulder rotation, including when
/// the player is crouching. The model origin lies on the handle.
pub fn attach(out: &mut Vec<Vertex>, p: &rustcraft_net::Peer, arm: f32, crouch: f32) {
    let Some(stack) = p.held else { return };
    let body = Quat::from_rotation_y(-p.yaw);
    let bend = Quat::from_rotation_x(arm);
    let (offset, tilt, size) = match grip(Some(stack)) {
        Grip::Tool => (1.15, -0.94, 0.83),
        Grip::Bow => (2.25, -1.42, 0.86),
        Grip::Block => (3.95, -0.36, 0.39),
        _ => (2.4, -0.7, 0.52),
    };
    let wrist = Vec3::new(6., 23. - crouch, 0.) + bend * Vec3::new(0., -9.55, -offset);
    let scale = 1.8 / 32.;
    let center = Vec3::from(p.feet) + body * wrist * scale;
    let guard = if p.weapon_pose == Some(0) {
        0.89
    } else {
        -0.22
    };
    let orientation = body
        * Quat::from_rotation_z(guard)
        * bend
        * Quat::from_rotation_x(tilt)
        * Quat::from_rotation_y(if grip(Some(stack)) == Grip::Block {
            0.15
        } else {
            -0.66
        });
    model::append(
        out,
        Some(stack),
        p.weapon_pose,
        center,
        orientation,
        scale * size,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(stack: Option<Stack>, swing: f32, aspect: f32) -> Vec<Vertex> {
        let mut vertices = Vec::new();
        Equip::default()
            .view(stack, None, swing, Vec2::ZERO, aspect)
            .vertices(&mut vertices);
        vertices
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
            0, 1, 35, 44, 53, 261, 267, 270, 278, 279, 260, 264, 346, 359, 373,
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

    #[test]
    fn wear_does_not_lower_the_equipped_tool() {
        let mut equip = Equip::default();
        let mut pick = Stack::one(274);
        equip.view(Some(pick), None, 0., Vec2::ZERO, 1.);
        pick.meta = 1;
        let hand = equip.view(Some(pick), None, 0.4, Vec2::ZERO, 1.);
        assert_eq!(hand.lower, 0.);
    }
}
