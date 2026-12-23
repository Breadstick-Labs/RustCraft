//! Both sides of a chunk boundary must agree on the same single-use bed.
use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Command, Explorer, Feedback, Life, REST_TICKS},
    placement,
};
use rustcraft_voxel::{
    Block::{self, *},
    Generator, World,
    player::Player,
};

type Cell = [i32; 3];
const HOME: Cell = [5, 116, 5];
const PAIRS: [(Cell, Cell, Block, Block); 4] = [
    (
        [8, 116, 0],
        [8, 116, -1],
        StrawBedFootNorth,
        StrawBedHeadNorth,
    ),
    (
        [15, 116, 8],
        [16, 116, 8],
        StrawBedFootEast,
        StrawBedHeadEast,
    ),
    (
        [-8, 116, 15],
        [-8, 116, 16],
        StrawBedFootSouth,
        StrawBedHeadSouth,
    ),
    (
        [0, 116, -8],
        [-1, 116, -8],
        StrawBedFootWest,
        StrawBedHeadWest,
    ),
];

fn aim([x, y, z]: Cell) -> Aim {
    Aim {
        feet: [x as f32 + 0.5, y as f32, z as f32 + 2.5],
        hit: Some(([x, y, z], [x, y + 1, z])),
        direction: [0., -0.5, -0.866_025_4],
        slot: 0,
        can_place: true,
    }
}

fn state(w: &mut World, [x, y, z]: Cell) -> Block {
    w.get(x, y, z)
}

fn night() -> Life {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(15000);
    life
}

fn straw_drops(life: &Life) -> usize {
    life.entities
        .iter()
        .map(|e| match e.body {
            Body::Drop(s) if s.id == 4173 => {
                assert_eq!(s.meta, 0);
                usize::from(s.count)
            }
            _ => 0,
        })
        .sum()
}

#[test]
fn side_placement_across_seams_then_reload_and_mine_either_half() {
    for (turn, (foot, head, mat, roll)) in PAIRS.into_iter().enumerate() {
        let mut w = World::new(37);
        let mut life = night();
        let mut actor = Explorer::default();
        let [x, y, z] = foot;
        let dx = head[0] - x;
        let dz = head[2] - z;
        let wall = [x - dz, y, z + dx];
        w.set(wall[0], y, wall[2], Stone);
        let mut player = Player::new(w.seed());
        player.relocate([
            (x - 2 * dx) as f32 + 0.5,
            y as f32,
            (z - 2 * dz) as f32 + 0.5,
        ]);
        // Aim at the side of the wall half a block to the right of the foot.
        player.yaw = turn as f32 * std::f32::consts::FRAC_PI_2 + 0.5_f32.atan2(2.);
        player.pitch = -0.5;
        let held = Stack::one(4173);
        actor.pack.items.belt[0] = Some(held);
        for obstruction in [Glass, Air] {
            w.set(head[0], y, head[2], obstruction);
            let preview = placement::target(&mut w, &player, Some(held)).unwrap();
            assert_eq!(preview.hit, (wall, foot));
            let ray = Aim {
                feet: player.feet,
                hit: Some(preview.hit),
                direction: player.forward().into(),
                can_place: preview.clear_of(&player),
                slot: 0,
            };
            let result = life.act_from(
                &mut w,
                &mut actor,
                ray,
                false,
                Some(Command::Use),
                Some(&player),
            );
            assert_eq!(result.changed, (obstruction == Air).then_some(foot));
            assert_eq!(
                actor.pack.items.belt[0],
                (obstruction != Air).then_some(held)
            );
        }
        life.change(&mut w, wall, Air);
        for _ in 0..4 {
            life.tick(&mut w, &[player.feet]);
        }
        let mut bytes = vec![];
        w.snapshot().write_to(&mut bytes).unwrap();
        for target in [foot, head] {
            let mut w = World::from_bytes(&bytes).unwrap();
            let mut life = night();
            for ([x, y, z], pose) in [(foot, mat), (head, roll)] {
                assert_eq!(w.get(x, y - 1, z), Air);
                assert_eq!(w.get(x, y, z), pose);
                assert_eq!(placement::pick(pose), Some(held));
            }
            let mut miner = Explorer::default();
            miner.pack.items.belt[0] = Some(Stack::one(293));
            let result = life.act(&mut w, &mut miner, aim(target), true, None);
            assert_eq!(result.changed, Some(target));
            assert_eq!([state(&mut w, foot), state(&mut w, head)], [Air, Air]);
            let changes = life.take_changes();
            assert!(changes.contains(&foot) && changes.contains(&head));
            assert_eq!(straw_drops(&life), 1);
        }
    }
}

