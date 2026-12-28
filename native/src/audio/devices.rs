//! Mix one short buffer per group of confirmed device transitions.
use super::{Audio, Cue, TAU, wildlife::balance};
use glam::Vec3;
use rustcraft_voxel::{
    machines::{ApiarySound, DeviceEvent, DeviceSound},
    wood::Sound,
};

impl Audio {
    pub fn devices(
        &mut self,
        events: impl Iterator<Item = DeviceEvent>,
        previous: u64,
        now: u64,
        feet: [f32; 3],
        gain: f32,
        yaw: f32,
    ) {
        if gain <= 0. || previous >= now {
            return;
        }
        // Newest first. A row of switches sounding together uses the
        // gain of the nearest one. Keep on/off edges and missed ticks.
        let mut batch: Vec<(DeviceEvent, f32)> = Vec::new();
        for e in events.take(DeviceEvent::PER_LISTENER) {
            if !(previous < e.tick && e.tick <= now && now - e.tick < DeviceEvent::WINDOW) {
                continue;
            }
            let Some(level) = e.gain(feet) else { continue };
            if let Some(loudest) = batch
                .iter_mut()
                .find(|(old, _)| old.tick == e.tick && old.sound == e.sound)
            {
                if level > loudest.1 {
                    *loudest = (e, level);
                }
            } else {
                batch.push((e, level));
            }
        }
        // Localize an isolated reaction at the actual changed block. Keep
        // mixed batches together so their relative tick timing is preserved.
        if let &[(event, level)] = batch.as_slice()
            && matches!(
                event.sound,
                DeviceSound::CoolLava | DeviceSound::Extinguish | DeviceSound::Evaporate
            )
        {
            let center = Vec3::from(event.at.map(|n| n as f32 + 0.5));
            let pan = balance(yaw, center - Vec3::from(feet));
            self.play(Cue::Reaction(event, pan), gain * level);
        } else if !batch.is_empty() {
            self.play(Cue::Devices(batch), gain);
        }
    }
}

const RATE: usize = 24_000;
const PER_TICK: usize = RATE / 20;

