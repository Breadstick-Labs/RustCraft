//! Confirmed impacts leave a short, non-repeating plume. Reconstruct its
//! particles from the original tick, even when an update arrives late.
use super::motes::Dust;
use glam::Vec3;
use rustcraft_voxel::{
    World,
    machines::{DeviceEvent, DeviceSound},
};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Steam(VecDeque<DeviceEvent>);

impl Steam {
    pub(super) fn emit(&mut self, event: DeviceEvent) {
        if self.0.contains(&event) {
            return;
        }
        if self.0.len() == DeviceEvent::PER_LISTENER {
            self.0.pop_front();
        }
        self.0.push_back(event);
    }

    pub(super) fn append(&mut self, dust: &mut Dust<'_>, world: &World) {
        self.0.retain(|event| {
            let (life, count, color) = match event.sound {
                DeviceSound::Evaporate => (12, 8, [218, 230, 237]),
                DeviceSound::CoolLava => (14, 9, [163, 160, 154]),
                DeviceSound::Extinguish => (10, 5, [87, 91, 99]),
                _ => return false,
            };
            let Some(age) = dust.tick.checked_sub(event.tick).filter(|&n| n < life) else {
                return false;
            };
            let [x, y, z] = event.at;
            let Some(cell) = world.loaded_block(event.at) else {
                return false;
            };
            let above = world
                .loaded_block([x, y + 1, z])
                .is_some_and(|b| !b.is_solid());
            let origin = Vec3::from(event.at.map(|n| n as f32)) + Vec3::new(0.5, 0., 0.5);
            let seed = event
                .at
                .into_iter()
                .fold(event.tick, |s, n| s.rotate_left(21) ^ n as u64);
            let base = if cell.is_solid() {
                1.04
            } else if cell.is_fluid() {
                0.81
            } else {
                0.18
            };
            let t = age as f32 / life as f32;
            for i in 0..count {
                let offset = ((i * 5 + 1) % 9) as f32 / 9.;
                let rise = base + 0.13 * offset + (0.58 + 0.28 * offset) * t;
                if !above && rise >= 1. {
                    continue;
                }
                let angle = (seed % 64) as f32 + 2.4 * i as f32 + t * 0.74;
                let radius = 0.08 + 0.22 * offset + 0.15 * t;
                let pos = origin + Vec3::new(radius * angle.cos(), rise, radius * angle.sin());
                dust.mote(pos, (0.052 + 0.047 * offset) * (1. - t * t), color, 0.28);
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Block;

    #[test]
    fn one_plume_per_impact_rises_then_expires_without_a_new_event() {
        use DeviceSound::*;
        let mut w = World::new(11);
        for (sound, host, count, life) in [
            (Evaporate, Block::Air, 8, 12),
            (CoolLava, Block::Obsidian, 9, 14),
            (Extinguish, Block::Water, 5, 10),
        ] {
            w.set(0, 116, 0, host);
            w.set(0, 117, 0, Block::Air);
            let event = DeviceEvent {
                tick: 101,
                at: [0, 116, 0],
                sound,
            };
            let mut steam = Steam::default();
            steam.emit(event);
            steam.emit(event);
            let mut sample = |tick, left| {
                let mut vertices = vec![];
                steam.append(
                    &mut Dust {
                        vertices: &mut vertices,
                        eye: Vec3::new(0., 118., 3.),
                        tick,
                        left,
                    },
                    &w,
                );
                vertices
            };
            let first = sample(101, 256);
            assert_eq!(first.len(), count * 6);
            assert_eq!(sample(101, 1).len(), 6);
            let later = sample(108, 256);
            assert_eq!(later.len(), first.len());
            assert!(first.iter().zip(later).all(|(a, b)| a.pos[1] < b.pos[1]));
            assert!(sample(101 + life, 256).is_empty());
            assert!(steam.0.is_empty());
        }
    }

    #[test]
    fn a_cooling_wave_is_bounded_and_cannot_emit_through_a_roof() {
        let mut steam = Steam::default();
        for x in -64..=0 {
            steam.emit(DeviceEvent {
                tick: 11,
                at: [x, 116, 0],
                sound: DeviceSound::CoolLava,
            });
        }
        assert_eq!(steam.0.len(), DeviceEvent::PER_LISTENER);
        let mut w = World::new(11);
        for x in -31..=0 {
            w.set(x, 116, 0, Block::Cobblestone);
            w.set(x, 117, 0, Block::Stone);
        }
        let mut vertices = vec![];
        steam.append(
            &mut Dust {
                vertices: &mut vertices,
                eye: Vec3::new(0., 118., 3.),
                tick: 11,
                left: 4096,
            },
            &w,
        );
        assert!(vertices.is_empty());
    }
}
