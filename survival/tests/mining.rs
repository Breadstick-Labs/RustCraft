use rustcraft_survival::{
    Stack, harvest,
    life::{Aim, Body, Command, Creature, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, player::Player};

const STONE: [i32; 3] = [0, 114, -2];
fn aim() -> Aim {
    Aim {
        feet: [0.5, 113., 0.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((STONE, [0, 114, -1])),
        can_place: false,
    }
}

#[test]
fn stone_uses_material_speed_and_separate_environmental_penalties() {
    for (tool, ticks) in [(0, 150), (270, 23), (274, 12), (257, 8), (278, 6), (285, 4)] {
        let info = harvest(1, tool, false, true).unwrap();
        assert_eq!(info.ticks, ticks);
        assert_eq!(info.drop.is_some(), tool != 0);
    }
    assert_eq!(harvest(1, 278, true, true).unwrap().ticks, 29);
    assert_eq!(harvest(1, 278, false, false).unwrap().ticks, 29);
    assert_eq!(harvest(1, 278, true, false).unwrap().ticks, 141);
    assert_eq!(harvest(49, 278, false, true).unwrap().ticks, 188);
    assert_eq!(harvest(35, 359, false, true).unwrap().ticks, 5);
}

#[test]
fn changing_environment_preserves_work_and_switching_slots_does_not() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut world = World::new(7);
    world.set(0, 114, -2, Block::Stone);
    actor.pack.items.belt[0] = Some(Stack::one(274));
    actor.pack.items.belt[1] = actor.pack.items.belt[0];
    life.act(&mut world, &mut actor, aim(), true, None);
    let first = actor.progress;
    let mut player = Player::new(7);
    player.relocate(aim().feet);
    assert!(!player.grounded());
    life.act_from(&mut world, &mut actor, aim(), true, None, Some(&player));
    assert!((actor.progress / first - 1.2).abs() < 0.001);
    world.set(0, 114, 0, Block::Water);
    life.act_from(&mut world, &mut actor, aim(), true, None, Some(&player));
    assert!((actor.progress / first - 1.24).abs() < 0.001);
    world.set(0, 114, 0, Block::Air);
    life.act(&mut world, &mut actor, Aim { slot: 1, ..aim() }, true, None);
    assert_eq!(actor.progress, first);
    life.act(&mut world, &mut actor, aim(), false, None);
    assert_eq!(actor.progress, 0.);
}

#[test]
fn held_mining_pauses_after_break_and_fresh_click_starts_immediately() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut world = World::new(7);
    world.set(0, 114, -2, Block::Stone);
    actor.pack.items.belt[0] = Some(Stack::one(278));
    for i in 1..=6 {
        let out = life.act(&mut world, &mut actor, aim(), true, None);
        assert_eq!(out.changed.is_some(), i == 6);
    }
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
    world.set(0, 114, -2, Block::Stone);
    for _ in 0..5 {
        life.act(&mut world, &mut actor, aim(), true, None);
        assert_eq!(actor.mining_cell(), None);
    }
    life.act(&mut world, &mut actor, aim(), true, None);
    assert_eq!(actor.mining_cell(), Some(STONE));
    actor.mode = Mode::Creative;
    let click = Some(Command::Attack);
    assert_eq!(
        life.act(&mut world, &mut actor, aim(), true, click).changed,
        Some(STONE)
    );
    world.set(0, 114, -2, Block::Stone);
    assert_eq!(
        life.act(&mut world, &mut actor, aim(), true, None).changed,
        None
    );
    assert_eq!(
        life.act(&mut world, &mut actor, aim(), true, click).changed,
        Some(STONE)
    );
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
}

#[test]
fn one_swing_cannot_damage_an_entity_and_the_block_behind_it() {
    for mode in [Mode::Survival, Mode::Creative] {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        let mut world = World::new(7);
        world.set(0, 114, -2, Block::Stone);
        life.entity([0.5, 113., -0.35], Body::Creature(Creature::Zombie), 20);
        actor.pack.items.belt[0] = Some(Stack::one(261));
        for command in [Some(Command::Attack), None, Some(Command::Attack)] {
            let out = life.act(&mut world, &mut actor, aim(), true, command);
            assert!(out.changed.is_none());
            assert_eq!(actor.mining_cell(), None);
        }
        assert_eq!(life.entities[0].health, 19);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 0);
        life.entities[0].at[2] = -2.45;
        life.act(&mut world, &mut actor, aim(), true, Some(Command::Attack));
        assert_eq!(life.entities[0].health, 19);
        assert_eq!(world.get(0, 114, -2) == Block::Air, mode == Mode::Creative);
    }
}
