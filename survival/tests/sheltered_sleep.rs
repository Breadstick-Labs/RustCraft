use rustcraft_survival::life::{
    Aim, Body, Command, Creature, Explorer, Feedback, Life, REST_TICKS,
};
use rustcraft_voxel::{Block::*, World};

fn bedroom() -> (World, Life, Explorer, Aim) {
    let mut w = World::new(123);
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            for y in 115..=118 {
                let wall = x.abs() == 2 || z.abs() == 2 || y == 115 || y == 118;
                w.set(x, y, z, if wall { Planks } else { Air });
            }
        }
    }
    w.set(0, 116, 0, BedHeadNorth);
    w.set(0, 116, 1, BedFootNorth);
    w.set(0, 116, -2, OakLeftDoorNorth);
    w.set(0, 117, -2, UpperOakLeftDoorNorth);
    let mut life = Life::default();
    life.set_world_time(15000);
    let aim = Aim {
        feet: [1.5, 116., 0.5],
        direction: [-1., -0.5, 0.],
        hit: Some(([0, 116, 0], [1, 116, 0])),
        slot: 0,
        can_place: false,
    };
    (w, life, Explorer::default(), aim)
}

#[test]
fn monsters_already_outside_block_entry_even_through_walls() {
    for monster in [Creature::Zombie, Creature::Skeleton] {
        let (mut w, mut life, mut actor, aim) = bedroom();
        life.entity([0.5, 116., -2.5], Body::Creature(monster), 20);
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        assert!(!actor.interaction.resting());
        assert_eq!(actor.interaction.message(life.time), Some(Feedback::Unsafe));
        assert_eq!(actor.bed, Some([0, 116, 0]));
    }
}

#[test]
fn approaching_monsters_do_not_interrupt_accepted_sleep() {
    for shared in [false, true] {
        let (mut w, mut life, mut actor, aim) = bedroom();
        if shared {
            life.begin_sleep_tick(std::iter::once(&actor));
        }
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        assert!(actor.interaction.resting());
        life.entity([3.5, 116., 0.5], Body::Creature(Creature::Skeleton), 20);
        life.time += REST_TICKS;
        if shared {
            life.finish_sleep_tick(&mut w, std::iter::once(&mut actor));
        } else {
            life.act(&mut w, &mut actor, aim, false, None);
        }
        assert_eq!(
            actor.interaction.message(life.time),
            Some(Feedback::Morning)
        );
        assert!(life.world_time() % 24000 < 12000);
    }
}

#[test]
fn releasing_use_with_a_sword_does_not_cancel_sleep_but_damage_does() {
    let (mut w, mut life, mut actor, aim) = bedroom();
    actor.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(267));
    life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
    assert!(actor.interaction.resting());
    life.act(&mut w, &mut actor, aim, false, Some(Command::ReleaseWeapon));
    assert!(actor.interaction.resting());
    actor.vitals.hit(2);
    life.act(&mut w, &mut actor, aim, false, None);
    assert!(!actor.interaction.resting());
    assert_eq!(
        actor.interaction.message(life.time),
        Some(Feedback::Interrupted)
    );
}
