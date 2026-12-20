//! Measure movement from consecutive visible vehicles. No extra packet
//! fields and no scheduled events survive a missing body or layer change.
use glam::Vec3;
use std::{collections::HashMap, f32::consts::TAU};

struct Track {
    at: Vec3,
    tick: u64,
    pitch: f32,
    gain: f32,
}

#[derive(Default)]
pub(super) struct Rolling {
    tracks: HashMap<u64, Track>,
    next: u64,
}

impl Rolling {
    pub(super) fn hear(&mut self, id: u64, now: u64, listener: Vec3, at: Vec3) {
        let distance = listener.distance(at);
        if !distance.is_finite() || distance >= 16. {
            return;
        }
        let cart = self.tracks.entry(id).or_insert(Track {
            at,
            tick: now,
            pitch: 0.,
            gain: 0.,
        });
        let elapsed = now.saturating_sub(cart.tick);
        if elapsed == 0 {
            return;
        }
        let movement = at - cart.at;
        let speed = movement.x.hypot(movement.z) / elapsed as f32;
        cart.tick = now;
        cart.at = at;
        // Ignore discontinuities (including teleport and remapped ids).
        if speed > 0.5 || movement.y.abs() > elapsed as f32 {
            cart.pitch = 0.;
            cart.gain = 0.;
            return;
        }
        cart.pitch = if speed > 0.01 {
            (cart.pitch + elapsed as f32 * 0.0025).min(1.)
        } else {
            0.
        };
        cart.gain = 0.35 * (speed / 0.5) * (1. - distance / 16.);
    }

    pub(super) fn mix(&mut self, now: u64) -> Option<(f32, f32)> {
        if self.tracks.is_empty() {
            return None;
        }
        // Sum the energy of all audible wheels into one bounded sound.
        // A busy loading dock cannot queue a separate tone for every cart.
        let (mut energy, mut pitch) = (0., 0.);
        self.tracks.retain(|_, t| {
            if t.tick != now {
                return false;
            }
            let weight = t.gain * t.gain;
            energy += weight;
            pitch += t.pitch * weight;
            true
        });
        if energy <= f32::EPSILON || now < self.next {
            return None;
        }
        self.next = now.saturating_add(2);
        Some((pitch / energy, energy.sqrt().min(1.)))
    }
}

/// A pair of wheel joints above a low, brushed metal rumble. The ends
/// of each two-tick window taper to zero even if the cart disappears.
pub(super) fn render(pitch: f32, gain: f32, variant: u32) -> Vec<f32> {
    let mut seed = variant.wrapping_add(1);
    let mut noise = 0.;
    let freq = 67. + 83. * pitch;
    (0..2400)
        .map(|i| {
            let t = i as f32 / 24_000.;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            noise = 0.82 * noise + 0.18 * (seed as f32 / u32::MAX as f32 * 2. - 1.);
            let fade = ((i.min(2399 - i)) as f32 / 120.).min(1.);
            let joint = 0.20 * (TAU * freq * 7.1 * t).sin() * (-108. * (t % 0.05)).exp();
            gain * fade * (0.16 * (TAU * freq * t).sin() + 0.53 * noise + joint)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_roll_tracks_speed_pitch_and_real_distance_without_ghost_tones() {
        let mut r = Rolling::default();
        let here = Vec3::ZERO;
        for id in 1..=3 {
            r.hear(id, 0, here, Vec3::new(-0.5, 0., 0.));
        }
        assert!(r.mix(0).is_none());
        r.hear(1, 1, here, here);
        r.hear(2, 1, here, Vec3::new(-0.5, 0., 0.));
        r.hear(3, 1, here, Vec3::new(16., 0., 0.));
        let (pitch, gain) = r.mix(1).unwrap();
        assert_eq!((pitch, gain), (0.0025, 0.35));
        assert_eq!(r.tracks.len(), 2);
        assert!(r.mix(1).is_none());
        r.hear(1, 3, here, Vec3::new(0.5, 0., 0.));
        r.hear(2, 3, here, Vec3::new(0., 0., 0.));
        let (high, pair) = r.mix(3).unwrap();
        assert!(high > pitch && pair > 0.175 && pair < gain);
        r.hear(1, 5, here, Vec3::new(1.5, 0., 0.));
        assert!(r.mix(5).unwrap().1 > pair);
        assert_eq!(r.tracks.len(), 1);
        assert!(r.mix(6).is_none());
        assert!(r.tracks.is_empty());
        r.hear(1, 7, here, Vec3::new(3., 0., 0.));
        assert!(r.mix(7).is_none());
        r.hear(1, 9, here, Vec3::new(6., 0., 0.));
        assert!(r.mix(9).is_none());
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn dimension_reset_and_disappearing_carts_leave_no_queued_motion() {
        use crate::audio::{Audio, Cue};
        use rustcraft_survival::life::{Body, Life};
        use rustcraft_voxel::vehicles::VehicleKind;
        let mut life = Life::default();
        for kind in [
            VehicleKind::Cart,
            VehicleKind::ChestCart,
            VehicleKind::FurnaceCart,
            VehicleKind::HopperCart { enabled: false },
        ] {
            life.entity([-0.5, 0., 0.], Body::Vehicle(kind, 0.), 1);
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(16);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let view = Default::default();
        audio.wildlife(&life.entities, 1, [0.; 3], 1., &view);
        for e in &mut life.entities {
            e.at[0] = 0.;
        }
        audio.wildlife(&life.entities, 2, [0.; 3], 1., &view);
        let tone = rx.try_recv().unwrap();
        assert!(matches!(tone.cue, Cue::Freight(_)));
        assert_eq!(tone.gain, 0.35);
        assert!(rx.try_recv().is_err());
        audio.reset_wildlife();
        for e in &mut life.entities {
            e.at[0] = 0.5;
        }
        audio.wildlife(&life.entities, 4, [0.; 3], 1., &view);
        audio.wildlife(&[], 5, [0.; 3], 1., &view);
        audio.wildlife(&life.entities, 6, [0.; 3], 1., &view);
        for e in &mut life.entities {
            e.at[0] = 0.75;
        }
        audio.wildlife(&life.entities, 7, [0.; 3], 0., &view);
        audio.wildlife(&life.entities, 8, [0.; 3], 1., &view);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn wheel_joints_are_bounded_audible_and_tapered() {
        let a = render(0., 1., 2);
        let b = render(1., 1., 2);
        assert_eq!(a.len(), 2400);
        assert_eq!(a[0], 0.);
        assert_eq!(*a.last().unwrap(), 0.);
        assert_ne!(a, b);
        assert!(a.iter().all(|s| s.is_finite() && s.abs() < 1.));
        assert!(a.iter().any(|s| s.abs() > 0.1));
        assert!(render(0.25, 0., 0).iter().all(|s| *s == 0.));
    }
}
