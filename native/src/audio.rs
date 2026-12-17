//! Original, short synthesized cues. Audio generation and opening the playback device
//! run off the render thread. A missing output device leaves the game playable.
#[cfg(not(target_arch = "wasm32"))]
use rodio::{OutputStreamBuilder, Source, buffer::SamplesBuffer};
mod collections;
mod devices;
mod footsteps;
mod interaction;
mod wildlife;
use rustcraft_survival::life::{ActionSound, Explorer, FieldAction};
use rustcraft_voxel::machines::Note;
use std::f32::consts::TAU;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, SyncSender};
use web_time::{Duration, Instant};

enum Cue {
    Step,
    Dig,
    Timber,
    Crunch,
    Glass,
    Till,
    Grow,
    Ignite,
    Blast,
    Button,
    Place,
    Hurt,
    Water,
    Music,
    Title,
    Action(ActionSound),
    Collections(Vec<collections::Voice>),
    Notes(Vec<(Note, f32)>),
    Devices(Vec<(rustcraft_voxel::machines::DeviceEvent, f32)>),
    Wildlife(wildlife::Voice),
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
        Cue::Timber => (146., 0.37, 0.078),
        Cue::Crunch => (93., 0.94, 0.055),
        Cue::Till => (119., 0.81, 0.045),
        Cue::Grow => (372., 0.32, 0.049),
        Cue::Glass => (1320., 0.24, 0.11),
        Cue::Ignite => (860., 0.84, 0.17),
        Cue::Blast => (62., 0.54, 0.26),
        Cue::Button => (392., 0.13, 0.039),
        Cue::Place => (122., 0.45, 0.051),
        Cue::Hurt => (78., 0.19, 0.12),
        Cue::Water => (420., 0.77, 0.09),
        Cue::Action(sound) => return interaction::render(t, sound),
        Cue::Collections(events) => return collections::render(&events, t.gain, t.variant),
        Cue::Devices(events) => return devices::render(&events, t.gain, t.variant),
        Cue::Notes(notes) => return crate::chime::render(&notes, t.gain),
        Cue::Wildlife(voice) => return wildlife::render(voice, t.gain),
        Cue::Music | Cue::Title => unreachable!(),
    };
    let mut state = t.variant.wrapping_mul(991).wrapping_add(1);
    (0..(RATE * decay * 6.) as usize)
        .map(|i| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (state >> 8) as f32 / 8388608. - 1.;
            let time = i as f32 / RATE;
            let env = (1. - (-time * 720.).exp()) * (-time / decay).exp();
            let phase = if matches!(t.cue, Cue::Grow) {
                // A short rising tone over the initial rustle.
                TAU * pitch * (time + 2. * time * time)
            } else if matches!(t.cue, Cue::Blast) {
                // A quick initial crack settling into a low rumble.
                TAU * pitch * (time + 0.045 * (1. - (-30. * time).exp()))
            } else {
                TAU * pitch * time
            };
            (phase.sin() * (1. - noise) + noise * n) * env * t.gain * 0.3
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
    audio.update(&explorer, 1., 0.);
    assert!(rx.try_recv().is_err());
    audio.update(&explorer, 0., 0.35);
    let tone = rx.try_recv().unwrap();
    assert!(matches!(tone.cue, Cue::Music) && render(tone).iter().any(|v| v.abs() > 0.02));
    audio.edit(true, rustcraft_voxel::Block::Stone, 0.);
    audio.update(&explorer, 1., 0.35);
    assert!(rx.try_recv().is_err());
    audio.edit(true, rustcraft_voxel::Block::Stone, 1.);
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Place));
}

