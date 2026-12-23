//! Pig calls use a nasal resonator over a pulsed throat. Seedpods
//! have no voiced reed, just dry shells and escaping gas.
use super::{Band, Creeper, RATE, Sound::*, TAU, Voice, arch, noise};

pub(super) fn render(v: Voice, gain: f32) -> Vec<f32> {
    let pod = v.kind == Creeper;
    let bank = match (v.young, v.seed >> 30) {
        (true, _) => 3,
        (_, code @ 1..=2) => code as usize,
        _ => 0,
    };
    let mut seed = if pod { v.seed } else { v.seed & 0x3fff_ffff };
    let bend = 1. + noise(&mut seed) * 0.085;
    let pitch = bend * if v.young { 1.28 } else { 1. };
    let duration = match v.sound {
        Motion => 0.16,
        Saddle => 0.47,
        Unsaddle => 0.38,
        Hiss => 2.36,
        Lost if pod => 0.98,
        _ if pod => 0.38,
        Eat => [0.53, 0.76, 0.78, 0.48][bank],
        Hurt => [0.28, 0.31, 0.37, 0.29][bank],
        Lost => [0.51, 0.63, 0.47, 0.39][bank],
        _ => [0.31, 0.68, 0.56, 0.46][bank],
    };
    let frames = (duration * RATE) as usize & !1;
    let mut out = Vec::with_capacity(frames + 1);
    let mut phase = 0.;
    let mut flutter = 0.;
    let mut peak = 0.0001_f32;
    let mut energy = 0.;
    let (base, nasal, resonance) = match v.sound {
        Saddle | Unsaddle => (190., 860., 3980.),
        Motion if pod => (163., 430., 2760.),
        Motion => (166., 286., if v.young { 1590. } else { 920. }),
        Hiss => (0., 3440., 4720.),
        _ if pod => (0., 1790., 4960.),
        _ => [
            (92., 680., 1310.),
            (64., 405., 985.),
            (153., 719., 1650.),
            (258., 1160., 2360.),
        ][bank],
    };
    let mut low = Band::new(nasal * pitch, 0.28 * nasal);
    let mut high = Band::new(resonance * pitch, 0.32 * resonance);
    for i in 0..=frames {
        let t = i as f32 / frames as f32;
        let seconds = i as f32 / RATE;
        let air = noise(&mut seed);
        flutter += 0.06 * (air - flutter);
        let value = match v.sound {
            Hiss => {
                // A dry pop opens into a brighter, sustained jet. The
                // sound decays on its own even if the fuse backs off.
                let opening = arch(seconds * 7.);
                let vent = arch(t).sqrt() * (1.14 - 0.83 * t);
                let hiss = low.sample(air) + high.sample(air) * 0.88;
                (hiss + 0.11 * air) * (0.24 * opening + vent) * (1. + flutter)
            }
            Motion | Saddle | Unsaddle => {
                let buckle = v.sound != Motion;
                let gap = match v.sound {
                    Saddle => 0.19,
                    Unsaddle => 0.08,
                    _ => 0.031,
                };
                let hit = arch(seconds * if buckle { 6. } else { 31. });
                let follow = arch((seconds - gap) * if buckle { 4. } else { 18. });
                let pulse = (TAU * base * pitch * seconds).sin();
                let thud = low.sample(air) + pulse * if buckle || pod { 0.22 } else { 0.94 };
                let scrape = high.sample(air);
                hit * thud + follow * (0.47 * thud + scrape * if buckle { 1. } else { 0.24 })
            }
            _ if pod => {
                let rattle = 0.72 + 0.28 * (seconds * TAU * (18. - 8. * t)).cos();
                let hiss = high.sample(air);
                let crack = low.sample(air);
                let attack = (seconds * 115.).min(1.);
                let tail = if v.sound == Lost { 1. - t * t } else { 1. - t };
                (crack + 1.7 * hiss) * rattle * attack * tail
            }
            _ => {
                let (u, accent) = match v.sound {
                    Eat => ((t * 3.).fract(), 1. - 0.52 * t),
                    Idle if bank != 0 => ((t * 2.).fract(), if t < 0.5 { 1. } else { 0.73 }),
                    _ => (t, 1.),
                };
                let tone = match v.sound {
                    Lost => 2.18 - 1.49 * t,
                    Hurt => 1.30 + 0.47 * arch(t * 1.43),
                    Eat => 0.91 + 0.12 * u,
                    _ => 0.74 + 0.54 * arch(u),
                };
                phase = (phase + base * bend * tone * (1. + 0.17 * flutter) / RATE).fract();
                let valve = arch(phase * 3.4);
                let rasp = if v.sound == Eat { 0.57 } else { 0.19 };
                let source = valve + air * (rasp + 0.22 * valve);
                let grunt = low.sample(source);
                let nose = high.sample(source);
                let bite = if v.sound == Eat {
                    0.28 * air * arch(6. * u)
                } else {
                    0.
                };
                let pressure = arch(u) * (1.32 - 0.77 * u);
                (pressure * (grunt + nose * (0.37 + 0.27 * u) + 0.12 * (TAU * phase).sin()) + bite)
                    * accent
            }
        };
        let sample = value * (i.min(frames - i) as f32 / 64.).min(1.);
        out.push(sample);
        peak = peak.max(sample.abs());
        energy += sample * sample;
    }
    let rms = (energy / out.len() as f32).sqrt();
    let level = gain * (0.235 / peak).min(0.055 / rms.max(0.0001));
    out.iter_mut().for_each(|s| *s *= level);
    out
}
