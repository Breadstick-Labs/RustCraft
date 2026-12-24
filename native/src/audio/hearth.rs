//! One nearby fire bed drives a quiet, irregular crackle. Independent
//! snaps and a falling hiss distinguish it from dousing or re-ignition.
use super::{Audio, Cue, RATE, TAU};
use rustcraft_voxel::{Block, SOUND_WINDOW, World};

impl Audio {
    pub fn campfires(&mut self, world: &World, feet: [f32; 3], previous: u64, now: u64, gain: f32) {
        if previous >= now || gain <= 0. {
            return;
        }
        // One opportunity per second. Overlapping snapshots share a tick.
        let window = now / 20;
        let seed = world.seed() ^ window.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let at = window * 20 + 4 + (seed ^ (seed >> 31)) % 12;
        if previous >= at || at > now || now - at >= SOUND_WINDOW {
            return;
        }
        let nearest = world
            .lit_campfires_near(feet)
            .map(|p| glam::Vec3::from(p.map(|n| n as f32 + 0.5)).distance_squared(feet.into()))
            .fold(16. * 16., f32::min);
        if nearest < 16. * 16. {
            self.play(Cue::Crackle, gain * (1. - nearest.sqrt() / 16.));
        }
    }

    pub fn campfire_change(&mut self, before: Block, after: Block, gain: f32) {
        if before.campfire_lit() && !after.campfire_lit() {
            self.play(
                Cue::Douse,
                gain * if after.is_waterlogged() { 1. } else { 0.5 },
            );
        } else if !before.campfire_lit() && after.campfire_lit() {
            self.ignite(gain);
        }
    }
}

pub(super) fn render(gain: f32, variant: u32, douse: bool) -> Vec<f32> {
    let mut seed = variant.wrapping_mul(0x9e37_79b9) | 1;
    let pitch = 0.6 + (seed % 8) as f32 * 0.1;
    let length = (RATE * if douse { 0.45 } else { 0.72 / pitch }) as usize;
    let (mut slow, mut fast, mut pop, mut phase) = (0., 0., 0., 0.);
    let mut interval = 550;
    let mut frequency = 0.;
    let mut out = Vec::with_capacity(length);
    for i in 0..length {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = seed as i32 as f32 / i32::MAX as f32;
        let age = i as f32 / (length - 1) as f32;
        slow += 0.045 * (noise - slow);
        fast += (0.75 - age * 0.36) * (noise - fast);
        let sample = if douse {
            let pressure = (age * 50.).min(1.) * (1. - age).powi(2);
            pressure * ((noise - fast) * 0.27 + (fast - slow) * 0.22)
        } else {
            if i == interval {
                interval += 380 + (seed % 4000) as usize;
                frequency = (450. + (seed % 1300) as f32) * pitch;
                phase = 0.;
                pop = 0.05 + 0.11 * noise.abs();
            }
            phase += TAU * frequency / RATE;
            pop *= 0.982;
            let envelope = (age * 12.).min(1.) * ((1. - age) * 7.).min(1.);
            envelope * (0.16 * slow + 0.022 * fast + pop * (phase.sin() + noise))
        };
        out.push(gain * sample);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{ChunkPos, Column, Generator};

    #[test]
    fn hearth_crackles_once_and_stops_in_water() {
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let mut world = World::with_generator(9, Generator::Tall);
        world.install(ChunkPos::at(-1, 0), Column::empty_for(world.generator()));
        for block in [Block::Campfire, Block::SoulCampfire] {
            world.set(-1, -21, 0, block);
            let feet = [-0.5, -20.5, 0.5];
            for tick in 1..20 {
                audio.campfires(&world, feet, tick - 1, tick, 1.);
                audio.campfires(&world, feet, tick, tick, 1.);
                audio.campfires(&world, [-0.5, -20.5, 16.5], tick - 1, tick, 1.);
            }
            assert!(matches!(rx.try_recv().unwrap().cue, Cue::Crackle));
            assert!(rx.try_recv().is_err());
            let wet = block.campfire_pose(0, false, false, true);
            world.set(-1, -21, 0, wet);
            audio.campfire_change(block, wet, 1.);
            assert!(matches!(rx.try_recv().unwrap().cue, Cue::Douse));
            for tick in 1..20 {
                audio.campfires(&world, feet, tick - 1, tick, 1.);
            }
            assert!(rx.try_recv().is_err());
            audio.campfire_change(block.with_campfire_lit(false), block, 1.);
            assert!(matches!(rx.try_recv().unwrap().cue, Cue::Ignite));
        }
    }

    #[test]
    fn hearth_audio_has_quiet_edges_and_varied_snaps() {
        for douse in [false, true] {
            for variant in 0..8 {
                let samples = render(1., variant, douse);
                assert_eq!(samples[0], 0.);
                assert_eq!(*samples.last().unwrap(), 0.);
                let peak = samples.iter().map(|s| s.abs()).fold(0., f32::max);
                assert!((0.05..0.5).contains(&peak));
                assert_ne!(samples, render(1., variant + 1, douse));
            }
        }
    }
}
