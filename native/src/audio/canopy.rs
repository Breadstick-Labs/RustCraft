//! A quiet breath of wind and two distant wood resonances. Sharing a single
//! window across nearby strands keeps a dense canopy at the same level.
use super::{Audio, Cue, TAU};
use rustcraft_voxel::{SOUND_WINDOW, World};

pub(super) fn scheduled(seed: u64, now: u64) -> u64 {
    // One opportunity per 30 seconds at 20 Hz. Jitter the middle 20 seconds
    // so two neighboring windows never sound back to back.
    let window = now / 600;
    let mut bits = seed ^ window.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (window * 600).saturating_add(100 + (bits ^ (bits >> 31)) % 400)
}

impl Audio {
    pub fn canopy(&mut self, world: &World, feet: [f32; 3], previous: u64, now: u64, sound: f32) {
        if sound <= 0. || previous >= now {
            return;
        }
        let at = scheduled(world.seed(), now);
        if previous >= at || at > now || now - at >= SOUND_WINDOW {
            return;
        }
        let nearest = world
            .pale_moss_near(feet)
            .map(|p| {
                p.into_iter()
                    .zip(feet)
                    .map(|(n, x)| (n as f32 + 0.5 - x).powi(2))
                    .sum::<f32>()
            })
            .fold(16. * 16., f32::min);
        if nearest < 16. * 16. {
            self.play(Cue::Canopy, sound * (1. - nearest.sqrt() / 16.));
        }
    }
}

pub(super) fn render(gain: f32, variant: u32) -> Vec<f32> {
    const RATE: f32 = 24_000.;
    let voice = variant % 15;
    let pitch = [91., 108., 122., 143., 168.][voice as usize % 5];
    let overtone = [1.49, 2.03, 2.52][voice as usize / 5];
    let step = pitch * TAU / RATE;
    let mut a = (0., 1.);
    let mut b = (0., 1.);
    let mut bits = voice.wrapping_add(1);
    let (mut air, mut low) = (0., 0.);
    let length = 32_000 + 872 * voice as usize;
    // Rotate two unit vectors. Keep trigonometry outside the sample loop
    // on browser builds, where synthesis runs on the event thread.
    let oscillator = |angle: f32| {
        let (s, c) = angle.sin_cos();
        move |v: &mut (f32, f32)| {
            *v = (v.0 * c + v.1 * s, v.1 * c - v.0 * s);
            v.0
        }
    };
    let base = oscillator(step);
    let upper = oscillator(step * overtone);
    (0..length)
        .map(|i| {
            let phase = i as f32 / (length - 1) as f32;
            let envelope = 4. * phase * (1. - phase);
            bits = bits.wrapping_mul(1664525).wrapping_add(1013904223);
            air += 0.08 * (bits as i32 as f32 / i32::MAX as f32 - air);
            low += 0.025 * (air - low);
            let creak = base(&mut a) * (1. - phase) + upper(&mut b) * 0.48 * phase;
            gain * envelope * envelope * (0.11 * (air - low) + 0.072 * creak)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Block, Generator};

    #[test]
    fn each_canopy_voice_fades_to_silence_and_obeys_volume() {
        let mut voices = std::collections::HashSet::new();
        for n in 0..15 {
            let full = render(1., n);
            let quiet = render(0.5, n);
            assert_eq!(full.first(), Some(&0.));
            assert_eq!(full.last(), Some(&0.));
            assert!(full.iter().any(|x| x.abs() > 0.02));
            assert!(
                full.iter()
                    .zip(quiet)
                    .all(|(&x, q)| x.abs() < 0.16 && x * 0.5 == q)
            );
            assert!(
                voices.insert(
                    full.into_iter()
                        .map(|x| (x * 32767.) as i16)
                        .collect::<Vec<_>>()
                )
            );
        }
        assert_eq!(render(1., 15), render(1., 0));
    }

    #[test]
    fn only_one_nearby_attached_strand_sounds_on_a_fresh_tick() {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let mut w = World::with_generator(5, Generator::End);
        let now = scheduled(w.seed(), 0);
        assert!((100..500).contains(&now));
        let near = [15.5, 114.5, 0.5];
        let far = [15.5, 98.5, 0.5];
        w.set(15, 114, 0, Block::PaleHangingMoss);
        w.set(15, 115, 0, Block::Planks);
        audio.canopy(&w, near, now - 1, now, 1.);
        w.set(15, 115, 0, Block::StrippedPaleOakWoodX);
        w.set(16, 114, 0, Block::PaleHangingMoss);
        w.set(16, 115, 0, Block::PlacedPaleOakLeaves);
        audio.canopy(&w, near, now - 1, now, 0.);
        audio.canopy(&w, near, now, now, 1.);
        audio.canopy(&w, near, now - 1, now + SOUND_WINDOW, 1.);
        audio.canopy(&w, far, now - 1, now, 1.);
        assert!(rx.try_recv().is_err());
        audio.canopy(&w, near, now - 1, now + 3, 0.75);
        let tone = rx.try_recv().unwrap();
        assert!(matches!(tone.cue, Cue::Canopy));
        assert_eq!(tone.gain, 0.75);
        audio.canopy(&w, near, now + 3, now + 4, 1.);
        assert!(rx.try_recv().is_err());
        audio.canopy(&w, [15.5, 106.5, 0.5], now - 1, now, 1.);
        assert_eq!(rx.try_recv().unwrap().gain, 0.5);
    }
}
