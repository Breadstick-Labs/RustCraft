//! Measure movement from consecutive visible vehicles. No extra packet
//! fields and no scheduled events survive a missing body or layer change.
use glam::Vec3;
use std::{collections::HashMap, f32::consts::TAU};

struct Track {
    at: Vec3,
    tick: u64,
    pitch: f32,
    gain: f32,
    speed: f32,
}

#[derive(Default)]
pub(super) struct Rolling {
    tracks: HashMap<u64, Track>,
    next: u64,
    cabin: u64,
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
            speed: 0.,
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
            cart.speed = 0.;
            return;
        }
        cart.speed = speed;
        cart.pitch = if speed > 0.01 {
            (cart.pitch + elapsed as f32 * 0.0025).min(1.)
        } else {
            0.
        };
        cart.gain = 0.35 * (speed / 0.5) * (1. - distance / 16.);
    }

    pub(super) fn inside(&mut self, now: u64, feet: Vec3) -> Option<f32> {
        if now < self.cabin {
            return None;
        }
        let cart = self.tracks.values().find(|t| {
            t.tick == now && t.speed > 0.01 && (t.at + Vec3::Y * 0.45).abs_diff_eq(feet, 0.001)
        })?;
        self.cabin = now.saturating_add(2);
        Some(0.75 * (cart.speed / 0.5).min(1.))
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
        use rustcraft_survival::life::Body;
        use rustcraft_voxel::vehicles::VehicleKind;
        let mut life = crate::avatars::Cast::default();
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
        assert_eq!(tone.gain, 0.70);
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

#[derive(Default)]
pub(super) struct Riding {
    phases: HashMap<u64, (u64, crate::machine_art::Rowing)>,
}

impl Riding {
    /// One splash at the catch of each stroke. Keep the strongest pair
    /// of blades when a whole fleet rows in unison.
    pub(super) fn stroke(
        &mut self,
        entities: &[rustcraft_survival::life::ActorView],
        now: u64,
        listener: Vec3,
    ) -> Option<(Vec3, f32)> {
        use rustcraft_survival::life::Body;
        let mut nearest = None;
        let mut range = 16.;
        for e in entities.iter().take(512) {
            let Body::Vehicle(kind, _) = e.body else {
                continue;
            };
            if !kind.boat() || !e.ride().seats.front {
                continue;
            }
            let (tick, phase) = self.phases.entry(e.id).or_insert((now, Default::default()));
            let elapsed = now.saturating_sub(*tick);
            *tick = now;
            if elapsed > 3
                || matches!(
                    e.ride().paddles(),
                    rustcraft_voxel::vehicles::Paddles::Idle
                        | rustcraft_voxel::vehicles::Paddles::Reverse
                )
            {
                *phase = Default::default();
                continue;
            }
            if phase.advance(e.ride().paddles(), elapsed) {
                let at = Vec3::from(e.at);
                let distance = listener.distance(at);
                if distance < range {
                    range = distance;
                    nearest = Some((at, 1. - distance / 16.));
                }
            }
        }
        self.phases.retain(|_, (tick, _)| *tick == now);
        nearest
    }
}

/// A short hollow knock followed by a washed splash or dry scrape.
/// The catch is intentionally sharper than the trailing water.
pub(super) fn paddle(wet: bool, gain: f32, variant: u32) -> Vec<f32> {
    let mut seed = variant.wrapping_mul(0x9e3779b9);
    let pitch = 0.8 + 0.4 * seed as f32 / u32::MAX as f32;
    let mut wash = 0.;
    let mut low = 0.;
    (0..7200)
        .map(|i| {
            let t = i as f32 * pitch / 24_000.;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
            wash += (noise - wash) * if wet { 0.22 } else { 0.69 };
            low += (wash - low) * 0.065;
            let knock = (TAU * 321. * t).sin() * (-84. * t).exp();
            let fade = (i.min(7199 - i) as f32 / 180.).min(1.);
            let tail = if wet {
                let bubble =
                    (TAU * (490. + 1300. * t) * t).sin() * (-62. * (t - 0.067).abs()).exp();
                (0.53 * wash + 0.86 * low + 0.16 * bubble) * (-13. * t).exp()
            } else {
                0.49 * (wash - low) * (0.75 + 0.25 * (TAU * 91. * t).sin()) * (-19. * t).exp()
            };
            gain * fade * (0.21 * knock + tail)
        })
        .collect()
}

pub(super) fn interior(wet: bool, gain: f32, variant: u32) -> Vec<f32> {
    let mut samples = render(0.28, gain, variant ^ 0xc376);
    if wet {
        let mut low = 0.;
        for sample in &mut samples {
            low += 0.047 * (*sample - low);
            *sample = low;
        }
        for (i, s) in samples.iter_mut().rev().take(120).enumerate() {
            *s *= i as f32 / 120.;
        }
    }
    samples
}

#[test]
fn synthesized_paddles_and_cabin_are_bounded_and_tapered() {
    for wet in [false, true] {
        for seed in [0, 1, 2, u32::MAX] {
            for sound in [paddle(wet, 1., seed), interior(wet, 1., seed)] {
                assert_eq!(sound[0], 0.);
                assert_eq!(*sound.last().unwrap(), 0.);
                assert!(sound.iter().all(|s| s.is_finite() && s.abs() < 1.));
                assert!(sound.iter().any(|s| s.abs() > 0.08));
            }
        }
    }
    assert_ne!(paddle(true, 1., 0), paddle(false, 1., 0));
    assert_ne!(interior(true, 1., 0), interior(false, 1., 0));
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn paddle_catch_once_per_stroke_and_inside_only_while_riding() {
    use super::{Audio, Cue};
    use rustcraft_survival::life::Body;
    use rustcraft_voxel::{Block, World, vehicles::VehicleKind};
    let mut life = crate::avatars::Cast::default();
    life.entity(
        [0., 120., 0.],
        Body::Vehicle(VehicleKind::WoodBoat(641), 0.),
        1,
    );
    let (tx, rx) = std::sync::mpsc::sync_channel(16);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut world = World::new(1);
    world.set(0, 119, 0, Block::Water);
    for tick in 0..=21 {
        if tick == 14 {
            world.set(0, 119, 0, Block::BlueIce);
        }
        use rustcraft_voxel::vehicles::{RideState, Seats, VehicleKind};
        life.entities[0].set_ride(RideState::staged(
            VehicleKind::Boat,
            Seats::FRONT,
            tick < 20,
        ));
        for _ in 0..2 {
            audio.ride_sounds(&life.entities, tick, [0., 120., 0.], None, 1., &world);
        }
        if tick == 2 || tick == 18 {
            let tone = rx.try_recv().unwrap();
            assert!(matches!(tone.cue, Cue::Paddle(wet) if wet == (tick == 2)));
            assert_eq!(tone.gain, if tick == 2 { 0.8 } else { 1. });
        }
        assert!(rx.try_recv().is_err());
    }
    life.entities[0].body = Body::Vehicle(VehicleKind::Cart, 0.);
    for tick in 22..=27 {
        let x = (tick - 22) as f32 * 0.5;
        life.entities[0].at[0] = x;
        let feet = [x, 120.45, 0.];
        audio.wildlife(&life.entities, tick, feet, 1., &Default::default());
        audio.ride_sounds(
            &life.entities,
            tick,
            feet,
            (tick < 25).then_some(Vec3::new(x, 121., 0.)),
            1.,
            &world,
        );
        if tick % 2 != 0 {
            assert!(matches!(rx.try_recv().unwrap().cue, Cue::Freight(_)));
        }
        if tick == 23 {
            let tone = rx.try_recv().unwrap();
            assert!(matches!(tone.cue, Cue::InsideCart(false)));
            assert_eq!(tone.gain, 0.75);
        }
        assert!(rx.try_recv().is_err());
    }
}
