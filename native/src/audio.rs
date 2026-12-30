//! Original, short synthesized cues. Audio generation and opening the playback device
//! run off the render thread. A missing output device leaves the game playable.
#[cfg(not(target_arch = "wasm32"))]
use rodio::{OutputStreamBuilder, Source, buffer::SamplesBuffer};
mod brewing;
mod canopy;
mod chests;
mod collections;
mod devices;
mod fireflies;
mod footsteps;
mod freight;
mod hearth;
mod interaction;
mod materials;
#[cfg(not(target_arch = "wasm32"))]
mod output;
pub(crate) mod stonecutter;
mod water;
mod wildlife;
use materials::Impact;
use rustcraft_survival::life::{ActionSound, Explorer, FieldAction};
use rustcraft_voxel::Block;
use rustcraft_voxel::machines::Note;
use std::f32::consts::TAU;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, SyncSender};
use web_time::{Duration, Instant};
pub(crate) use wildlife::head_call;

mod ink;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JournalCue {
    Show,
    Challenge,
    Hide,
}

enum Cue {
    Contact(Impact, Block),
    Till,
    Grow,
    Bud,
    Wither,
    ShelfFall,
    ShelfBounce,
    Canopy,
    Fireflies,
    Crackle,
    Douse,
    PickBerries,
    ClipVine,
    Flatten,
    Ink(bool),
    Scrape,
    RemoveWax,
    Wax,
    StatuePose(u8),
    Ignite,
    Blast,
    Button,
    Journal(JournalCue),
    Saw(stonecutter::Saw),
    Brewing(rustcraft_survival::life::StandSound),
    Hurt,
    Music,
    Title,
    Action(ActionSound),
    PositionedAction(ActionSound, f32),
    Collections(Vec<collections::Voice>),
    Notes(Vec<(Note, f32, bool)>),
    Devices(Vec<(rustcraft_voxel::machines::DeviceEvent, f32)>),
    Wildlife(wildlife::Voice),
    Positioned(wildlife::Voice, f32),
    Lodged(u32, f32),
    Freight(f32),
    Paddle(bool),
    InsideCart(bool),
    Chest(Block, bool),
}
struct Tone {
    cue: Cue,
    gain: f32,
    variant: u32,
}

const RATE: f32 = 24_000.;

