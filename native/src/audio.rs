//! Original, short synthesized cues. Audio generation and opening the playback device
//! run off the render thread. A missing output device leaves the game playable.
use rodio::{OutputStreamBuilder, buffer::SamplesBuffer};
use std::{
    f32::consts::TAU,
    sync::mpsc::{self, SyncSender},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
enum Cue {
    Step,
    Dig,
    Place,
    Hurt,
    Water,
    Music,
}
struct Tone {
    cue: Cue,
    gain: f32,
    variant: u32,
}

fn render(t: Tone) -> Vec<f32> {
    const RATE: f32 = 24_000.;
    if matches!(t.cue, Cue::Music) {
        let notes = [146.83, 220., 261.63, 196., 174.61, 220., 164.81, 196.];
        return (0..(RATE as usize * 12))
            .map(|i| {
                let time = i as f32 / RATE;
                let beat = (time / 1.5) as usize;
                let envelope = (1. - (-15. * (time % 1.5)).exp()) * (-2.8 * (time % 1.5)).exp();
                let note = notes[(beat + t.variant as usize) % notes.len()];
                t.gain
                    * 0.13
                    * envelope
                    * ((TAU * note * time).sin() + 0.25 * (TAU * note * 2. * time).sin())
            })
            .collect();
    }
    let (pitch, noise, decay) = match t.cue {
        Cue::Step => (88., 0.68, 0.037),
        Cue::Dig => (233., 0.7, 0.065),
        Cue::Place => (122., 0.45, 0.051),
        Cue::Hurt => (78., 0.19, 0.12),
        Cue::Water => (420., 0.77, 0.09),
        Cue::Music => unreachable!(),
    };
    let mut state = t.variant.wrapping_mul(991).wrapping_add(1);
    (0..(RATE * decay * 6.) as usize)
        .map(|i| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (state >> 8) as f32 / 8388608. - 1.;
            let time = i as f32 / RATE;
            let env = (1. - (-time * 720.).exp()) * (-time / decay).exp();
            ((TAU * pitch * time).sin() * (1. - noise) + noise * n) * env * t.gain * 0.3
        })
        .collect()
}

#[derive(Default)]
pub struct Audio {
    tx: Option<SyncSender<Tone>>,
    previous: Option<([f32; 3], u8)>,
    stride: f32,
    last_music: Option<Instant>,
    sequence: u32,
}
impl Audio {
    fn play(&mut self, cue: Cue, gain: f32) {
        if gain <= 0. {
            return;
        }
        let tx = self.tx.get_or_insert_with(|| {
            let (tx, rx) = mpsc::sync_channel::<Tone>(16);
            std::thread::spawn(move || {
                let Ok(mut device) = OutputStreamBuilder::open_default_stream() else {
                    return;
                };
                device.log_on_drop(false);
                for tone in rx {
                    device
                        .mixer()
                        .add(SamplesBuffer::new(1, 24_000, render(tone)));
                }
            });
            tx
        });
        self.sequence = self.sequence.wrapping_add(1);
        let _ = tx.try_send(Tone {
            cue,
            gain,
            variant: self.sequence,
        });
    }
    pub fn edit(&mut self, placed: bool, gain: f32) {
        self.play(if placed { Cue::Place } else { Cue::Dig }, gain);
    }
    pub fn update(&mut self, feet: [f32; 3], health: u8, wet: bool, sound: f32, music: f32) {
        let now = Instant::now();
        if let Some((prev, hp)) = self.previous {
            let d = (feet[0] - prev[0]).hypot(feet[2] - prev[2]);
            if health < hp {
                self.play(Cue::Hurt, sound);
            }
            if d < 2. && (feet[1] - prev[1]).abs() < 0.08 {
                self.stride += d;
                if self.stride > 1.8 {
                    self.stride = 0.;
                    self.play(if wet { Cue::Water } else { Cue::Step }, sound);
                }
            }
        }
        let last = self.last_music.get_or_insert(now);
        if now.duration_since(*last) >= Duration::from_secs(65) {
            *last = now;
            self.play(Cue::Music, music);
        }
        self.previous = Some((feet, health));
    }
    pub fn pause(&mut self) {
        self.previous = None;
    }
}
