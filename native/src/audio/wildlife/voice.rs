//! A small source-filter synthesizer. A soft valve pulse and turbulent air
//! excite two resonances. Changing the resonances independently of pitch
//! keeps a calf and an adult recognizable as members of the same family.
use super::{Creature::*, Sound, Voice};
use std::f32::consts::{PI, TAU};

mod glow;

const RATE: f32 = 24_000.;

struct Band {
    input: f32,
    feedback: f32,
    decay: f32,
    last: f32,
    previous: f32,
}

impl Band {
    fn new(hz: f32, width: f32) -> Self {
        let angle = TAU * hz / RATE;
        let r = (-PI * width / RATE).exp();
        Self {
            input: 2. * (1. - r) * angle.sin(),
            feedback: 2. * r * angle.cos(),
            decay: r * r,
            last: 0.,
            previous: 0.,
        }
    }

    fn sample(&mut self, source: f32) -> f32 {
        let y = self.input * source + self.feedback * self.last - self.decay * self.previous;
        self.previous = self.last;
        self.last = y;
        y
    }
}

fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 8388608. - 1.
}

fn arch(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    4. * x * (1. - x)
}

pub(in crate::audio) fn render(voice: Voice, gain: f32) -> Vec<f32> {
    let Voice {
        kind,
        young,
        sound,
        mut seed,
    } = voice;
    if matches!(sound, Sound::Hiss | Sound::Release) {
        let hiss = sound == Sound::Hiss;
        let frames = if hiss { 16800 } else { 4800 };
        let mut band = Band::new(if hiss { 4200. } else { 1850. }, 1450.);
        return (0..frames)
            .map(|i| {
                let t = i as f32 / frames as f32;
                let air = band.sample(noise(&mut seed));
                let env = (t * 50.).min(1.) * (1. - t);
                let wave = if hiss {
                    air * 0.48
                } else {
                    0.28 * air + 0.18 * (TAU * t * (67. - 26. * t)).sin()
                };
                gain * env * wave.clamp(-0.65, 0.65)
            })
            .collect();
    }
    let tuning = 1. + 0.094 * noise(&mut seed);
    let pitch = tuning * if young { 1.39 } else { 1. };
    let pace = (1. + 0.105 * noise(&mut seed)) * if young { 0.81 } else { 1. };
    if sound == Sound::Motion && kind != Bee {
        return stride(voice, gain, pitch);
    }

    // Duration, pitch contour, cavities and breath component.
    let (ms, [start, top, end], [chest, nose], air) = match kind {
        Horse => (908., [183., 692., 181.], [631., 1640.], 0.125),
        Cow => (915., [78., 132., 89.], [365., 853.], 0.07),
        Mooshroom => (735., [107., 148., 75.], [425., 685.], 0.17),
        Sheep => (690., [244., 278., 192.], [869., 1650.], 0.085),
        Pig => (364., [62., 113., 58.], [677., 1225.], 0.30),
        Chicken if young => (270., [1120., 1470., 900.], [1550., 3000.], 0.08),
        Chicken => (300., [387., 451., 355.], [1040., 1780.], 0.32),
        Wolf => (286., [121., 352., 145.], [680., 1330.], 0.58),
        Villager => (465., [133., 159., 184.], [305., 1060.], 0.11),
        Cod => (214., [126., 251., 201.], [486., 1002.], 0.69),
        Salmon => (275., [174., 438., 246.], [537., 1050.], 0.79),
        Pufferfish if sound == Sound::Inflate => (205., [117., 362., 612.], [615., 973.], 0.71),
        Pufferfish if sound == Sound::Deflate => (272., [527., 326., 103.], [413., 794.], 0.76),
        Pufferfish => (314., [208., 772., 162.], [705., 1690.], 0.56),
        TropicalFish => (173., [427., 940., 562.], [1250., 2240.], 0.71),
        GlowSquid => return glow::render(voice, gain),
        Bee => return super::bee::render(voice, gain),
        Squid => (362., [158., 378., 504.], [480., 1040.], 0.55),
        SnowGolem => (241., [395., 268., 155.], [1160., 3340.], 0.95),
        Zombie => (666., [76., 105., 64.], [494., 1100.], 0.34),
        Husk => (725., [72., 90., 54.], [421., 1240.], 0.55),
        Pigman => (419., [85., 128., 65.], [620., 1420.], 0.45),
        Spider => (392., [205., 251., 183.], [1350., 3590.], 0.94),
        CaveSpider => (308., [420., 320., 240.], [2230., 3880.], 0.92),
        Silverfish => (268., [431., 498., 375.], [1730., 3190.], 0.90),
        Creeper => (213., [135., 162., 84.], [650., 2360.], 0.85),
        Skeleton => (278., [370., 231., 186.], [870., 2265.], 0.47),
        Stray => (351., [415., 335., 245.], [930., 2550.], 0.61),
        Bogged => (315., [263., 186., 131.], [704., 1640.], 0.50),
        Shulker => (363., [118., 84., 173.], [358., 1244.], 0.23),
        Enderman => (670., [105., 72., 144.], [242., 688.], 0.20),
        Slime => (188., [180., 345., 155.], [490., 890.], 0.26),
        MagmaCube => (240., [138., 219., 79.], [332., 1370.], 0.53),
        Blaze => (516., [125., 184., 111.], [551., 2240.], 0.97),
        Breeze => (548., [349., 510., 268.], [741., 1900.], 0.92),
        HappyGhast => (615., [326., 638., 491.], [721., 1186.], 0.17),
        Frog => (238., [174., 286., 106.], [447., 979.], 0.31),
        Sniffer => (543., [106., 134., 83.], [323., 810.], 0.72),
        Turtle => (294., [259., 193., 183.], [603., 1104.], 0.68),
        Ghast => (787., [318., 472., 308.], [497., 989.], 0.24),
    };
    let (length, transpose) = match sound {
        Sound::Hurt => (0.64, 1.26),
        Sound::Lost => (0.86, 0.95),
        _ => (1., 1.),
    };
    let inflection = noise(&mut seed);
    let top = top * (1. + 0.12 * inflection);
    let speed = 8.3 + 1.4 * noise(&mut seed);
    let size = tuning * if young { 1.22 } else { 1. };
    let mut low = Band::new(chest * size, chest * 0.32);
    let mut high = Band::new(nose * size, nose * 0.29);
    // Use an odd sample count including both silent endpoints.
    let frames = (ms * 24. * length * pace) as usize & !1;
    let mut phase = 0.;
    let mut alternate = false;
    let mut flutter = 0.;
    let mut samples = Vec::with_capacity(frames + 1);
    let mut peak = 0.001_f32;
    let mut energy = 0.;
    let wobble = match kind {
        Horse => 0.062,
        Sheep => 0.049,
        Enderman | Pigman => 0.081,
        _ => 0.022,
    };
    for i in 0..=frames {
        let t = i as f32 / frames as f32;
        let breath = noise(&mut seed);
        flutter += (breath - flutter) * 0.029;
        let vibrato = (TAU * speed * i as f32 / RATE).sin();
        // Paired clucks, a rippling bleat, a short bark or a single
        // long breath. Articulation restarts the pitch sweep, not phase.
        let (u, syllable) = match kind {
            Chicken if sound == Sound::Idle => {
                if inflection > 0.58 {
                    ((t * 3.).fract(), 1. - 0.4 * t)
                } else if t < 0.45 {
                    (t / 0.35, 0.76)
                } else {
                    ((t - 0.49) / 0.51, 1.)
                }
            }
            Skeleton | Stray | Bogged | Squid => ((t * 3.).fract(), 1. - 0.5 * t),
            Horse => (t, 1. - 0.33 * t * (1. - vibrato)),
            Sheep => (t, 0.8 + 0.2 * vibrato),
            Spider | CaveSpider | Silverfish | Blaze => (t, 0.72 + 0.28 * (172. * t).sin()),
            _ => (t, 1.),
        };
        let u = u.clamp(0., 1.);
        let crest = match kind {
            Skeleton | Stray | Bogged => 0.12,
            Horse => 0.26,
            Wolf => 0.30,
            Pig => 0.47,
            Chicken if !young => 0.25,
            _ if sound == Sound::Hurt => 0.19,
            _ => 0.42,
        };
        let glide = match kind {
            Skeleton | Stray | Bogged | Pigman => 1. - (1. - u).powi(3),
            Wolf => 1. - (1. - u).powi(2),
            Chicken if !young => 1. - (1. - u).powi(2),
            _ => u,
        };
        let hz = if glide < crest {
            start + (top - start) * glide / crest
        } else {
            top + (end - top) * (glide - crest) / (1. - crest)
        };
        let bend = if sound == Sound::Lost {
            1. - 0.49 * t
        } else {
            1.
        };
        phase += hz * pitch * transpose * bend * (1. + wobble * vibrato + 0.19 * flutter) / RATE;
        if phase >= 1. {
            phase -= 1.;
            alternate = !alternate;
        }
        let (openness, body, roughness) = match kind {
            Chicken if young => (3.2, 0.72, 0.),
            Chicken => (5.4, 0.09, 0.37),
            Pig | Pigman => (10.5, 0.072, 0.35),
            Horse => (4.7, 0.28, 0.13),
            Sheep => (6.3, 0.13, 0.07),
            Cow | Mooshroom => (4.9, 0.21, 0.),
            Wolf | Zombie | Husk => (5.2, 0.11, 0.58),
            _ => (3.65, 0.24, 0.),
        };
        let x = phase * openness - 1.;
        let reed = 4. * x * (1. - x.abs()).max(0.);
        let pressure = if alternate { 1. - roughness } else { 1. };
        let breathiness = match kind {
            Pig | Pigman => air + 0.45 * arch(u) * (0.5 + 0.5 * vibrato),
            Wolf => air + 0.32 * u,
            Chicken if !young => air + 0.35 * u,
            _ => air,
        };
        let source = (1. - breathiness) * reed * pressure + breathiness * breath;
        let throat = low.sample(source);
        let mouth = high.sample(source);
        let voiced = (TAU * phase).sin() * (1. - air);
        let v = body * voiced + throat * (1.23 - 0.48 * u) + mouth * (0.34 + 0.44 * u);
        let envelope =
            if matches!(kind, Chicken | Wolf | Skeleton | Stray | Bogged) || sound == Sound::Hurt {
                (u * 13.).clamp(0., 1.) * (1. - u).powi(2)
            } else {
                arch(u) * (1.1 - 0.42 * u)
            };
        let fade = (i.min(frames - i) as f32 / 96.).min(1.);
        let sample = v * syllable * envelope * fade;
        samples.push(sample);
        peak = peak.max(sample.abs());
        energy += sample * sample;
    }
    // Keep perceived level consistent without boosting a noisy transient
    // above the peak budget. The effects slider is applied last.
    let rms = (energy / samples.len() as f32).sqrt();
    let level = (0.062 / rms).min(0.235 / peak) * gain;
    samples.iter_mut().for_each(|s| *s *= level);
    samples
}

