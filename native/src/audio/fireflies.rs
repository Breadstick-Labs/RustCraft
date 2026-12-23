//! Occasional wings, shared by a whole patch so the mix stays quiet.
use super::{Audio, Cue, RATE, TAU, canopy};
use rustcraft_survival::life::DAY;
use rustcraft_voxel::{Block, ChunkPos, SOUND_WINDOW, WIDTH, World, shape};

fn scheduled(seed: u64, tick: u64) -> u64 {
    canopy::scheduled(seed ^ 0xfee1_f1e5, tick)
}

fn open(world: &World, [x, y, z]: [i32; 3]) -> bool {
    let Some(column) = world.loaded(ChunkPos::at(x, z)) else {
        return false;
    };
    let top = column.min_y() + column.occupied_height() as i32;
    let local = |v: i32| v.rem_euclid(WIDTH as i32) as usize;
    (y + 1..top).all(|h| {
        let b = column.get_signed(local(x), h, local(z));
        b == Block::Air || b.is_leaves() || shape::at(b, [Block::Air; 4], true).parts().is_empty()
    })
}

impl Audio {
    pub fn fireflies(
        &mut self,
        world: &World,
        feet: [f32; 3],
        previous: u64,
        now: u64,
        clock: u64,
        gain: f32,
    ) {
        // Schedule against elapsed game ticks. Sleep and /time change only
        // the night gate, never the opportunity to replay a missed sound.
        let night = 12600..=23400;
        if gain <= 0. || previous >= now || !night.contains(&(clock % DAY)) {
            return;
        }
        let at = scheduled(world.seed(), now);
        if previous >= at
            || at > now
            || now - at >= SOUND_WINDOW
            || !night.contains(&((clock - (now - at)) % DAY))
        {
            return;
        }
        let mut nearest = 16. * 16.;
        for p in world.firefly_bushes_near(feet) {
            let d = glam::Vec3::from(p.map(|n| n as f32 + 0.5)).distance_squared(feet.into());
            if d < nearest && open(world, p) {
                nearest = d;
            }
        }
        if nearest < 16. * 16. {
            self.play(Cue::Fireflies, gain * (1. - nearest.sqrt() / 16.));
        }
    }
}

pub(super) fn render(gain: f32, variant: u32) -> Vec<f32> {
    // Two slightly detuned wings pass one another under a soft amplitude
    // envelope. Vary their separation and the little rise in pitch per call.
    let voice = (variant % 7) as f32;
    let length = (RATE * (0.85 + 0.05 * voice)) as usize;
    let mut state = variant.wrapping_add(1);
    let (mut air, mut drift, mut phase) = (0., 0., 0.);
    (0..length)
        .map(|i| {
            let t = i as f32 / RATE;
            let u = i as f32 / (length - 1) as f32;
            let arch = 4. * u * (1. - u);
            let flutter = (TAU * (9. + 0.3 * voice) * t).sin();
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            air += 0.27 * (state as i32 as f32 / i32::MAX as f32 - air);
            drift += 0.035 * (air - drift);
            let pitch = 225. + 9. * voice + 14. * arch + 8. * flutter + 150. * drift;
            phase += TAU * pitch / RATE;
            let pair = (phase + TAU * (4. + 0.6 * voice) * t).sin();
            let stroke = phase.sin().powi(5);
            let wings = stroke + 0.43 * (2. * phase).sin() + 0.44 * pair + 0.56 * air;
            gain * arch * arch * (0.028 + 0.009 * flutter) * wings
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Column, Generator};

    #[test]
    fn fireflies_only_buzz_on_a_fresh_night_tick_under_open_sky_or_leaves() {
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let mut w = World::with_generator(9, Generator::Tall);
        let pos = ChunkPos::at(-1, 0);
        w.install(pos, Column::empty_for(w.generator()));
        let now = scheduled(w.seed(), 0);
        let feet = [-0.5, -20.5, 0.5];
        let night = DAY + 12600;
        let mut hear = |world: &World, clock, listener, previous, tick, gain| {
            audio.fireflies(world, listener, previous, tick, clock, gain);
            rx.try_recv().ok().map(|tone| {
                assert!(matches!(tone.cue, Cue::Fireflies));
                tone.gain
            })
        };
        assert_eq!(hear(&w, night, feet, now - 1, now, 1.), None);
        w.set(-1, -21, 0, Block::FireflyBush);
        for clock in [0, 6000, 12599, 23401] {
            assert_eq!(hear(&w, clock, feet, now - 1, now, 1.), None);
        }
        for (prev, tick) in [
            (now, now),
            (now - 1, now + 3),
            (now - 1, now + SOUND_WINDOW),
            (now, now + 1),
            (now + 1, now),
        ] {
            assert_eq!(hear(&w, night, feet, prev, tick, 1.), None);
        }
        assert_eq!(hear(&w, night, feet, now - 1, now, 0.), None);
        assert_eq!(hear(&w, night, [-0.5, -4.5, 0.5], now - 1, now, 1.), None);
        assert_eq!(hear(&w, night, feet, now - 1, now, 0.7), Some(0.7));
        w.set(-1, -20, 0, Block::PlacedPaleOakLeaves);
        w.set(-1, 203, 0, Block::Leaves);
        w.set(-1, 299, 0, Block::Stone);
        assert_eq!(hear(&w, night, feet, now - 1, now, 1.), None);
        w.set(-1, 299, 0, Block::Air);
        assert_eq!(
            hear(&w, 23400, [-0.5, -12.5, 0.5], now - 1, now + 3, 1.),
            Some(0.5)
        );
        w.set(-1, -20, 0, Block::Glass);
        assert_eq!(hear(&w, night, feet, now - 1, now, 1.), None);
        w.set(-2, -21, 0, Block::FireflyBush);
        w.set(-3, -21, 0, Block::FireflyBush);
        assert_eq!(hear(&w, night, feet, now - 1, now, 1.), Some(15. / 16.));
        w.unload(pos);
        assert_eq!(hear(&w, night, feet, now - 1, now, 1.), None);
        assert_eq!(w.loaded_count(), 0);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn fireflies_mix_quiet_varied_wings_with_silent_edges_and_linear_gain() {
        let mut lengths = std::collections::HashSet::new();
        for variant in 0..7 {
            let mix = |gain| {
                super::super::render(super::super::Tone {
                    cue: Cue::Fireflies,
                    gain,
                    variant,
                })
            };
            let full = mix(1.);
            assert!(lengths.insert(full.len()));
            assert_eq!(full.first(), Some(&0.));
            assert_eq!(full.last(), Some(&0.));
            assert!(full.iter().any(|v| v.abs() > 0.03));
            assert!(
                full.iter()
                    .zip(mix(0.5))
                    .all(|(&v, q)| v.abs() < 0.08 && v * 0.5 == q)
            );
        }
    }
}
