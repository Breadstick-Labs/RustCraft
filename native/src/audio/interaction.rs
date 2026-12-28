//! Short, original action sounds. The render path is the same for the
//! native mixer and Web Audio, including noise variation and timing.
use super::{Audio, Cue, TAU, Tone};
use rustcraft_survival::life::{ActionSound, Gesture};

const RATE: f32 = 24_000.;

impl Audio {
    /// Two keepers can receive the same birth notification. A bond has a
    /// single mono sound, so use the loudest copy per tick. Keep independent
    /// voices, bites and sips on their normal per-participant path.
    pub fn gestures(
        &mut self,
        events: impl IntoIterator<Item = (Gesture, glam::Vec3)>,
        previous: u64,
        now: u64,
        gain: f32,
        yaw: f32,
    ) {
        let mut bonds = [0_f32; rustcraft_voxel::SOUND_WINDOW as usize];
        for (gesture, delta) in events {
            let distance = delta.length();
            if let Some((tick, ActionSound::Bond)) = gesture.sound
                && let Some((ActionSound::Bond, level)) = gesture.audible(previous, now, distance)
            {
                let loudest = &mut bonds[(now - tick) as usize];
                *loudest = loudest.max(level);
            } else if delta.x == 0. && delta.z == 0. {
                self.gesture(gesture, previous, now, distance, gain);
            } else if gain.is_finite()
                && gain > 0.
                && let Some((sound, level)) = gesture.audible(previous, now, distance)
            {
                let pan = super::wildlife::balance(yaw, delta);
                self.play(Cue::PositionedAction(sound, pan), level * gain);
            }
        }
        if gain.is_finite() && gain > 0. {
            for level in bonds.into_iter().rev().filter(|v| *v > 0.) {
                self.play(Cue::Action(ActionSound::Bond), level * gain);
            }
        }
    }

    /// A reply may repeat a simulation tick or skip right over a cue.
    /// Only play events crossed by this clock step, once per participant.
    pub fn gesture(&mut self, gesture: Gesture, previous: u64, now: u64, distance: f32, gain: f32) {
        if gain.is_finite()
            && gain > 0.
            && let Some((sound, level)) = gesture.audible(previous, now, distance)
        {
            self.play(Cue::Action(sound), level * gain);
        }
    }
}

// Smooth attack and release prevent clicks at either buffer boundary.
fn envelope(t: f32, length: f32) -> f32 {
    if t <= 0. || t >= length {
        return 0.;
    }
    (t * 250.).min(1.) * ((length - t) * 70.).min(1.) * (-3.5 * t / length).exp()
}