fn render(t: Tone) -> Vec<f32> {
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
        Cue::Contact(hit, block) => return materials::render(hit, block, t.gain, t.variant),
        Cue::Till => return materials::render(Impact::Till, Block::Dirt, t.gain, t.variant),
        Cue::Chest(block, opening) => {
            return chests::render(block, opening, t.gain, t.variant);
        }
        Cue::Canopy => return canopy::render(t.gain, t.variant),
        Cue::Crackle => return hearth::render(t.gain, t.variant, false),
        Cue::Douse => return hearth::render(t.gain, t.variant, true),
        Cue::Fireflies => return fireflies::render(t.gain, t.variant),
        Cue::Bud => (462., 0.38, 0.068),
        Cue::Wither => (278., 0.64, 0.092),
        Cue::ShelfFall => (96., 0.72, 0.047),
        Cue::ShelfBounce => (128., 0.23, 0.083),
        Cue::Grow => (372., 0.32, 0.049),
        Cue::PickBerries => (512., 0.41, 0.028),
        Cue::ClipVine => (1096., 0.73, 0.024),
        Cue::Flatten => (117., 0.78, 0.069),
        Cue::Ink(glow) => return ink::splotch(glow, t.gain, t.variant),
        Cue::Scrape => (714., 0.68, 0.061),
        Cue::RemoveWax => (375., 0.82, 0.049),
        Cue::Wax => (548., 0.81, 0.083),
        // A spring click with a rising series of detents. The wrap back
        // to standing resolves to the lowest note.
        Cue::StatuePose(pose) => ([466., 554., 698., 831.][usize::from(pose)], 0.46, 0.044),
        Cue::Ignite => (673., 0.88, 0.13),
        Cue::Blast => (58., 0.54, 0.22),
        Cue::Saw(cue) => return stonecutter::render(cue, t.gain, t.variant),
        Cue::Brewing(cue) => return brewing::render(cue, t.gain, t.variant),
        Cue::Button => (392., 0.13, 0.035),
        Cue::Journal(JournalCue::Show) => (680., 0.16, 0.054),
        Cue::Journal(JournalCue::Challenge) => (880., 0.04, 0.145),
        Cue::Journal(JournalCue::Hide) => (315., 0.42, 0.035),
        Cue::Hurt => (99., 0.27, 0.098),
        Cue::Action(sound) | Cue::PositionedAction(sound, _) => {
            return interaction::render(t, sound);
        }
        Cue::Collections(events) => return collections::render(&events, t.gain, t.variant),
        Cue::Devices(events) => return devices::render(&events, t.gain, t.variant),
        Cue::Notes(notes) => return crate::chime::render(&notes, t.gain),
        Cue::Lodged(seed, _) => {
            let speed = 0.93 + 0.14 * (seed & 255) as f32 / 255.;
            return wildlife::sample_clip(
                include_bytes!("audio/wildlife/launch/thunk.ulaw"),
                speed,
                t.gain * 0.46,
            );
        }
        Cue::Positioned(voice, _) | Cue::Wildlife(voice) => return wildlife::render(voice, t.gain),
        Cue::Paddle(wet) => return freight::paddle(wet, t.gain, t.variant),
        Cue::InsideCart(wet) => return freight::interior(wet, t.gain, t.variant),
        Cue::Freight(pitch) => return freight::render(pitch, t.gain, t.variant),
        Cue::Music | Cue::Title => unreachable!(),
    };
    let mut state = t.variant.wrapping_mul(991).wrapping_add(1);
    let mut low = 0.;
    let mut smooth = 0.;
    let variation = (t.variant.wrapping_mul(0x9e37_79b9) >> 16) as f32 / 65535. - 0.5;
    let pitch = pitch
        * match t.cue {
            Cue::PickBerries => 1. + variation * 0.4,
            Cue::ClipVine | Cue::Flatten => 1.,
            Cue::Scrape | Cue::RemoveWax | Cue::Wax => [0.9, 1., 1.1][(t.variant % 3) as usize],
            _ => 1. + variation * 0.10,
        };
    (0..(RATE * decay * 6.) as usize)
        .map(|i| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (state >> 8) as f32 / 8388608. - 1.;
            let time = i as f32 / RATE;
            // Darken the tail of the initial crack as the rumble takes over.
            let filter = if matches!(t.cue, Cue::Blast) {
                0.095 + 0.36 * (-34. * time).exp()
            } else {
                0.42
            };
            low += (n - low) * filter;
            smooth += (low - smooth) * filter;
            let env = (1. - (-time * 720.).exp()) * (-time / decay).exp();
            let phase = if matches!(t.cue, Cue::Wither) {
                TAU * pitch * (time + 0.063 * (1. - (-23. * time).exp()))
            } else if matches!(t.cue, Cue::ShelfBounce) {
                // Spring back from a low impact to a resonant pop.
                TAU * pitch * (1.8 * time - 0.04 * (1. - (-28. * time).exp()))
            } else if matches!(t.cue, Cue::Journal(JournalCue::Challenge)) {
                // A bright strike that settles quickly into a longer ring.
                TAU * pitch * (time - 0.006 * (1. - (-42. * time).exp()))
            } else if matches!(t.cue, Cue::Grow | Cue::PickBerries | Cue::Bud) {
                // A short rising tone over the initial rustle.
                TAU * pitch * (time + 2. * time * time)
            } else if matches!(t.cue, Cue::Scrape | Cue::RemoveWax) {
                // The edge rises against metal but slows as the wax lifts.
                let sweep = if matches!(t.cue, Cue::Scrape) {
                    0.86
                } else {
                    -0.52
                };
                TAU * pitch * (time + sweep * time * time)
            } else if matches!(t.cue, Cue::Blast) {
                // A quick initial crack settling into a low rumble.
                TAU * pitch * (time + 0.045 * (1. - (-30. * time).exp()))
            } else if matches!(t.cue, Cue::Hurt) {
                TAU * pitch * (time + 0.018 * (1. - (-46. * time).exp()))
            } else {
                TAU * pitch * time
            };
            let ring = phase.sin() + 0.18 * (phase * 1.93).sin();
            (ring * (1. - noise) + noise * smooth * 1.21) * env * t.gain * 0.245
        })
        .collect()
}

