//! Protect the sum of simultaneous effects, notes and music. Mixing at
//! source rate keeps the filter ahead of device conversion without buffering.
use crate::score::{Fader, Lake};
use rodio::{
    Source,
    mixer::{Mixer, MixerSource, mixer},
};
use std::time::Duration;

pub(super) fn mix(fader: Fader) -> (Mixer, impl Source<Item = f32> + Send + 'static) {
    let (bus, output) = mixer(2, 24_000);
    // Lake also keeps the bus alive in the silent gaps between cues.
    bus.add(Lake::new(fader));
    (bus, Output(output))
}

struct Output(MixerSource);

impl Iterator for Output {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        self.0.next().map(limit)
    }
}

// Same zero-delay curve as web/platform.js. Unit slope at the knee.
fn limit(sample: f32) -> f32 {
    let excess = sample.abs() - 0.625;
    if excess <= 0. {
        sample
    } else {
        (0.625 + 0.3125 * excess / (0.3125 + excess)).copysign(sample)
    }
}

impl Source for Output {
    fn current_span_len(&self) -> Option<usize> {
        self.0.current_span_len()
    }
    fn channels(&self) -> u16 {
        self.0.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.0.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.0.total_duration()
    }
}

#[test]
fn overlapping_voices_share_headroom_without_delaying_or_pumping_quiet_sounds() {
    use rodio::buffer::SamplesBuffer;
    let (bus, mut output) = mix(Fader::default());
    assert!(output.by_ref().take(4800).all(|x| x == 0.));
    let input = [0.25, -0.125, 0.3125, -0.3125, 0.5, -0.5, 1., -1., 0.1, -0.1];
    for _ in 0..2 {
        bus.add(SamplesBuffer::new(2, 24_000, input.to_vec()));
    }
    for x in input {
        let y = output.next().unwrap();
        assert_eq!(y, limit(x * 2.));
        if x.abs() <= 0.3125 {
            assert_eq!(y, 2. * x);
        } else {
            assert!((0.625..0.938).contains(&y.abs()));
        }
    }
    assert_eq!(output.next(), Some(0.));
}
