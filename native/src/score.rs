//! "Copper Lake" — a rolling eight-bar figure with two alternating answers.
//! Voices overlap across the loop seam. No sample allocation on the mixer thread.
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

#[derive(Clone, Default)]
pub struct Fader(Arc<AtomicU32>);
impl Fader {
    pub fn gain(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub fn set(&self, gain: f32) {
        self.0
            .store(gain.clamp(0., 1.).to_bits(), Ordering::Relaxed);
    }
}
#[derive(Default, Clone, Copy)]
struct Voice {
    phase: f32,
    step: f32,
    level: f32,
    decay: f32,
    attack: f32,
    pan: f32,
}
const RATE: u32 = 24000;
const STEP: u32 = 9600;
pub struct Lake {
    fader: Fader,
    gain: f32,
    sample: u32,
    right: Option<f32>,
    voices: [Voice; 24],
    cursor: usize,
}
impl Lake {
    pub fn new(fader: Fader) -> Self {
        Self {
            fader,
            gain: 0.,
            sample: 0,
            right: None,
            voices: Default::default(),
            cursor: 0,
        }
    }
    fn strike(&mut self, key: u8, level: f32, seconds: f32, pan: f32) {
        let hz = 440. * 2_f32.powf((key as f32 - 69.) / 12.);
        self.voices[self.cursor] = Voice {
            phase: 0.,
            step: std::f32::consts::TAU * hz / RATE as f32,
            level,
            decay: (-1. / (seconds * RATE as f32)).exp(),
            attack: 1.,
            pan,
        };
        self.cursor = (self.cursor + 1) % self.voices.len();
    }
    fn beat(&mut self, n: usize) {
        const CHORDS: [[u8; 5]; 8] = [
            [38, 50, 57, 64, 66],
            [35, 50, 54, 57, 62],
            [31, 47, 54, 57, 62],
            [33, 49, 52, 59, 64],
            [35, 47, 54, 62, 66],
            [30, 45, 52, 57, 61],
            [31, 47, 50, 57, 59],
            [33, 45, 52, 59, 62],
        ];
        let c = CHORDS[n / 8 % 8];
        let step = n % 8;
        if step == 0 {
            self.strike(c[0], 0.15, 1.22, 0.47);
        }
        let index = [1, 2, 3, 0, 4, 2, 0, 3][step];
        if index != 0 && (step != 7 || (n / 8).is_multiple_of(2)) {
            self.strike(c[index], 0.105, 0.69, 0.24 + 0.11 * index as f32);
        }
        if step == 3 || step == 6 {
            let tune = [
                73, 69, 71, 0, 69, 66, 64, 0, 66, 69, 73, 76, 71, 69, 64, 0, 78, 76, 73, 0, 71, 69,
                73, 76, 78, 73, 69, 66, 71, 69, 0, 0,
            ];
            let key = tune[(n / 8 * 2 + usize::from(step == 6)) % 32];
            if key > 0 {
                self.strike(key, 0.11, 0.91, 0.61);
            }
        }
    }
}
impl Iterator for Lake {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let target = self.fader.gain();
        self.gain += (target - self.gain) * 0.00024;
        if self.gain < 0.00001 && target == 0. {
            self.right = Some(0.);
            return Some(0.);
        }
        if self.sample.is_multiple_of(STEP) {
            self.beat((self.sample / STEP) as usize);
        }
        self.sample = (self.sample + 1) % (128 * STEP);
        let (mut l, mut r) = (0., 0.);
        for v in &mut self.voices {
            if v.level < 0.0001 {
                continue;
            }
            let wave = v.phase.sin() + 0.21 * (2. * v.phase).sin() + 0.055 * (3. * v.phase).sin();
            let a = wave * v.level * (1. - v.attack);
            l += a * (1. - v.pan);
            r += a * v.pan;
            v.phase += v.step;
            if v.phase > std::f32::consts::TAU {
                v.phase -= std::f32::consts::TAU;
            }
            v.level *= v.decay;
            v.attack *= 0.996;
        }
        // Keep the default 35% level audible on laptop speakers, with room
        // for menu clicks when the music slider is at its maximum.
        let gain = self.gain * 2.25;
        self.right = Some(r * gain);
        Some(l * gain)
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl rodio::Source for Lake {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}
#[test]
fn score_loops_without_clipping_and_fades_to_silence() {
    let f = Fader::default();
    let mut lake = Lake::new(f.clone());
    assert_eq!(lake.next(), Some(0.));
    f.set(1.);
    let mut peak = 0_f32;
    let mut energy = 0_f64;
    let samples = STEP * 260;
    for v in lake.by_ref().take(samples as usize) {
        assert!(v.is_finite());
        peak = peak.max(v.abs());
        energy += f64::from(v).powi(2);
    }
    let rms = (energy / f64::from(samples)).sqrt();
    assert!((0.07..0.14).contains(&rms));
    assert!((0.25..0.72).contains(&peak));
    f.set(0.);
    assert_eq!(lake.nth(110000), Some(0.));
}
