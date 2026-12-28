//! Listen at the rendered eye, including in third person. Reuse the
//! existing short water effects. Nothing loops or queues beyond earshot.
use super::{ActionSound, Audio, Block, Cue, Impact};
use crate::renderer::weather::Surroundings;
use glam::Vec3;

#[derive(Default)]
pub(super) struct Listener {
    last: Option<(Vec3, bool, u64)>,
    crossing: u64,
    ambient: u64,
}

impl Audio {
    pub fn water(&mut self, eye: Vec3, medium: Block, nearby: Surroundings, tick: u64, gain: f32) {
        let wet = medium.is_water();
        let l = &mut self.listener;
        let prev = l.last.replace((eye, wet, tick));
        let Some((_, submerged, _)) =
            prev.filter(|&(last, _, t)| t <= tick && last.distance_squared(eye) < 64.)
        else {
            l.ambient = tick.saturating_add(5);
            l.crossing = tick;
            return;
        };
        if wet != submerged && tick >= l.crossing {
            // One splash per crossing, never one per render frame.
            l.crossing = tick.saturating_add(4);
            l.ambient = tick.saturating_add(10);
            self.play(
                Cue::Action(if wet {
                    ActionSound::PourWater
                } else {
                    ActionSound::DrawWater
                }),
                gain * 0.56,
            );
        } else if !medium.is_fluid() && tick >= l.ambient {
            let level = (0.33 * nearby.stream).max(0.18 * nearby.rain);
            if level > 0. {
                let jitter = (tick.wrapping_mul(71) >> 5) % 8;
                l.ambient = tick.saturating_add(7 + jitter);
                self.play(Cue::Contact(Impact::Step, Block::Water), gain * level);
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn crossings_and_nearby_sounds_respect_pause_mute_and_departure() {
        let (tx, rx) = std::sync::mpsc::sync_channel(16);
        let mut a = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let splash = Surroundings {
            rain: 0.,
            stream: 1.,
            ..Default::default()
        };
        for _ in 0..8 {
            a.water(Vec3::ZERO, Block::Air, splash, 0, 1.);
        }
        for _ in 0..8 {
            a.water(Vec3::ZERO, Block::Air, splash, 5, 1.);
        }
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Contact(Impact::Step, Block::Water)
        ));
        for t in 6..=35 {
            a.water(Vec3::ZERO, Block::FlowingWater, splash, t, 1.);
        }
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Action(ActionSound::PourWater)
        ));
        for t in 36..=80 {
            a.water(Vec3::ZERO, Block::Air, Surroundings::default(), t, 1.);
        }
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Action(ActionSound::DrawWater)
        ));
        a.water(Vec3::X * 30., Block::Water, splash, 81, 1.);
        a.pause();
        a.water(Vec3::ZERO, Block::Air, splash, 90, 1.);
        a.water(Vec3::ZERO, Block::Water, splash, 91, 0.);
        a.water(Vec3::ZERO, Block::Water, splash, 92, 1.);
        assert!(rx.try_recv().is_err());
    }
}