#[test]
fn journal_cues_respect_the_effects_gain_and_keep_the_exit_quiet() {
    let (tx, rx) = mpsc::sync_channel(3);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut length = 0;
    let mut gain = 0.;
    for cue in [JournalCue::Hide, JournalCue::Show, JournalCue::Challenge] {
        audio.journal(cue, 0.);
        assert!(rx.try_recv().is_err());
        audio.journal(cue, 0.5);
        let tone = rx.try_recv().unwrap();
        assert!(matches!(tone.cue, Cue::Journal(c) if c == cue));
        assert!(tone.gain >= gain && tone.gain <= 0.5);
        gain = tone.gain;
        let samples = render(tone);
        assert!(samples.len() > length);
        assert!(samples.iter().all(|v| v.abs() <= 0.2));
        assert!(samples.iter().any(|v| v.abs() > 0.005));
        length = samples.len();
    }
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
    assert!(matches!(
        rx.try_recv().unwrap().cue,
        Cue::Contact(Impact::Place, Block::Stone)
    ));
}

#[derive(Default)]
pub struct Audio {
    #[cfg(not(target_arch = "wasm32"))]
    tx: Option<SyncSender<Tone>>,
    wildlife: wildlife::Nearby,
    listener: water::Listener,
    masons: stonecutter::Masons,
    previous_feet: Option<[f32; 3]>,
    previous_health: Option<f32>,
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
            let pan = if let Cue::Positioned(_, p)
            | Cue::Lodged(_, p)
            | Cue::PositionedAction(_, p) = &cue
            {
                *p
            } else {
                0.
            };
            let samples = render(Tone {
                cue,
                gain: if music { 1. } else { gain },
                variant: self.sequence,
            });
            crate::web::play_samples(&samples, 24_000, music, pan);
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
                                let (bus, source) = output::mix(fader.clone());
                                stream.mixer().add(source);
                                output = Some((stream, bus));
                            }
                            Err(e) => eprintln!("RustCraft audio output unavailable: {e}"),
                        }
                    }
                    let Some((_stream, bus)) = &output else {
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
                        bus.add(music);
                    } else if let Cue::Positioned(_, pan)
                    | Cue::Lodged(_, pan)
                    | Cue::PositionedAction(_, pan) = tone.cue
                    {
                        let stereo: Vec<_> = render(tone)
                            .into_iter()
                            .flat_map(|v| [v * (1. - pan.max(0.)), v * (1. + pan.min(0.))])
                            .collect();
                        bus.add(SamplesBuffer::new(2, 24_000, stereo));
                    } else {
                        bus.add(SamplesBuffer::new(1, 24_000, render(tone)));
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
    pub fn notes(&mut self, notes: Vec<(Note, f32, bool)>, gain: f32) {
        self.play(Cue::Notes(notes), gain);
    }
    pub fn chest(&mut self, block: Block, opening: bool, gain: f32) {
        self.play(Cue::Chest(block, opening), gain);
    }

    pub fn click(&mut self, gain: f32) {
        self.play(Cue::Button, gain * 0.55);
    }
    pub(crate) fn journal(&mut self, cue: JournalCue, gain: f32) {
        let volume = match cue {
            JournalCue::Show => 0.50,
            JournalCue::Challenge => 0.75,
            JournalCue::Hide => 0.22,
        };
        self.play(Cue::Journal(cue), gain * volume);
    }
    pub fn statue_pose(&mut self, before: Block, after: Block, gain: f32) -> bool {
        if let Some(statue) = before.copper_statue()
            && statue.next_pose().block() == Some(after)
        {
            self.play(Cue::StatuePose(statue.next_pose().pose), gain);
            true
        } else {
            false
        }
    }
    pub fn edit(&mut self, placed: bool, block: Block, gain: f32) {
        let hit = if placed { Impact::Place } else { Impact::Break };
        self.play(Cue::Contact(hit, block), gain);
    }
    pub fn block_change(&mut self, before: Block, after: Block, gain: f32) {
        if before == Block::Pumpkin && after.launch_id() == 4256 {
            self.play(Cue::Action(ActionSound::Shear), gain);
        } else if after == Block::Air {
            self.edit(false, before, gain);
        } else {
            self.edit(true, after, gain);
        }
    }
    pub fn mine(&mut self, block: Block, gain: f32) {
        self.play(Cue::Contact(Impact::Tap, block), gain);
    }
    pub fn field(&mut self, action: FieldAction, gain: f32) {
        match action {
            FieldAction::BreakIce(_) => self.edit(false, rustcraft_voxel::Block::Ice, gain),
            FieldAction::Strip => self.play(Cue::Contact(Impact::Strip, Block::Log), gain * 0.8),
            FieldAction::Till => self.play(Cue::Till, gain * 0.8),
            FieldAction::PickBerries => self.play(Cue::PickBerries, gain),
            FieldAction::ClipVine => self.play(Cue::ClipVine, gain),
            FieldAction::Flatten => self.play(Cue::Flatten, gain),
            FieldAction::Ink { glow } => self.play(Cue::Ink(glow), gain),
            FieldAction::Scrape => self.play(Cue::Scrape, gain),
            FieldAction::RemoveWax => self.play(Cue::RemoveWax, gain),
            FieldAction::Wax => self.play(Cue::Wax, gain),
            FieldAction::Grow => self.play(Cue::Grow, gain * 0.55),
        }
    }
    pub fn shelf_landing(&mut self, bounce: bool, gain: f32) {
        self.play(
            if bounce {
                Cue::ShelfBounce
            } else {
                Cue::ShelfFall
            },
            gain,
        );
    }

    /// Local simulation sorts and deduplicates the edits for one tick.
    /// A growing tip becomes a branch and writes at least one new bud.
    /// Count the parent once, even when it splits into several buds.
    pub fn chorus_changes(
        &mut self,
        world: &rustcraft_voxel::World,
        feet: [f32; 3],
        changes: &[[i32; 3]],
        manual: Option<[i32; 3]>,
        gain: f32,
    ) {
        let mut nearest = 16.;
        let mut cue = None;
        for &p in changes {
            if Some(p) == manual {
                continue;
            }
            let distance =
                (glam::Vec3::from(p.map(|v| v as f32 + 0.5)) - glam::Vec3::from(feet)).length();
            if distance >= nearest {
                continue;
            }
            match world.loaded_block(p) {
                Some(Block::DeadChorusFlower) => cue = Some(Cue::Wither),
                Some(Block::ChorusPlant)
                    if [[0, 1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]]
                        .into_iter()
                        .any(|d| {
                            let q = std::array::from_fn(|i| p[i] + d[i]);
                            changes.binary_search(&q).is_ok()
                                && world
                                    .loaded_block(q)
                                    .and_then(Block::chorus_age)
                                    .is_some_and(|age| age < 5)
                        }) =>
                {
                    cue = Some(Cue::Bud)
                }
                _ => continue,
            }
            nearest = distance;
        }
        if let Some(cue) = cue {
            self.play(cue, gain * (1. - nearest / 16.));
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
        let health = explorer.vitals.exact_health();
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
        self.listener = Default::default();
        self.reset_wildlife();
        self.reset_masons();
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
    let world = rustcraft_voxel::World::new(42);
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
        chime.update(&mut audio, &[a, b, c], now, [0.5; 3], gain, &world);
    }
    let played = rx.try_recv().unwrap();
    assert!(matches!(&played.cue, Cue::Notes(notes) if notes == &[(b, 1.,false)]));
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
    let world = rustcraft_voxel::World::new(42);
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
    chime.update(&mut audio, &events, 29, feet, 1., &world);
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
        chime.update(&mut audio, &events, clock, feet, 1., &world);
        assert!(rx.try_recv().is_err());
    }
    // The same note on each subsequent tick must play each time.
    for tick in [31, 32] {
        let n = Note {
            tick,
            at: [0; 3],
            ..events[0]
        };
        chime.update(&mut audio, &[n, n], tick, feet, 1., &world);
        assert!(matches!(rx.try_recv().unwrap().cue, Cue::Notes(bank) if bank == [(n,1.,false)]));
        chime.update(&mut audio, &[n], tick, feet, 1., &world);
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
    let world = rustcraft_voxel::World::new(42);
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
            chime.update(&mut audio, &[past, at_join], start, [0.5; 3], 1., &world);
            assert!(rx.try_recv().is_err());
        }
        for tick in [start + 6, start + 6, start + 2, start + 8] {
            chime.update(
                &mut audio,
                &[past, at_join, fresh, fresh],
                tick,
                [0.5; 3],
                1.,
                &world,
            );
        }
        assert!(matches!(rx.try_recv().unwrap().cue,Cue::Notes(bank) if bank==[(fresh,1.,false)]));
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
    for turn in 0..4 {
        let carved = Block::carved_pumpkin(turn);
        audio.block_change(Block::Pumpkin, carved, 0.);
        assert!(rx.try_recv().is_err());
        audio.block_change(Block::Pumpkin, carved, 1.);
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Action(ActionSound::Shear)
        ));
        audio.block_change(Block::Air, carved, 1.);
        assert!(matches!(rx.try_recv().unwrap().cue, Cue::Contact(Impact::Place,b) if b == carved));
        audio.block_change(carved, Block::Air, 1.);
        assert!(matches!(rx.try_recv().unwrap().cue, Cue::Contact(Impact::Break,b) if b == carved));
    }
    for action in [
        FieldAction::BreakIce([1, 2, 3]),
        FieldAction::Till,
        FieldAction::Strip,
        FieldAction::Grow,
        FieldAction::PickBerries,
        FieldAction::ClipVine,
        FieldAction::Flatten,
        FieldAction::Ink { glow: true },
        FieldAction::Ink { glow: false },
        FieldAction::Scrape,
        FieldAction::RemoveWax,
        FieldAction::Wax,
    ] {
        audio.field(action, 0.);
        assert!(rx.try_recv().is_err());
        audio.field(action, 0.5);
        let tone = rx.try_recv().unwrap();
        assert!(matches!(
            (action, &tone.cue),
            (
                FieldAction::BreakIce(_),
                Cue::Contact(Impact::Break, Block::Ice)
            ) | (FieldAction::Till, Cue::Till)
                | (FieldAction::Strip, Cue::Contact(Impact::Strip, Block::Log))
                | (FieldAction::Grow, Cue::Grow)
                | (FieldAction::PickBerries, Cue::PickBerries)
                | (FieldAction::ClipVine, Cue::ClipVine)
                | (FieldAction::Flatten, Cue::Flatten)
                | (FieldAction::Ink { glow: true }, Cue::Ink(true))
                | (FieldAction::Ink { glow: false }, Cue::Ink(false))
                | (FieldAction::Scrape, Cue::Scrape)
                | (FieldAction::RemoveWax, Cue::RemoveWax)
                | (FieldAction::Wax, Cue::Wax)
        ));
        assert!(tone.gain > 0. && tone.gain <= 0.5);
        let samples = render(tone);
        assert!(samples.iter().all(|v| v.is_finite() && v.abs() <= 1.));
        assert!(samples.iter().any(|v| v.abs() > 0.02));
        assert!(rx.try_recv().is_err());
    }
}

