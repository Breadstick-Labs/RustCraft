use rustcraft_survival::{
    Difficulty,
    life::{Explorer, Life},
};
use rustcraft_voxel::{Block, World, millwater, player::Player};

// Exercise the ordinary collision solver, swim stroke and breath clock.
fn walk_to(
    x: f32,
    player: &mut Player,
    world: &mut World,
    life: &mut Life,
    actor: &mut Explorer,
) -> i16 {
    let dir = (x - player.feet[0]).signum();
    player.yaw = dir * std::f32::consts::FRAC_PI_2;
    let mut air = actor.vitals.air;
    let mut jump = false;
    for _ in 0..900 {
        let start = player.feet[0];
        for _ in 0..3 {
            player.step(world, [0., 1.].into(), jump, 1. / 60.);
        }
        let at = player.feet;
        // Swim down under the lintel. Jump only at the banks and ledges.
        jump = (at[0] - start).abs() < 0.01 && !(39.0..45.0).contains(&at[0]);
        life.tick_players(world, [(&*actor, &*player)]);
        life.tick_actor(world, actor, at, true);
        life.take_changes();
        air = air.min(actor.vitals.air);
        assert_eq!(actor.vitals.health, 20, "at {at:?}");
        if (x - at[0]) * dir < 0.12 {
            return air;
        }
    }
    panic!("route blocked going to {x} at {:?}", player.feet);
}

#[test]
fn dive_walk_mark_unload_reopen_and_return_without_flight() {
    for seed in [64, 9472, 0, u64::MAX] {
        let mut world = World::new(seed);
        let h = millwater::deck(seed);
        let mut player = Player::in_world(&world);
        let mut actor = Explorer::default();
        let mut life = Life::default();
        life.rules.difficulty = Difficulty::Peaceful;
        let outward = walk_to(71.5, &mut player, &mut world, &mut life, &mut actor);
        assert!((1..300).contains(&outward));
        assert_eq!(actor.vitals.air, 300);
        let light = world.light_at([71, h + 1, 0], 0);
        assert!(light > 0);
        world.set(70, h + 1, 1, Block::BlueWool);
        let mut terrain = Vec::new();
        world.snapshot().write_to(&mut terrain).unwrap();
        for pos in world.loaded_positions().collect::<Vec<_>>() {
            world.unload(pos);
        }
        world.get(800, h, -300);
        world = World::from_bytes(&terrain).unwrap();
        (life, actor, player) =
            serde_json::from_slice(&serde_json::to_vec(&(&life, &actor, &player)).unwrap())
                .unwrap();
        assert_eq!(world.get(70, h + 1, 1), Block::BlueWool);
        assert_eq!(world.light_at([71, h + 1, 0], 0), light);
        let home = walk_to(0.5, &mut player, &mut world, &mut life, &mut actor);
        assert!((1..300).contains(&home));
        assert!(!actor.flying);
        println!(
            "seed {seed} round trip {} ticks, minimum air {outward}/{home}, hall light {light}",
            life.time
        );
    }
}
