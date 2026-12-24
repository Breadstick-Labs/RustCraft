//! Flying companions use the stride interpolator for a reversible grip
//! or roost, independent of the wing clock and of navigation.
use super::*;
use crate::terrain::Vertex;
use rustcraft_survival::{Stack, life::Creature};
use std::f32::consts::TAU;

fn spin(beat: u8) -> f32 {
    (f32::from(beat.min(15)) / 15.) * (2. * TAU)
}

impl Motion {
    pub(super) fn flight(
        &mut self,
        instance: &mut Instance,
        e: &Entity,
        prior: Option<(&Self, Gaze)>,
        elapsed: f32,
        kind: Creature,
    ) -> u32 {
        let active = e.health > 0 && e.fleece & 1 != 0;
        let target = if active { 1_f32 } else { 0. };
        let from = prior.map_or(target, |(m, _)| m.phase);
        let step = elapsed * 0.2;
        self.phase = from + (target - from).clamp(-step, step);
        instance.look[3] = from;
        instance.stride = self.phase;
        if kind == Creature::Bat {
            return 21;
        }

        // A record starts two turns in fifteen ticks, once every 55.
        // Leave the path heading alone. Interpolate through the seam,
        // including a skipped packet or an early stop during a turn.
        let previous = prior.map_or(0, |(_, g)| g.dance);
        let beat = if e.health > 0 && e.fleece & 4 != 0 {
            (previous + elapsed as u8) % 55
        } else {
            0
        };
        if let Some(gaze) = &mut self.gaze {
            gaze.dance = beat;
        }
        let angle = spin(beat);
        if prior.is_some() {
            let delta = spin(previous) - angle;
            instance.look[0] += delta.sin().atan2(delta.cos());
        }
        instance.turn(-angle);
        20
    }

    fn palms(&self, id: u64) -> (Vec3, f32) {
        let gaze = self.gaze.expect("sampled Allay pose");
        let yaw = self.heading.x.atan2(self.heading.y) + spin(gaze.dance);
        let beat = gaze.tick.wrapping_add(id.wrapping_mul(7)) % 20;
        let bob = 0.041 * (beat as f32 * TAU / 10.).sin();
        let reach = 0.112 + self.phase * 0.028;
        let center = Vec3::new(
            reach * yaw.sin(),
            0.143 + self.phase * 0.034 + bob,
            -reach * yaw.cos(),
        );
        (center, yaw)
    }

    /// Fit the actual public sample between both hands, including blocks,
    /// upright item sprites and variant-specific art. Never draw the cargo.
    pub(in crate::renderer) fn carry(
        &self,
        out: &mut Vec<Vertex>,
        stack: Stack,
        id: u64,
        last: Option<&Self>,
    ) -> Vec3 {
        let (center, yaw) = self.palms(id);
        let first = out.len();
        crate::avatars::miniature(out, [0.; 3], 0., stack);
        let mesh = &mut out[first..];
        let (lo, hi) = mesh.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), v| {
                let p = Vec3::from(v.pos);
                (lo.min(p), hi.max(p))
            },
        );
        let mid = (lo + hi) * 0.5;
        let scale = 0.133 / (hi - lo).max_element().max(0.01);
        let turn = glam::Quat::from_rotation_y(-yaw);
        for v in mesh {
            let local = (Vec3::from(v.pos) - mid) * scale;
            v.pos = (Vec3::from(self.at) + center + turn * local).to_array();
        }
        last.filter(|m| m.gaze.is_some())
            .map_or(Vec3::ZERO, |m| m.palms(id).0 - center)
    }
}

