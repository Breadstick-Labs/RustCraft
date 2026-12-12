//! Original, short synthesized cues. Audio generation and opening the playback device
//! run off the render thread. A missing output device leaves the game playable.
use rodio::{OutputStreamBuilder, buffer::SamplesBuffer};
use rustcraft_survival::life::Explorer;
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
                    * 0.32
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

#[test]
fn gameplay_starts_music_and_respects_independent_gains() {
    let (tx, rx) = mpsc::sync_channel(8);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let explorer = Explorer::default();
    audio.update([0.; 3], &explorer, 1., 0.);
    assert!(rx.try_recv().is_err());
    audio.update([0.; 3], &explorer, 0., 0.35);
    let tone = rx.try_recv().unwrap();
    assert!(matches!(tone.cue, Cue::Music) && render(tone).iter().any(|v| v.abs() > 0.02));
    audio.edit(true, 0.);
    audio.update([0.; 3], &explorer, 1., 0.35);
    assert!(rx.try_recv().is_err());
    audio.edit(true, 1.);
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Place));
}

#[test]
fn flight_discards_stride_and_landing_starts_a_new_one() {
    let (tx, rx) = mpsc::sync_channel(16);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut explorer = Explorer::default();
    audio.update([0., 10., 0.], &explorer, 1., 0.);
    audio.update([1.5, 10., 0.], &explorer, 1., 0.);
    explorer.flying = true;
    explorer.vitals.health -= 1;
    for x in 2..9 {
        audio.update([x as f32, 10., 0.], &explorer, 1., 0.);
    }
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Hurt));
    assert!(rx.try_recv().is_err());
    explorer.flying = false;
    audio.update([9., 10., 0.], &explorer, 1., 0.);
    audio.update([10., 10., 0.], &explorer, 1., 0.);
    assert!(rx.try_recv().is_err());
    audio.update([11., 10., 0.], &explorer, 1., 0.);
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Step));
}

#[derive(Default)]
pub struct Audio {
    pub pending_edit: Option<(rustcraft_net::Edit, Instant)>,
    tx: Option<SyncSender<Tone>>,
    previous_feet: Option<[f32; 3]>,
    previous_health: Option<u8>,
    stride: f32,
    last_music: Option<Instant>,
    last_dig: Option<Instant>,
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
                let mut output = None;
                let mut last_attempt = None;
                for tone in rx {
                    let now = Instant::now();
                    if output.is_none()
                        && last_attempt
                            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(2))
                    {
                        last_attempt = Some(now);
                        match OutputStreamBuilder::open_default_stream() {
                            Ok(mut stream) => {
                                stream.log_on_drop(false);
                                output = Some(stream);
                            }
                            Err(e) => eprintln!("RustCraft audio output unavailable: {e}"),
                        }
                    }
                    let Some(device) = &output else {
                        continue;
                    };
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
    pub fn dig(&mut self, mining: bool, gain: f32) {
        if !mining {
            self.last_dig = None;
            return;
        }
        let now = Instant::now();
        if self
            .last_dig
            .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(300))
        {
            self.play(Cue::Dig, gain);
            self.last_dig = Some(now);
        }
    }
    pub fn update(&mut self, feet: [f32; 3], explorer: &Explorer, sound: f32, music: f32) {
        let now = Instant::now();
        let health = explorer.vitals.health;
        if self
            .previous_health
            .replace(health)
            .is_some_and(|hp| health < hp)
        {
            self.play(Cue::Hurt, sound);
        }
        if explorer.flying || explorer.mount.is_some() {
            self.previous_feet = None;
            self.stride = 0.;
        } else if let Some(prev) = self.previous_feet.replace(feet) {
            let d = (feet[0] - prev[0]).hypot(feet[2] - prev[2]);
            if d < 2. && (feet[1] - prev[1]).abs() < 0.08 {
                self.stride += d;
                if self.stride > 1.8 {
                    self.stride = 0.;
                    let cue = if explorer.vitals.air < 300 {
                        Cue::Water
                    } else {
                        Cue::Step
                    };
                    self.play(cue, sound);
                }
            }
        }
        if music > 0.
            && self
                .last_music
                .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(65))
        {
            self.last_music = Some(now);
            self.play(Cue::Music, music);
        }
    }
    pub fn pause(&mut self) {
        self.previous_feet = None;
        self.previous_health = None;
        self.stride = 0.;
        self.last_dig = None;
    }
}