#[derive(Default)]
pub struct Audio {
    #[cfg(not(target_arch = "wasm32"))]
    tx: Option<SyncSender<Tone>>,
    wildlife: wildlife::Nearby,
    previous_feet: Option<[f32; 3]>,
    previous_health: Option<u8>,
    stride: f32,
    last_music: Option<Instant>,
    sequence: u32,
    fader: crate::score::Fader,
    ambient: crate::score::Fader,
    title: bool,
}
impl Audio {
    #[cfg(target_arch = "wasm32")]
    fn play(&mut self, cue: Cue, gain: f32) {
        if gain > 0. && !matches!(cue, Cue::Title) {
            self.sequence = self.sequence.wrapping_add(1);
            let music = matches!(cue, Cue::Music);
            let samples = render(Tone {
                cue,
                gain: if music { 1. } else { gain },
                variant: self.sequence,
            });
            crate::web::play_samples(&samples, 24_000, music);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn play(&mut self, cue: Cue, gain: f32) {
        if gain <= 0. {
            return;
        }
        let tx = self.tx.get_or_insert_with(|| {
            let (tx, rx) = mpsc::sync_channel::<Tone>(16);
            let fader = self.fader.clone();
            let ambient = self.ambient.clone();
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
                                stream.mixer().add(crate::score::Lake::new(fader.clone()));
                                output = Some(stream);
                            }
                            Err(e) => eprintln!("RustCraft audio output unavailable: {e}"),
                        }
                    }
                    let Some(device) = &output else {
                        continue;
                    };
                    if matches!(tone.cue, Cue::Title) {
                        continue;
                    }
                    if matches!(tone.cue, Cue::Music) {
                        // Keep the gameplay cue responsive to the slider and fade
                        // it out when the player goes back to the lake.
                        let mut gain = tone.gain;
                        let fader = ambient.clone();
                        let music =
                            SamplesBuffer::new(1, 24_000, render(Tone { gain: 1., ..tone }))
                                .amplify(gain)
                                .periodic_access(Duration::from_millis(8), move |source| {
                                    gain += (fader.gain() - gain) * 0.09;
                                    source.set_factor(gain);
                                });
                        device.mixer().add(music);
                    } else {
                        device
                            .mixer()
                            .add(SamplesBuffer::new(1, 24_000, render(tone)));
                    }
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
    pub fn title(&mut self, gain: f32) {
        self.fader.set(gain);
        #[cfg(target_arch = "wasm32")]
        crate::web::volumes(gain, self.ambient.gain());
        if gain > 0. && !self.title {
            self.play(Cue::Title, 1.);
        }
        if self.title && gain == 0. {
            self.last_music = Some(Instant::now());
        }
        self.title = gain > 0.;
    }
    pub fn notes(&mut self, notes: Vec<(Note, f32)>, gain: f32) {
        self.play(Cue::Notes(notes), gain);
    }
    pub fn click(&mut self, gain: f32) {
        self.play(Cue::Button, gain * 0.55);
    }
    pub fn edit(&mut self, placed: bool, block: rustcraft_voxel::Block, gain: f32) {
        let cue = match block.launch_id() {
            5 | 17 | 25 | 47 | 53 | 54 | 58 | 64 | 65 | 72 | 84 | 85 | 96 | 107 => Cue::Timber,
            2 | 3 | 6 | 12 | 13 | 18 | 31 | 35 | 37..=40 | 59 | 60 | 78 | 80 | 82 | 83 => {
                Cue::Crunch
            }
            20 | 79 | 102 if !placed => Cue::Glass,
            _ if placed => Cue::Place,
            _ => Cue::Dig,
        };
        self.play(cue, if placed { 0.8 * gain } else { gain });
    }
    pub fn field(&mut self, action: FieldAction, gain: f32) {
        match action {
            FieldAction::BreakIce(_) => self.edit(false, rustcraft_voxel::Block::Ice, gain),
            FieldAction::Till => self.play(Cue::Till, gain * 0.8),
            FieldAction::Grow => self.play(Cue::Grow, gain * 0.55),
        }
    }
    pub fn ignite(&mut self, gain: f32) {
        self.play(Cue::Ignite, gain * 0.65);
    }
    pub fn blast(&mut self, gain: f32) {
        self.play(Cue::Blast, gain);
    }
    pub fn update(&mut self, explorer: &Explorer, sound: f32, music: f32) {
        let now = Instant::now();
        self.ambient.set(music);
        let health = explorer.vitals.health;
        if self
            .previous_health
            .replace(health)
            .is_some_and(|hp| health < hp)
        {
            self.play(Cue::Hurt, sound);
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
        self.reset_wildlife();
        self.ambient.set(0.);
        self.previous_feet = None;
        self.previous_health = None;
        self.stride = 0.;
    }
}

#[test]
fn title_only_starts_once_and_live_music_fades_between_screens() {
    let (tx, rx) = mpsc::sync_channel(4);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    audio.title(0.);
    assert!(rx.try_recv().is_err());
    audio.title(0.5);
    audio.title(0.25);
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Title));
    assert_eq!(audio.fader.gain(), 0.25);
    audio.title(0.);
    audio.update(&Explorer::default(), 0., 0.75);
    assert_eq!(audio.fader.gain(), 0.);
    assert_eq!(audio.ambient.gain(), 0.75);
    assert!(rx.try_recv().is_err());
    audio.pause();
    assert_eq!(audio.ambient.gain(), 0.);
}

#[test]
fn muted_or_repeated_notes_never_open_a_second_stream_or_replay() {
    use rustcraft_voxel::machines::{Instrument, Note};
    let (tx, rx) = mpsc::sync_channel(4);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut chime = crate::chime::Chime::default();
    let a = Note {
        at: [0; 3],
        tick: 7,
        pitch: 12,
        instrument: Instrument::Harp,
    };
    let b = Note {
        tick: 8,
        pitch: 24,
        instrument: Instrument::Bass,
        ..a
    };
    let c = Note {
        tick: 8,
        at: [48, 0, 0],
        ..a
    };
    for (now, gain) in [(7, 0.), (8, 0.5), (9, 1.), (20, 1.)] {
        chime.update(&mut audio, &[a, b, c], now, [0.5; 3], gain);
    }
    let played = rx.try_recv().unwrap();
    assert!(matches!(&played.cue, Cue::Notes(notes) if notes == &[(b, 1.)]));
    assert_eq!(played.gain, 0.5);
    let samples = render(played);
    assert!(samples.iter().any(|s| s.abs() > 0.05));
    assert!(samples.iter().all(|s| s.abs() <= 0.1));
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_large_chord_uses_one_queue_entry_and_late_replies_cannot_replay_it() {
    use rustcraft_voxel::machines::Instrument;
    let (tx, rx) = mpsc::sync_channel(1);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut chime = crate::chime::Chime::default();
    let mut events: Vec<_> = (-12..=12)
        .map(|x| Note {
            tick: 20,
            at: [x, 0, 0],
            pitch: 15,
            instrument: Instrument::Harp,
        })
        .collect();
    events.insert(0, events[0]);
    let feet = [0.5; 3];
    chime.update(&mut audio, &events, 29, feet, 1.);
    let tone = rx.try_recv().unwrap();
    let Cue::Notes(ref chord) = tone.cue else {
        panic!()
    };
    assert_eq!(chord.len(), 25);
    assert_eq!(chord[12].1, 1.);
    assert_eq!(chord[0].1, 0.75);
    assert_eq!(chord[24].1, 0.75);
    let samples = render(tone);
    assert!(samples.iter().all(|s| s.abs() <= 1.));
    assert!(samples.iter().any(|s| s.abs() > 0.99));
    for clock in [29, 30, 20, 29] {
        chime.update(&mut audio, &events, clock, feet, 1.);
        assert!(rx.try_recv().is_err());
    }
    // The same note on each subsequent tick must play each time.
    for tick in [31, 32] {
        let n = Note {
            tick,
            at: [0; 3],
            ..events[0]
        };
        chime.update(&mut audio, &[n, n], tick, feet, 1.);
        assert!(matches!(rx.try_recv().unwrap().cue, Cue::Notes(bank) if bank == [(n,1.)]));
        chime.update(&mut audio, &[n], tick, feet, 1.);
        assert!(rx.try_recv().is_err());
    }
}

#[test]
fn sparse_link_actions_keep_their_original_tick_and_do_not_repeat() {
    use rustcraft_survival::life::Gesture;
    use rustcraft_voxel::machines::{DeviceEvent, DeviceSound};
    let (tx, rx) = mpsc::sync_channel(4);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    for sound in [
        ActionSound::PourWater,
        ActionSound::DrawWater,
        ActionSound::Bite,
        ActionSound::Sip,
        ActionSound::Finish,
        ActionSound::Gulp,
    ] {
        for gap in [5, 6, 8, 9] {
            let gesture = Gesture {
                sound: Some((101, sound)),
                ..Default::default()
            };
            let event = DeviceEvent {
                at: [0; 3],
                tick: 101,
                sound: DeviceSound::Lever(true),
            };
            let now = 100 + gap;
            for (previous, at) in [(100, now), (now, now), (now, now - 2), (now, now + 1)] {
                audio.gesture(gesture, previous, at, 0., 1.);
                audio.devices(std::iter::once(event), previous, at, [0.5; 3], 1.);
            }
            if gap <= 8 {
                assert!(matches!(rx.try_recv().unwrap().cue,Cue::Action(s) if s==sound));
                assert!(matches!(rx.try_recv().unwrap().cue,Cue::Devices(d) if d==[(event,1.)]));
            }
            assert!(rx.try_recv().is_err());
        }
    }
}

#[test]
fn sparse_link_notes_skip_prearrival_history_in_each_scene() {
    use rustcraft_voxel::machines::Instrument;
    let (tx, rx) = mpsc::sync_channel(4);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut chime = crate::chime::Chime::default();
    let note = |tick| Note {
        at: [0; 3],
        tick,
        pitch: 12,
        instrument: Instrument::Harp,
    };
    for (start, coalesced) in [(1000, false), (20, true)] {
        chime.begin_scene(start);
        let past = note(start - 1);
        let at_join = note(start);
        let fresh = note(start + 1);
        if !coalesced {
            chime.update(&mut audio, &[past, at_join], start, [0.5; 3], 1.);
            assert!(rx.try_recv().is_err());
        }
        for tick in [start + 6, start + 6, start + 2, start + 8] {
            chime.update(
                &mut audio,
                &[past, at_join, fresh, fresh],
                tick,
                [0.5; 3],
                1.,
            );
        }
        assert!(matches!(rx.try_recv().unwrap().cue,Cue::Notes(bank) if bank==[(fresh,1.)]));
        assert!(rx.try_recv().is_err());
    }
}

#[test]
fn field_feedback_plays_one_material_or_action_sound_and_respects_mute() {
    let (tx, rx) = mpsc::sync_channel(8);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    for action in [
        FieldAction::BreakIce([1, 2, 3]),
        FieldAction::Till,
        FieldAction::Grow,
    ] {
        audio.field(action, 0.);
        assert!(rx.try_recv().is_err());
        audio.field(action, 0.5);
        let tone = rx.try_recv().unwrap();
        assert!(matches!(
            (action, &tone.cue),
            (FieldAction::BreakIce(_), Cue::Glass)
                | (FieldAction::Till, Cue::Till)
                | (FieldAction::Grow, Cue::Grow)
        ));
        assert!(tone.gain > 0. && tone.gain <= 0.5);
        let samples = render(tone);
        assert!(samples.iter().all(|v| v.is_finite() && v.abs() <= 1.));
        assert!(samples.iter().any(|v| v.abs() > 0.02));
        assert!(rx.try_recv().is_err());
    }
}