#[test]
fn a_courier_lifts_the_sample_and_spins_without_changing_course() {
    let mut life = rustcraft_survival::life::Life::default();
    life.entity([2., 6., -8.], Body::Creature(Creature::Allay), 20);
    let mut e = life.entities.pop().unwrap();
    let mut prior = None;
    let mut old = Vec2::Y;
    for tick in (0..12).chain([11, 12, 14, 15, 17, 55, 56, 57, 58, 59, 60, 62, 64]) {
        e.fleece = if tick == 0 || tick > 59 { 0 } else { 5 };
        let (mut m, mut i) = Motion::sample(prior, e.at, 20, tick, 107);
        i.react(&e);
        m.watch(&mut i, prior.as_ref(), &e, tick);
        assert_eq!(i.lighting & 511, 107);
        assert_eq!(i.lighting >> 22 & 31, 20);
        assert_eq!(m.heading, Vec2::Y);
        let angle = i.facing[0].atan2(i.facing[1]);
        let previous = angle + i.look[0];
        if tick != 55 {
            assert!(Vec2::new(previous.sin(), previous.cos()).distance(old) < 0.0001);
        }
        old = Vec2::from(i.facing);
        let lift = if tick < 5 {
            tick as f32 / 5.
        } else {
            (64 - tick).min(5) as f32 / 5.
        };
        assert!((i.stride - lift).abs() < 0.001);
        if tick <= 17 {
            let expected = spin(tick as u8);
            assert!(old.distance(Vec2::new(expected.sin(), expected.cos())) < 0.0001);
        }
        if e.fleece != 0 {
            for stack in [
                Stack::one(264),
                Stack::one(1),
                Stack {
                    meta: 10,
                    ..Stack::one(35)
                },
            ] {
                let mut out = Vec::new();
                let offset = m.carry(&mut out, stack, e.id, prior.as_ref());
                let center = m.palms(e.id).0;
                assert!(offset.is_finite() && !out.is_empty());
                for v in out {
                    let local = Vec3::from(v.pos) - Vec3::from(e.at);
                    assert!(local.distance(center) < 0.12 && local.is_finite());
                }
            }
        }
        prior = Some(m);
    }
}

#[test]
fn roost_grips_and_releases_without_restarting_on_a_repeated_tick() {
    let mut life = rustcraft_survival::life::Life::default();
    life.entity([0.; 3], Body::Creature(Creature::Bat), 6);
    let mut e = life.entities.pop().unwrap();
    let mut prior = None;
    for (tick, state, expected) in [
        (0, 1, 1.),
        (1, 0, 0.8),
        (1, 0, 0.8),
        (3, 0, 0.4),
        (4, 1, 0.6),
        (6, 1, 1.),
        (19, 0, 0.),
    ] {
        e.fleece = state;
        let (mut m, mut i) = Motion::sample(prior, e.at, 6, tick, 131);
        m.watch(&mut i, prior.as_ref(), &e, tick);
        assert_eq!(i.lighting >> 22 & 31, 21);
        assert!((i.stride - expected).abs() < 0.0001);
        prior = Some(m);
    }
}

#[test]
fn a_dolphin_tracks_the_arc_then_levels_out_without_pitching_across_a_cut() {
    for young in [false, true] {
        let mut life = rustcraft_survival::life::Life::default();
        let k = Creature::Dolphin;
        life.entity(
            [0.; 3],
            if young {
                Body::Young(k)
            } else {
                Body::Creature(k)
            },
            10,
        );
        let mut e = life.entities.pop().unwrap();
        let mut prior: Option<Motion> = None;
        for tick in (0..=25).chain([25, 26, 28, 29, 40]) {
            let h = if tick == 40 { 8. } else { e.stage_breach(tick) };
            e.at = [0., h, -(tick as f32) * 0.29];
            let (mut m, mut i) = Motion::sample(prior, e.at, 10, u64::from(tick), 107);
            i.react(&e);
            m.watch(&mut i, prior.as_ref(), &e, u64::from(tick));
            assert_eq!((i.lighting >> 22) & 31, if young { 18 } else { 2 });
            if let Some(prev) = prior.filter(|_| tick != 40) {
                assert_eq!(prev.phase, i.look[3]);
                assert!((i.stride - prev.phase).abs() <= 0.431);
            }
            match tick {
                4 => assert!(i.stride > 0.8),
                13 => assert!(i.stride < -0.8),
                23.. => assert_eq!(i.stride, 0.),
                _ => {}
            }
            prior = Some(m);
        }
    }
}
