#[cfg(not(target_arch = "wasm32"))]
use rodio::{OutputStream, OutputStreamBuilder, buffer::SamplesBuffer};
use rustcraft_voxel::machines::{Instrument, Note};

#[derive(Default)]
pub struct Chime {
    #[cfg(not(target_arch = "wasm32"))]
    device: Option<OutputStream>,
    #[cfg(not(target_arch = "wasm32"))]
    probed: bool,
    heard: Vec<Note>,
}

impl Chime {
    pub fn update(&mut self, notes: &[Note], clock: u64, feet: [f32; 3]) {
        self.heard.retain(|n| clock.abs_diff(n.tick) < 10);
        for &note in notes {
            if clock.abs_diff(note.tick) >= 10 || self.heard.contains(&note) {
                continue;
            }
            self.heard.push(note);
            let distance = feet
                .into_iter()
                .zip(note.at)
                .map(|(a, b)| (a - b as f32).powi(2))
                .sum::<f32>()
                .sqrt();
            if distance >= 32. {
                continue;
            }
            #[cfg(target_arch = "wasm32")]
            crate::web::play_samples(&voice(note, (1. - distance / 32.) * 0.2), 22_050, false);
            #[cfg(not(target_arch = "wasm32"))]
            if !self.probed {
                self.probed = true;
                self.device = OutputStreamBuilder::open_default_stream().ok();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(device) = &self.device {
                let samples = voice(note, (1. - distance / 32.) * 0.2);
                device.mixer().add(SamplesBuffer::new(1, 22050, samples));
            }
        }
    }
}

// Short synthesized envelopes avoid asset or codec dependencies.
fn voice(note: Note, gain: f32) -> Vec<f32> {
    let hz = 185. * 2_f32.powf(f32::from(note.pitch) / 12.);
    let mut seed = note.tick as u32 | 1;
    let mut previous = 0.;
    (0..6615)
        .map(|i| {
            let t = i as f32 / 22050.;
            let phase = std::f32::consts::TAU * t * hz;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
            let (tone, decay) = match note.instrument {
                Instrument::Harp => ((phase.sin() + 0.25 * (phase * 2.).sin()) * 0.8, 13.),
                Instrument::Bass => (((phase * 0.5).sin() + 0.25 * phase.sin()) * 0.8, 11.),
                Instrument::Drum => ((phase * (0.16 + 0.2 * (-t * 35.).exp())).sin(), 25.),
                Instrument::Snare => (noise * 0.7 + (phase * 0.45).sin() * 0.3, 29.),
                Instrument::Hat => ((noise - previous) * 0.5, 45.),
            };
            previous = noise;
            tone * gain * (-t * decay).exp() * (t * 1000.).min(1.)
        })
        .collect()
}
