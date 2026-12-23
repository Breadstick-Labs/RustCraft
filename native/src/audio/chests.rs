//! Short impacts and irregular hinge friction excite the hollow box and lid.
use super::{Block, RATE, TAU};
use crate::chest::DURATION;

// Each mode rings at its own frequency and decays to 1/e in the given time.
fn mode(hz: f32, decay_ms: f32, level: f32) -> impl FnMut(f32) -> f32 {
    let radius = (-1000. / (RATE * decay_ms)).exp();
    let (sin, cos) = (TAU * hz / RATE).sin_cos();
    let (mut last, mut older) = (0., 0.);
    move |drive| {
        let next = sin * level * drive + radius * (2. * cos * last - radius * older);
        older = last;
        last = next;
        next
    }
}

pub(super) fn render(block: Block, opening: bool, gain: f32, variant: u32) -> Vec<f32> {
    if block.is_shulker_box() {
        return shulker(opening, gain, variant);
    }
    let pitch = 0.95 + (variant % 11) as f32 * 0.01;
    let mut seed = variant;
    let noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as i32 as f32 / i32::MAX as f32
    };
    let mut samples = vec![0.; (RATE * (DURATION + 0.23)) as usize];
    if block.is_barrel() {
        plug(&mut samples, opening, pitch, noise);
    } else {
        hinge(&mut samples, block, opening, pitch, noise);
    }
    finish(samples, gain)
}

// The plug slides a short way across the grain, releases the air in the
// cavity and taps the far rim. Closing seats the rim twice with a low thud.
fn plug(samples: &mut [f32], opening: bool, pitch: f32, mut noise: impl FnMut() -> f32) {
    let mut air = mode(if opening { 142. } else { 94. } * pitch, 31., 1.2);
    let mut stave = mode(328. * pitch, 10., 0.72);
    let mut rim = mode(771. * pitch, 5., 0.49);
    let mut band = mode(1410. * pitch, 15., 0.085);
    let hits = if opening {
        [(0., 0.27), (0.059, -1.), (0.161, 0.21)]
    } else {
        [(0., 0.36), (0.027, 0.95), (0.044, -0.52)]
    };
    for (time, strength) in hits {
        let at = (time * RATE / pitch) as usize;
        samples[at] += strength;
    }
    let mut rub = 0.;
    for (i, sample) in samples.iter_mut().enumerate() {
        let t = i as f32 * pitch / RATE;
        let phase = (t / if opening { 0.059 } else { 0.027 }).min(1.);
        rub += 0.36 * (noise() - rub);
        let scrape = rub * phase * (1. - phase) * 0.25;
        let hit = *sample;
        *sample = air(hit) + stave(hit + scrape) + rim(hit + scrape) + band(hit) + scrape;
    }
}

fn hinge(
    samples: &mut [f32],
    block: Block,
    opening: bool,
    pitch: f32,
    mut noise: impl FnMut() -> f32,
) {
    contacts(samples, opening, &mut noise);
    let mut cavity = mode(112. * pitch, 19., 1.5);
    let mut lid = mode(246. * pitch, 12., 0.88);
    let mut plank = mode(394. * pitch, 6., 0.62);
    let mut edge = mode(806. * pitch, 3.5, 0.36);
    let mut grain = mode(1540. * pitch, 2.5, 0.28);
    let mut snap = mode(2990. * pitch, 1.4, 0.24);
    let mut accent = match block.launch_id() {
        240 => mode(530. * pitch, 66., 0.23),
        241 => mode(1070. * pitch, 42., 0.31),
        _ => mode(0., 1., 0.),
    };

    // Stick-slip friction. The hinge catches, moves in short bursts and slows again.
    let start = if opening { 0.095 } else { 0.025 };
    let mut next_slip = start;
    let end = if opening {
        DURATION + 0.07
    } else {
        DURATION - 0.091
    };
    let mut friction = 0.;
    let mut air = 0.;
    for (i, sample) in samples.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        let phase = ((t - start) / (end - start)).clamp(0., 1.);
        let travel = 4. * phase * (1. - phase);
        let mut slip = 0.;
        if t >= next_slip && t < end {
            let speed = if opening {
                29. + travel * 23.
            } else {
                130. + travel * 112.
            };
            next_slip += (1. + noise() * if opening { 0.16 } else { 0.07 }) / (speed * pitch);
            friction = (0.12 + travel * 0.85) * (1. + noise() * 0.26);
            slip = friction * if opening { 2.1 } else { 0.67 };
        }
        air += 0.24 * (noise() - air);
        let rasp = slip + air * 0.085 * travel + friction * noise() * 0.215;
        friction *= 0.977;
        let hit = *sample;
        let drive = hit + rasp;
        *sample = cavity(hit)
            + lid(hit)
            + plank(hit + rasp * 0.45)
            + edge(drive)
            + grain(drive)
            + snap(drive)
            + drive * 0.28
            + accent(hit);
    }
}

fn finish(mut samples: Vec<f32>, gain: f32) -> Vec<f32> {
    // Early reflections soften the dry contact.
    for (delay, scale) in [(337, 0.24), (211, -0.17)] {
        for i in delay..samples.len() {
            samples[i] += samples[i - delay] * scale;
        }
    }
    let peak = samples.iter().map(|x| x.abs()).fold(0., f32::max);
    let scale = 0.62 * gain / peak;
    for (i, sample) in samples.iter_mut().rev().enumerate() {
        *sample *= scale * (i as f32 / (RATE * 0.015)).min(1.);
    }
    samples
}

