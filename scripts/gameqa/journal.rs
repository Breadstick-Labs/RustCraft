//! Check the tick that awards each milestone, including across a saved game.
use super::*;
use rustcraft_survival::progress::Goal;

mod field;
mod opening;

#[test]
fn simultaneous_pickups_unlock_before_opening_the_pack_and_pay_once() {
    let mut g = Game::new(316);
    for id in [264, 667, 668, 669, 670, 671, 4224, 4225, 4228, 680] {
        g.life.drop_stack(g.player.feet, Stack::one(id));
    }
    let completed = [
        Goal::Diamonds,
        Goal::NetheriteHoe,
        Goal::NetheriteArmor,
        Goal::Froglights,
    ];
    g.wait(9);
    g.reload();
    for goal in completed {
        assert!(!g.actor.journal.has(goal), "before pickup {goal:?}");
    }
    assert_eq!(g.actor.journal.count(Goal::SalvageSherd), 0);
    assert_eq!((g.actor.gear.levels, g.actor.gear.progress), (0, 0));

    for _ in 0..3 {
        g.wait(1);
        let j = &g.actor.journal;
        for goal in completed {
            assert!(j.has(goal), "after pickup {goal:?}");
        }
        for goal in [Goal::Pack, Goal::Iron, Goal::Nether, Goal::SalvageSherd] {
            assert!(!j.has(goal), "unrelated event {goal:?}");
        }
        assert_eq!(j.count(Goal::SalvageSherd), 1);
        assert_experience(&g, 200);
        g.reload();
    }
    g.press(0, Command::Inventory);
    assert!(g.actor.journal.has(Goal::Pack));
    assert!(!g.actor.journal.has(Goal::Wood));
    g.press(0, Command::Close);
    g.reload();
    assert!(g.actor.journal.has(Goal::Pack));
}

fn assert_experience(g: &Game, points: u32) {
    let mut expected = Explorer::default();
    expected.gear.gain(points);
    assert_eq!(
        (g.actor.gear.levels, g.actor.gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );
}

#[test]
fn habitat_tours_use_personal_ticks_across_saves_and_dimensions() {
    use rustcraft_survival::travel::Dimension;
    use rustcraft_voxel::Generator;
    use std::collections::BTreeMap;

    const SEED: u64 = 3_905_553;
    let mut g = Game::new(SEED);
    let mut paid = 0;
    for (goal, heights, total) in [
        (Goal::OverworldTour, &[240, -25][..], 57),
        (Goal::NetherTour, &[75][..], 5),
    ] {
        if goal == Goal::NetherTour {
            let mut nether = Game::new(SEED);
            nether.world = World::with_generator(SEED, Generator::CURRENT.nether());
            nether.actor = g.actor;
            nether.actor.journey.teleported(Dimension::Nether);
            g = nether;
        }
        // Offset world time from the player's clock and sample the same
        // climate as the actual world, including the underground layers.
        g.life.time = 7;
        let mut stops = BTreeMap::new();
        'scan: for z in (-4096..4096).step_by(32) {
            for x in (-4096..4096).step_by(32) {
                for &y in heights {
                    stops
                        .entry(g.world.habitat(x, y, z).key())
                        .or_insert([x, y, z]);
                    if stops.len() == total {
                        break 'scan;
                    }
                }
            }
        }
        assert_eq!(stops.len(), total);
        for (i, (name, [x, y, z])) in stops.into_iter().enumerate() {
            // A safe landing pad preserves the generator's natural habitat.
            g.world.set(x, y - 1, z, Block::Stone);
            g.world.set(x, y, z, Block::Air);
            g.world.set(x, y + 1, z, Block::Air);
            g.player
                .relocate([x as f32 + 0.5, y as f32, z as f32 + 0.5]);
            g.actor.reset_fall();
            let last = i + 1 == total;
            g.wait(19);
            if last {
                g.reload();
            }
            assert_eq!(g.actor.journal.count(goal) as usize, i, "early {name}");
            assert_experience(&g, paid);
            g.wait(1);
            assert_eq!(g.actor.journal.count(goal) as usize, i + 1, "due {name}");
            assert_eq!(g.actor.journal.has(goal), last);
            if last {
                paid += 500;
                assert_experience(&g, paid);
                g.reload();
            }
            g.wait(20);
            assert_eq!(
                g.actor.journal.remaining(goal).count(),
                total - i - 1,
                "repeated {name}"
            );
            assert_experience(&g, paid);
        }
    }
    assert!(g.actor.journal.has(Goal::OverworldTour));
    assert!(g.actor.journal.has(Goal::NetherTour));
}

