//! Three controller samples per world turn, just as on the host.
use super::*;
use crate::{
    Stack,
    alchemy::{Dose, Effect},
    life::Aim,
};
use rustcraft_voxel::{
    Block::{self, Air, Lava, Stone, Water},
    ChunkPos, Column,
    player::Player,
};

const Y: i32 = 110;
const FLOOR: f32 = Y as f32;

struct Pool {
    w: World,
    life: Life,
    actor: Explorer,
    player: Player,
}

impl Pool {
    fn new(liquid: Block, depth: i32, feet: Point) -> Self {
        let mut w = World::new(7);
        w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
        for x in 1..15 {
            for z in 5..=11 {
                w.set(x, Y - 1, z, Stone);
                for y in Y..Y + depth {
                    w.set(x, y, z, liquid);
                }
            }
        }
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        life.rules.natural_regeneration = false;
        let mut player = Player::new(7);
        player.relocate(feet);
        player.yaw = std::f32::consts::FRAC_PI_2;
        Self {
            w,
            life,
            actor: Explorer::default(),
            player,
        }
    }

    fn turn(&mut self, forward: f32, jump: bool, sprint: bool) -> bool {
        for _ in 0..3 {
            self.actor
                .move_player(
                    &mut self.w,
                    &mut self.player,
                    [0., forward],
                    jump,
                    false,
                    sprint,
                )
                .apply(&mut self.actor);
        }
        // The world observes this pose before the avatar turn consumes it.
        let swimming = self.actor.sprint_swim;
        self.life
            .tick_players(&mut self.w, [(&self.actor, &self.player)]);
        self.life.tick_avatar(
            &mut self.w,
            &mut self.actor,
            &mut self.player,
            forward != 0.,
        );
        swimming
    }
}

#[test]
fn swimmers_sink_rise_sprint_and_drop_below_the_surface_again() {
    let mut pool = Pool::new(Water, 6, [6.5, FLOOR + 2.5, 8.5]);
    for _ in 0..20 {
        assert!(!pool.turn(0., false, false));
    }
    let low = pool.player.feet[1];
    // A free 20-turn descent in a six-deep pool ends at +2.124.
    // Allow one world step for the controller's substep integration.
    assert!((low - FLOOR - 2.124).abs() < 0.026, "{low}");
    for _ in 0..8 {
        assert!(!pool.turn(0., true, false));
    }
    assert!(pool.player.feet[1] > low + 1.);
    assert!(pool.turn(1., false, true));
    assert!(pool.player.swimming);
    assert!(pool.player.feet[0] > 6.5);
    pool.player.relocate([8.5, FLOOR + 5.8, 8.5]);
    assert!(!pool.player.swimming);
    for _ in 0..20 {
        assert!(!pool.turn(0., false, false));
        assert!(!pool.player.grounded());
    }
    assert!(pool.player.feet[1] < FLOOR + 5.);
}

#[test]
fn only_a_submerged_sprint_can_start_a_dive_and_the_new_eye_controls_breathing() {
    let mut pool = Pool::new(Water, 1, [4.5, FLOOR, 8.5]);
    pool.turn(1., false, true);
    assert!(!pool.player.swimming);
    assert_eq!(pool.actor.vitals.air, 300);
    for x in 3..=6 {
        pool.w.set(x, Y + 1, 8, Water);
    }
    pool.turn(1., false, false);
    assert!(!pool.player.swimming);
    assert_eq!(pool.actor.vitals.air, 299);
    pool.turn(1., false, true);
    assert!(pool.player.swimming);
    assert_eq!(pool.player.eye().y, FLOOR + 0.4);
    assert_eq!(pool.player.height(), 0.6);
    for x in 3..=6 {
        pool.w.set(x, Y + 1, 8, Air);
    }
    pool.turn(1., false, true);
    assert!(pool.player.swimming);
    assert_eq!(pool.actor.vitals.air, 297);
    pool.turn(0., false, false);
    assert!(!pool.player.swimming);
    assert_eq!(pool.player.eye().y, FLOOR + 1.62);
    assert_eq!(pool.actor.vitals.air, 300);
}

