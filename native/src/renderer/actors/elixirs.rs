//! Deterministic, camera-facing motes. Timers and dimensions come from the
//! visible gameplay samples. No render particle is a gameplay entity.
use super::{ActorFrame, Vertex};
use crate::item_art::{pigment, solution};
use glam::Vec3;
use rustcraft_survival::{
    Stack,
    alchemy::{BREATH, Effect, Formula, ICE_BALL, Kind, SPECTRAL},
    life::{Body, Mist, Point, Status},
};
use std::f32::consts::TAU;

fn color(stack: Stack) -> [u8; 3] {
    match stack.id {
        BREATH => [229, 83, 224],
        SPECTRAL => tone(Effect::Glowing),
        ICE_BALL => [85, 117, 207],
        _ => Formula::read(stack).map_or([178, 139, 218], |(f, _)| solution(f)),
    }
}

// Keep the white flight trail distinct from the gold arrowhead
// and olive motes on the affected creature.
fn trail(stack: Stack) -> [u8; 3] {
    if stack.id == SPECTRAL {
        [255; 3]
    } else {
        color(stack)
    }
}

fn tone(effect: Effect) -> [u8; 3] {
    use Effect::*;
    pigment(match effect {
        Speed => Kind::Swiftness,
        Slowness => Kind::Slowness,
        Strength => Kind::Strength,
        Healing => Kind::Healing,
        Harming => Kind::Harming,
        Regeneration => Kind::Regeneration,
        FireResistance => Kind::FireResistance,
        Weakness => Kind::Weakness,
        Poison => Kind::Poison,
        Hunger => return [99, 134, 50],
        Nausea => return [103, 37, 149],
        WaterBreathing => Kind::WaterBreathing,
        NightVision => Kind::NightVision,
        Invisibility => Kind::Invisibility,
        JumpBoost => Kind::Leaping,
        Luck => Kind::Luck,
        Resistance => return [143, 69, 237],
        SlowFalling => Kind::SlowFalling,
        Infested => Kind::Infestation,
        Oozing => Kind::Oozing,
        Weaving => Kind::Weaving,
        WindCharged => Kind::WindCharging,
        Freezing => Kind::Freezing,
        Glowing => return [148, 160, 97],
    })
}

struct Dust<'a> {
    vertices: &'a mut Vec<Vertex>,
    eye: Vec3,
    tick: u64,
    left: usize,
}
impl Dust<'_> {
    fn mote(&mut self, position: Vec3, size: f32, rgb: [u8; 3], light: f32) {
        if self.left == 0 {
            return;
        }
        let ray = self.eye - position;
        let d = ray.length_squared();
        if !(0.12..64. * 64.).contains(&d) {
            return;
        }
        let right = Vec3::Y.cross(ray).try_normalize().unwrap_or(Vec3::X);
        let up = ray.cross(right).normalize_or_zero();
        let hue = rgb.map(|c| f32::from(c) / 255.);
        let pale = hue.map(|c| c + (1. - c) * light);
        let right = right * size;
        let up = up * size * 1.25;
        for (offset, color) in [
            (right, hue),
            (up, pale),
            (-right, hue),
            (-right, hue),
            (-up, hue),
            (right, hue),
        ] {
            self.vertices.push(Vertex {
                pos: (position + offset).into(),
                color,
                tile: 510 | (511 << 9),
            });
        }
        self.left -= 1;
    }

    fn cloud(&mut self, mist: Mist) {
        let Mist { at, radius, source } = mist;
        let center = Vec3::from(at);
        let color = color(source);
        let full = if center.distance_squared(self.eye) < 26. * 26. {
            1.
        } else {
            0.5
        };
        let count = ((radius * radius * 7. + 12.) * full).clamp(8., 96.) as usize;
        let phase = (self.tick % 80) as f32 / 80.;
        for i in 0..count {
            let drift = (phase * 2. + (i * 37 % 79) as f32 / 79.).fract();
            let radius = radius
                * if i % 4 == 0 {
                    0.965
                } else {
                    ((i * 23 % 79) as f32 / 79.).sqrt()
                };
            let angle = i as f32 * 2.3999631 + phase * TAU;
            let (s, c) = angle.sin_cos();
            let height = if source.id == BREATH { 1.05 } else { 0.46 };
            let p = center + Vec3::new(c * radius, 0.055 + height * drift, s * radius);
            let pulse = (4. * drift * (1. - drift)).max(0.21);
            self.mote(p, pulse * 0.046, color, 0.15 + 0.42 * drift);
        }
    }
    fn splash(&mut self, time: u64, at: Point, source: Stack) {
        let elapsed = self.tick.saturating_sub(time);
        if elapsed >= 8 {
            return;
        }
        let phase = (elapsed + 1) as f32 / 9.;
        let center = Vec3::from(at);
        let color = color(source);
        for i in 0..24 {
            let angle = (i as f32 * 2.3999631) + (time % 60) as f32;
            let (s, c) = angle.sin_cos();
            let radius = (0.48 + (i * 7 % 11) as f32 / 11.) * phase;
            let rise = phase * (1.45 + (i % 4) as f32 * 0.24) - 1.70 * phase * phase;
            self.mote(
                center + Vec3::new(c * radius, rise, s * radius),
                0.048 * (1. - phase),
                color,
                (i % 4) as f32 * 0.18,
            );
        }
    }
    fn orbit(&mut self, at: Point, id: u64, status: Status, height: f32) {
        let Some(effect) = status.effect else {
            return;
        };
        let phase = (self.tick % 40 + id % 37) as f32 / 40.;
        let hue = tone(effect);
        for i in 0..if status.invisible { 1 } else { 3 } {
            let t = (phase + i as f32 / 3.).fract();
            let (s, c) = (TAU * (t + 0.16 * i as f32)).sin_cos();
            let p = Vec3::from(at) + Vec3::new(0.42 * s, height * (0.06 + t), 0.42 * c);
            self.mote(p, 0.027, hue, 0.27 + 0.25 * t);
        }
    }
}

