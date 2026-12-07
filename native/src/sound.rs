//! Short original percussion sounds, synthesized from the confirmed player state.
use rodio::{OutputStream, OutputStreamBuilder, buffer::SamplesBuffer};
use rustcraft::expedition::Explorer;
use std::{
    cell::OnceCell,
    f32::consts::TAU,
    time::{Duration, Instant},
};

const RATE: u32 = 24_000;
const FULL_AIR: u32 = 240;

#[derive(Clone, Copy)]
enum Cue {
    Cut(usize),
    Set(usize),
    Footstep,
    Splash,
    Damage,
    Respawn,
}

/// Frequency in Hz, noise mix and decay time in seconds for each material.
const MATERIAL: [(f32, f32, f32); 7] = [
    (380., 0.52, 0.037),
    (173., 0.78, 0.032),
    (244., 0.96, 0.041),
    (490., 0.84, 0.043),
    (1230., 0.18, 0.068),
    (274., 0.44, 0.047),
    (1580., 0.09, 0.10),
];

fn samples(cue: Cue, variant: u32) -> Vec<f32> {
    let (base, grit, decay, bend) = match cue {
        Cue::Cut(slot) => {
            let (f, g, d) = MATERIAL[slot];
            (f, g, d, 1.05)
        }
        Cue::Set(slot) => {
            let (f, g, d) = MATERIAL[slot];
            (f * 0.52, g * 0.69, d * 0.72, 0.72)
        }
        Cue::Footstep => (117., 0.85, 0.021, 0.85),
        Cue::Splash => (340., 0.82, 0.075, 1.8),
        Cue::Damage => (102., 0.31, 0.075, 0.48),
        Cue::Respawn => (361., 0.035, 0.16, 1.48),
    };
    let duration = decay * 5.0;
    let pitch = base * (0.96 + 0.08 * (variant % 41) as f32 / 40.);
    let mut rng = variant.wrapping_mul(0x85ebca6b).wrapping_add(1);
    let (mut phase, mut previous_noise) = (0.0_f32, 0.0_f32);
    (0..(duration * RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (rng >> 8) as f32 / (1u32 << 23) as f32 - 1.;
            let grain = (noise - previous_noise) * 0.47;
            previous_noise = noise;
            phase += TAU * pitch * (1. + (bend - 1.) * t / duration) / RATE as f32;
            let ring = 0.68 * phase.sin() + 0.32 * (2.71 * phase).sin();
            let envelope = (t / 0.0025).min(1.) * (-t / decay).exp();
            0.21 * envelope * (ring * (1. - grit) + grain * grit)
        })
        .collect()
}

#[derive(Default)]
pub struct Sound {
    output: OnceCell<Option<OutputStream>>,
    previous: Option<Explorer>,
    stride: f32,
    last_damage: Option<Instant>,
    sequence: u32,
    muted: bool,
}

impl Sound {
    pub fn toggle(&mut self) {
        self.muted = !self.muted;
    }

    pub fn observe(&mut self, current: Option<Explorer>) {
        let previous = std::mem::replace(&mut self.previous, current);
        let (Some(before), Some(after)) = (previous, current) else {
            self.stride = 0.;
            return;
        };
        if self.muted {
            return;
        }
        let cue = if after.deaths != before.deaths {
            self.stride = 0.;
            Some(Cue::Respawn)
        } else if let Some(slot) =
            (0..MATERIAL.len()).find(|&i| after.inventory[i] != before.inventory[i])
        {
            Some(if after.inventory[slot] > before.inventory[slot] {
                Cue::Cut(slot)
            } else {
                Cue::Set(slot)
            })
        } else if before.breath == FULL_AIR && after.breath < FULL_AIR {
            Some(Cue::Splash)
        } else if after.health < before.health
            && self
                .last_damage
                .is_none_or(|last| last.elapsed() >= Duration::from_millis(450))
        {
            self.last_damage = Some(Instant::now());
            Some(Cue::Damage)
        } else {
            if after.breath == FULL_AIR && (after.y - before.y).abs() < 0.25 {
                self.stride += (after.x - before.x).abs();
            }
            (self.stride >= 4.).then(|| {
                self.stride = 0.;
                Cue::Footstep
            })
        };
        if let Some(cue) = cue {
            let stream = self.output.get_or_init(|| {
                let mut output = OutputStreamBuilder::open_default_stream().ok()?;
                output.log_on_drop(false);
                Some(output)
            });
            if let Some(device) = stream {
                self.sequence = self.sequence.wrapping_add(1);
                device
                    .mixer()
                    .add(SamplesBuffer::new(1, RATE, samples(cue, self.sequence)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn material_strikes_have_distinct_bounded_waveforms() {
        let stone = samples(Cue::Cut(0), 0);
        for slot in 0..MATERIAL.len() {
            let strike = samples(Cue::Cut(slot), 0);
            assert!(strike.iter().all(|s| s.is_finite() && s.abs() <= 0.22));
            assert!(strike.iter().any(|s| s.abs() > 0.01));
            assert_ne!(strike, samples(Cue::Set(slot), 0));
            if slot > 0 {
                assert_ne!(strike, stone);
            }
        }
    }
}
