use rodio::{OutputStream, OutputStreamBuilder, Source, source::SineWave};
use std::time::Duration;

#[derive(Default)]
pub struct Chime {
    device: Option<OutputStream>,
    probed: bool,
    last: Option<(u64, [i32; 3], u8)>,
}
impl Chime {
    pub fn update(&mut self, cue: Option<(u64, [i32; 3], u8)>, clock: u64, feet: [f32; 3]) {
        let Some((time, p, pitch)) = cue else { return };
        if self.last == cue || clock.saturating_sub(time) > 10 {
            return;
        }
        self.last = cue;
        let distance = (0..3)
            .map(|a| (feet[a] - p[a] as f32).powi(2))
            .sum::<f32>()
            .sqrt();
        if distance >= 32. {
            return;
        }
        if !self.probed {
            self.probed = true;
            self.device = OutputStreamBuilder::open_default_stream().ok();
        }
        if let Some(device) = &self.device {
            let hz = 185. * 2_f32.powf(f32::from(pitch) / 12.);
            device.mixer().add(
                SineWave::new(hz)
                    .take_duration(Duration::from_millis(210))
                    .amplify(0.15 * (1. - distance / 32.)),
            );
        }
    }
}
