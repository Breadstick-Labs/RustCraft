//! Compare the host strides and client prediction after a real blast, including
//! frames with no tick and frames that need two ticks.
use super::*;
use rustcraft_survival::{
    Difficulty, Stack,
    life::{Body, Creature, Life},
};
use rustcraft_voxel::{Block, ChunkPos, Column};

#[derive(Debug, PartialEq)]
struct Sample {
    feet: [f32; 3],
    health: u8,
    living: usize,
}

fn encounter(fps: u32, armor: bool, resume: bool) -> Vec<Sample> {
    let mut world = World::new(16);
    for x in -1..=1 {
        for z in -1..=1 {
            world.install(ChunkPos { x, z }, Column::empty_for(world.generator()));
        }
    }
    for x in -16..32 {
        for z in -16..32 {
            world.set(x, 115, z, Block::Stone);
        }
    }
    let mut life = Life::default();
    life.rules.difficulty = Difficulty::Normal;
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.rules.advance_time = false;
    life.set_world_time(18000);
    let mut actor = Explorer::default();
    actor.owner = 1;
    if armor {
        actor.gear.armor = [306, 307, 308, 309].map(|id| Some(Stack::one(id)));
    }
    let mut player = Player::new(16);
    player.feet = [8.5, 116., 8.5];
    for (kind, x, z) in [
        (Creature::Zombie, -1.5, 8.5),
        (Creature::Creeper, 0.5, 14.5),
        (Creature::Skeleton, 0.5, 2.5),
    ] {
        life.entity([x, 116., z], Body::Creature(kind), 20);
    }
    let mut elapsed = 0.;
    let mut samples = Vec::new();
    let mut saved = false;
    for _ in 0..fps * 7 {
        for _ in 0..frame_ticks(&mut elapsed, 1. / fps as f32) {
            let mut predicted = player;
            let input = Input::default();
            input.step_player(&mut world, &mut predicted, &actor);
            let strides = input
                .player_strides(&mut world, &mut player, &actor, &[None; 3], |_, _, _, _| {})
                .unwrap();
            for step in strides {
                step.apply(&mut actor);
            }
            assert_eq!(player.feet, predicted.feet);
            life.tick_players(&mut world, [(&actor, &player)]);
            life.tick_avatar(&mut world, &mut actor, &mut player, false);
            samples.push(Sample {
                feet: player.feet,
                health: actor.vitals.health,
                living: life
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Creature(_)) && e.health > 0)
                    .count(),
            });
            if resume
                && !saved
                && !life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Creature(Creature::Creeper)))
            {
                let bytes = serde_json::to_vec(&(&life, &actor, &player)).unwrap();
                (life, actor, player) = serde_json::from_slice(&bytes).unwrap();
                saved = true;
            }
        }
    }
    assert_eq!(saved, resume);
    assert_eq!(samples.len(), 140);
    samples
}

#[test]
fn mixed_blast_preserves_damage_and_displacement_across_draw_rates() {
    let bare = encounter(60, false, false);
    let iron = encounter(60, true, false);
    assert_eq!(bare[0].living, 3);
    assert!(bare.iter().any(|s| s.living < 3 && s.feet[0] != 8.5));
    assert!(bare.iter().zip(&iron).any(|(b, i)| b.health < i.health));
    for (armor, reference) in [(false, &bare), (true, &iron)] {
        for fps in [10, 30, 60, 120] {
            let actual = encounter(fps, armor, fps != 30);
            for (index, (sample, expected)) in actual.iter().zip(reference).enumerate() {
                assert_eq!(
                    sample,
                    expected,
                    "{fps} fps, armor={armor}, tick {}",
                    index + 1
                );
            }
        }
    }
}
