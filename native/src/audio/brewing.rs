//! A completed batch has a rising run of bubbles. A working cleric
//! taps two glass necks. Both use the player's ordinary effects mix.
use super::{Audio, Cue};
use rustcraft_survival::life::{BrewingView, StandSound};
use std::f32::consts::TAU;

impl Audio {
    pub fn brewing(
        &mut self,
        view: &BrewingView,
        previous: u64,
        now: u64,
        feet: [f32; 3],
        volume: f32,
    ) {
        if !volume.is_finite() || volume <= 0. {
            return;
        }
        for sound in [StandSound::Batch, StandSound::Cleric] {
            let gain = volume * view.gain(sound, previous, now, feet);
            if gain > 0. {
                self.play(Cue::Brewing(sound), gain);
            }
        }
    }
}

pub(super) fn render(cue: StandSound, gain: f32, variant: u32) -> Vec<f32> {
    const RATE: usize = 24_000;
    let pitch = match cue {
        StandSound::Batch => 1.,
        StandSound::Cleric => 0.8 + 0.4 * (variant % 23) as f32 / 22.,
    };
    let voices: &[(usize, f32, f32, f32)] = match cue {
        // Offset in milliseconds, starting pitch, upward sweep and decay.
        StandSound::Batch => &[
            (0, 249., 2230., 20.),
            (84, 345., 2720., 25.),
            (133, 369., 3080., 26.),
            (228, 280., 3460., 21.),
            (338, 567., 2570., 21.),
            (391, 657., 1810., 22.),
        ],
        StandSound::Cleric => &[(0, 1370., -14., 18.), (138, 1683., -25., 16.)],
    };
    let mut out = vec![0_f32; RATE * 7 / 10];
    for &(onset, hz, sweep, decay) in voices {
        for (i, sample) in out[onset * RATE / 1000..].iter_mut().enumerate() {
            let time = i as f32 / RATE as f32;
            let amp = (1. - (-700. * time).exp()) * (-decay * time).exp();
            let phase = TAU * pitch * time * (hz + 0.5 * sweep * time);
            *sample += 0.31 * gain * amp * (phase.sin() + 0.21 * (2.05 * phase).sin());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_distinct_bounded_cues_respect_gain_and_cleric_pitch() {
        let mut sounds = Vec::new();
        for kind in [StandSound::Batch, StandSound::Cleric] {
            let first = render(kind, 1., 0);
            let last = render(kind, 1., 22);
            assert_eq!(first.len(), 16_800);
            assert!(first.iter().all(|v| v.is_finite() && v.abs() < 1.));
            assert!(first.iter().any(|v| v.abs() > 0.18));
            assert!(first.last().unwrap().abs() < 0.001);
            assert_eq!(first == last, kind == StandSound::Batch);
            let quieter = render(kind, 0.5, 0);
            assert!(
                first
                    .iter()
                    .zip(quieter)
                    .all(|(v, quiet)| (*v * 0.5 - quiet).abs() < 1e-5)
            );
            assert!(render(kind, 0., 0).iter().all(|&v| v == 0.));
            sounds.push(first);
        }
        assert_ne!(sounds[0], sounds[1]);
    }
}
