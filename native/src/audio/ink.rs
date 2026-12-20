//! A wet impact followed by two small droplets. The glow sac rings higher.
use super::{RATE, TAU};
pub(super) fn splotch(glow: bool, gain: f32, variant: u32) -> Vec<f32> {
    let pitch = if glow {
        [1., 0.95, 1.05]
    } else {
        [0.85, 0.88, 0.90]
    }[(variant % 3) as usize];
    let mut seed = variant.wrapping_mul(317).wrapping_add(83);
    let mut noise = 0.;
    let base = if glow { 408. } else { 291. };
    (0..(RATE * 0.32) as usize)
        .map(|i| {
            let t = i as f32 * pitch / RATE;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let random = (seed >> 8) as f32 / 8388608. - 1.;
            noise += (random - noise) * 0.54;
            let mut wet = 0.;
            for (onset, mult, weight) in [(0., 1., 1.), (0.034, 1.53, 0.56), (0.081, 2.11, 0.29)] {
                let u = t - onset;
                if u > 0. {
                    let phase = TAU * base * mult * (u * 0.52 + 0.005 * (1. - (-138. * u).exp()));
                    let pulse = (1. - (-930. * u).exp()) * (-36. * u).exp();
                    wet += weight * pulse * (0.65 * noise + 0.35 * phase.sin());
                }
            }
            gain * 0.42 * wet * ((0.26 - t) * 100.).clamp(0., 1.)
        })
        .collect()
}
