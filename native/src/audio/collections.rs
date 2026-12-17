//! Mix accepted transfers into one short buffer. Individual orbs keep their
//! attacks, even when a delayed snapshot carries several ticks of pickups.
use super::{Audio, Cue, TAU};
use rustcraft_survival::life::{Collected, Collection, Point};
use rustcraft_voxel::SOUND_WINDOW;

const RATE: usize = 24_000;
const TICK: usize = RATE / 20;
const POP: usize = RATE * 96 / 1000;
const CHIME: usize = RATE * 244 / 1000;

#[derive(Clone, Copy)]
pub(super) struct Voice {
    tick: u64,
    orb: bool,
    level: f32,
}

impl Audio {
    pub fn collections(
        &mut self,
        events: &[Collection],
        previous: u64,
        now: u64,
        listener: Point,
        gain: f32,
    ) {
        if gain <= 0. || previous >= now {
            return;
        }
        let voices: Vec<_> = events
            .iter()
            .take(Collection::LIMIT)
            .filter(|e| e.confirmed(previous, now, listener))
            .map(|e| {
                let distance = glam::Vec3::from(listener).distance(e.at.into());
                Voice {
                    tick: e.tick,
                    orb: matches!(e.kind, Collected::Experience(_)),
                    level: if e.local {
                        1.
                    } else {
                        (1. - distance / 16.).powi(2)
                    },
                }
            })
            .collect();
        if !voices.is_empty() {
            self.play(Cue::Collections(voices), gain);
        }
    }
}

fn strike(out: &mut [f32], orb: bool, pitch: usize, level: f32) {
    // Four nearby tunings of a small bell and a soft rising bubble. The
    // second resonator in the bell rings a fifth above its fundamental.
    let ratio = [1., 1.059_463, 0.943_874, 1.029_302][pitch];
    let len = out.len();
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let voice = if orb {
            let phase = TAU * 987.77 * ratio * t;
            let attack = 1. - (-1100. * t).exp();
            let body = phase.sin() * (-21. * t).exp();
            let ring = (phase * 1.5).sin() * 0.38 * (-28. * t).exp()
                + (phase * 3.03).sin() * 0.17 * (-55. * t).exp();
            0.10 * attack * (body + ring)
        } else {
            // Integrate the pitch curve so the transition has no clicks.
            let phase = TAU * ratio * (805. * t - (475. / 55.) * (1. - (-55. * t).exp()));
            let envelope = (1. - (-610. * t).exp()) * (-53. * t).exp();
            0.20 * envelope * (phase.sin() + 0.15 * (phase * 2.).sin())
        };
        *sample += level * voice * ((len - i - 1) as f32 / 144.).min(1.);
    }
}

pub(super) fn render(voices: &[Voice], gain: f32, seed: u32) -> Vec<f32> {
    let Some(first) = voices.iter().map(|e| e.tick).min() else {
        return vec![];
    };
    // Sum coincident voices of equal pitch before synthesis. Even a chest
    // emptying at once only needs four oscillators per sound and tick.
    let mut groups = [[0_f32; 8]; SOUND_WINDOW as usize];
    for (i, voice) in voices.iter().enumerate() {
        let age = voice.tick - first;
        if age < SOUND_WINDOW {
            let pitch = (seed as usize).wrapping_add(i) % 4;
            groups[age as usize][usize::from(voice.orb) * 4 + pitch] += voice.level;
        }
    }
    let mut samples = Vec::new();
    for (tick, group) in groups.into_iter().enumerate() {
        let start = tick * TICK;
        for (index, level) in group.into_iter().enumerate() {
            if level <= 0. {
                continue;
            }
            let orb = index >= 4;
            let end = start + if orb { CHIME } else { POP };
            samples.resize(samples.len().max(end), 0.);
            strike(&mut samples[start..end], orb, index % 4, level);
        }
    }
    // Leave quiet sounds alone and apply the listener's slider last.
    let peak = samples.iter().fold(0.23_f32, |p, s| p.max(s.abs()));
    for s in &mut samples {
        *s *= gain * 0.23 / peak;
    }
    samples
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use rustcraft_survival::Stack;
    use std::sync::mpsc;

    fn transfer(tick: u64, count: u8, complete: bool) -> Collection {
        Collection {
            tick,
            at: [0.; 3],
            feet: [0.; 3],
            local: true,
            kind: Collected::Item {
                entity: 12,
                stack: Stack {
                    count,
                    ..Stack::one(45)
                },
                complete,
            },
        }
    }

    #[test]
    fn a_pile_and_a_partial_transfer_each_pop_once_and_respect_the_listener() {
        let (tx, rx) = mpsc::sync_channel(4);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let pile = transfer(10, 5, true);
        let partial = Collection {
            local: false,
            ..transfer(11, 2, false)
        };
        let history = [pile, partial];
        audio.collections(&history, 9, 10, [0.; 3], 0.7);
        audio.collections(&history, 10, 11, [8., 0., 0.], 0.5);
        for (gain, level) in [(0.7, 1.), (0.5, 0.25)] {
            let tone = rx.try_recv().unwrap();
            assert_eq!(tone.gain, gain);
            let Cue::Collections(batch) = &tone.cue else {
                panic!()
            };
            assert_eq!(batch.len(), 1);
            assert!(!batch[0].orb);
            assert_eq!(batch[0].level, level);
            assert_eq!(super::super::render(tone).len(), POP);
        }
        audio.collections(&history, 11, 12, [0.; 3], 1.);
        audio.collections(&history, 9, 11, [0.; 3], 0.);
        audio.collections(&history, 9, 11, [16., 0., 0.], 1.);
        audio.collections(&[transfer(11, 0, false)], 10, 11, [0.; 3], 1.);
        audio.collections(&[], 10, 11, [0.; 3], 1.);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn mixed_rapid_receipts_keep_timing_with_bounded_peaks_and_linear_volume() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let mut events = vec![transfer(10, 5, true)];
        for tick in 10..18 {
            events.push(Collection {
                tick,
                kind: Collected::Experience(1),
                ..events[0]
            });
        }
        audio.collections(&events, 9, 17, [0.; 3], 1.);
        let Cue::Collections(batch) = rx.try_recv().unwrap().cue else {
            panic!()
        };
        assert_eq!(batch.len(), 9);
        assert_eq!(batch.iter().filter(|v| v.orb).count(), 8);
        let normal = render(&batch, 1., 3);
        let quiet = render(&batch, 0.25, 3);
        assert_eq!(normal.len(), TICK * 7 + CHIME);
        assert!(normal.iter().zip(&quiet).all(|(&a, &b)| a * 0.25 == b));
        assert_ne!(normal, render(&batch, 1., 4));
        assert_eq!(normal[0], 0.);
        assert_eq!(normal.last(), Some(&0.));
        for n in 0..8 {
            assert!(
                normal[TICK * n..TICK * (n + 1)]
                    .iter()
                    .any(|s| s.abs() > 0.04)
            );
        }
        let storm = render(&batch.repeat(28), 1., 17);
        assert!(storm.iter().all(|s| s.abs() < 0.231));
        assert!(storm.iter().any(|s| s.abs() > 0.22));
    }
}
