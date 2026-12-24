//! Accumulate horizontal travel at physics or host cadence, independently of rendering.
use super::{Audio, Cue, Impact};
use rustcraft_survival::life::Explorer;
use rustcraft_voxel::{Block, ChunkPos, World, player};

impl Audio {
    pub fn footsteps(
        &mut self,
        world: &mut World,
        feet: [f32; 3],
        explorer: &Explorer,
        sound: f32,
        ticks: u64,
    ) {
        if explorer.flying
            || explorer.mount.is_some()
            || explorer.interaction.resting()
            || explorer.vitals.health == 0
        {
            self.previous_feet = None;
            self.stride = 0.;
            return;
        }
        let Some(prev) = self.previous_feet.replace(feet) else {
            return;
        };
        let distance = (feet[0] - prev[0]).hypot(feet[2] - prev[2]);
        // Repeated frames don't spend a stride. Corrections, teleports
        // and gaps past the host's five-tick input timeout start afresh.
        if ticks == 0 && feet == prev {
            return;
        }
        // Speed II can reach 0.40 blocks per host tick. Include a fixed
        // margin for rounding and uneven substep boundaries.
        if !(1..=5).contains(&ticks)
            || distance > 0.42 * ticks as f32 + 0.08
            || (feet[1] - prev[1]).abs() > 1.
        {
            self.stride = 0.;
            return;
        }
        if distance == 0. {
            return;
        }
        // The footprint can cross a column boundary, and fluid heights
        // and connected shapes also read the adjoining cells. Never load
        // terrain for audio while a new area is still streaming in.
        let x = feet[0].floor() as i32;
        let z = feet[2].floor() as i32;
        if [-2, 2].into_iter().any(|dx| {
            [-2, 2]
                .into_iter()
                .any(|dz| world.loaded(ChunkPos::at(x + dx, z + dz)).is_none())
        }) {
            self.stride = 0.;
            return;
        }
        // Binary player snapshots omit grounded. Use the same footprint as
        // movement, including partial floors and the surface of flowing water.
        let surface = if player::contact(world, feet).water {
            Block::Water
        } else if let Some(block) = player::support(world, feet) {
            block
        } else {
            self.stride = 0.;
            return;
        };
        self.stride += distance;
        if self.stride >= 1.8 {
            self.stride -= 1.8;
            self.play(Cue::Contact(Impact::Step, surface), sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Tone;
    use rustcraft_net::Input;
    use rustcraft_survival::life::Ride;
    use rustcraft_voxel::player::Player;
    use std::sync::mpsc;

    fn capture() -> (Audio, mpsc::Receiver<Tone>) {
        let (tx, rx) = mpsc::sync_channel(32);
        (
            Audio {
                tx: Some(tx),
                ..Default::default()
            },
            rx,
        )
    }

    fn lane(depth: i32) -> World {
        let mut world = World::new(123);
        for z in [-26, -12, 2] {
            world.column(ChunkPos::at(-2, z));
        }
        for z in -26..=2 {
            for y in 115..=121 {
                world.set(
                    0,
                    y,
                    z,
                    if y == 115 {
                        Block::Stone
                    } else if y <= 115 + depth {
                        Block::Water
                    } else {
                        Block::Air
                    },
                );
            }
        }
        world
    }

    #[test]
    fn scaffold_footsteps_follow_both_decks_and_submerged_feet() {
        let actor = Explorer::default();
        let mut world = lane(0);
        for (bottom, wet, height) in [
            (false, false, 117.),
            (true, false, 116.125),
            (true, true, 116.125),
        ] {
            let block = Block::scaffold(u8::from(bottom), bottom, wet);
            for z in -3..=1 {
                world.set(0, 116, z, block);
            }
            let (mut audio, rx) = capture();
            for i in 0..=8 {
                audio.footsteps(&mut world, [0.5, height, -0.25 * i as f32], &actor, 1., 1);
            }
            let expected = if wet { Block::Water } else { block };
            assert!(
                matches!(rx.try_recv().unwrap().cue, Cue::Contact(Impact::Step, b) if b == expected)
            );
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn dry_steps_sit_below_action_cues_and_follow_the_effects_slider() {
        for sound in [0., 0.7, 1.] {
            let (mut audio, rx) = capture();
            let mut world = lane(0);
            let mut explorer = Explorer::default();
            explorer.vitals.air -= 1;
            audio.update(&explorer, sound, 0.);
            for i in 0..=8 {
                audio.footsteps(
                    &mut world,
                    [0.5, 116., -0.25 * i as f32],
                    &explorer,
                    sound,
                    1,
                );
            }
            explorer.vitals.health -= 1;
            explorer.vitals.air = 300;
            audio.update(&explorer, sound, 0.);
            world.set(0, 116, -4, Block::Water);
            for i in 9..=16 {
                audio.footsteps(
                    &mut world,
                    [0.5, 116., -0.25 * i as f32],
                    &explorer,
                    sound,
                    1,
                );
            }
            if sound > 0. {
                let step = rx.try_recv().unwrap();
                assert!(matches!(step.cue, Cue::Contact(Impact::Step, Block::Stone)));
                assert_eq!(step.gain, sound);
                let peak = |tone| {
                    crate::audio::render(tone)
                        .into_iter()
                        .map(f32::abs)
                        .fold(0., f32::max)
                };
                assert!(peak(step) < 0.08 * sound);
                let hurt = rx.try_recv().unwrap();
                assert!(matches!(hurt.cue, Cue::Hurt) && hurt.gain == sound);
                let water = rx.try_recv().unwrap();
                assert!(
                    matches!(water.cue, Cue::Contact(Impact::Step, Block::Water))
                        && water.gain == sound
                );
                assert!(peak(water) < 0.08 * sound);
            }
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn solo_and_ordered_host_samples_follow_contact() {
        for online in [false, true] {
            for (depth, jump) in [(0, false), (1, false), (2, false), (0, true), (3, true)] {
                let mut world = lane(depth);
                let mut player = Player::new(123);
                player.relocate([0.5, 116., 0.5]);
                player.yaw = 0.;
                let actor = Explorer::default();
                let (mut audio, rx) = capture();
                audio.footsteps(&mut world, player.feet, &actor, 1., 1);
                let mut count = 0;
                for tick in 1..=if online { 80 } else { 240 } {
                    if online {
                        Input {
                            movement: [0, 1],
                            jump,
                            ..Default::default()
                        }
                        .step_player(&mut world, &mut player, &actor);
                    } else {
                        player.step(&mut world, glam::Vec2::Y, jump, 1. / 60.);
                    }
                    audio.footsteps(&mut world, player.feet, &actor, 1., 1);
                    // Uneven draw cadence and repeated views cannot add distance.
                    for _ in 0..tick % 4 {
                        audio.update(&actor, 1., 0.);
                    }
                    for tone in rx.try_iter() {
                        count += 1;
                        if depth > 0 {
                            assert!(matches!(tone.cue, Cue::Contact(Impact::Step, Block::Water)));
                        } else {
                            assert!(
                                matches!(tone.cue, Cue::Contact(Impact::Step, Block::Stone))
                                    && player.grounded()
                            );
                        }
                    }
                }
                if !jump {
                    assert_eq!(count, if depth == 0 { 9 } else { 6 });
                } else if depth == 0 {
                    assert_eq!(count, 0);
                } else {
                    assert!(count > 0);
                }
            }
        }
    }

    #[test]
    fn flight_discards_stride_and_landing_starts_a_new_one() {
        let mut world = lane(0);
        for i in -20..=0 {
            world.set(0, 115, i, Block::Slab);
        }
        for mounted in [false, true] {
            let (mut audio, rx) = capture();
            let mut actor = Explorer::default();
            audio.update(&actor, 1., 0.);
            for i in 0..=22 {
                actor.flying = !mounted && (7..14).contains(&i);
                actor.mount = (mounted && (7..14).contains(&i)).then_some(Ride::Craft(1));
                if i == 10 {
                    actor.vitals.health -= 1;
                }
                audio.update(&actor, 1., 0.);
                audio.footsteps(&mut world, [0.5, 115.5, -0.25 * i as f32], &actor, 1., 1);
                if i == 10 {
                    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Hurt));
                }
                if i == 22 {
                    assert!(matches!(
                        rx.try_recv().unwrap().cue,
                        Cue::Contact(Impact::Step, _)
                    ));
                }
                assert!(rx.try_recv().is_err());
            }
        }
    }

    #[test]
    fn sparse_frames_preserve_the_walk_and_ignore_warps_and_repeated_snapshots() {
        let actor = Explorer::default();
        for depth in [0, 1] {
            let mut world = lane(depth);
            for gap in [1, 2, 3, 5] {
                let (mut audio, rx) = capture();
                let mut played = 0;
                for t in (0..=60).step_by(gap) {
                    let point = [0.5, 116., -(t as f32) * 0.2];
                    audio.footsteps(&mut world, point, &actor, 1., gap as u64);
                    audio.footsteps(&mut world, point, &actor, 1., 0);
                    for tone in rx.try_iter() {
                        assert!(matches!(
                            (depth, tone.cue),
                            (0, Cue::Contact(Impact::Step, Block::Stone))
                                | (1, Cue::Contact(Impact::Step, Block::Water))
                        ));
                        played += 1;
                    }
                }
                assert_eq!(played, 6, "depth={depth}, gap={gap}");
                // A warp in one sample, a plausible distance over a stale
                // interval and a same-tick correction cannot add steps.
                for (z, ticks) in [(-6., 5), (-7.8, 6), (-9.8, 0), (-10., 1)] {
                    audio.footsteps(&mut world, [0.5, 116., z], &actor, 1., ticks);
                }
                assert!(rx.try_recv().is_err());
            }
        }
    }

    #[test]
    fn stationary_and_discontinuous_positions_never_build_a_stride() {
        let mut world = lane(0);
        let actor = Explorer::default();
        let (mut audio, rx) = capture();
        for z in [0., -1., -2., -3., -4., -5., -5., -5.] {
            audio.footsteps(&mut world, [0.5, 116., z], &actor, 1., 1);
        }
        let mut missing = World::new(123);
        for i in 0..15 {
            audio.footsteps(
                &mut missing,
                [0.5, 116., -5. - i as f32 * 0.2],
                &actor,
                1.,
                1,
            );
        }
        assert_eq!(missing.loaded_count(), 0);
        assert_eq!(audio.stride, 0.);
        assert!(rx.try_recv().is_err());
    }
}