#[test]
fn breathing_and_starting_a_dive_use_the_depth_in_the_eye_cell() {
    let mut pool = Pool::new(Water, 2, [6.5, FLOOR, 8.5]);
    // The tip slopes down toward air. The eye crosses the same one-unit
    // depth on both sides even while the rendered surface stays above or below.
    for z in 7..=9 {
        pool.w.set(5, Y + 2, z, Block::WaterFlow6);
        pool.w.set(6, Y + 2, z, Block::WaterFlow7);
    }
    let top = FLOOR + 2. + 1. / 9.;
    for (x, view_wet) in [(6.32, true), (6.68, false)] {
        for (offset, wet) in [(1. / 512., false), (0., true), (-1. / 512., true)] {
            for (sneak, swim) in [(false, false), (true, false), (false, true)] {
                let player = &mut pool.player;
                player.relocate([x, 0., 8.5]);
                player.sneaking = sneak;
                player.swimming = swim;
                player.feet[1] = top + offset - player.eye().y;
                assert_eq!(player.eye().y, top + offset);
                assert_eq!(
                    pool.w.loaded_medium(player.eye().into()).is_water(),
                    view_wet
                );

                pool.actor.vitals.air = 100;
                pool.life
                    .tick_avatar(&mut pool.w, &mut pool.actor, player, false);
                assert_eq!(
                    pool.actor.vitals.air,
                    if wet { 99 } else { 104 },
                    "{x} {offset} {sneak} {swim}"
                );
                if !sneak && !swim {
                    pool.actor
                        .move_player(&mut pool.w, player, [0., 1.], false, false, true);
                    assert_eq!(player.swimming, wet, "{x} {offset}");
                }
            }
        }
    }
}

fn stopped_in_tunnel() -> Pool {
    let mut pool = Pool::new(Water, 1, [4.5, FLOOR, 8.5]);
    for x in 3..=5 {
        pool.w.set(x, Y + 1, 8, Water);
    }
    for x in 6..=9 {
        pool.w.set(x, Y + 1, 8, Stone);
    }
    for _ in 0..15 {
        pool.turn(1., false, true);
    }
    assert!((6.5..9.).contains(&pool.player.feet[0]));
    pool.turn(0., false, false);
    assert!(pool.player.swimming);
    assert!(!pool.player.obstructed_by_edit(&pool.w));
    pool
}

#[test]
fn short_pose_toss_starts_below_the_roof_and_returns_only_after_its_delay() {
    let mut pool = stopped_in_tunnel();
    let log = Stack::one(17);
    pool.actor.pack.items.belt[0] = Some(log);
    let feet = pool.player.feet;
    pool.life.act_from(
        &mut pool.w,
        &mut pool.actor,
        Aim {
            feet,
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        },
        false,
        Some(Command::Toss),
        Some(&pool.player),
    );
    assert!(pool.actor.pack.items.belt[0].is_none());
    let item = pool
        .life
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Drop(s) if s == log))
        .unwrap();
    assert!(
        item.at[1] >= feet[1] && item.at[1] + 0.25 <= feet[1] + pool.player.height(),
        "{:?}",
        item.at
    );
    for _ in 0..39 {
        pool.turn(0., false, false);
        assert!(pool.actor.pack.items.belt[0].is_none());
    }
    pool.turn(0., false, false);
    assert_eq!(pool.actor.pack.items.belt[0], Some(log));
    assert_eq!(pool.life.collections(&pool.actor, feet).len(), 1);
}

#[test]
fn short_pose_collects_in_the_tunnel_but_cannot_reach_through_its_roof() {
    let mut pool = stopped_in_tunnel();
    let [x, y, z] = pool.player.feet;
    let log = Stack::one(17);
    let gem = Stack::one(264);
    pool.life.drop_stack([x, y, z], log);
    pool.life.drop_stack([x, y + 2., z], gem);
    for _ in 0..10 {
        pool.turn(0., false, false);
    }
    assert!(pool.player.swimming);
    assert_eq!(pool.actor.pack.items.belt[0], Some(log));
    assert!(pool.actor.pack.items.belt[1].is_none());
    assert!(
        pool.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if s == gem))
    );
    for x in 6..=9 {
        pool.w.set(x, Y + 1, 8, Air);
    }
    pool.turn(0., false, false);
    assert!(!pool.player.swimming);
    assert_eq!(pool.actor.pack.items.belt[1], Some(gem));
    assert_eq!(
        pool.life.collections(&pool.actor, pool.player.feet).len(),
        2
    );
}