// Frequency in Hz, pitch sweep, duration in ms and noisy component.
// The sound sources are a damped resonator, filtered noise and a brief
// second impact at the end of the travel for the longer devices.
fn voice(sound: DeviceSound) -> (f32, f32, usize, f32) {
    use DeviceSound::*;
    let spring =
        |on: bool, hz, duration, grain| (if on { hz * 1.2 } else { hz }, -18., duration, grain);
    let hinge = |open: bool, hz: f32, duration, grain| {
        if open {
            (hz, hz * 0.48, duration, grain)
        } else {
            (hz * 1.25, -hz * 0.53, duration * 4 / 5, grain)
        }
    };
    match sound {
        Dripleaf(false) => (315., -171., 148, 0.69),
        Dripleaf(true) => (173., 212., 138, 0.62),
        GardenFall(sound) => {
            let (hz, _, _, _, grit) = super::materials::garden::voice(sound);
            (hz, -hz * 0.27, 147, 0.45 * grit)
        }
        Lever(on) => spring(on, 363., 84, 0.30),
        // Tension pulls the wire up in pitch. On release the shorter
        // loose end twangs down. The latch itself has much less sustain.
        TripwireAttach => (691., 134., 142, 0.36),
        TripwireDetach => (609., -198., 145, 0.48),
        TripwireClick(_) => (1610., -156., 59, 0.52),
        MudFall(false) => (181., -55., 124, 0.56),
        MudFall(true) => (321., -89., 138, 0.47),
        PotFall => (343., -72., 104, 0.41),
        ResourceFall(surface) => {
            use rustcraft_voxel::machines::ResourceSound;
            match surface {
                ResourceSound::Stone => (326., -80., 142, 0.5),
                ResourceSound::Bone => (610., -132., 91, 0.43),
                ResourceSound::Grass => (188., -108., 145, 0.83),
                ResourceSound::Netherite => (264., -62., 216, 0.32),
                ResourceSound::Debris => (192., -39., 186, 0.49),
                ResourceSound::Deepslate => (227., -75., 159, 0.43),
                ResourceSound::GoldOre => (411., -124., 166, 0.37),
                ResourceSound::Glass => (808., -145., 142, 0.24),
                ResourceSound::Cinnabar => (386., -115., 143, 0.37),
                ResourceSound::Sulfur => (243., -88., 127, 0.68),
                ResourceSound::ChiseledSoulshale => (168., -38., 148, 0.36),
                ResourceSound::PackedIce => (676., -186., 131, 0.42),
                ResourceSound::BlueIce => (944., -216., 147, 0.21),
                ResourceSound::Snow => (264., -107., 120, 0.86),
            }
        }
        Button(on) => spring(on, 578., 60, 0.20),
        // Pitch is applied once by the mixer. A shallow spring taps a
        // shorter piece of the same material than a full pressure plate.
        WoodButton(group, _) => match group {
            Sound::Wood => (786., -55., 75, 0.34),
            Sound::Cherry => (923., -72., 65, 0.25),
            Sound::Bamboo => (1085., -91., 78, 0.31),
            Sound::Nether => (612., -46., 86, 0.43),
        },
        WoodPlate(_) | SpeciesPlate(Sound::Wood, _) => (380., -54., 110, 0.44),
        SpeciesPlate(Sound::Cherry, _) => (491., -61., 99, 0.32),
        SpeciesPlate(Sound::Bamboo, _) => (621., -73., 108, 0.39),
        SpeciesPlate(Sound::Nether, _) => (306., -44., 121, 0.51),
        WeightedPlate(_) => (858., -39., 126, 0.16),
        StonePlate(on) => spring(on, 448., 76, 0.46),
        WoodDoor(open) => hinge(open, 163., 315, 0.31),
        // A short, descending body tone without the latch's second click.
        WoodFall(kind) => match kind {
            Sound::Wood => (156., -50., 133, 0.49),
            Sound::Cherry => (204., -58., 121, 0.39),
            Sound::Bamboo => (287., -81., 114, 0.45),
            Sound::Nether => (118., -28., 145, 0.55),
        },
        SculkSensor(true) => (341., 412., 179, 0.22),
        SculkSensor(false) => (514., -347., 124, 0.24),
        SculkShriek => (291., 356., 4500, 0.29),
        SculkBloom => (121., 179., 364, 0.49),
        FoxSniff => (980., 520., 194, 0.94),
        FoxSpit => (445., -310., 110, 0.71),
        Evaporate => (890., 420., 345, 0.98),
        CoolLava => (460., -275., 530, 0.96),
        Extinguish => (710., -460., 223, 0.99),
        // The same armature latches in either direction. Its short
        // brass tick opens into a glassy note when the lens lights.
        CopperBulb(true) => (556., 164., 143, 0.18),
        CopperBulb(false) => (556., -179., 107, 0.27),
        ChainFall => (817., -111., 163, 0.21),
        CoralFall(true) => (520., -152., 148, 0.51),
        CoralFall(false) => (336., -72., 117, 0.39),
        CopperHinge { hatch: true, open } => hinge(open, 457., 218, 0.30),
        CopperHinge { hatch: false, open } => hinge(open, 318., 358, 0.36),
        Apiary(kind) => match kind {
            ApiarySound::Enter => (334., -198., 204, 0.24),
            ApiarySound::Exit => (154., 185., 173, 0.19),
            ApiarySound::Shear => (592., -198., 112, 0.77),
            ApiarySound::Work => (196., 44., 312, 0.34),
            ApiarySound::Drip => (810., 485., 91, 0.12),
        },
        CopperFall(group) => match group {
            rustcraft_voxel::CopperSound::Stone => (343., -88., 132, 0.49),
            rustcraft_voxel::CopperSound::Deepslate => (227., -64., 153, 0.53),
            rustcraft_voxel::CopperSound::Copper => (481., -75., 185, 0.32),
            rustcraft_voxel::CopperSound::Grate => (679., -132., 161, 0.39),
            rustcraft_voxel::CopperSound::Chain => (817., -111., 163, 0.21),
            rustcraft_voxel::CopperSound::Bulb => (568., -98., 143, 0.24),
        },
        BeamFall(kind) => match kind {
            Sound::Wood => (194., -65., 161, 0.36),
            Sound::Cherry => (248., -68., 157, 0.30),
            Sound::Bamboo => (318., -84., 153, 0.37),
            Sound::Nether => (135., -35., 179, 0.43),
        },
        SpeciesDoor(group, open) | SpeciesHatch(group, open) | SpeciesGate(group, open) => {
            // Pair resonance and scrape duration with the panel material.
            let (hz, grain) = match group {
                Sound::Cherry => (211., 0.22),
                Sound::Nether => (127., 0.49),
                Sound::Bamboo => (298., 0.37),
                Sound::Wood => (163., 0.31),
            };
            match sound {
                SpeciesGate(..) => hinge(open, hz * 1.28, 242, grain + 0.06),
                SpeciesHatch(..) => hinge(open, hz * 0.86, 183, grain + 0.09),
                _ => hinge(open, hz, 306, grain),
            }
        }
        IronDoor(open) => hinge(open, 334., 265, 0.22),
        Gate(open) => hinge(open, 213., 250, 0.36),
        Hatch(open) => hinge(open, 142., 190, 0.41),
        Piston(true) => (81., 53., 290, 0.76),
        Piston(false) => (135., -68., 245, 0.69),
        Dispense => (232., -154., 145, 0.58),
        Empty => (278., -73., 91, 0.22),
    }
}