#[test]
fn opposite_halves_reserve_one_bed_and_a_frozen_clock_still_consumes_it() {
    for (foot, head, mat, roll) in PAIRS {
        let mut w = World::new(37);
        let mut life = night();
        life.rules.advance_time = false;
        let mut actor = Explorer::default();
        actor.bed = Some(HOME);
        let mut peer = Explorer::default();
        for ([x, y, z], pose) in [(foot, mat), (head, roll)] {
            w.set(x, y - 1, z, Stone);
            w.set(x, y, z, pose);
        }
        life.begin_sleep_tick([&actor, &peer].into_iter());
        life.act(&mut w, &mut actor, aim(head), false, Some(Command::Use));
        assert!(actor.interaction.resting());
        life.act(&mut w, &mut peer, aim(foot), false, Some(Command::Use));
        assert_eq!(
            peer.interaction.message(life.time),
            Some(Feedback::Occupied)
        );
        for _ in 0..REST_TICKS {
            life.tick(&mut w, &[]);
        }
        life.finish_sleep_tick(&mut w, [&mut actor, &mut peer].into_iter());
        assert_eq!(actor.interaction.message(life.time), Some(Feedback::Rested));
        assert_eq!(actor.bed, Some(HOME));
        assert_eq!(peer.bed, None);
        assert_eq!(life.world_time(), 15000);
        assert_eq!([state(&mut w, foot), state(&mut w, head)], [Air, Air]);
        assert_eq!(straw_drops(&life), 0);
    }
}

#[test]
fn a_blast_then_a_rebuild_before_the_vote_cannot_consume_the_new_pair() {
    let (foot, head, mat, roll) = PAIRS[1];
    let mut w = World::new(37);
    let mut life = night();
    let mut actor = Explorer::default();
    actor.bed = Some(HOME);
    for ([x, y, z], pose) in [(foot, mat), (head, roll)] {
        w.set(x, y - 1, z, Obsidian);
        w.set(x, y, z, pose);
    }
    let tnt = [15, 116, 9];
    life.change(&mut w, tnt, Tnt);
    assert!(life.machines.prime(&mut w, tnt, life.time));
    life.begin_sleep_tick(std::iter::once(&actor));
    life.act(&mut w, &mut actor, aim(head), false, Some(Command::Use));
    assert!(actor.interaction.resting());
    for _ in 0..80 {
        life.tick(&mut w, &[]);
    }
    assert_eq!([state(&mut w, foot), state(&mut w, head)], [Air, Air]);
    assert!(straw_drops(&life) <= 1);
    assert!(life.change(&mut w, foot, mat));
    assert!(life.change(&mut w, head, roll));
    life.time += REST_TICKS;
    life.finish_sleep_tick(&mut w, std::iter::once(&mut actor));
    assert_eq!(
        actor.interaction.message(life.time),
        Some(Feedback::Interrupted)
    );
    assert_eq!([state(&mut w, foot), state(&mut w, head)], [mat, roll]);
    assert_eq!(actor.bed, Some(HOME));
    assert!(life.world_time() < 24000);
}

#[test]
fn using_the_roll_in_other_dimensions_spares_adjacent_glass_and_the_old_home() {
    for generator in [Generator::CagesNether, Generator::NaturalEnd] {
        let mut w = World::with_generator(37, generator);
        let mut life = night();
        let mut actor = Explorer::default();
        actor.bed = Some(HOME);
        for (foot, head, mat, roll) in PAIRS {
            for ([x, y, z], pose) in [(foot, mat), (head, roll)] {
                w.set(x, y - 1, z, Glass);
                w.set(x, y, z, pose);
            }
            life.act(&mut w, &mut actor, aim(head), false, Some(Command::Use));
            for [x, y, z] in [foot, head] {
                assert_eq!(w.get(x, y, z), Air);
                assert_eq!(w.get(x, y - 1, z), Glass);
            }
            assert_eq!(actor.bed, Some(HOME));
            assert_eq!(actor.vitals.health, 20);
            assert!(life.blasts().is_empty());
            assert_eq!(straw_drops(&life), 0);
        }
    }
}

#[test]
fn blocked_exit_and_threat_across_a_seam_leave_the_pair_available() {
    use rustcraft_survival::life::Creature;
    let (foot, head, mat, roll) = PAIRS[1];
    let mut w = World::new(37);
    let mut life = night();
    let mut actor = Explorer::default();
    actor.bed = Some(HOME);
    for ([x, y, z], pose) in [(foot, mat), (head, roll)] {
        w.set(x, y, z, pose);
        w.set(x, y + 1, z, Stone);
    }
    life.act(&mut w, &mut actor, aim(foot), false, Some(Command::Use));
    assert_eq!(
        actor.interaction.message(life.time),
        Some(Feedback::BedBlocked)
    );
    // A single safe exit beside the head is sufficient, even with a ceiling.
    w.set(16, 115, 7, Stone);
    life.entity([24.5, 116.5, 8.5], Body::Creature(Creature::Zombie), 20);
    life.act(&mut w, &mut actor, aim(foot), false, Some(Command::Use));
    assert_eq!(actor.interaction.message(life.time), Some(Feedback::Unsafe));
    assert!(!actor.interaction.resting());
    assert_eq!([state(&mut w, foot), state(&mut w, head)], [mat, roll]);
    life.entities.clear();
    life.act(&mut w, &mut actor, aim(foot), false, Some(Command::Use));
    assert!(actor.interaction.resting());
    life.time += REST_TICKS;
    life.finish_sleep_tick(&mut w, std::iter::once(&mut actor));
    assert_eq!(actor.take_wake_position(), Some([16.5, 116., 7.5]));
    assert_eq!(actor.bed, Some(HOME));
    assert_eq!([state(&mut w, foot), state(&mut w, head)], [Air, Air]);
    assert_eq!(straw_drops(&life), 0);
}
