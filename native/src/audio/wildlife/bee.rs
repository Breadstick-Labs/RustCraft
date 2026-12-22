//! A short wing tone with softly detuned harmonics. The projectile-like
//! sting uses a separate transient. Each loop covers one listener window.
use super::{Sound, Voice};
use std::f32::consts::TAU;

pub(super) fn render(v: Voice, gain: f32) -> Vec<f32> {
    let speed = (v.seed >> 24) as f32 / 255.;
    let pitch = match v.sound {
        Sound::Motion | Sound::Alarm => (if v.young { 1.54 } else { 0.98 }) + 0.16 * speed,
        Sound::Sting => {
            if v.seed & 1 != 0 {
                1.
            } else {
                0.8
            }
        }
        Sound::Hurt | Sound::Lost => (if v.young { 1.3 } else { 0.8 }) + 0.4 * speed,
        _ => 1.,
    };
    let (ms, start, bend, beat) = match v.sound {
        Sound::Motion => (250, 178., 9., 6.),
        Sound::Alarm => (250, 235., 16., 16.),
        Sound::Pollinate => (375, 186., 68., 8.),
        Sound::Sting => (160, 714., -560., 28.),
        Sound::Lost => (420, 198., -139., 5.),
        _ => (210, 315., -90., 13.),
    };
    let len = ms * 24;
    let mut samples = Vec::with_capacity(len);
    let mut phase = 0.;
    let mut air = 0.;
    let mut drift = 0.;
    let mut random = v.seed;
    for n in 0..len {
        let u = n as f32 / (len - 1) as f32;
        let t = n as f32 / 24000.;
        let flutter = (t * TAU * beat).sin();
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        let grit = (random >> 8) as f32 / 8_388_608. - 1.;
        air += 0.34 * (grit - air);
        drift += 0.016 * (grit - drift);
        let pitch_hz = (start + bend * u + 9. * flutter + 51. * drift) * pitch;
        phase += TAU * pitch_hz / 24000.;
        // Sharp pressure pulses on the downstroke. A softer return and a
        // little turbulence keep the hum rough even in a stationary hover.
        let wing = if v.sound == Sound::Sting {
            (0.46 * phase.sin() + 0.70 * grit) * (1. - u).powi(2)
        } else {
            let stroke = phase.sin();
            let breeze = (phase * 1.98 + 0.3 * flutter).sin();
            let pulse = stroke * stroke * stroke;
            let peak = pulse * pulse;
            (1.05 * pulse + 0.68 * (peak - 0.3125) + 0.35 * breeze + 0.42 * air * (0.4 + peak))
                .clamp(-1.9, 1.9)
        };
        let fade = (u * 18.).min(1.) * ((1. - u) * 12.).min(1.);
        let beat = if v.sound == Sound::Pollinate {
            0.65 + 0.35 * flutter
        } else {
            0.87 + 0.13 * flutter
        };
        samples.push(gain * 0.35 * fade * wing * beat);
    }
    samples
}