// Use the same three physics substeps per simulation tick as the player.
fn motion_tick(g: &mut Game) {
    for _ in 0..3 {
        g.actor
            .move_player(&mut g.world, &mut g.player, [0.; 2], false, false, false)
            .apply(&mut g.actor);
    }
    g.life.tick_players(&mut g.world, [(&g.actor, &g.player)]);
    g.life
        .tick_avatar(&mut g.world, &mut g.actor, &mut g.player, false);
}

#[test]
fn the_world_height_fall_checks_both_ends_and_survival_after_reload() {
    use rustcraft_survival::progress::Mode::{Creative, Survival};
    for (mode, start, end, water, earns) in [
        (Survival, 319., -62, true, true),
        (Survival, 318.99, -62, true, false),
        (Survival, 320., -58, true, false),
        (Survival, 320., -62, false, false),
        (Creative, 320., -62, true, true),
        (Creative, 320., -62, false, true),
    ] {
        let mut g = Game::new(4);
        g.actor.mode = mode;
        for y in end..320 {
            g.world.set(8, y, 8, Block::Air);
        }
        g.world.set(8, end - 1, 8, Block::Stone);
        if water {
            g.world.set(8, end, 8, Block::Water);
        }
        g.player.relocate([8.5, start, 8.5]);
        g.wait(1);
        for tick in 1..=320 {
            motion_tick(&mut g);
            if tick == 50 {
                assert!(g.player.feet[1] < start && g.player.feet[1] > 0.);
                g.reload();
            }
            if g.player.feet[1] > end as f32 + 1. {
                assert!(!g.actor.journal.has(Goal::HighFall));
            }
            if g.actor.vitals.health == 0 || g.player.grounded() {
                break;
            }
        }
        assert!(
            (g.player.feet[1] - end as f32).abs() < 0.01,
            "{:?}",
            g.player.feet
        );
        assert_eq!(g.actor.vitals.health > 0, water || mode == Creative);
        if mode == Creative {
            assert_eq!(g.actor.vitals.health, 20);
        }
        assert_eq!(
            g.actor.journal.has(Goal::HighFall),
            earns,
            "{mode:?} {start} {end} {water}"
        );
        g.reload();
        assert_eq!(g.actor.journal.has(Goal::HighFall), earns);
    }
}

#[test]
fn repeated_levitation_hits_keep_one_origin_and_one_reward() {
    let mut g = Game::new(4);
    g.world.set(8, 139, 8, Block::Stone);
    for y in 140..=205 {
        g.world.set(8, y, 8, Block::Air);
    }
    g.player.relocate([8.5, 140., 8.5]);
    g.actor.levitate(200);
    g.wait(1);
    for tick in 1..=1250 {
        // Refresh the effect before each ten-second dose expires.
        if tick % 175 == 0 {
            g.actor.levitate(200);
        }
        motion_tick(&mut g);
        if tick == 700 {
            g.reload();
        }
        let risen = g.player.feet[1] - 140.;
        assert_eq!(
            g.actor.journal.has(Goal::Levitate),
            risen >= 50.,
            "{tick} {risen}"
        );
        if risen < 50. {
            assert_eq!((g.actor.gear.levels, g.actor.gear.progress), (0, 0));
        }
    }
    assert!(g.actor.journal.has(Goal::Levitate));
    g.reload();
    assert_experience(&g, 50);
}
