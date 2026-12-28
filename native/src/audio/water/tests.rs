use super::*;
use crate::audio::{Tone, render as samples};
use rustcraft_voxel::{Block::*, ChunkPos, Column};
use std::sync::mpsc;

fn scene() -> (World, Audio, mpsc::Receiver<Tone>) {
    let mut world = World::new(64);
    world.install(
        ChunkPos { x: 0, z: 0 },
        Column::empty_for(world.generator()),
    );
    let (tx, rx) = mpsc::sync_channel(32);
    (
        world,
        Audio {
            tx: Some(tx),
            ..Default::default()
        },
        rx,
    )
}

fn view(w: &World, eye: Vec3) -> LiquidView {
    LiquidView {
        eye,
        look: Vec3::NEG_Z,
        medium: w.loaded_medium(eye.into()),
        feet: Some(eye - Vec3::Y * 1.62),
        swimming: false,
    }
}

#[test]
fn a_crawl_below_an_upper_slab_cannot_splash_in_the_pool_above() {
    let (mut w, mut audio, rx) = scene();
    for x in 7..=8 {
        w.set(x, 110, 8, Slab);
        w.set(x, 111, 8, UpperSlab);
    }
    w.set(8, 112, 8, Water);
    // A standing scan reaches the pool even though the short body
    // and the player's eyes are both below the roof.
    let under = Vec3::new(8.1, 110.5, 8.5);
    assert!(surface(&w, under, false).is_some());
    assert!(surface(&w, under, true).is_none());
    for (tick, x) in [(10, 7.5), (11, 8.1), (16, 7.5)] {
        let feet = Vec3::new(x, 110.5, 8.5);
        let listener = LiquidView {
            feet: Some(feet),
            swimming: true,
            ..view(&w, feet + Vec3::Y * player::SWIM_EYE)
        };
        assert!(!listener.medium.is_fluid());
        audio.water(&w, listener, Surroundings::default(), tick, 1.);
    }
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_jump_and_a_shallow_step_splash_at_the_surface_once_each_way() {
    for liquid in [Water, WaterFlow7] {
        let (mut w, mut audio, rx) = scene();
        w.set(8, 110, 8, liquid);
        let y = w.loaded_water_surface([8.5, 110., 8.5]).unwrap();
        let at = |dy| view(&w, Vec3::new(8.5, y + dy + 1.62, 8.5));
        let dry = at(0.002);
        let wet = at(-0.002);
        assert!(surface(&w, dry.feet.unwrap(), false).is_none());
        assert_eq!(surface(&w, wet.feet.unwrap(), false).unwrap().y, y);
        let toe = surface(&w, Vec3::new(7.8, 110., 8.5), false).unwrap();
        assert_eq!(toe.x, 8.);
        assert_eq!(toe.y, w.loaded_water_surface([8., 110., 8.5]).unwrap());
        assert_eq!(wet.medium, Air);
        let mut hear = |frame, tick| audio.water(&w, frame, Surroundings::default(), tick, 1.);
        hear(dry, 40);
        hear(wet, 41);
        hear(dry, 40);
        for t in 41..=80 {
            hear(wet, t);
            hear(wet, t);
        }
        hear(dry, 81);
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Liquid(Sound::Enter, _)
        ));
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Liquid(Sound::Leave, _)
        ));
        assert!(rx.try_recv().is_err());
        assert_eq!(w.loaded_count(), 1);
    }
}

#[test]
fn jumping_across_a_cell_corner_in_a_level_pool_keeps_the_splash_centered() {
    let (mut w, mut audio, rx) = scene();
    for x in 6..=10 {
        for z in 6..=10 {
            w.set(x, 110, z, Water);
        }
    }
    for (tick, y) in [(1, 113.), (2, 112.)] {
        let listener = view(&w, Vec3::new(8.25, y, 8.25));
        audio.water(&w, listener, Surroundings::default(), tick, 1.);
    }
    assert!(matches!(
        rx.try_recv().unwrap().cue,
        Cue::Liquid(Sound::Enter, 0.)
    ));
}

#[test]
fn the_eye_switches_ambience_without_splashing_and_the_stream_fades_with_distance() {
    let (mut w, mut audio, rx) = scene();
    w.set(8, 110, 8, Water);
    let above = view(&w, Vec3::new(8.5, 111., 8.5));
    let below = LiquidView {
        feet: above.feet,
        ..view(&w, Vec3::new(8.5, 110.2, 8.5))
    };
    let mut hear = |frame, tick, stream| {
        let nearby = Surroundings {
            stream,
            ..Default::default()
        };
        audio.water(&w, frame, nearby, tick, 1.);
    };
    for t in 0..=6 {
        hear(above, t, 1.);
    }
    let stream = rx.try_recv().unwrap();
    assert!(matches!(stream.cue, Cue::Liquid(Sound::Stream, _)));
    for t in 7..=36 {
        hear(below, t, 1.);
        hear(below, t, 1.);
    }
    for _ in 0..5 {
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Liquid(Sound::Immersion, _)
        ));
    }
    hear(above, 37, 0.25);
    let distant = rx.try_recv().unwrap();
    assert!(matches!(distant.cue, Cue::Liquid(Sound::Stream, _)));
    assert_eq!(distant.gain, stream.gain * 0.25);
    for t in 38..=80 {
        hear(above, t, 0.);
    }
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_muted_entry_reconnect_teleport_or_standing_in_rising_water_never_queues_a_splash() {
    let (mut w, mut audio, rx) = scene();
    let dry = view(&w, Vec3::new(8.5, 113., 8.5));
    let wet = view(&w, Vec3::new(8.5, 111.62, 8.5));
    let none = Surroundings::default();
    audio.water(&w, wet, none, 60, 1.);
    w.set(8, 110, 8, Water);
    audio.water(&w, wet, none, 61, 1.);
    audio.pause();
    audio.water(&w, dry, none, 100, 1.);
    audio.water(&w, wet, none, 101, 0.);
    audio.water(&w, wet, none, 102, 1.);
    audio.water(&w, view(&w, dry.eye + Vec3::X * 30.), none, 108, 1.);
    audio.water(&w, wet, none, 109, 1.);
    audio.water(&w, dry, none, 140, 1.);
    audio.reset_water();
    audio.water(&w, wet, none, 141, 1.);
    assert!(rx.try_recv().is_err());
    assert_eq!(w.loaded_count(), 1);
}