pub(super) fn render(events: &[(DeviceEvent, f32)], gain: f32, mut seed: u32) -> Vec<f32> {
    let Some(first) = events.iter().map(|(e, _)| e.tick).min() else {
        return vec![];
    };
    let mut out = Vec::new();
    for &(e, level) in events {
        let (hz, sweep, ms, grain) = voice(e.sound);
        let pitch = e.sound.pitch(seed.rotate_left(17));
        let (hz, sweep) = (hz * pitch, sweep * pitch);
        let start = (e.tick - first) as usize * PER_TICK;
        let len = RATE * ms / 1000;
        out.resize(out.len().max(start + len), 0_f32);
        let amplitude = gain * level * e.sound.volume() * 0.25;
        let hook = matches!(
            e.sound,
            DeviceSound::TripwireAttach
                | DeviceSound::TripwireDetach
                | DeviceSound::TripwireClick(_)
        );
        let mut filtered = 0.;
        for (i, value) in out[start..start + len].iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (seed >> 8) as f32 / 8388608. - 1.;
            filtered += (n - filtered) * 0.55;
            let t = i as f32 / RATE as f32;
            let u = i as f32 / len as f32;
            let phase = TAU * t * (hz + 0.5 * sweep * u);
            let mut ring = phase.sin() + 0.23 * (phase * 2.46).sin();
            if e.sound == DeviceSound::SculkShriek {
                let tremolo = (TAU * (4. + 3. * u) * t).sin();
                ring =
                    (0.65 * ring + 0.35 * (phase * 1.04 + tremolo).sin()) * (0.7 + 0.3 * tremolo);
            }
            if let DeviceSound::CopperBulb(lit) = e.sound {
                let click = (-424. * t).exp() * (n - filtered);
                let overtone = if lit { 0.48 } else { 0.23 };
                ring = 0.64 * ring + 2.1 * click + overtone * (phase * 2.02).sin();
            }
            if hook {
                // A sharp metal strike against the backplate, then a
                // softer rebound as the spring comes to rest.
                let rebound = (t - 0.012).max(0.);
                let strike = (-390. * t).exp() + 425. * rebound * (-320. * rebound).exp();
                ring = 0.66 * ring
                    + strike * (1.65 * (n - filtered) + (phase * 3.71).sin())
                    + 0.32 * (phase * 1.97).sin();
            }
            let envelope = if matches!(
                e.sound,
                DeviceSound::Evaporate | DeviceSound::CoolLava | DeviceSound::Extinguish
            ) {
                // Steam has a single noisy attack and no mechanical rebound.
                (1. - (-150. * t).exp()) * (-3.2 * u).exp()
            } else if e.sound == DeviceSound::FoxSniff {
                (0.5 * TAU * u).sin().powi(2)
            } else if ms >= 150 {
                let click = (u - 0.76).max(0.);
                0.33 + 0.55 * (-12. * u).exp() + 56. * click * (-31. * click).exp()
            } else {
                (-5. * u).exp()
            };
            let fade = (i as f32 / 15.).min(1.) * ((len - i) as f32 / 160.).min(1.);
            *value += amplitude * envelope * fade * (grain * filtered + (1. - grain) * ring);
        }
    }
    let peak = out.iter().fold(0_f32, |m, x| m.max(x.abs()));
    if peak > 0.85 * gain {
        for v in &mut out {
            *v *= 0.85 * gain / peak;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeviceSound::*;
    use rustcraft_voxel::GardenSound;
    use std::sync::mpsc;

    fn event(tick: u64, sound: DeviceSound, x: i32) -> DeviceEvent {
        DeviceEvent {
            tick,
            sound,
            at: [x, 0, 0],
        }
    }

    #[test]
    fn each_direction_and_family_has_a_distinct_bounded_waveform() {
        let mut heard = std::collections::HashSet::new();
        for sound in [
            Lever(true),
            Lever(false),
            TripwireAttach,
            TripwireDetach,
            TripwireClick(true),
            TripwireClick(false),
            MudFall(false),
            MudFall(true),
            PotFall,
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Stone),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Bone),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Grass),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Netherite),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Debris),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Deepslate),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::GoldOre),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Glass),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Cinnabar),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Sulfur),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::ChiseledSoulshale),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::PackedIce),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::BlueIce),
            ResourceFall(rustcraft_voxel::machines::ResourceSound::Snow),
            Button(true),
            Button(false),
            WoodPlate(true),
            WoodPlate(false),
            WoodButton(Sound::Wood, true),
            WoodButton(Sound::Wood, false),
            WoodButton(Sound::Cherry, true),
            WoodButton(Sound::Cherry, false),
            WoodButton(Sound::Bamboo, true),
            WoodButton(Sound::Bamboo, false),
            WoodButton(Sound::Nether, true),
            WoodButton(Sound::Nether, false),
            SpeciesPlate(Sound::Cherry, true),
            SpeciesPlate(Sound::Cherry, false),
            SpeciesPlate(Sound::Bamboo, true),
            SpeciesPlate(Sound::Bamboo, false),
            SpeciesPlate(Sound::Nether, true),
            SpeciesPlate(Sound::Nether, false),
            WeightedPlate(true),
            WeightedPlate(false),
            StonePlate(true),
            StonePlate(false),
            WoodDoor(true),
            WoodDoor(false),
            IronDoor(true),
            IronDoor(false),
            Gate(true),
            Gate(false),
            Dripleaf(true),
            Dripleaf(false),
            GardenFall(GardenSound::RootedDirt),
            GardenFall(GardenSound::MossCarpet),
            GardenFall(GardenSound::Moss),
            GardenFall(GardenSound::SmallDripleaf),
            GardenFall(GardenSound::BigDripleaf),
            WoodFall(Sound::Wood),
            WoodFall(Sound::Cherry),
            WoodFall(Sound::Bamboo),
            WoodFall(Sound::Nether),
            ChainFall,
            CoralFall(true),
            CoralFall(false),
            Apiary(ApiarySound::Enter),
            Apiary(ApiarySound::Exit),
            Apiary(ApiarySound::Shear),
            Apiary(ApiarySound::Work),
            Apiary(ApiarySound::Drip),
            CopperFall(rustcraft_voxel::CopperSound::Stone),
            CopperFall(rustcraft_voxel::CopperSound::Deepslate),
            CopperFall(rustcraft_voxel::CopperSound::Copper),
            CopperFall(rustcraft_voxel::CopperSound::Grate),
            CopperFall(rustcraft_voxel::CopperSound::Bulb),
            SculkSensor(true),
            SculkSensor(false),
            SculkShriek,
            SculkBloom,
            FoxSniff,
            FoxSpit,
            Evaporate,
            CoolLava,
            Extinguish,
            CopperBulb(true),
            CopperBulb(false),
            CopperHinge {
                hatch: true,
                open: true,
            },
            CopperHinge {
                hatch: true,
                open: false,
            },
            CopperHinge {
                hatch: false,
                open: true,
            },
            CopperHinge {
                hatch: false,
                open: false,
            },
            BeamFall(Sound::Wood),
            BeamFall(Sound::Cherry),
            BeamFall(Sound::Bamboo),
            BeamFall(Sound::Nether),
            SpeciesDoor(Sound::Cherry, true),
            SpeciesDoor(Sound::Cherry, false),
            SpeciesGate(Sound::Cherry, true),
            SpeciesGate(Sound::Cherry, false),
            SpeciesHatch(Sound::Cherry, true),
            SpeciesHatch(Sound::Cherry, false),
            SpeciesDoor(Sound::Bamboo, true),
            SpeciesDoor(Sound::Bamboo, false),
            SpeciesGate(Sound::Bamboo, true),
            SpeciesGate(Sound::Bamboo, false),
            SpeciesHatch(Sound::Bamboo, true),
            SpeciesHatch(Sound::Bamboo, false),
            SpeciesDoor(Sound::Nether, true),
            SpeciesDoor(Sound::Nether, false),
            SpeciesGate(Sound::Nether, true),
            SpeciesGate(Sound::Nether, false),
            SpeciesHatch(Sound::Nether, true),
            SpeciesHatch(Sound::Nether, false),
            Hatch(true),
            Hatch(false),
            Piston(true),
            Piston(false),
            Dispense,
            Empty,
        ] {
            let batch = [(event(1, sound, 0), 1.)];
            let wave = render(&batch, 1., 144);
            let quiet = render(&batch, 0.25, 144);
            assert!(wave.iter().any(|s| s.abs() > 0.02), "{sound:?}");
            assert!(wave.iter().all(|s| s.is_finite() && s.abs() <= 0.85));
            assert!(
                wave.iter()
                    .zip(quiet)
                    .all(|(s, q)| (*s * 0.25 - q).abs() < 1e-6)
            );
            assert!(heard.insert(wave.iter().map(|v| (v * 32767.) as i16).collect::<Vec<_>>()));
        }
    }

    #[test]
    fn previous_epoch_sounds_cannot_replay_after_the_clock_wraps() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let fresh = event(1, Button(true), 0);
        let events = [fresh, event(u64::MAX, Button(false), 0)];
        audio.devices(events.into_iter(), 0, 1, [0.5; 3], 1., 0.);
        let Cue::Devices(samples) = rx.try_recv().unwrap().cue else {
            panic!("expected device audio")
        };
        assert_eq!(samples, vec![(fresh, 1.)]);
    }

    #[test]
    fn one_buffer_keeps_timing_and_filters_duplicates_distant_and_expired_actions() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let events = [
            event(16, Empty, 0),
            event(15, Button(false), 0),
            event(15, Piston(false), 9),
            event(12, Button(true), 12),
            event(12, Button(true), 0),
            event(7, Dispense, 0),
        ];
        let mut play =
            |previous, gain| audio.devices(events.into_iter(), previous, 15, [0.5; 3], gain, 0.);
        play(15, 1.);
        play(16, 1.);
        play(10, 0.);
        assert!(rx.try_recv().is_err());
        play(6, 1.);
        let tone = rx.try_recv().unwrap();
        assert!(rx.try_recv().is_err());
        let Cue::Devices(ref samples) = tone.cue else {
            panic!("expected device audio")
        };
        assert_eq!(samples.len(), 2);
        assert!(samples.iter().all(|(_, g)| *g == 1.));
        let pcm = super::super::render(tone);
        let loud = |v: &f32| v.abs() > 0.01;
        assert!(pcm[..PER_TICK].iter().any(loud));
        assert!(!pcm[2 * PER_TICK..3 * PER_TICK].iter().any(loud));
        assert!(pcm[3 * PER_TICK..].iter().any(loud));
    }
}