pub(super) fn render(tone: Tone, sound: ActionSound) -> Vec<f32> {
    use ActionSound::*;
    let duration = match sound {
        Bite | Feed => 0.17,
        Finish => 0.38,
        Sip => 0.21,
        Gulp => 0.28,
        Bond => 0.41,
        FillMilk => 0.32,
        FillBowl => 0.26,
        DrawWater => 0.29,
        PourWater => 0.36,
        DrawLava => 0.38,
        PourLava => 0.46,
        Brush => 0.19,
        Shear => 0.24,
        FlintAndSteel => 0.23,
        FireCharge => 0.44,
        ShieldBlock => {
            let speed = 0.94 + 0.12 * (tone.variant.wrapping_mul(113) & 255) as f32 / 255.;
            return super::wildlife::sample_clip(
                include_bytes!("wildlife/launch/deflect.ulaw"),
                speed,
                tone.gain * 0.61,
            );
        }
        ShieldBreak => 0.39,
        Rescue => 0.79,
        Lunge => 0.29,
        GoatHorn(horn) => {
            use rustcraft_survival::life::GoatHorn::*;
            // Each horn has one recognizable call, independent of the
            // player's other sounds or the listener's local event order.
            let clip: &[u8] = match horn {
                Ponder => include_bytes!("wildlife/horn/ponder.ulaw"),
                Sing => include_bytes!("wildlife/horn/sing.ulaw"),
                Seek => include_bytes!("wildlife/horn/seek.ulaw"),
                Feel => include_bytes!("wildlife/horn/feel.ulaw"),
                Admire => include_bytes!("wildlife/horn/admire.ulaw"),
                Call => include_bytes!("wildlife/horn/call.ulaw"),
                Yearn => include_bytes!("wildlife/horn/yearn.ulaw"),
                Dream => include_bytes!("wildlife/horn/dream.ulaw"),
            };
            return super::wildlife::sample_clip(clip, 1., tone.gain * 0.51);
        }
    };
    let mut state = tone.variant.wrapping_mul(0x9e37_79b9) | 1;
    let detune = [1., 0.91, 1.12][tone.variant as usize % 3];
    let mut low = 0.;
    let mut high = 0.;
    let mut smooth = 0.;
    (0..(RATE * duration) as usize)
        .map(|i| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (state >> 8) as f32 / 8388608. - 1.;
            low += (noise - low) * 0.069;
            high += (noise - high) * 0.51;
            smooth += (high - smooth) * 0.47;
            let grain = smooth - low;
            let t = i as f32 / RATE;
            let value = match sound {
                Bite | Feed | Finish => {
                    // Three small crunches, followed by a rounded throat note
                    // only when a serving was actually consumed.
                    let pace = if sound == Feed { 0.85 } else { 1. };
                    let u = t * detune / pace;
                    let crunch = 0.9 * envelope(u, 0.064)
                        + 0.77 * envelope(u - 0.031, 0.081)
                        + 0.46 * envelope(u - 0.075, 0.070);
                    let mut v = (grain + 0.26 * (TAU * 156. * u).sin()) * crunch;
                    if sound == Finish {
                        let s = (t - 0.105).max(0.);
                        let phase = TAU * (95. * s + 1.56 * (1. - (-32. * s).exp())) * detune;
                        let throat = phase.sin() + 0.45 * (phase * 2.04).sin() + low * 0.32;
                        v += 0.62 * throat * envelope(s, 0.27) * (s * 55.).min(1.);
                    }
                    v
                }
                Sip | Gulp => {
                    let base = if sound == Gulp { 125. } else { 232. };
                    let mut v = 0.;
                    for (i, delay) in [0., 0.047, 0.104].into_iter().enumerate() {
                        let s = (t - delay).max(0.);
                        let phase = TAU * s * base * detune * (1. + i as f32 * 0.23 + s * 5.);
                        v += (phase.sin() + low) * envelope(s, duration - 0.11) * 0.48;
                    }
                    v
                }
                FillMilk | FillBowl => {
                    // Two drops and the ring of a hollow vessel.
                    let metal = sound == FillMilk;
                    let ring = if metal { 1316. } else { 540. };
                    let s = (t - 0.092).max(0.);
                    let drop = |x: f32, pitch: f32| {
                        (TAU * x * (pitch + 2100. * x) * detune).sin() * envelope(x, 0.11)
                    };
                    let ring = (TAU * ring * detune * t).sin() * envelope(t, duration);
                    0.65 * drop(t, 290.)
                        + 0.53 * drop(s, 187.)
                        + 0.28 * ring
                        + low * envelope(t, duration)
                }
                DrawWater | PourWater | DrawLava | PourLava => {
                    // Draw rises, pour falls. Lava bubbles more slowly
                    // and has less of the bright splash of water.
                    let draw = matches!(sound, DrawWater | DrawLava);
                    let lava = matches!(sound, DrawLava | PourLava);
                    let time = if lava { t * 0.61 } else { t };
                    let u = (time - if draw { 0.080 } else { 0.129 }).max(0.);
                    let bubble = |s: f32, f: f32| {
                        (TAU * s * (f + 970. * s) * detune).sin() * envelope(s, 0.135)
                    };
                    let splash = if lava { 0.18 } else { 0.65 };
                    0.51 * bubble(time, if draw { 246. } else { 417. })
                        + 0.46 * bubble(u, if draw { 463. } else { 192. })
                        + (low + grain * splash) * envelope(t, duration)
                }
                Brush => {
                    // A short dry sweep across the fleece.
                    let s = (t - 0.076).max(0.);
                    (grain + low * 0.4) * (envelope(t, 0.12) + 0.7 * envelope(s, 0.11))
                }
                Shear => {
                    let s = (t - 0.081).max(0.);
                    let snip = (TAU * 1690. * s * detune).sin() * envelope(s, 0.067);
                    grain * (envelope(t, 0.132) + 1.35 * envelope(s, 0.156)) + 0.32 * snip
                }
                ShieldBlock | GoatHorn(_) => unreachable!("sampled before the envelope"),
                Lunge => {
                    // Air rushing past the shaft, followed by a quieter tail.
                    let swell = (t * 23.).min(1.) * envelope(t, duration);
                    (1.5 * grain + low) * swell * detune + low * envelope(t - 0.075, 0.21)
                }
                FlintAndSteel => {
                    let spark = (TAU * 2430. * detune * t).sin();
                    (noise - smooth + 0.38 * spark) * envelope(t, 0.051)
                        + grain * envelope(t - 0.034, 0.19)
                }
                FireCharge => {
                    // A sharp crack, then a low rush of expanding flame.
                    let burst = (TAU * detune * t * (144. - 132. * t)).sin();
                    grain * envelope(t, 0.072)
                        + (low * 1.65 + 0.41 * burst) * envelope(t - 0.012, 0.42)
                }
                ShieldBreak => {
                    let wood = (TAU * t * detune * 152.).sin() * envelope(t, 0.114);
                    let rim = (TAU * t * detune * 1123.).sin() * envelope(t, 0.225);
                    let mut hit = wood * 0.9 + rim * 0.37 + grain * envelope(t, 0.09);
                    for delay in [0.047, 0.092, 0.153] {
                        hit += (noise - low) * 0.66 * envelope(t - delay, 0.18);
                    }
                    hit
                }
                Rescue => {
                    // Short pressure pulse, then a rising sweep of airy glass.
                    let pulse = (TAU * detune * t * (185. - 372. * t)).sin();
                    let sweep = (TAU * detune * t * (603. + 625. * t)).sin();
                    let air = 1.3 * low + 0.6 * grain;
                    (0.8 * pulse + grain) * envelope(t, 0.14)
                        + (air + 0.43 * sweep) * envelope(t - 0.055, 0.735)
                }
                Bond => {
                    let second = (t - 0.105).max(0.);
                    0.4 * ((TAU * 493.88 * t).sin() * envelope(t, 0.25)
                        + (TAU * 739.99 * second).sin() * envelope(second, 0.30))
                }
            };
            value * 0.23 * tone.gain
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn action_cues_have_distinct_variants_silent_edges_and_linear_gain() {
        use ActionSound::*;
        for sound in [
            Bite,
            Feed,
            Finish,
            Sip,
            Gulp,
            Bond,
            FillMilk,
            FillBowl,
            Brush,
            Shear,
            DrawWater,
            PourWater,
            DrawLava,
            PourLava,
            ShieldBlock,
            ShieldBreak,
            FlintAndSteel,
            FireCharge,
            Rescue,
        ] {
            let samples = |gain, variant| {
                super::super::render(Tone {
                    cue: Cue::Action(sound),
                    gain,
                    variant,
                })
            };
            let full = samples(1., 1);
            let half = samples(0.5, 1);
            assert!(!full.is_empty() && full[0] == 0. && full.last().unwrap().abs() < 1e-3);
            assert!(full.iter().any(|v| v.abs() > 0.05));
            assert!(
                full.iter()
                    .zip(half)
                    .all(|(x, y)| x.abs() < 0.68 && x * 0.5 == y)
            );
            if sound != Bond {
                assert_ne!(full, samples(1., 2));
                assert_ne!(full, samples(1., 3));
            }
        }
    }

    #[test]
    fn horns_are_distinct_fixed_blows_with_spatial_replay_protection() {
        use rustcraft_survival::life::GoatHorn;
        let (tx, rx) = mpsc::sync_channel(8);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let mut unique = std::collections::HashSet::new();
        for horn in GoatHorn::ALL {
            let signal = ActionSound::GoatHorn(horn);
            let event = Gesture {
                sound: Some((200, signal)),
                ..Default::default()
            };
            let at = glam::Vec3::X * 128.;
            for (prev, now, position, volume) in [
                (198, 202, at, 0.),
                (198, 202, at * 2., 1.),
                (200, 202, at, 1.),
                (198, 199, at, 1.),
                (198, 232, at, 1.),
            ] {
                audio.gestures([(event, position)], prev, now, volume, 0.);
                assert!(rx.try_recv().is_err());
            }
            audio.gestures([(event, at), (event, -at)], 198, 202, 1., 0.);
            let right = rx.try_recv().unwrap();
            let left = rx.try_recv().unwrap();
            assert_eq!(right.gain, 0.5);
            assert!(matches!(right.cue, Cue::PositionedAction(s,p) if s==signal && p>0.8));
            assert!(matches!(left.cue, Cue::PositionedAction(s,p) if s==signal && p < -0.8));
            let data = super::super::render(right);
            assert_eq!(data, super::super::render(left));
            assert!((24000..168000).contains(&data.len()));
            assert_eq!((data[0], data[data.len() - 1]), (0., 0.));
            assert!(data.iter().all(|s| s.abs() < 0.2));
            assert!(data[..480].iter().any(|s| s.abs() > 0.02));
            assert!(
                unique.insert(
                    data.iter()
                        .take(4096)
                        .map(|v| v.to_bits())
                        .collect::<Vec<_>>()
                )
            );
        }
    }

    #[test]
    fn joint_birth_has_one_chime_but_separate_feedings_and_later_chimes_survive() {
        use ActionSound::{Bond, Feed};
        let (tx, rx) = mpsc::sync_channel(10);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let at = |tick, sound| Gesture {
            sound: Some((tick, sound)),
            ..Default::default()
        };
        let batch = [
            (at(91, Bond), 0.), // expired
            (at(100, Bond), 8.),
            (at(100, Bond), 4.),
            (at(100, Bond), f32::NAN),
            (at(101, Bond), 16.),
            (at(101, Feed), 4.),
            (at(101, Feed), 8.),
            (at(102, Bond), 0.),
            (at(102, Bond), 12.),
            (at(103, Bond), 0.), // future
        ]
        .map(|(g, d)| (g, glam::Vec3::Y * d));
        for (last, volume) in [(90, 0.), (90, f32::NAN), (102, 1.)] {
            audio.gestures(batch, last, 102, volume, 0.);
            assert!(rx.try_recv().is_err());
        }
        for reverse in [false, true] {
            let mut inputs = batch;
            if reverse {
                inputs.reverse();
            }
            audio.gestures(inputs, 90, 102, 0.5, 0.);
            let mut feedings = 0;
            let mut bonds = vec![];
            for tone in rx.try_iter() {
                match tone.cue {
                    Cue::Action(Bond) => bonds.push(tone.gain),
                    Cue::Action(Feed) => feedings += 1,
                    _ => panic!("unexpected action sound"),
                }
            }
            assert_eq!(feedings, 2);
            assert_eq!(bonds, [0.375, 0.5]);
        }
    }

    #[test]
    fn meal_gain_reaches_silence_exactly_at_the_range_boundary() {
        use ActionSound::*;
        let (tx, rx) = mpsc::sync_channel(1);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        for sound in [Bite, Finish, Sip, Gulp] {
            let event = Gesture {
                sound: Some((72, sound)),
                ..Default::default()
            };
            for distance in [0., 0.5, 8., 15., 15.999, 16_f32.next_down()] {
                audio.gesture(event, 70, 74, distance, 0.75);
                let tone = rx.try_recv().unwrap();
                assert!(matches!(tone.cue, Cue::Action(cue) if cue == sound));
                assert_eq!(tone.gain, 0.75 * (16. - distance) / 16.);
                assert!(tone.gain > 0.);
                assert!(rx.try_recv().is_err());
            }
            for distance in [
                16.,
                16_f32.next_up(),
                16.001,
                23.,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NAN,
            ] {
                audio.gesture(event, 70, 74, distance, 1.);
                assert!(rx.try_recv().is_err());
            }
            for gain in [0., -0.5, f32::NAN, f32::INFINITY] {
                audio.gesture(event, 70, 74, 0., gain);
                assert!(rx.try_recv().is_err());
            }
        }
    }

    #[test]
    fn snapshot_overlap_distance_and_mute_cannot_replay_a_bite() {
        let (tx, rx) = mpsc::sync_channel(8);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let gesture = Gesture {
            sound: Some((17, ActionSound::Bite)),
            ..Default::default()
        };
        for (prev, now, meters, gain) in [
            (17, 18, 0., 1.),
            (8, 16, 0., 1.),
            (15, 25, 0., 1.),
            (16, 19, 16., 1.),
            (16, 17, 0., 0.),
            (16, 24, 8., 1.),
        ] {
            audio.gesture(gesture, prev, now, meters, gain);
        }
        let tone = rx.try_recv().unwrap();
        assert!(matches!(tone.cue, Cue::Action(ActionSound::Bite)));
        assert_eq!(tone.gain, 0.5);
        assert!(rx.try_recv().is_err());
    }
}
