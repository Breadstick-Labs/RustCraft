//! Transient, clocked notes for solo and network play. A packet can
//! contain chords, missed ticks and repeats of previously delivered notes.
use crate::audio::Audio;
use rustcraft_voxel::machines::{Instrument, Note};
use std::f32::consts::TAU;

use crate::renderer::bell;

#[derive(Default)]
pub struct Chime {
    through: Option<u64>,
}

impl Chime {
    /// History in the first network snapshot can predate this listener.
    /// Establish the baseline even if a later frame supersedes this one.
    pub fn begin_scene(&mut self, clock: u64) {
        self.through = Some(clock);
    }

    pub fn update(
        &mut self,
        audio: &mut Audio,
        notes: &[Note],
        clock: u64,
        feet: [f32; 3],
        gain: f32,
        world: &rustcraft_voxel::World,
    ) {
        // A late frame must not rewind the listener or restart old notes.
        let elapsed = self
            .through
            .map_or(Note::WINDOW, |last| clock.wrapping_sub(last));
        if elapsed == 0 || elapsed > u64::MAX / 2 {
            return;
        }
        let mut fresh = Vec::new();
        for (note, level) in Note::audible(notes, clock, feet) {
            if clock.wrapping_sub(note.tick) >= elapsed
                || fresh.iter().any(|(old, _, _)| *old == note)
            {
                continue;
            }
            if gain > 0. {
                fresh.push((note, level, bell(world, note).is_some()));
            }
        }
        self.through = Some(clock);
        if !fresh.is_empty() {
            fresh.reverse();
            audio.notes(fresh, gain);
        }
    }
}

const LEVEL: f32 = 0.2;
const RATE: usize = 24_000;
const TICK: usize = RATE / 20;
const LENGTH: usize = RATE * 3 / 10;

// One queue entry and one audio buffer per arrival. Chords start on the
// same sample and missed ticks keep their spacing, including on Web Audio.
pub(super) fn render(notes: &[(Note, f32, bool)], gain: f32) -> Vec<f32> {
    let Some((first, _, _)) = notes.first() else {
        return Vec::new();
    };
    let start = first.tick;
    let mut samples = vec![0.; LENGTH];
    for &(note, level, village) in notes {
        let delay = note.tick.wrapping_sub(start);
        if delay >= Note::WINDOW {
            continue;
        }
        let first = delay as usize * TICK;
        if let Instrument::Imitate(head) = note.instrument {
            let call = crate::audio::head_call(head);
            if call.is_empty() {
                continue;
            }
            let end = first + call.len();
            if end > samples.len() {
                samples.resize(end, 0.);
            }
            for (sample, value) in samples[first..end].iter_mut().zip(call) {
                *sample += value * level;
            }
            continue;
        }
        let end = first + if village { RATE } else { LENGTH };
        if end > samples.len() {
            samples.resize(end, 0.);
        }
        if village {
            peal(level, &mut samples[first..end]);
        } else {
            voice(note, level, &mut samples[first..end]);
        }
    }
    // Leave single tones alone. Keep even a full bank of unisons below
    // clipping and apply the player's volume after any peak reduction.
    let peak = samples
        .iter()
        .fold(LEVEL.recip(), |peak, v| peak.max(v.abs()));
    for s in &mut samples {
        *s *= gain / peak;
    }
    samples
}

// The clapper excites a low hum and an inharmonic minor third.
// A slightly split principal beats as the rim settles.
fn peal(level: f32, samples: &mut [f32]) {
    for (i, sample) in samples.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let p = TAU * 392. * t;
        let hum = 0.28 * (p * 0.5).sin() + 0.55 * p.sin() + 0.22 * (p * 1.006).sin();
        let rim = 0.26 * (p * 1.19).sin() + 0.22 * (p * 2.02).sin() + 0.12 * (p * 2.72).sin();
        let envelope = (t * 500.).min(1.) * ((1. - t) * 15.).min(1.);
        *sample += level * envelope * (hum * (-3.8 * t).exp() + rim * (-9. * t).exp());
    }
}