#[test]
fn occasional_pops_follow_the_exposed_pool_and_stop_even_with_a_stale_scan() {
    for liquid in [Lava, LavaFlow6] {
        let (mut w, mut audio, rx) = scene();
        let eye = Vec3::new(8.5, 111.5, 8.5);
        let nearby = Surroundings {
            lava: Some([11, 110, 8]),
            ..Default::default()
        };
        w.set(11, 110, 8, liquid);
        let mut pops = Vec::new();
        for tick in 0..=250 {
            let mut listener = view(&w, eye);
            if tick > 100 {
                listener.look = Vec3::Z;
            }
            for _ in 0..3 {
                audio.water(&w, listener, nearby, tick, 1.);
            }
            if let Ok(tone) = rx.try_recv() {
                let Cue::Liquid(Sound::Pop, pan) = tone.cue else {
                    panic!("unexpected pool sound")
                };
                assert!(if tick > 100 { pan < -0.8 } else { pan > 0.8 });
                assert!(tone.gain > 0. && tone.gain < 0.5);
                pops.push(tick);
            }
            assert!(rx.try_recv().is_err());
        }
        assert!(pops.len() >= 4);
        assert!(pops.windows(2).all(|p| (27..=77).contains(&(p[1] - p[0]))));
        w.set(11, 111, 8, Stone);
        for t in 251..=350 {
            audio.water(&w, view(&w, eye), nearby, t, 1.);
        }
        w.set(11, 111, 8, Air);
        w.set(11, 110, 8, Obsidian);
        for t in 351..=500 {
            audio.water(&w, view(&w, eye), nearby, t, 1.);
        }
        assert!(rx.try_recv().is_err());
        assert_eq!(w.loaded_count(), 1);
    }
}

#[test]
fn a_confirmed_cooling_hisses_once_at_the_changed_block() {
    use rustcraft_survival::life::Life;
    use rustcraft_voxel::machines::DeviceSound;
    let (mut w, mut audio, rx) = scene();
    let mut life = Life::default();
    life.time = 101;
    let site = [11, 110, 8];
    let listener = [8.5, 110.5, 8.5];
    assert!(life.change(&mut w, site, Lava));
    assert!(life.change(&mut w, [11, 110, 7], Water));
    assert_eq!(w.loaded_block(site), Some(Obsidian));
    let events: Vec<_> = life.machines.audible_devices(life.time, listener).collect();
    let event = events[0];
    assert_eq!(event.at, site);
    assert_eq!(event.sound, DeviceSound::CoolLava);
    assert_eq!(events.len(), 1);
    // A fresh scene starts at now. A continuing peer gets one late cue,
    // including when multiple copies of the impact occur in the same batch.
    for (previous, now) in [(101, 101), (100, 104), (104, 104), (104, 105), (100, 109)] {
        audio.devices([event, event].into_iter(), previous, now, listener, 1., 0.);
    }
    let tone = rx.try_recv().unwrap();
    assert!(rx.try_recv().is_err());
    assert!(matches!(tone.cue, Cue::Reaction(seen, _) if seen == event));
    assert!(tone.cue.pan().unwrap() > 0.8);
    assert_eq!(tone.gain, event.gain(listener).unwrap());
    let hiss = samples(tone);
    assert_ne!(hiss, render(Sound::Pop, 1., 1));
    assert!(hiss.iter().any(|s| s.abs() > 0.03));
    let far = rustcraft_voxel::machines::DeviceEvent {
        at: [0, 110, 8],
        ..event
    };
    audio.devices(
        [far, event].into_iter(),
        100,
        101,
        listener,
        1.,
        std::f32::consts::PI,
    );
    let nearest = rx.try_recv().unwrap();
    assert!(matches!(nearest.cue, Cue::Reaction(seen, _) if seen == event));
    assert!(nearest.cue.pan().unwrap() < -0.8);
    assert!(rx.try_recv().is_err());
}

#[test]
fn liquid_effects_are_bounded_distinct_and_muffled_underwater() {
    use Sound::*;
    let mut waves = Vec::new();
    for sound in [Enter, Leave, Stream, Immersion, Pop] {
        let wave = samples(Tone {
            cue: Cue::Liquid(sound, 0.),
            gain: 1.,
            variant: 21,
        });
        let quiet = render(sound, 0.25, 21);
        assert!(wave.iter().all(|s| s.abs() <= 0.48));
        assert!(wave.iter().any(|s| s.abs() > 0.04));
        assert_eq!(wave.first(), Some(&0.));
        assert_eq!(wave.last(), Some(&0.));
        assert!(wave.iter().zip(&quiet).all(|(a, b)| *a * 0.25 == *b));
        assert_ne!(wave, render(sound, 1., 22));
        assert!(!waves.contains(&wave));
        waves.push(wave);
    }
    let brightness = |wave: &[f32]| {
        let high = wave.windows(2).map(|s| (s[0] - s[1]).powi(2)).sum::<f32>();
        high / wave.iter().map(|s| s * s).sum::<f32>()
    };
    assert!(brightness(&waves[3]) < 0.1 * brightness(&waves[2]));
}