// A quick surface brush followed by the softer trailing contact.
fn stride(voice: Voice, gain: f32, pitch: f32) -> Vec<f32> {
    let mut seed = voice.seed;
    let (base, grit, gap) = match voice.kind {
        Horse => (243., 0.13, 0.047),
        Cow | Mooshroom => (117., 0.24, 0.041),
        Pig | Sheep => (186., 0.33, 0.029),
        Chicken | Spider | CaveSpider | Silverfish => (492., 0.76, 0.020),
        Cod | Salmon | TropicalFish | Pufferfish => (348., 0.42, 0.024),
        Squid | Slime | MagmaCube => (246., 0.22, 0.035),
        Skeleton | Stray | Bogged => (383., 0.41, 0.032),
        _ => (124., 0.67, 0.024),
    };
    let mut brush = Band::new(1160. * pitch, 1140.);
    let wet = voice.kind.fish() || matches!(voice.kind, Squid | Slime | MagmaCube);
    let mut phase = 0.;
    (0..=2880)
        .map(|i| {
            let t = i as f32 / RATE;
            let tap = |s: f32| (s * 1200.).clamp(0., 1.) * (1. - s * 14.).max(0.).powi(4);
            let env = tap(t) + 0.55 * tap(t - gap);
            let grain = grit * brush.sample(noise(&mut seed));
            let bend = if wet { 0.72 + 16. * t } else { 1.15 - 4. * t };
            phase += TAU * base * pitch * bend / RATE;
            gain * env * (0.18 * (1. - grit) * phase.sin() + 0.38 * grain)
        })
        .collect()
}