fn voice(note: Note, level: f32, samples: &mut [f32]) {
    // Equal temperament, with concert A at step 15. A bass string
    // sounds two octaves below the corresponding harp string.
    let hz = 440. * 2_f32.powf((f32::from(note.pitch.min(24)) - 15.) / 12.);
    let mut seed = note.at.into_iter().fold(note.tick as u32, |h, v| {
        h.wrapping_mul(0x9e37_79b9).wrapping_add(v as u32)
    });
    // Two older finishes sound an octave lower and each bell uses
    // its own balance of even and odd partials.
    let brass = note.instrument.trumpet().map(|i| {
        [
            (1., 0.46, 0.35, 0.12, 8.),
            (1., 0.23, 0.49, 0.19, 9.5),
            (0.5, 0.38, 0.27, 0.10, 6.5),
            (0.5, 0.21, 0.39, 0.15, 7.),
        ][usize::from(i)]
    });
    let mut previous = 0.;
    for (i, sample) in samples.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let phase = TAU * t * hz;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
        let (tone, decay) = match note.instrument {
            // Three odd harmonics make a rounded pulse. Even the fifth
            // stays below Nyquist at the highest playable pitch.
            Instrument::Bit => (
                (phase.sin() + (3. * phase).sin() / 3. + (5. * phase).sin() / 5.) * 0.75,
                10.,
            ),
            // The guitar is an octave below the harp. The bright upper
            // partials fade faster than the fundamental after the pluck.
            Instrument::Guitar => {
                let string = phase * 0.5;
                let pick =
                    0.32 * phase.sin() + 0.19 * (string * 3.).sin() + 0.1 * (string * 5.).sin();
                ((string.sin() + pick * (-18. * t).exp()) * 0.78, 9.)
            }
            Instrument::Trumpet
            | Instrument::ExposedTrumpet
            | Instrument::WeatheredTrumpet
            | Instrument::OxidizedTrumpet => {
                let (octave, second, third, fourth, fade) = brass.unwrap();
                let bell = phase * octave;
                let upper = second * (bell * 2.).sin()
                    + third * (bell * 3.).sin()
                    + fourth * (bell * 4.).sin();
                ((bell.sin() + upper * (-4. * t).exp()) * 0.69, fade)
            }
            Instrument::Chime => {
                // A suspended crystal rings two octaves above the harp.
                // Its high overtones fade faster than the fundamental.
                let bell = phase * 4.;
                let ring = 0.22 * (bell * 2.).sin() + 0.12 * (bell * 3.).sin();
                ((bell.sin() + ring * (-14. * t).exp()) * 0.72, 7.)
            }
            Instrument::Xylophone => {
                // The struck bar sounds two octaves high. At the top of
                // the scale its fourth partial is already near Nyquist.
                let bar = phase * 4.;
                let tap = (bar * 4.).sin() * 0.20 * (-52. * t).exp();
                ((bar.sin() + tap) * 0.82, 16.)
            }
            Instrument::Banjo => {
                // A taut membrane sharpens the attack of a picked string.
                // The upper partials die away before the string itself.
                let pick = 0.44 * (phase * 2.).sin()
                    + 0.23 * (phase * 3.).sin()
                    + 0.15 * (phase * 5.).sin();
                ((phase.sin() + pick * (-26. * t).exp()) * 0.72, 11.)
            }
            Instrument::Flute => {
                let pipe = phase * 2.;
                let breath = (1. - (-85. * t).exp()) * (0.89 + 0.05 * noise);
                ((pipe.sin() + 0.08 * (pipe * 2.).sin()) * breath, 6.)
            }
            Instrument::Bell => {
                let body = phase * 4.;
                let rim = (2. * body).sin() * 0.14 * (-23. * t).exp();
                ((body.sin() + rim) * 0.85, 5.)
            }
            Instrument::IronXylophone => {
                let strike = 0.32 * (5. * phase).sin() * (-42. * t).exp();
                ((phase.sin() + strike) * 0.75, 9.)
            }
            Instrument::CowBell => {
                let clang = (phase * 3.).sin() * 0.29 + (phase * 4.).sin() * 0.1;
                ((phase.sin() + clang * (-9. * t).exp()) * 0.72, 12.)
            }
            Instrument::Didgeridoo => {
                let drone = phase * 0.25;
                let reed = 0.28 * (3. * drone).sin() + 0.2 * (5. * drone).sin();
                ((drone.sin() + reed) * 0.67, 5.)
            }
            Instrument::Pling => {
                let pluck = (phase * 2.).sin() * 0.37 * (-33. * t).exp();
                ((phase.sin() + pluck) * 0.8, 18.)
            }
            Instrument::Imitate(_) => unreachable!("head calls use the voice bank"),
            Instrument::Harp => ((phase.sin() + 0.25 * (phase * 2.).sin()) * 0.8, 13.),
            Instrument::Bass => (
                ((phase * 0.25).sin() + 0.25 * (phase * 0.5).sin()) * 0.8,
                11.,
            ),
            // A falling drum resonance, a rattling membrane and a
            // high-passed hiss are independent of the saved string tuning.
            Instrument::Drum => ((TAU * (55. * t + 2.5 * (1. - (-40. * t).exp()))).sin(), 25.),
            Instrument::Snare => (noise * 0.7 + (TAU * 184. * t).sin() * 0.3, 29.),
            Instrument::Hat => ((noise - previous) * 0.5, 45.),
        };
        previous = noise;
        let attack = (i as f32 / 24.).min(1.);
        let release = ((LENGTH - 1 - i) as f32 / 288.).min(1.);
        *sample += tone * level * (-t * decay).exp() * attack * release;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(notes: &[(Note, f32)], gain: f32) -> Vec<f32> {
        super::render(
            &notes
                .iter()
                .map(|&(n, l)| (n, l, false))
                .collect::<Vec<_>>(),
            gain,
        )
    }

    #[test]
    fn village_peal_requires_a_loaded_bell_and_rings_beyond_the_crystal_tail() {
        let mut world = rustcraft_voxel::World::new(121);
        let note = tone(Instrument::Chime, 12);
        let [x, y, z] = note.at;
        world.set(x, y, z, rustcraft_voxel::Block::Stone);
        assert!(bell(&world, note).is_none());
        world.set(x, y, z, rustcraft_voxel::Block::Bell);
        assert!(bell(&world, note).is_some());
        assert!(bell(&world, tone(Instrument::Chime, 11)).is_none());
        let samples = super::render(&[(note, 1., true)], 1.);
        assert_eq!(samples.len(), RATE);
        assert!(samples[LENGTH..].iter().any(|s| s.abs() > 0.02));
        assert!(samples.iter().all(|s| s.abs() <= 1.));
        assert!((samples[RATE - 1]).abs() < 0.001);
    }

    fn tone(instrument: Instrument, pitch: u8) -> Note {
        Note {
            at: [1, 4, -2],
            tick: 12,
            pitch,
            instrument,
        }
    }

    fn measured_hz(samples: &[f32]) -> f32 {
        let crossings: Vec<_> = samples[24..LENGTH - 288]
            .windows(2)
            .enumerate()
            .filter(|(_, s)| s[0] <= 0. && s[1] > 0.)
            .map(|(i, s)| i as f32 - s[0] / (s[1] - s[0]))
            .collect();
        // Fit all upward crossings. At F#7 there are only eight samples
        // per period and interpolating just two endpoints biases the pitch.
        let center = (crossings.len() - 1) as f64 / 2.;
        let mut sum = 0.;
        let mut norm = 0.;
        for (i, x) in crossings.iter().enumerate() {
            let n = i as f64 - center;
            sum += n * f64::from(*x);
            norm += n * n;
        }
        (RATE as f64 * norm / sum) as f32
    }

    #[test]
    fn string_samples_follow_the_full_tuning_cycle_and_percussion_is_unpitched() {
        use Instrument::*;
        let mut voices = Vec::new();
        for instrument in [
            Harp,
            Bass,
            Drum,
            Snare,
            Hat,
            Bit,
            Guitar,
            Trumpet,
            ExposedTrumpet,
            WeatheredTrumpet,
            OxidizedTrumpet,
            Xylophone,
            Banjo,
            Chime,
            Flute,
            Bell,
            IronXylophone,
            CowBell,
            Didgeridoo,
            Pling,
        ] {
            let base = render(&[(tone(instrument, 0), 1.)], 1.);
            assert!(voices.iter().all(|v| *v != base));
            for pitch in 0..=24 {
                let pair = [(tone(instrument, pitch), 1.)];
                let full = render(&pair, 1.);
                assert_eq!(full.len(), 7200);
                assert_eq!((full[0], full[LENGTH - 1]), (0., 0.));
                assert!(full.iter().all(|s| s.abs() <= 0.2));
                assert!(full.iter().any(|s| s.abs() > 0.04));
                assert!(
                    render(&pair, 0.5)
                        .iter()
                        .zip(&full)
                        .all(|(a, b)| *a == b * 0.5)
                );
                if !matches!(instrument, Drum | Snare | Hat) {
                    let root = match instrument {
                        Guitar | WeatheredTrumpet | OxidizedTrumpet => 92.4986,
                        Bass | Didgeridoo => 46.2493,
                        Flute => 369.9944,
                        Xylophone | Chime | Bell => 739.9888,
                        _ => 184.9972,
                    };
                    let expected = root * 2_f32.powf(pitch as f32 / 12.);
                    let measured = measured_hz(&full);
                    assert!(
                        (measured - expected).abs() < 0.01,
                        "{instrument:?} {pitch} {measured} vs {expected}"
                    );
                } else {
                    assert_eq!(full, base);
                }
            }
            voices.push(base);
        }
    }

    #[test]
    fn heads_play_distinct_fixed_calls_and_an_unconfigured_player_head_is_silent() {
        use rustcraft_voxel::machines::HeadSound::*;
        let mut voices = Vec::new();
        for head in [Creeper, Dragon, Piglin, Skeleton, WitherSkeleton, Zombie] {
            let call = Instrument::Imitate(head);
            let sound = render(&[(tone(call, 0), 1.)], 1.);
            assert!(sound.iter().any(|v| v.abs() > 0.001));
            assert!(sound.iter().all(|v| v.abs() <= 1.));
            assert_eq!(render(&[(tone(call, 24), 1.)], 1.), sound);
            assert!(!voices.contains(&sound));
            voices.push(sound);
        }
        let player = tone(Instrument::Imitate(Player), 12);
        assert!(render(&[(player, 1.)], 1.).iter().all(|v| *v == 0.));
    }

    #[test]
    fn notes_from_a_single_reply_keep_their_tick_offsets_even_at_clock_wrap() {
        let a = Note {
            tick: u64::MAX - 1,
            ..tone(Instrument::Snare, 0)
        };
        let b = Note {
            tick: 1,
            ..tone(Instrument::Bass, 12)
        };
        let chord = render(&[(a, 1.), (b, 0.5)], 1.);
        let first = render(&[(a, 1.)], 1.);
        let second = render(&[(b, 0.5)], 1.);
        assert_eq!(chord.len(), LENGTH + 3 * TICK);
        for (i, s) in chord.iter().enumerate() {
            let overlap = first.get(i).copied().unwrap_or_default()
                + second
                    .get(i.wrapping_sub(3 * TICK))
                    .copied()
                    .unwrap_or_default();
            assert!((s - overlap).abs() < 1e-6);
        }
    }
}