pub(super) fn append(mesh: &mut Vec<Vertex>, frame: &ActorFrame<'_>) {
    let Some(view) = frame.elixirs else { return };
    let mut dust = Dust {
        vertices: mesh,
        eye: Vec3::from(frame.listener) + Vec3::Y * 1.62,
        tick: frame.tick,
        left: 4096,
    };
    for &(time, at, source) in &view.splashes {
        dust.splash(time, at, source);
    }
    for (id, (peer, &status)) in frame.peers.iter().zip(&view.peers).enumerate() {
        dust.orbit(peer.feet, id as u64, status, 1.64);
    }
    if !view.shots.is_empty() || !view.creatures.is_empty() {
        for e in frame.entities.iter().take(super::MAX_ACTORS) {
            if let Body::Thrown { velocity, .. } = e.body {
                if let Some(stack) = view.projectile(e.id) {
                    let dir = Vec3::from(velocity).normalize_or_zero();
                    let rgb = trail(stack);
                    for i in 0..4 {
                        let t = (i as f32 + ((frame.tick % 5) as f32 / 5.)) * 0.17;
                        let (s, c) = (TAU * t * 2.).sin_cos();
                        let p = Vec3::from(e.at) - dir * t + Vec3::new(c, 0.3 * s, s) * 0.083;
                        dust.mote(p, 0.019, rgb, t);
                    }
                }
            } else {
                let status = view.creature(e.id);
                if status.effect.is_some() {
                    let height = if matches!(e.body, Body::Young(_)) {
                        0.55
                    } else {
                        1.14
                    };
                    dust.orbit(e.at, e.id, status, height);
                }
            }
        }
    }
    for &mist in &view.clouds {
        if dust.left == 0 {
            break;
        }
        dust.cloud(mist);
    }
}

#[test]
fn bounded_motes_follow_the_authoritative_radius_and_expiry() {
    use rustcraft_survival::alchemy::Delivery;
    let draw = |r, delay: u64| {
        let mut mesh = vec![];
        let sample = Mist {
            at: [0., 10., 0.],
            radius: r,
            source: Stack::one(BREATH),
        };
        let mut dust = Dust {
            vertices: &mut mesh,
            tick: 100 + delay,
            eye: Vec3::ZERO,
            left: 4096,
        };
        dust.cloud(sample);
        let cloud = dust.vertices.len();
        dust.splash(100, sample.at, sample.source);
        assert_eq!(dust.vertices.len() > cloud, delay < 8);
        assert!(cloud.is_multiple_of(6));
        for v in &dust.vertices[..cloud] {
            assert!(v.pos[0].hypot(v.pos[2]) <= r + 0.06);
            assert_eq!(v.tile & 511, 510);
        }
        let mut limited = vec![];
        let mut cap = Dust {
            vertices: &mut limited,
            tick: 100 + delay,
            eye: Vec3::ZERO,
            left: 10,
        };
        for _ in 0..3 {
            cap.cloud(sample);
        }
        assert_eq!(limited.len(), 60);
        cloud
    };
    for delay in 0..=8 {
        assert!(draw(0.5, delay) < draw(3., delay));
    }
    assert_eq!(color(Stack::one(ICE_BALL)), [85, 117, 207]);
    assert_eq!(trail(Stack::one(SPECTRAL)), [255; 3]);
    assert_eq!(color(Stack::one(SPECTRAL)), [148, 160, 97]);
    assert_eq!(tone(Effect::Resistance), [143, 69, 237]);
    for f in Formula::all() {
        assert_eq!(color(f.stack(Delivery::Lingering)), solution(f));
    }
}