#[test]
fn a_swimmer_can_stop_under_a_low_ceiling_and_leave_after_the_water_drains() {
    let mut pool = stopped_in_tunnel();
    let old_air = pool.actor.vitals.air;
    for x in 1..15 {
        pool.w.set(x, Y, 8, Air);
    }
    for _ in 0..4 {
        pool.turn(0., true, false);
        assert!(pool.player.swimming);
        assert!(pool.player.feet[1] <= FLOOR + 0.4001);
    }
    assert!(pool.actor.vitals.air > old_air);
    for _ in 0..30 {
        pool.turn(1., false, false);
    }
    assert!(pool.player.feet[0] > 10.3);
    assert!(!pool.player.swimming);
    assert!(!pool.player.obstructed_by_edit(&pool.w));
}

#[test]
fn reversing_a_channel_reverses_drift_and_the_faster_direction_of_travel() {
    for sign in [-1, 1] {
        let travel = |input: f32| {
            let mut pool = Pool::new(Air, 0, [8.5, FLOOR, 8.5]);
            for x in 2..=14 {
                for z in [7, 9] {
                    pool.w.set(x, Y, z, Stone);
                }
            }
            let source = 8 - 3 * sign;
            pool.w.set(source - sign, Y, 8, Stone);
            pool.life.change(&mut pool.w, [source, Y, 8], Water);
            for _ in 0..40 {
                pool.life.tick(&mut pool.w, &[pool.player.feet]);
            }
            assert_eq!(pool.w.get(8, Y, 8), Block::water(3));
            for _ in 0..10 {
                pool.turn(input * sign as f32, false, false);
            }
            (pool.player.feet[0] - 8.5) * sign as f32
        };
        let idle = travel(0.);
        let upstream = -travel(-1.);
        let downstream = travel(1.);
        assert!(
            idle > 0. && downstream > upstream && upstream > 0.,
            "sign={sign} idle={idle} upstream={upstream} downstream={downstream}"
        );
    }
}

#[test]
fn holding_forward_against_a_submerged_wall_cannot_launch_the_player() {
    for (liquid, depth) in [(Water, 1), (Water, 4), (Lava, 1)] {
        let ledge = Y + depth + 1;
        let mut pool = Pool::new(liquid, depth, [5.5, ledge as f32, 8.5]);
        for y in Y..ledge {
            pool.w.set(5, y, 8, Stone);
        }
        for y in Y..=ledge + 3 {
            pool.w.set(8, y, 8, Stone);
        }
        if liquid == Lava {
            pool.actor.gear.effects.push(Dose {
                effect: Effect::FireResistance,
                ticks: 200,
                amplifier: 0,
                splash: false,
            });
        }
        // Allow for the full four-block descent at the idle sink rate.
        for _ in 0..160 {
            let previous = pool.player.feet[1];
            pool.turn(1., false, false);
            assert!(pool.player.feet[1] <= previous + 0.001);
        }
        let [x, y, _] = pool.player.feet;
        assert!(
            (7.5..8.).contains(&x) && y == FLOOR,
            "{liquid:?} depth={depth} x={x} y={y}"
        );
        if liquid == Water {
            pool.turn(1., true, false);
            assert!(pool.player.feet[1] > FLOOR);
        } else {
            assert_eq!(pool.actor.vitals.fire_ticks, 0);
        }
    }
}

#[test]
fn a_single_layer_of_water_breaks_a_twelve_block_fall_without_bouncing() {
    for liquid in [Air, Water] {
        let mut pool = Pool::new(liquid, 1, [8.5, FLOOR + 12., 8.5]);
        for _ in 0..60 {
            let previous = pool.player.feet[1];
            pool.turn(0., false, false);
            assert!(pool.player.feet[1] <= previous + 0.001);
        }
        assert_eq!(pool.player.feet[1], FLOOR);
        assert_eq!(pool.actor.vitals.health == 20, liquid == Water);
    }
}