// A hollow ceramic click, then air passing over a widening aperture.
// Reverse the pitch bend and let the seal strike last when closing.
fn shulker(opening: bool, gain: f32, variant: u32) -> Vec<f32> {
    let duration = crate::chest::SHELL_DURATION;
    let pitch = 0.9 + (variant % 11) as f32 * 0.01;
    let mut chamber = mode(195. * pitch, 34., 1.3);
    let mut lip = mode(748. * pitch, 13., 0.64);
    let mut seed = variant;
    let (mut phase, mut air) = (0., 0.);
    let mut samples = vec![0.; (RATE * (duration + 0.2)) as usize];
    for (i, sample) in samples.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        let travel = (t / duration).min(1.);
        let gap = if opening { travel } else { 1. - travel };
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = seed as i32 as f32 / i32::MAX as f32;
        air += (noise - air) * 0.14;
        let pulse = |at| if t < at { 0. } else { ((at - t) * 210.).exp() };
        let knock = if opening {
            pulse(0.) + 0.45 * pulse(0.042)
        } else {
            0.42 * pulse(duration - 0.03) + pulse(duration)
        };
        phase += TAU * (118. + 214. * gap * gap) * pitch / RATE;
        let breath = 4. * gap * (1. - gap) * (phase.sin() + air * 2.4);
        *sample = chamber(knock * noise) + lip(knock * noise) + 1.8 * breath;
    }
    let peak = samples.iter().map(|x| x.abs()).fold(0., f32::max);
    for (i, sample) in samples.iter_mut().rev().enumerate() {
        *sample *= 0.31 * gain / peak * (i as f32 / (RATE * 0.015)).min(1.);
    }
    samples
}

fn contacts(samples: &mut [f32], opening: bool, mut noise: impl FnMut() -> f32) {
    // The latch lifts first. On closing the heavy impact lands when the lid seats.
    let hits = if opening {
        [(0., 0.86), (0.044, -0.6), (DURATION, 0.19)]
    } else {
        [
            (DURATION - 0.021, 0.26),
            (DURATION, 1.),
            (DURATION + 0.033, -0.4),
        ]
    };
    for (time, strength) in hits {
        let start = (time * RATE) as usize;
        samples[start] += strength;
        let mut level = strength * 0.285;
        let mut previous = 0.;
        for sample in samples[start..].iter_mut().take(960) {
            let grit = noise();
            *sample += (grit - previous * 0.62) * level;
            previous = grit;
            level *= 0.996;
        }
    }
}

#[test]
fn barrel_plug_seats_promptly_without_waiting_for_a_hinge() {
    for variant in 0..11 {
        let cue = render(Block::Barrel, false, 1., variant);
        let peak = |s: &[f32]| s.iter().copied().map(f32::abs).fold(0., f32::max);
        assert!(peak(&cue[..(0.07 * RATE) as usize]) > 0.6);
        assert!(peak(&cue[(DURATION * RATE) as usize..]) < 0.01);
        assert_ne!(cue, render(Block::Barrel, true, 1., variant));
    }
}

#[test]
fn wooden_lid_knocks_on_release_and_on_seating() {
    let energy = |samples: &[f32]| samples.iter().map(|x| x * x).sum::<f32>();
    let seat = (RATE * DURATION) as usize;
    let attack = (RATE * 0.07) as usize;
    for variant in 0..11 {
        let open = render(Block::Chest, true, 1., variant);
        let close = render(Block::Chest, false, 1., variant);
        assert!(energy(&open[..attack]) > energy(&open[seat..]));
        assert!(energy(&close[seat..]) > energy(&close[..attack]));
        for cue in [&open, &close] {
            assert!(energy(&cue[attack..seat - attack]) > 0.1, "missing creak");
            assert_eq!(cue.last(), Some(&0.));
        }
    }
    assert_ne!(
        render(Block::Chest, false, 1., 0),
        render(Block::Chest, false, 1., 1)
    );
}

#[test]
fn chest_cues_have_distinct_attacks_and_respect_volume() {
    let wood = render(Block::Chest, true, 1., 4);
    for id in [54, 239, 240, 241, 4250] {
        let block = Block::from_item(id, 0).unwrap();
        let open = render(block, true, 1., 4);
        let close = render(block, false, 1., 4);
        assert_ne!(open, close);
        if id >= 240 {
            assert_ne!(wood, open);
        }
        for cue in [open, close] {
            assert!(cue.iter().all(|v| v.abs() < 1.));
            assert!(cue.iter().any(|v| v.abs() > 0.1));
        }
        assert!(render(block, true, 0., 4).iter().all(|&v| v == 0.));
    }
}

#[test]
fn shulker_seal_strikes_on_release_and_on_closing() {
    let energy = |samples: &[f32]| samples.iter().map(|x| x * x).sum::<f32>();
    for variant in 0..11 {
        let make = |open, gain| render(Block::ShulkerBox, open, gain, variant);
        let a = make(true, 1.);
        let b = make(false, 1.);
        let attack = (RATE * 0.06) as usize;
        let seat = (RATE * crate::chest::SHELL_DURATION) as usize;
        assert!(energy(&a[..attack]) > energy(&b[..attack]));
        assert!(energy(&b[seat..]) > energy(&a[seat..]));
        for cue in [a, b] {
            assert!(cue.iter().all(|s| s.abs() < 0.32));
            assert!(energy(&cue[attack..seat - attack]) > 0.1);
            assert_eq!(cue.last(), Some(&0.));
        }
        assert_eq!(energy(&make(false, 0.)), 0.);
    }
}