#[test]
fn wild_growth_feedback_requires_a_nearby_transition_and_distinct_landings() {
    let (tx, rx) = mpsc::sync_channel(8);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut world = rustcraft_voxel::World::new(123);
    let parent = [4, 108, 4];
    let feet = parent.map(|n| n as f32);
    let changes = [parent, [4, 109, 4], [5, 108, 4]];
    world.set(4, 108, 4, Block::ChorusPlant);
    world.set(4, 109, 4, Block::ChorusFlower);
    world.set(5, 108, 4, Block::ChorusFlower1);
    audio.chorus_changes(&world, feet, &changes, Some(parent), 1.);
    audio.chorus_changes(&world, feet, &[parent], None, 1.);
    audio.chorus_changes(&world, [0.; 3], &changes, None, 1.);
    audio.chorus_changes(&world, feet, &changes, None, 0.);
    audio.shelf_landing(true, 0.);
    assert!(rx.try_recv().is_err());
    audio.chorus_changes(&world, feet, &changes, None, 1.);
    world.set(4, 108, 4, Block::DeadChorusFlower);
    audio.chorus_changes(&world, feet, &[parent], None, 1.);
    audio.shelf_landing(false, 1.);
    audio.shelf_landing(true, 1.);
    let voices: Vec<_> = rx.try_iter().map(render).collect();
    assert_eq!(voices.len(), 4);
    for (i, voice) in voices.iter().enumerate() {
        assert!(voice.iter().all(|v| v.abs() < 1.));
        assert!(voice.iter().any(|v| v.abs() > 0.02));
        assert!(!voices[..i].contains(voice));
    }
}

#[test]
fn statue_pose_cue_requires_a_confirmed_single_step_and_respects_mute() {
    let (tx, rx) = mpsc::sync_channel(1);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    for &block in Block::ALL {
        let Some(statue) = block.copper_statue() else {
            continue;
        };
        let next = statue.next_pose();
        assert!(!audio.statue_pose(block, block, 1.));
        assert!(!audio.statue_pose(block, Block::Air, 1.));
        assert!(!audio.statue_pose(block, next.next_pose().block().unwrap(), 1.));
        assert!(audio.statue_pose(block, next.block().unwrap(), 0.));
        assert!(rx.try_recv().is_err());
        assert!(audio.statue_pose(block, next.block().unwrap(), 1.));
        let tone = rx.try_recv().unwrap();
        assert!(matches!(tone.cue, Cue::StatuePose(pose) if pose == next.pose));
        let sound = render(tone);
        assert!(sound.iter().all(|s| s.abs() < 1.));
        assert!(sound.iter().any(|s| s.abs() > 0.02));
    }
}
